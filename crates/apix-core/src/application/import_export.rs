//! ImportPlan sessions, apply-import orchestration and cURL export use cases.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::*;
use crate::domain::{
    self, export_invalid, import_invalid, import_too_large, CurlExport, ExistingImportSource,
    ImportApplyResult, ImportApplyWrite, ImportConflict, ImportConflictPolicy,
    ImportCreatedRequest, ImportDiagnostic, ImportPlanInput, ImportPlanItemView, ImportPlanView,
    ImportSkippedItem, ImportVariableToConfirm, ImportWriteItem, MappingCategory, MappingReport,
    ParsedImport, ParsedImportItem, RequestDefinition, VariableScopes,
};

#[derive(Default)]
pub(super) struct ImportSessions {
    pub(super) workspace_id: Option<String>,
    pub(super) plans: HashMap<String, ImportPlanSession>,
}

pub(super) struct ImportPlanSession {
    created: Instant,
    items: Vec<ParsedImportItem>,
    collection_variables: Vec<KeyValue>,
    report: MappingReport,
    applied: Option<AppliedImportCache>,
}

#[derive(Clone)]
struct AppliedImportCache {
    collection_id: String,
    collection_name: String,
    created: Vec<ImportCreatedRequest>,
    skipped: Vec<ImportSkippedItem>,
    conflicts: Vec<ImportConflict>,
    report: MappingReport,
}

fn purge_expired(sessions: &mut ImportSessions, ttl: std::time::Duration) {
    sessions
        .plans
        .retain(|_, plan| plan.created.elapsed() < ttl);
}

fn evict_oldest_applied(sessions: &mut ImportSessions) -> bool {
    let oldest = sessions
        .plans
        .iter()
        .filter(|(_, plan)| plan.applied.is_some())
        .min_by_key(|(_, plan)| plan.created)
        .map(|(plan_id, _)| plan_id.clone());
    match oldest {
        Some(plan_id) => sessions.plans.remove(&plan_id).is_some(),
        None => false,
    }
}

fn update_item_status_entry(report: &mut MappingReport, item: &ParsedImportItem) {
    if item.status == MappingCategory::Partial {
        for entry in report.entries.iter_mut() {
            if entry.source_path == item.source_path
                && entry.category == MappingCategory::Complete
                && entry.message == "Imported completely"
            {
                entry.category = MappingCategory::Partial;
                entry.message = "Imported with diagnostics".to_owned();
            }
        }
    }
    if item.status == MappingCategory::Unsupported {
        for entry in report.entries.iter_mut() {
            if entry.source_path == item.source_path
                && matches!(
                    entry.category,
                    MappingCategory::Complete | MappingCategory::Partial
                )
            {
                entry.category = MappingCategory::Unsupported;
                entry.message = "Request could not be imported".to_owned();
            }
        }
    }
    report.recompute_summary();
}

/// Adds empty collection variables and confirmations for template variables referenced by
/// imported drafts but not defined by the source. This guarantees preview never shows dangling
/// `{{...}}` without a visible confirmation entry.
fn augment_unresolved_variables(parsed: &mut ParsedImport) {
    let mut defined: Vec<String> = parsed
        .collection_variables
        .iter()
        .filter(|row| row.enabled)
        .map(|row| row.key.clone())
        .collect();
    for item_index in 0..parsed.items.len() {
        let names = match &parsed.items[item_index].draft {
            Some(draft) => domain::request_template_variables(draft),
            None => continue,
        };
        let mut new_diagnostics = Vec::new();
        for name in names {
            if defined.iter().any(|key| key == &name) {
                continue;
            }
            defined.push(name.clone());
            parsed
                .collection_variables
                .push(KeyValue::enabled(name.clone(), String::new()));
            if !parsed
                .variables_to_confirm
                .iter()
                .any(|entry| entry.key == name)
            {
                parsed.variables_to_confirm.push(ImportVariableToConfirm {
                    key: name.clone(),
                    suggested_value: String::new(),
                    source_path: parsed.items[item_index].source_path.clone(),
                });
            }
            new_diagnostics.push(ImportDiagnostic::new(
                MappingCategory::VariableToConfirm,
                parsed.items[item_index].source_path.clone(),
                format!("Variable '{{{{{name}}}}}' has no value; confirm it before applying"),
            ));
        }
        if !new_diagnostics.is_empty() {
            for diagnostic in new_diagnostics {
                parsed.items[item_index]
                    .diagnostics
                    .push(diagnostic.clone());
                parsed.report.push(diagnostic);
            }
            parsed.items[item_index].status = ParsedImportItem::primary_status(
                parsed.items[item_index].draft.is_some(),
                &parsed.items[item_index].diagnostics,
            );
            let item = parsed.items[item_index].clone();
            update_item_status_entry(&mut parsed.report, &item);
        }
    }
}

fn source_conflicts_for_preview(
    items: &[ParsedImportItem],
    existing: &[ExistingImportSource],
) -> Vec<ImportConflict> {
    let mut conflicts = Vec::new();
    for item in items {
        let Some(source) = &item.source else {
            continue;
        };
        if let Some(found) = existing
            .iter()
            .find(|row| row.source.kind == source.kind && row.source.key == source.key)
        {
            conflicts.push(ImportConflict {
                item_id: item.item_id.clone(),
                source_path: item.source_path.clone(),
                source_kind: source.kind,
                source_key: source.key.clone(),
                existing_request_id: found.request_id.clone(),
                action: "sourceConflict".to_owned(),
            });
        }
    }
    conflicts
}

fn validate_variables(variables: &[KeyValue]) -> Result<(), AppError> {
    if variables.len() > 1000 {
        return Err(import_too_large(
            "Import collection variables exceed the 1000-row limit",
        ));
    }
    let mut issues = domain::validate_plain_variable_rows(variables, "variables");
    for (index, row) in variables.iter().enumerate() {
        if domain::has_forbidden_control(&row.key) || domain::has_forbidden_control(&row.value) {
            issues.push(FieldIssue::new(
                format!("variables[{index}]"),
                "Variable keys and values must not contain control characters",
            ));
        }
        if domain::is_sensitive_variable_name(&row.key)
            && !row.value.is_empty()
            && !domain::is_variable_placeholder(&row.value)
        {
            issues.push(FieldIssue::new(
                format!("variables[{index}].value"),
                "Sensitive variables must be configured through Auth or environment secrets",
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        let mut error = import_invalid("Import variables validation failed");
        error.field_errors = issues;
        Err(error)
    }
}

fn validate_selected_drafts(
    selected: &[&ParsedImportItem],
    variables: &[KeyValue],
    application: &Application,
) -> Result<Vec<ImportWriteItem>, AppError> {
    let mut write_items = Vec::with_capacity(selected.len());
    let mut issues: Vec<FieldIssue> = Vec::new();
    for item in selected {
        let Some(mut draft) = item.draft.clone() else {
            issues.push(FieldIssue::new(
                format!("selectedItemIds.{}", item.item_id),
                "Unsupported items cannot be applied",
            ));
            continue;
        };
        let name = match domain::normalize_request_name(&item.name) {
            Ok(name) => name,
            Err(issue) => {
                issues.push(FieldIssue::new(
                    format!("{}.{}", item.item_id, issue.field),
                    issue.message,
                ));
                continue;
            }
        };
        draft.name = Some(name);
        draft.id = None;
        draft.base_revision = None;
        let scopes = VariableScopes {
            collection: variables,
            ..VariableScopes::default()
        };
        let resolved = match domain::resolve_request_draft_variables_with_scopes(
            &draft,
            scopes,
            application.inner.deps.keychain.as_ref(),
            &domain::DeterministicDynamicValues,
        ) {
            Ok(resolved) => resolved,
            Err(error) => {
                if error.field_errors.is_empty() {
                    issues.push(FieldIssue::new(
                        item.item_id.clone(),
                        "Imported request variables could not be resolved",
                    ));
                } else {
                    for issue in &error.field_errors {
                        issues.push(FieldIssue::new(
                            format!("{}.{}", item.item_id, issue.field),
                            issue.message.clone(),
                        ));
                    }
                }
                continue;
            }
        };
        let draft_issues = domain::validate_request_content(&resolved.draft);
        if !draft_issues.is_empty() {
            for issue in draft_issues {
                issues.push(FieldIssue::new(
                    format!("{}.{}", item.item_id, issue.field),
                    issue.message,
                ));
            }
            continue;
        }
        write_items.push(ImportWriteItem {
            item_id: item.item_id.clone(),
            source_path: item.source_path.clone(),
            folder_path: item.folder_path.clone(),
            draft,
            source: item.source.clone(),
        });
    }
    if !issues.is_empty() {
        let mut error = import_invalid(
            "Import validation failed; resolve highlighted items or edit confirm variables",
        );
        error.field_errors = issues;
        return Err(error);
    }
    Ok(write_items)
}

fn request_definition_to_draft(definition: RequestDefinition) -> RequestDraft {
    RequestDraft {
        id: None,
        name: definition.name,
        method: definition.method,
        url: definition.url,
        query: definition.query,
        headers: definition.headers,
        body_kind: definition.body_kind,
        body: definition.body,
        form_fields: definition.form_fields,
        path_params: definition.path_params,
        multipart_fields: definition.multipart_fields,
        body_file_name: definition.body_file_name,
        graphql_variables: definition.graphql_variables,
        graphql_operation_name: definition.graphql_operation_name,
        variables: definition.variables,
        hooks: definition.hooks,
        timeout_ms: definition.timeout_ms,
        base_revision: Some(definition.revision),
        auth_mode: definition.auth_mode,
        auth_ref: definition.auth_ref,
        network: definition.network,
    }
}

impl Application {
    pub async fn import_plan_create(
        &self,
        input: ImportPlanInput,
    ) -> Result<ImportPlanView, AppError> {
        input.validate()?;
        let mut sessions = self.inner.import_sessions.lock().await;
        purge_expired(&mut sessions, self.inner.import_plan_ttl);
        while sessions.plans.len() >= domain::import_limits::MAX_IMPORT_PLANS
            && evict_oldest_applied(&mut sessions)
        {}
        if sessions.plans.len() >= domain::import_limits::MAX_IMPORT_PLANS {
            return Err(import_too_large(
                "Too many pending import previews; discard one and retry",
            ));
        }
        let mut parsed = self.inner.deps.import_parser.parse(&input)?;
        if parsed.items.len() > domain::import_limits::MAX_IMPORT_ITEMS {
            return Err(import_too_large("Import exceeds the 10000-item limit"));
        }
        let mut seen_ids = HashSet::new();
        for (index, item) in parsed.items.iter_mut().enumerate() {
            if item.item_id.is_empty() || !seen_ids.insert(item.item_id.clone()) {
                item.item_id = format!("item-{}", index + 1);
                while !seen_ids.insert(item.item_id.clone()) {
                    item.item_id = format!("item-{}-{}", index + 1, seen_ids.len() + 1);
                }
            }
        }
        augment_unresolved_variables(&mut parsed);
        let existing_sources = self.inner.deps.workspace.existing_import_sources().await?;
        let existing_collection_names = self
            .inner
            .deps
            .workspace
            .existing_collection_names()
            .await?;
        let collection_name_exists = existing_collection_names
            .iter()
            .any(|name| name == &parsed.collection_name);
        let conflicts = source_conflicts_for_preview(&parsed.items, &existing_sources);
        let plan_id = self.inner.deps.ids.next_id("imp");
        let view = ImportPlanView {
            plan_id: plan_id.clone(),
            format: parsed.format,
            version: parsed.version.clone(),
            source_name: parsed.source_name.clone(),
            collection_name: parsed.collection_name.clone(),
            collection_name_exists,
            items: parsed
                .items
                .iter()
                .map(|item| ImportPlanItemView {
                    item_id: item.item_id.clone(),
                    source_path: item.source_path.clone(),
                    folder_path: item.folder_path.clone(),
                    name: item.name.clone(),
                    method: item.method.clone(),
                    url: item.preview_url.clone(),
                    selected: item.selected,
                    status: item.status,
                    diagnostics: item.diagnostics.clone(),
                })
                .collect(),
            collection_variables: parsed.collection_variables.clone(),
            variables_to_confirm: parsed.variables_to_confirm.clone(),
            report: parsed.report.clone(),
            conflicts,
        };
        sessions.plans.insert(
            plan_id,
            ImportPlanSession {
                created: Instant::now(),
                items: parsed.items,
                collection_variables: parsed.collection_variables,
                report: parsed.report,
                applied: None,
            },
        );
        Ok(view)
    }

    pub async fn import_plan_discard(&self, plan_id: &str) -> Result<(), AppError> {
        let mut sessions = self.inner.import_sessions.lock().await;
        purge_expired(&mut sessions, self.inner.import_plan_ttl);
        match sessions.plans.get(plan_id) {
            Some(plan) if plan.created.elapsed() < self.inner.import_plan_ttl => {
                sessions.plans.remove(plan_id);
                Ok(())
            }
            Some(_) => {
                sessions.plans.remove(plan_id);
                Err(domain::import_plan_expired())
            }
            None => Err(domain::import_plan_not_found()),
        }
    }

    pub async fn import_apply(
        &self,
        plan_id: &str,
        selected_item_ids: Vec<String>,
        collection_name: &str,
        conflict_policy: ImportConflictPolicy,
        variables: Option<Vec<KeyValue>>,
    ) -> Result<ImportApplyResult, AppError> {
        if selected_item_ids.is_empty() {
            return Err(import_invalid(
                "Select at least one import item before applying",
            ));
        }
        let mut sessions = self.inner.import_sessions.lock().await;
        purge_expired(&mut sessions, self.inner.import_plan_ttl);
        let Some(session) = sessions.plans.get(plan_id) else {
            return Err(domain::import_plan_not_found());
        };
        if session.created.elapsed() >= self.inner.import_plan_ttl {
            sessions.plans.remove(plan_id);
            return Err(domain::import_plan_expired());
        }
        if let Some(cached) = &session.applied {
            let mut result = ImportApplyResult {
                collection_id: cached.collection_id.clone(),
                collection_name: cached.collection_name.clone(),
                created: cached.created.clone(),
                skipped: cached.skipped.clone(),
                conflicts: cached.conflicts.clone(),
                report: cached.report.clone(),
                workspace: WorkspaceView {
                    workspace_id: String::new(),
                    workspace_name: String::new(),
                    format_version: domain::limits::WORKSPACE_FORMAT_VERSION,
                    collections: Vec::new(),
                    requests: Vec::new(),
                },
            };
            drop(sessions);
            result.workspace = self.inner.deps.workspace.open().await?;
            return Ok(result);
        }
        let selected_set: HashSet<String> = selected_item_ids.into_iter().collect();
        let known: HashSet<String> = session
            .items
            .iter()
            .map(|item| item.item_id.clone())
            .collect();
        if let Some(unknown) = selected_set.iter().find(|id| !known.contains(*id)) {
            let mut error = import_invalid("Selected import item was not found");
            error.field_errors = vec![FieldIssue::new(
                format!("selectedItemIds.{unknown}"),
                "Unknown import item",
            )];
            return Err(error);
        }
        let normalized_name = match domain::normalize_collection_name(collection_name) {
            Ok(name) => name,
            Err(issue) => {
                let mut error = import_invalid("Collection name is invalid");
                error.field_errors = vec![FieldIssue::new(
                    format!("collectionName.{}", issue.field),
                    issue.message,
                )];
                return Err(error);
            }
        };
        let variables = variables.unwrap_or_else(|| session.collection_variables.clone());
        validate_variables(&variables)?;
        let selected_items: Vec<&ParsedImportItem> = session
            .items
            .iter()
            .filter(|item| selected_set.contains(&item.item_id))
            .collect();
        if selected_items.is_empty() {
            return Err(import_invalid(
                "No selected import item exists in this plan",
            ));
        }
        let write_items = validate_selected_drafts(&selected_items, &variables, self)?;
        let write = ImportApplyWrite {
            collection_name: normalized_name,
            collection_variables: variables,
            items: write_items,
            conflict_policy,
        };
        let write_result = self.inner.deps.workspace.apply_import(write).await?;
        let workspace_view = self.inner.deps.workspace.open().await?;
        let mut report = session.report.clone();
        for skipped in &write_result.skipped {
            report.push(ImportDiagnostic::new(
                MappingCategory::SourceConflict,
                skipped.source_path.clone(),
                "Skipped because an existing request has the same import source (policy: skip)",
            ));
        }
        for conflict in &write_result.conflicts {
            if conflict.action == "keepBoth" {
                report.push(ImportDiagnostic::new(
                    MappingCategory::SourceConflict,
                    conflict.source_path.clone(),
                    "Existing request shares the import source; keepBoth created a new request",
                ));
            }
        }
        let cache = AppliedImportCache {
            collection_id: write_result.collection_id.clone(),
            collection_name: write_result.collection_name.clone(),
            created: write_result.created.clone(),
            skipped: write_result.skipped.clone(),
            conflicts: write_result.conflicts.clone(),
            report: report.clone(),
        };
        if let Some(session) = sessions.plans.get_mut(plan_id) {
            session.applied = Some(cache);
        }
        Ok(ImportApplyResult {
            collection_id: write_result.collection_id,
            collection_name: write_result.collection_name,
            created: write_result.created,
            skipped: write_result.skipped,
            conflicts: write_result.conflicts,
            report,
            workspace: workspace_view,
        })
    }

    pub async fn request_export_curl(
        &self,
        request_id: Option<&str>,
        draft: Option<RequestDraft>,
    ) -> Result<CurlExport, AppError> {
        match (request_id, draft) {
            (Some(id), None) => {
                if !domain::is_safe_local_id(id) || !id.starts_with("req-") {
                    return Err(export_invalid("Invalid saved request id for export"));
                }
                let definition = self
                    .inner
                    .deps
                    .workspace
                    .load_request(&RequestId(id.to_owned()))
                    .await?;
                let draft = request_definition_to_draft(definition);
                domain::export_request_curl(&draft)
            }
            (None, Some(draft)) => domain::export_request_curl(&draft),
            (Some(_), Some(_)) => Err(export_invalid(
                "Provide either requestId or draft, not both",
            )),
            (None, None) => Err(export_invalid(
                "Provide a saved requestId or the current draft to export",
            )),
        }
    }
}
