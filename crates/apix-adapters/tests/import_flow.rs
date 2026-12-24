//! Application-level import flow tests: preview isolation, apply, execution and session limits.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, ExecutionEventKind, ImportConflictPolicy, ImportKind, ImportPlanInput,
};
use apix_core::ports::EventSink;
use tempfile::TempDir;
use tokio::sync::mpsc;

struct CollectSink {
    sender: mpsc::UnboundedSender<apix_core::domain::ExecutionEvent>,
}

impl EventSink for CollectSink {
    fn emit(&self, event: apix_core::domain::ExecutionEvent) {
        let _ = self.sender.send(event);
    }
}

fn yaml_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, output: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let relative = path.strip_prefix(base).unwrap().to_path_buf();
            if path.is_dir() {
                if relative
                    .components()
                    .any(|part| part.as_os_str() == ".apix")
                {
                    continue;
                }
                walk(base, &path, output);
            } else if path.extension().is_some_and(|ext| ext == "yaml") {
                output.insert(relative, fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut output = BTreeMap::new();
    walk(root, root, &mut output);
    output
}

fn plan_input_curl(text: &str) -> ImportPlanInput {
    ImportPlanInput {
        kind: ImportKind::Auto,
        display_name: Some("Flow Import".into()),
        text: Some(text.to_owned()),
        files: Vec::new(),
    }
}

#[tokio::test]
async fn preview_does_not_write_workspace_and_apply_then_executes_imported_request() {
    let (addr, server) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app: Application =
        compose_with_keychain(root.clone(), Arc::new(MemoryKeychain::new())).unwrap();
    app.workspace_open().await.unwrap();
    let before = yaml_tree(&root);

    let url = format!("http://{addr}/echo?from=curl");
    let plan = app
        .import_plan_create(plan_input_curl(&format!(
            "curl -X POST '{url}' -H 'Content-Type: application/json' -d '{{\"hello\":\"world\"}}'"
        )))
        .await
        .unwrap();
    assert_eq!(
        yaml_tree(&root),
        before,
        "preview must not write workspace files"
    );
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.collection_name, "Flow Import");

    // Plan capacity limit: four pending previews, fifth rejects.
    let mut plans = vec![plan.clone()];
    for index in 0..3 {
        plans.push(
            app.import_plan_create(plan_input_curl(&format!(
                "curl 'http://{addr}/ok?plan={index}'"
            )))
            .await
            .unwrap(),
        );
    }
    let fifth = app
        .import_plan_create(plan_input_curl(&format!("curl 'http://{addr}/ok?plan=5'")))
        .await
        .unwrap_err();
    assert_eq!(fifth.code, error_codes::IMPORT_TOO_LARGE);
    for extra in &plans[1..] {
        app.import_plan_discard(&extra.plan_id).await.unwrap();
    }

    let applied = app
        .import_apply(
            &plan.plan_id,
            vec![plan.items[0].item_id.clone()],
            "Imported Echo",
            ImportConflictPolicy::Skip,
            None,
        )
        .await
        .unwrap();
    assert_eq!(applied.created.len(), 1);
    assert_eq!(applied.collection_name, "Imported Echo");
    let loaded = app
        .request_load(applied.created[0].request_id.as_str())
        .await
        .unwrap();
    assert_eq!(loaded.query.len(), 1);
    assert!(loaded
        .import_source
        .as_ref()
        .unwrap()
        .key
        .starts_with("curl:"));

    let draft = apix_core::domain::RequestDraft {
        id: Some(loaded.id.clone()),
        name: loaded.name.clone(),
        method: loaded.method.clone(),
        url: loaded.url.clone(),
        query: loaded.query.clone(),
        headers: loaded.headers.clone(),
        body_kind: loaded.body_kind,
        body: loaded.body.clone(),
        form_fields: loaded.form_fields.clone(),
        path_params: loaded.path_params.clone(),
        multipart_fields: loaded.multipart_fields.clone(),
        body_file_name: loaded.body_file_name.clone(),
        graphql_variables: loaded.graphql_variables.clone(),
        graphql_operation_name: loaded.graphql_operation_name.clone(),
        variables: loaded.variables.clone(),
        hooks: loaded.hooks.clone(),
        timeout_ms: loaded.timeout_ms,
        base_revision: Some(loaded.revision.clone()),
        auth_mode: loaded.auth_mode,
        auth_ref: loaded.auth_ref.clone(),
        network: loaded.network.clone(),
    };
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(CollectSink { sender });
    let execution_id = app.request_execute(draft, sink).await.unwrap();
    let status = loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .unwrap()
            .unwrap();
        match event.kind {
            ExecutionEventKind::Completed { status_code, .. } => break status_code,
            ExecutionEventKind::Failed { error, .. } => panic!("execution failed: {error:?}"),
            ExecutionEventKind::Cancelled { .. } => panic!("execution cancelled"),
            _ => {}
        }
    };
    assert_eq!(status, 200);
    let slice = app
        .execution_read_body(&execution_id, 0, 4096)
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&slice.data).into_owned();
    assert!(text.contains("\"hello\":\"world\"") || text.contains("hello"));
    assert!(text.contains("from=curl"));
    let history = app.history_list(None, Some(10)).await.unwrap();
    assert!(history
        .items
        .iter()
        .any(|item| item.execution_id == execution_id));
    server.abort();
}

#[tokio::test]
async fn second_import_conflict_skip_and_keep_both_through_application() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app: Application = compose_with_keychain(root, Arc::new(MemoryKeychain::new())).unwrap();
    app.workspace_open().await.unwrap();
    let text = "curl 'https://example.test/same?x=1'";
    let first = app.import_plan_create(plan_input_curl(text)).await.unwrap();
    let first_apply = app
        .import_apply(
            &first.plan_id,
            vec![first.items[0].item_id.clone()],
            "First",
            ImportConflictPolicy::Skip,
            None,
        )
        .await
        .unwrap();
    assert_eq!(first_apply.created.len(), 1);

    let second = app.import_plan_create(plan_input_curl(text)).await.unwrap();
    assert_eq!(second.conflicts.len(), 1);
    assert_eq!(
        second.conflicts[0].existing_request_id,
        first_apply.created[0].request_id
    );
    let skipped = app
        .import_apply(
            &second.plan_id,
            vec![second.items[0].item_id.clone()],
            "Second",
            ImportConflictPolicy::Skip,
            None,
        )
        .await
        .unwrap();
    assert!(skipped.created.is_empty());
    assert_eq!(skipped.skipped.len(), 1);
    assert!(skipped
        .report
        .entries
        .iter()
        .any(|entry| entry.category == apix_core::domain::MappingCategory::SourceConflict));

    let third = app.import_plan_create(plan_input_curl(text)).await.unwrap();
    let kept = app
        .import_apply(
            &third.plan_id,
            vec![third.items[0].item_id.clone()],
            "Third",
            ImportConflictPolicy::KeepBoth,
            None,
        )
        .await
        .unwrap();
    assert_eq!(kept.created.len(), 1);
    assert!(kept.skipped.is_empty());
    assert_eq!(kept.conflicts[0].action, "keepBoth");
    let workspace = app.workspace_open().await.unwrap();
    assert!(workspace.collections.len() >= 4);
}

#[tokio::test]
async fn apply_requires_confirm_variable_and_invalid_selection_keeps_plan_retryable() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app: Application = compose_with_keychain(root, Arc::new(MemoryKeychain::new())).unwrap();
    app.workspace_open().await.unwrap();
    let yaml = "openapi: 3.0.0\ninfo:\n  title: Variable API\nservers:\n  - url: https://{env}.example.test\npaths:\n  /ping:\n    get:\n      responses:\n        '200':\n          description: ok\n";
    let plan = app
        .import_plan_create(ImportPlanInput {
            kind: ImportKind::Auto,
            display_name: None,
            text: Some(yaml.into()),
            files: vec![],
        })
        .await
        .unwrap();
    assert!(plan
        .variables_to_confirm
        .iter()
        .any(|row| row.key == "baseUrl"));
    // Applying with an empty baseUrl row resolves the URL to a relative path and fails validation.
    let invalid = app
        .import_apply(
            &plan.plan_id,
            vec![plan.items[0].item_id.clone()],
            "Variable API",
            ImportConflictPolicy::Skip,
            Some(vec![apix_core::domain::KeyValue::enabled("baseUrl", "")]),
        )
        .await
        .unwrap_err();
    assert_eq!(invalid.code, error_codes::IMPORT_INVALID);
    assert!(!invalid.field_errors.is_empty());
    // Invalid selection also keeps the plan active and retryable.
    let missing_selection = app
        .import_apply(
            &plan.plan_id,
            vec!["item-missing".into()],
            "Nope",
            ImportConflictPolicy::Skip,
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(missing_selection.code, error_codes::IMPORT_INVALID);
    // Plan remains retryable after validation failure.
    let applied = app
        .import_apply(
            &plan.plan_id,
            vec![plan.items[0].item_id.clone()],
            "Variable API",
            ImportConflictPolicy::Skip,
            Some(vec![apix_core::domain::KeyValue::enabled(
                "baseUrl",
                "https://api.example.test",
            )]),
        )
        .await
        .unwrap();
    assert_eq!(applied.created.len(), 1);
    let loaded = app
        .request_load(applied.created[0].request_id.as_str())
        .await
        .unwrap();
    assert_eq!(loaded.url, "{{baseUrl}}/ping");
    let vars = app
        .collection_variables_load(applied.collection_id.as_str())
        .await
        .unwrap();
    assert_eq!(
        vars.variables,
        vec![apix_core::domain::KeyValue::enabled(
            "baseUrl",
            "https://api.example.test"
        )]
    );
    // A successful plan is applied at most once; retries return the cached outcome.
    let retried = app
        .import_apply(
            &plan.plan_id,
            vec!["item-missing".into()],
            "Different Name",
            ImportConflictPolicy::KeepBoth,
            None,
        )
        .await
        .unwrap();
    assert_eq!(retried.collection_id, applied.collection_id);
    assert_eq!(retried.created.len(), 1);
}
