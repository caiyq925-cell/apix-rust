//! Pure v1 → v2 model mapping. Filesystem orchestration (scan/backup/atomic replace/rollback)
//! belongs to S1b; this module only transforms validated domain models losslessly.

use std::collections::BTreeSet;

use super::*;

/// Model migration contract implemented by `HttpRequestModelMigratorV1ToV2`. S1b invokes the
/// same implementation for every scanned v1 document.
pub trait RequestModelMigrator {
    fn migrate_request(&self, source: &RequestDefinition) -> RequestDefinitionV2;
    fn migrate_saved_example_request(&self, source: &SavedExampleRequest) -> RequestContentV2;
    fn migrate_saved_example(&self, source: &SavedExample) -> SavedExampleV2;
    fn migrate_collection(
        &self,
        source: &Collection,
        generated_revision: &str,
    ) -> Result<CollectionV2, AppError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HttpRequestModelMigratorV1ToV2;

impl RequestModelMigrator for HttpRequestModelMigratorV1ToV2 {
    fn migrate_request(&self, source: &RequestDefinition) -> RequestDefinitionV2 {
        migrate_request_v1_to_v2(source)
    }

    fn migrate_saved_example_request(&self, source: &SavedExampleRequest) -> RequestContentV2 {
        migrate_saved_example_request_v1_to_v2(source)
    }

    fn migrate_saved_example(&self, source: &SavedExample) -> SavedExampleV2 {
        migrate_saved_example_v1_to_v2(source)
    }

    fn migrate_collection(
        &self,
        source: &Collection,
        generated_revision: &str,
    ) -> Result<CollectionV2, AppError> {
        migrate_collection_v1_to_v2(source, generated_revision)
    }
}

fn auth_envelope(mode: Option<AuthMode>, reference: Option<String>) -> Option<AuthEnvelopeV2> {
    if mode.is_none() && reference.is_none() {
        None
    } else {
        Some(AuthEnvelopeV2 { mode, reference })
    }
}

fn metadata_from_import_source(source: Option<&ImportSource>) -> MetadataV2 {
    match source {
        Some(source) => MetadataV2 {
            source: Some(source.clone()),
            ..MetadataV2::default()
        },
        None => MetadataV2::default(),
    }
}

#[allow(clippy::too_many_arguments)]
fn http_extension(
    method: &str,
    url: &str,
    query: &[KeyValue],
    headers: &[KeyValue],
    body_kind: BodyKind,
    body: &str,
    form_fields: &[KeyValue],
    path_params: &[KeyValue],
    multipart_fields: &[MultipartField],
    body_file_name: Option<&str>,
    graphql_variables: &str,
    graphql_operation_name: Option<&str>,
) -> HttpExtensionV2 {
    HttpExtensionV2 {
        method: normalize_method(method),
        url: url.to_owned(),
        query: query.to_vec(),
        headers: headers.to_vec(),
        body_kind,
        body: body.to_owned(),
        form_fields: form_fields.to_vec(),
        path_params: path_params.to_vec(),
        multipart_fields: multipart_fields.to_vec(),
        body_file_name: body_file_name.map(str::to_owned),
        graphql_variables: graphql_variables.to_owned(),
        graphql_operation_name: graphql_operation_name.map(str::to_owned),
    }
}

fn build_content(
    extension: HttpExtensionV2,
    auth: Option<AuthEnvelopeV2>,
    variables: &[KeyValue],
    scripts: ScriptsV2,
    execution: ExecutionV2,
) -> RequestContentV2 {
    RequestContentV2 {
        protocol: ProtocolType::Http,
        auth,
        variables: variables.to_vec(),
        scripts,
        execution,
        extension: ProtocolExtensionV2::Http(extension),
    }
}

pub fn migrate_request_v1_to_v2(source: &RequestDefinition) -> RequestDefinitionV2 {
    let extension = http_extension(
        &source.method,
        &source.url,
        &source.query,
        &source.headers,
        source.body_kind,
        &source.body,
        &source.form_fields,
        &source.path_params,
        &source.multipart_fields,
        source.body_file_name.as_deref(),
        &source.graphql_variables,
        source.graphql_operation_name.as_deref(),
    );
    let content = build_content(
        extension,
        auth_envelope(source.auth_mode, source.auth_ref.clone()),
        &source.variables,
        ScriptsV2 {
            pre_request: source.hooks.pre_request.clone(),
            post_response: source.hooks.post_response.clone(),
        },
        ExecutionV2 {
            timeout_ms: source.timeout_ms,
            network: source.network.clone(),
        },
    );
    RequestDefinitionV2 {
        id: source.id.clone(),
        revision: source.revision.clone(),
        name: source.name.clone(),
        description: None,
        metadata: metadata_from_import_source(source.import_source.as_ref()),
        content,
    }
}

pub fn migrate_saved_example_request_v1_to_v2(source: &SavedExampleRequest) -> RequestContentV2 {
    let extension = http_extension(
        &source.method,
        &source.url,
        &source.query,
        &source.headers,
        source.body_kind,
        &source.body,
        &source.form_fields,
        &source.path_params,
        &source.multipart_fields,
        source.body_file_name.as_deref(),
        &source.graphql_variables,
        source.graphql_operation_name.as_deref(),
    );
    build_content(
        extension,
        auth_envelope(source.auth_mode, source.auth_ref.clone()),
        &source.variables,
        ScriptsV2 {
            pre_request: source.pre_request_script.clone(),
            post_response: source.post_response_script.clone(),
        },
        ExecutionV2 {
            timeout_ms: source.timeout_ms,
            network: source.network.clone(),
        },
    )
}

pub fn migrate_saved_example_v1_to_v2(source: &SavedExample) -> SavedExampleV2 {
    SavedExampleV2 {
        id: source.id.clone(),
        request_id: source.request_id.clone(),
        revision: source.revision.clone(),
        order: source.order,
        name: source.name.clone(),
        request: migrate_saved_example_request_v1_to_v2(&source.request),
        response: source.response.clone(),
    }
}

/// Explicit legacy `requestIds` → `nodes` upgrade used when a collection has no `nodes`/revision.
pub fn legacy_request_ids_to_nodes(
    request_ids: &[String],
) -> Result<Vec<CollectionNode>, AppError> {
    let mut issues = Vec::new();
    let mut seen = BTreeSet::new();
    let mut nodes = Vec::with_capacity(request_ids.len());
    for (index, request_id) in request_ids.iter().enumerate() {
        if !is_safe_local_id(request_id) || !request_id.starts_with("req-") {
            issues.push(FieldIssue::new(
                format!("requestIds[{index}]"),
                "Request id must be a stable req- identifier",
            ));
            continue;
        }
        if !seen.insert(request_id.clone()) {
            issues.push(FieldIssue::new(
                format!("requestIds[{index}]"),
                "Duplicate request id",
            ));
            continue;
        }
        nodes.push(CollectionNode::Request {
            request_id: request_id.clone(),
        });
    }
    issues.extend(validate_collection_tree(&nodes));
    if !issues.is_empty() {
        return Err(AppError::validation("Collection migration failed", issues));
    }
    Ok(nodes)
}

/// Converts a validated v1 collection to v2. Collections that already have `nodes` keep their
/// revision and node order unchanged; legacy `requestIds` collections are upgraded to root
/// request nodes with the caller-generated `rev-<32hex>`.
pub fn migrate_collection_v1_to_v2(
    source: &Collection,
    generated_revision: &str,
) -> Result<CollectionV2, AppError> {
    let (revision, nodes) = match &source.revision {
        Some(revision) => (revision.clone(), source.nodes.clone()),
        None => {
            if !is_safe_revision(generated_revision) {
                return Err(AppError::validation(
                    "Collection migration failed",
                    vec![FieldIssue::new(
                        "revision",
                        "Generated collection revision must be rev- followed by 32 lowercase hex characters",
                    )],
                ));
            }
            let request_ids = collection_request_ids(&source.nodes);
            let nodes = legacy_request_ids_to_nodes(&request_ids)?;
            (generated_revision.to_owned(), nodes)
        }
    };
    let target = CollectionV2 {
        id: source.id.clone(),
        name: source.name.clone(),
        revision,
        auth_mode: source.auth_mode,
        auth_ref: source.auth_ref.clone(),
        nodes,
    };
    let issues = validate_collection_v2(&target);
    if !issues.is_empty() {
        return Err(AppError::validation("Collection migration failed", issues));
    }
    Ok(target)
}
