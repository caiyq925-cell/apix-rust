//! Contract/command tests for import preview/apply/discard and cURL export.

use super::*;
use apix_core::contract::{
    ImportApplyParams, ImportConflictPolicy, ImportKind, ImportPlanCreateParams,
    ImportPlanDiscardParams, MappingCategory, RequestExportCurlParams,
};

fn curl_params(text: &str) -> ImportPlanCreateParams {
    ImportPlanCreateParams {
        expected_kind: Some(ImportKind::Auto),
        display_name: None,
        text: Some(text.into()),
        files: vec![],
    }
}

#[tokio::test]
async fn import_plan_create_preview_apply_and_idempotent_retry_flow() {
    let (_temp, app) = temp_app();
    workspace_open_inner(&app).await.unwrap();
    let response = import_plan_create_inner(
        &app,
        curl_params("curl -X POST 'https://example.test/users?a=1&a=2' -H 'Content-Type: application/json' -d '{\"name\":\"Ada\"}'"),
    )
    .await
    .unwrap();
    assert_eq!(response.format, apix_core::contract::ImportFormat::Curl);
    assert_eq!(response.items.len(), 1);
    assert!(response.items[0].selected);
    assert_eq!(response.items[0].status, MappingCategory::Complete);
    assert_eq!(response.mapping_report.summary.complete, 1);
    assert!(response.plan_id.starts_with("imp-"));

    let planned = import_apply_inner(
        &app,
        ImportApplyParams {
            plan_id: response.plan_id.clone(),
            selected_item_ids: vec![response.items[0].item_id.clone()],
            collection_name: "Imported cURL".into(),
            conflict_policy: ImportConflictPolicy::Skip,
            variables: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(planned.collection_name, "Imported cURL");
    assert_eq!(planned.created.len(), 1);
    assert_eq!(
        planned.first_request_id.as_deref(),
        Some(planned.created[0].request_id.as_str())
    );
    assert!(planned.mapping_report.summary.total >= 1);
    let loaded = request_load_inner(
        &app,
        RequestLoadParams {
            request_id: planned.created[0].request_id.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(loaded.method, "POST");
    assert_eq!(loaded.url, "https://example.test/users");
    assert_eq!(loaded.query.len(), 2);
    assert_eq!(loaded.body_kind, apix_core::contract::BodyKind::Json);
    assert_eq!(
        loaded.import_source.as_ref().unwrap().kind,
        apix_core::contract::ImportFormat::Curl
    );

    // Same plan can be retried without creating a duplicate collection/request.
    let retried = import_apply_inner(
        &app,
        ImportApplyParams {
            plan_id: response.plan_id.clone(),
            selected_item_ids: vec![response.items[0].item_id.clone()],
            collection_name: "Ignored Retry Name".into(),
            conflict_policy: ImportConflictPolicy::Skip,
            variables: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(retried.collection_id, planned.collection_id);
    assert_eq!(retried.created.len(), 1);
    let opened = workspace_open_inner(&app).await.unwrap();
    assert_eq!(opened.collections.len(), 2);

    let discarded = import_plan_discard_inner(
        &app,
        ImportPlanDiscardParams {
            plan_id: response.plan_id.clone(),
        },
    )
    .await
    .unwrap();
    assert!(discarded.discarded);
    let missing = import_plan_discard_inner(
        &app,
        ImportPlanDiscardParams {
            plan_id: response.plan_id,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(missing.code, domain::error_codes::IMPORT_PLAN_NOT_FOUND);
}

#[tokio::test]
async fn import_commands_map_invalid_unsupported_too_large_and_conflict_errors() {
    let (_temp, app) = temp_app();
    workspace_open_inner(&app).await.unwrap();
    let invalid = import_plan_create_inner(&app, curl_params("curl 'unterminated"))
        .await
        .unwrap_err();
    assert_eq!(invalid.code, domain::error_codes::IMPORT_INVALID);
    assert!(!invalid.message.contains("unterminated"));
    let unsupported = import_plan_create_inner(&app, curl_params("definitely not an import"))
        .await
        .unwrap_err();
    assert_eq!(unsupported.code, domain::error_codes::IMPORT_UNSUPPORTED);
    let too_many = import_plan_create_inner(
        &app,
        ImportPlanCreateParams {
            expected_kind: None,
            display_name: None,
            text: None,
            files: (0..1001)
                .map(|index| apix_core::contract::ImportFileInput {
                    path: format!("f{index}.yaml"),
                    content: "x".into(),
                })
                .collect(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(too_many.code, domain::error_codes::IMPORT_TOO_LARGE);

    let plan = import_plan_create_inner(&app, curl_params("curl 'https://example.test/x'"))
        .await
        .unwrap();
    let conflict = import_apply_inner(
        &app,
        ImportApplyParams {
            plan_id: plan.plan_id.clone(),
            selected_item_ids: vec![plan.items[0].item_id.clone()],
            collection_name: "Default".into(),
            conflict_policy: ImportConflictPolicy::Skip,
            variables: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(conflict.code, domain::error_codes::IMPORT_CONFLICT);
    let keep = import_apply_inner(
        &app,
        ImportApplyParams {
            plan_id: plan.plan_id,
            selected_item_ids: vec![plan.items[0].item_id.clone()],
            collection_name: "Default".into(),
            conflict_policy: ImportConflictPolicy::KeepBoth,
            variables: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(keep.collection_name, "Default (2)");
}

#[tokio::test]
async fn request_export_curl_maps_saved_draft_errors_and_redaction() {
    let (_temp, app) = temp_app();
    let opened = workspace_open_inner(&app).await.unwrap();
    let saved_request_id = opened.requests[0].id.clone();
    let missing = request_export_curl_inner(
        &app,
        RequestExportCurlParams {
            request_id: None,
            draft: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(missing.code, domain::error_codes::EXPORT_INVALID);
    let both = request_export_curl_inner(
        &app,
        RequestExportCurlParams {
            request_id: Some("req-1".into()),
            draft: Some(draft("GET", "https://example.test/")),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(both.code, domain::error_codes::EXPORT_INVALID);

    let mut request = draft("POST", "https://example.test/echo?token=secret");
    request.headers = vec![apix_core::contract::KeyValue {
        key: "Authorization".into(),
        value: "Bearer secret".into(),
        enabled: true,
    }];
    let exported = request_export_curl_inner(
        &app,
        RequestExportCurlParams {
            request_id: None,
            draft: Some(request),
        },
    )
    .await
    .unwrap();
    assert!(exported.curl.contains("curl -X 'POST'"));
    assert!(exported.curl.contains("[REDACTED]"));
    assert!(!exported.curl.contains("secret"));
    assert!(exported
        .redacted_fields
        .iter()
        .any(|field| field == "headers.Authorization"));

    let definition = request_load_inner(
        &app,
        RequestLoadParams {
            request_id: saved_request_id.clone(),
        },
    )
    .await
    .unwrap();
    assert!(definition.import_source.is_none());
    let saved = request_export_curl_inner(
        &app,
        RequestExportCurlParams {
            request_id: Some(saved_request_id),
            draft: None,
        },
    )
    .await
    .unwrap();
    assert!(saved.curl.contains("curl -X 'GET'"));
}

#[test]
fn import_contract_wire_shapes_are_camel_case_and_optional_fields_are_omitted() {
    let minimum = serde_json::to_value(ImportPlanCreateParams {
        expected_kind: None,
        display_name: None,
        text: Some("curl 'https://example.test/'".into()),
        files: vec![],
    })
    .unwrap();
    assert!(minimum.get("expectedKind").is_none());
    assert!(minimum.get("displayName").is_none());
    assert_eq!(minimum["text"], "curl 'https://example.test/'");
    let params: ImportPlanCreateParams = serde_json::from_value(serde_json::json!({
        "text": "curl 'https://example.test/'"
    }))
    .unwrap();
    assert_eq!(params.expected_kind, None);

    let apply: ImportApplyParams = serde_json::from_value(serde_json::json!({
        "planId": "imp-1",
        "selectedItemIds": ["item-1"],
        "collectionName": "Imported",
        "conflictPolicy": "keepBoth"
    }))
    .unwrap();
    assert_eq!(apply.conflict_policy, ImportConflictPolicy::KeepBoth);
    assert!(apply.variables.is_none());

    let draft_wire = serde_json::to_value(draft("GET", "https://example.test/")).unwrap();
    assert!(draft_wire.get("importSource").is_none());
}

#[test]
fn export_and_import_error_codes_are_exposed_in_contract() {
    for code in [
        apix_core::contract::IMPORT_INVALID_ERROR_CODE,
        apix_core::contract::IMPORT_UNSUPPORTED_ERROR_CODE,
        apix_core::contract::IMPORT_TOO_LARGE_ERROR_CODE,
        apix_core::contract::IMPORT_PLAN_NOT_FOUND_ERROR_CODE,
        apix_core::contract::IMPORT_PLAN_EXPIRED_ERROR_CODE,
        apix_core::contract::IMPORT_CONFLICT_ERROR_CODE,
        apix_core::contract::EXPORT_INVALID_ERROR_CODE,
    ] {
        assert!(!code.is_empty());
    }
}
