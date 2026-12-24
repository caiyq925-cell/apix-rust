use super::*;
use crate::domain::{BodyKind, RequestHooks};

fn draft(url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: "GET".into(),
        url: url.into(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 30_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    }
}

#[test]
fn report_summary_counts_all_six_categories_and_constraints() {
    let report = MappingReport::from_entries(vec![
        ImportDiagnostic::new(MappingCategory::Complete, "a", "ok"),
        ImportDiagnostic::new(MappingCategory::Partial, "b", "approx"),
        ImportDiagnostic::new(MappingCategory::Unsupported, "c", "no"),
        ImportDiagnostic::new(MappingCategory::LostScript, "d", "script").preserved(true),
        ImportDiagnostic::new(MappingCategory::UnrecognizedAuth, "e", "auth"),
        ImportDiagnostic::new(MappingCategory::VariableToConfirm, "f", "var"),
        ImportDiagnostic::new(MappingCategory::SourceConflict, "g", "query"),
        ImportDiagnostic::new(MappingCategory::TargetConstraint, "h", "model"),
    ]);
    assert_eq!(report.summary.total, 8);
    assert_eq!(report.summary.complete, 1);
    assert_eq!(report.summary.partial, 1);
    assert_eq!(report.summary.unsupported, 1);
    assert_eq!(report.summary.lost_script, 1);
    assert_eq!(report.summary.unrecognized_auth, 1);
    assert_eq!(report.summary.variable_to_confirm, 1);
    assert_eq!(report.summary.source_conflict, 1);
    assert_eq!(report.summary.target_constraint, 1);
    assert!(report.entries[3].preserved);
}

#[test]
fn validates_relative_file_paths_and_rejects_traversal() {
    assert!(validate_import_file_path("collection/request.request.yaml").is_ok());
    assert!(validate_import_file_path(".resources/definition.yaml").is_ok());
    for bad in [
        "",
        "/abs/x.yaml",
        "C:/x.yaml",
        "a/../b.yaml",
        "a\\b.yaml",
        "a//b.yaml",
        "a/./b.yaml",
        "a\u{0000}b.yaml",
    ] {
        assert!(
            validate_import_file_path(bad).is_err(),
            "expected reject {bad:?}"
        );
    }
}

#[test]
fn enforces_input_size_count_and_exclusivity_limits() {
    let text = ImportPlanInput {
        kind: ImportKind::Auto,
        display_name: None,
        text: Some("curl https://x".into()),
        files: vec![],
    };
    assert!(text.validate().is_ok());
    let both = ImportPlanInput {
        files: vec![ImportInputFile {
            path: "a.yaml".into(),
            content: "x".into(),
        }],
        ..text.clone()
    };
    assert_eq!(
        both.validate().unwrap_err().code,
        error_codes::IMPORT_INVALID
    );
    let empty = ImportPlanInput {
        text: Some("   ".into()),
        ..text
    };
    assert_eq!(
        empty.validate().unwrap_err().code,
        error_codes::IMPORT_INVALID
    );
    let too_many = ImportPlanInput {
        kind: ImportKind::Auto,
        display_name: None,
        text: None,
        files: (0..1001)
            .map(|index| ImportInputFile {
                path: format!("f{index}.yaml"),
                content: "x".into(),
            })
            .collect(),
    };
    assert_eq!(
        too_many.validate().unwrap_err().code,
        error_codes::IMPORT_TOO_LARGE
    );
}

#[test]
fn sanitizes_names_truncates_utf8_and_uniquifies_collections() {
    assert_eq!(sanitize_import_name("  a\nb  ", "fallback", 128), "a b");
    assert_eq!(sanitize_import_name("   ", "fallback", 128), "fallback");
    assert!(truncate_utf8("测试abc".into(), 7).len() <= 7);
    let mut existing = vec!["Name".to_owned()];
    assert_eq!(unique_collection_name("Name", &existing), "Name (2)");
    existing.push("Name (2)".into());
    assert_eq!(unique_collection_name("Name", &existing), "Name (3)");
}

#[test]
fn extracts_templates_from_request_fields_and_ignores_dynamic_and_escaped() {
    let mut request = draft("{{baseUrl}}/users/{{id}}?q={{q}}");
    request
        .headers
        .push(KeyValue::enabled("X", "{{token}} \\{{literal}} {{$guid}}"));
    request.body_kind = BodyKind::Json;
    request.body = "{\"name\":\"{{name}}\"}".into();
    let vars = request_template_variables(&request);
    assert_eq!(vars, vec!["baseUrl", "id", "q", "token", "name"]);
    assert_eq!(
        extract_template_variables("{{baseUrl}} {{$guid}} \\{{x}}"),
        vec!["baseUrl"]
    );
}

#[test]
fn partitions_source_conflicts_by_skip_and_keep_both() {
    let source = ImportSource::new(ImportFormat::Openapi, "openapi:GET /x");
    let existing = vec![ExistingImportSource {
        request_id: RequestId("req-1".into()),
        source: source.clone(),
    }];
    let request = draft("https://example.test/x");
    let items = vec![ImportWriteItem {
        item_id: "item-1".into(),
        source_path: "paths./x.get".into(),
        folder_path: vec![],
        draft: request,
        source: Some(source),
    }];
    let (create, skipped, conflicts) =
        partition_import_items(&existing, &items, ImportConflictPolicy::Skip);
    assert!(create.is_empty());
    assert_eq!(skipped.len(), 1);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].action, "skip");
    let (create, skipped, conflicts) =
        partition_import_items(&existing, &items, ImportConflictPolicy::KeepBoth);
    assert_eq!(create, vec![0]);
    assert!(skipped.is_empty());
    assert_eq!(conflicts[0].action, "keepBoth");
}

#[test]
fn stable_hash_is_deterministic_and_key_bounded() {
    let a = stable_hash_hex(&["curl", "GET", "https://example.test"]);
    let b = stable_hash_hex(&["curl", "GET", "https://example.test"]);
    let c = stable_hash_hex(&["curl", "GET", "https://example.test/2"]);
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), 64);
    let source = ImportSource::new(ImportFormat::Curl, "x".repeat(2000));
    assert!(source.key.len() <= import_limits::MAX_IMPORT_SOURCE_KEY_BYTES);
}
