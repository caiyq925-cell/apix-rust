//! Postman v3 Local View basic importer. Reads user-selected relative file sets only;
//! examples, mocks, datasets, environments and scripts are reported, never executed.

use std::collections::{BTreeMap, BTreeSet};

use apix_core::domain::{
    import_invalid, is_supported_method, normalize_method, project_template_url_with_query,
    redact_import_url, sanitize_import_name, AppError, BodyKind, ImportDiagnostic, ImportFormat,
    ImportInputFile, ImportPlanInput, ImportSource, MappingCategory, ParsedImport, RequestDraft,
    RequestHooks,
};
use serde_json::Value;

use super::postman_v3_support::*;
use super::{
    assemble_report, default_collection_name, finalize_item, normalize_query_with_diagnostics,
};

pub(super) fn looks_like_v3_file_set(files: &[ImportInputFile]) -> bool {
    files.iter().any(|file| {
        file.path.ends_with(".request.yaml")
            || file.path.ends_with(".resources/definition.yaml")
            || file.path == ".resources/definition.yaml"
            || file.path.ends_with("/definition.yaml") && file.path.contains(".resources/")
    })
}

pub(super) fn parse(input: &ImportPlanInput) -> Result<ParsedImport, AppError> {
    let mut files = input.files.clone();
    if files.is_empty() {
        return Err(import_invalid(
            "Postman v3 import requires a Local View directory file set",
        ));
    }
    strip_root_prefix(&mut files);
    let file_map: BTreeMap<String, String> = files
        .iter()
        .map(|file| (file.path.clone(), file.content.clone()))
        .collect();
    let mut consumed = BTreeSet::new();
    let mut extras = Vec::new();

    let root_def_path = ".resources/definition.yaml";
    let root_def = if let Some(content) = file_map.get(root_def_path) {
        consumed.insert(root_def_path.to_owned());
        Some(parse_yaml_file(root_def_path, content)?)
    } else if let Some(content) = file_map.get("definition.yaml") {
        consumed.insert("definition.yaml".to_owned());
        Some(parse_yaml_file("definition.yaml", content)?)
    } else {
        extras.push(ImportDiagnostic::new(
            MappingCategory::SourceConflict,
            root_def_path,
            "Collection definition.yaml is missing",
        ));
        None
    };
    let mut collection_variables = Vec::new();
    if let Some(root_def) = &root_def {
        collection_variables.extend(parse_collection_variables_value(
            root_def,
            &mut extras,
            "variables",
        ));
        if root_def.get("scripts").is_some() || root_def.get("events").is_some() {
            extras.push(ImportDiagnostic::new(
                MappingCategory::LostScript,
                "collection.scripts",
                "Collection-level scripts were reported only and not executed",
            ));
        }
    }
    if let Some(content) = file_map
        .get("variables.yaml")
        .or_else(|| file_map.get(".resources/variables.yaml"))
    {
        let path = if file_map.contains_key("variables.yaml") {
            "variables.yaml"
        } else {
            ".resources/variables.yaml"
        };
        consumed.insert(path.to_owned());
        let value = parse_yaml_file(path, content)?;
        collection_variables.extend(parse_collection_variables_value(&value, &mut extras, path));
    }

    let mut folder_defs: BTreeMap<String, Value> = BTreeMap::new();
    let mut native_ids: BTreeMap<String, String> = BTreeMap::new();
    for (path, content) in &file_map {
        if path.ends_with(".resources/definition.yaml") && path != root_def_path {
            let dir = path
                .strip_suffix("/.resources/definition.yaml")
                .unwrap_or(path);
            consumed.insert(path.clone());
            let value = parse_yaml_file(path, content)?;
            if let Some(id) = value
                .get("id")
                .or_else(|| value.get("$id"))
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
            {
                if let Some(previous) = native_ids.insert(id.to_owned(), path.clone()) {
                    extras.push(ImportDiagnostic::new(
                        MappingCategory::SourceConflict,
                        path,
                        format!("Duplicate resource id also defined at {previous}"),
                    ));
                }
            }
            folder_defs.insert(dir.to_owned(), value);
        }
    }

    let mut request_paths: Vec<String> = file_map
        .keys()
        .filter(|path| {
            path.ends_with(".request.yaml")
                && !path.split('/').any(|segment| segment == ".resources")
        })
        .cloned()
        .collect();
    request_paths.sort();
    let mut missing_folder_defs = BTreeSet::new();
    for path in &request_paths {
        let dirs: Vec<&str> = path.split('/').collect();
        for depth in 1..dirs.len() {
            let dir = dirs[..depth].join("/");
            if !folder_defs.contains_key(&dir) {
                missing_folder_defs.insert(dir);
            }
        }
    }

    let mut items = Vec::new();
    let mut item_counter = 0usize;
    for path in &request_paths {
        consumed.insert(path.clone());
        let content = &file_map[path];
        let value = parse_yaml_file(path, content)?;
        let mut diagnostics = Vec::new();
        let kind = value.get("$kind").and_then(Value::as_str).unwrap_or("");
        if kind != "http-request" {
            extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                path,
                "Resource with .request.yaml suffix is not an http-request",
            ));
            continue;
        }
        if let Some(id) = value
            .get("id")
            .or_else(|| value.get("$id"))
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
        {
            if let Some(previous) = native_ids.insert(id.to_owned(), path.clone()) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::SourceConflict,
                    path,
                    format!("Duplicate resource id also defined at {previous}"),
                ));
            }
        }
        let dirs: Vec<&str> = path.split('/').collect();
        let mut folder_path = Vec::new();
        for depth in 1..dirs.len() {
            let dir = dirs[..depth].join("/");
            let name = folder_display_name(&folder_defs, &dir);
            folder_path.push(name);
            if missing_folder_defs.contains(&dir) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Partial,
                    format!("{dir}/.resources/definition.yaml"),
                    format!(
                        "Folder '{dir}' is missing its definition.yaml; directory name was used"
                    ),
                ));
            }
        }
        let fallback_name = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .strip_suffix(".request.yaml")
            .unwrap_or(path);
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.trim().is_empty())
            .map(|name| sanitize_import_name(name, fallback_name, 128))
            .unwrap_or_else(|| sanitize_import_name(fallback_name, "Postman Request", 128));
        let method = normalize_method(value.get("method").and_then(Value::as_str).unwrap_or("GET"));
        if !is_supported_method(&method) {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("{path}.method"),
                format!("Method {method} is not supported by APIX"),
            ));
        }
        let raw_url = value.get("url").and_then(Value::as_str).unwrap_or("");
        if raw_url.trim().is_empty() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                path,
                "Request URL is missing",
            ));
            item_counter += 1;
            items.push(finalize_item(
                format!("item-{item_counter}"),
                path.clone(),
                &name,
                None,
                String::new(),
                folder_path,
                diagnostics,
                false,
            ));
            continue;
        }
        let query_defs = parse_query_defs(&value);
        let (base_url, query, _preview_url) = match normalize_query_with_diagnostics(
            raw_url,
            &query_defs,
            &format!("{path}.url"),
            &mut diagnostics,
        ) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    path,
                    error.message,
                ));
                item_counter += 1;
                items.push(finalize_item(
                    format!("item-{item_counter}"),
                    path.clone(),
                    &name,
                    None,
                    String::new(),
                    folder_path,
                    diagnostics,
                    false,
                ));
                continue;
            }
        };
        let headers = parse_headers(&value, &mut diagnostics, path);
        let (
            body_kind,
            body,
            form_fields,
            multipart_fields,
            graphql_variables,
            graphql_operation_name,
        ) = match parse_body(&value, &mut diagnostics, path) {
            Ok(parts) => parts,
            Err(error) => {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    format!("{path}.body"),
                    error.message,
                ));
                (
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                )
            }
        };
        let mut path_params = parse_path_params(&value, &mut diagnostics);
        ensure_path_placeholders(&base_url, &mut path_params, &mut diagnostics);
        if let Some(auth) = value.get("auth").filter(|auth| !auth.is_null()) {
            let auth_type = auth
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                format!("{path}.auth"),
                format!("Postman v3 authentication type '{auth_type}' was reported only; configure Auth manually"),
            ));
        }
        if value.get("event").is_some()
            || value.get("events").is_some()
            || value.get("scripts").is_some()
        {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::LostScript,
                format!("{path}.scripts"),
                "Postman v3 scripts were reported only and not executed",
            ));
        }
        if value.get("settings").is_some() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("{path}.settings"),
                "Postman v3 request settings were reported only and not applied",
            ));
        }
        if let Some(examples) = value.get("examples").and_then(Value::as_str) {
            let mut resolved = path.clone();
            resolved.truncate(resolved.rfind('/').unwrap_or(0));
            for segment in examples.split('/') {
                match segment {
                    "" | "." => {}
                    ".." => {
                        resolved.truncate(resolved.rfind('/').unwrap_or(0));
                    }
                    other => {
                        if !resolved.is_empty() {
                            resolved.push('/');
                        }
                        resolved.push_str(other);
                    }
                }
            }
            let prefix = format!("{resolved}/");
            let exists = file_map.contains_key(&resolved)
                || file_map.keys().any(|key| key.starts_with(&prefix));
            if !exists {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::SourceConflict,
                    format!("{path}.examples"),
                    "Request example reference points to a missing resource and was reported only",
                ));
            } else {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    format!("{path}.examples"),
                    "Postman v3 examples are reported only and not imported in this batch",
                ));
            }
        }
        if let Some(reference) = value.get("$ref").and_then(Value::as_str) {
            if reference.starts_with("http://")
                || reference.starts_with("https://")
                || reference.starts_with("file:")
            {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    format!("{path}.$ref"),
                    "External resource reference was not fetched",
                ));
            } else if !file_map.contains_key(reference.trim_start_matches("./")) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::SourceConflict,
                    format!("{path}.$ref"),
                    "Resource reference is dangling",
                ));
            }
        }
        for key in value.as_object().into_iter().flat_map(|map| map.keys()) {
            if !matches!(
                key.as_str(),
                "$kind"
                    | "description"
                    | "name"
                    | "url"
                    | "method"
                    | "headers"
                    | "header"
                    | "queryParams"
                    | "query"
                    | "body"
                    | "auth"
                    | "event"
                    | "events"
                    | "scripts"
                    | "examples"
                    | "settings"
                    | "order"
                    | "id"
                    | "$id"
                    | "$ref"
                    | "pathParams"
                    | "pathVariables"
            ) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    format!("{path}.{key}"),
                    format!("Postman v3 request field '{key}' is not supported"),
                ));
            }
        }
        let draft = RequestDraft {
            id: None,
            name: None,
            method: method.clone(),
            url: base_url.clone(),
            query,
            headers,
            body_kind,
            body,
            form_fields,
            path_params,
            multipart_fields,
            body_file_name: None,
            graphql_variables,
            graphql_operation_name,
            variables: Vec::new(),
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
            auth_mode: None,
            auth_ref: None,
            network: None,
        };
        let preview_url =
            redact_import_url(&project_template_url_with_query(&draft.url, &draft.query));
        let resource_key = path.strip_suffix(".request.yaml").unwrap_or(path);
        item_counter += 1;
        let mut item = finalize_item(
            format!("item-{item_counter}"),
            path.clone(),
            &name,
            Some(draft),
            preview_url,
            folder_path,
            diagnostics,
            is_supported_method(&method),
        );
        item.source = Some(ImportSource::new(
            ImportFormat::PostmanV3,
            format!("postmanV3:{resource_key}"),
        ));
        items.push(item);
    }

    classify_ignored_resources(&files, &consumed, &mut extras);
    let root_name = root_def
        .as_ref()
        .and_then(|def| def.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let collection_name = if !root_name.trim().is_empty() {
        sanitize_import_name(root_name, "Postman v3 Collection", 128)
    } else {
        default_collection_name(input.display_name.as_deref(), "Postman v3 Collection")
    };
    let report = assemble_report(&items, extras);
    Ok(ParsedImport {
        format: ImportFormat::PostmanV3,
        version: "v3-local".into(),
        source_name: input
            .display_name
            .clone()
            .unwrap_or_else(|| "Postman v3 Local View".to_owned()),
        collection_name,
        items,
        collection_variables,
        variables_to_confirm: Vec::new(),
        report,
    })
}
