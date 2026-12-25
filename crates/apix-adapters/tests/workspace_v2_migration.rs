//! S1b six-step v1 → v2 migration integration tests (normal path, conflicts, fault injection,
//! crash recovery, offline rollback, backup tamper, multiprocess lock). All workspaces live in
//! temporary directories and never touch a real apix.yaml.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;

use apix_adapters::ids::UuidGenerator;
use apix_adapters::workspace::v2::{
    migrate_workspace_v1_to_v2, parse_auth_config_file_v2, parse_collection_file_v2,
    parse_collection_variables_file_v2, parse_environment_file_v2, parse_globals_file_v2,
    parse_network_file_v2, resume_migration, rollback_migration, BackupManifest, JournalFileEntry,
    MigrationJournal, MigrationJournalPhase, MigrationResumeOutcome, V2Workspace,
    BACKUP_MANIFEST_FILE, BACKUP_ROOT_DIR, MIGRATION_JOURNAL_FILE, MIGRATION_STATE_DIR,
};
use apix_adapters::workspace::FileWorkspaceRepository;
use apix_core::domain::{
    is_safe_endpoint_id, is_safe_revision, sha256_hex, AuthMode, BodyKind, CollectionNode,
    EndpointDraft, EndpointMetadataV2, ExecutionV2, HttpExtensionV2, ImportFormat, KeyValue,
    ProtocolExtensionV2, ProtocolType, RequestContentV2, RequestProxyMode, ScriptsV2,
};
use tempfile::TempDir;

const WS_ID: &str = "ws-0123456789abcdef0123456789abcdef";
const COL_LEGACY: &str = "col-default";
const COL_NODES: &str = "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const FOLDER_ID: &str = "fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const LEGACY_REQ: &str = "req-11111111111111111111111111111111";
const RICH_REQ: &str = "req-22222222222222222222222222222222";
const EXAMPLE_ID: &str = "ex-33333333333333333333333333333333";
const ENV_DEFAULT: &str = "env-default";
const ENV_STAGING: &str = "env-44444444444444444444444444444444";
const AUTH_ID: &str = "auth-55555555555555555555555555555555";
const REV_1: &str = "rev-66666666666666666666666666666666";
const REV_2: &str = "rev-77777777777777777777777777777777";
const REV_3: &str = "rev-88888888888888888888888888888888";
const REV_4: &str = "rev-99999999999999999999999999999999";
const SECRET_REF: &str = "keychain://apix-rust/env/env-44444444444444444444444444444444/api_token";

fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn workspace_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visit(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if relative == ".apix" || relative == BACKUP_ROOT_DIR {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                visit(root, &path, files);
            } else {
                files.insert(relative, fs::read(path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

fn backup_dir(root: &Path, migration_id: &str) -> PathBuf {
    root.join(BACKUP_ROOT_DIR)
        .join(format!("v1-{migration_id}"))
}

fn journal_path(root: &Path) -> PathBuf {
    root.join(MIGRATION_STATE_DIR).join(MIGRATION_JOURNAL_FILE)
}

fn staging_dir(root: &Path, migration_id: &str) -> PathBuf {
    root.join(MIGRATION_STATE_DIR)
        .join(migration_id)
        .join("staging")
}

fn write_v1_fixture(root: &Path) {
    write_file(
        root,
        "apix.yaml",
        &format!(
            "formatVersion: 1\nid: {WS_ID}\nname: V1 Migration Fixture\ncollections:\n  - {COL_LEGACY}\n  - {COL_NODES}\nenvironments:\n  - {ENV_DEFAULT}\n  - {ENV_STAGING}\nactiveEnvironment: {ENV_DEFAULT}\nauthConfigs:\n  - {AUTH_ID}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_LEGACY}/collection.yaml"),
        &format!(
            "formatVersion: 1\nid: {COL_LEGACY}\nname: Default\nrequestIds:\n  - {LEGACY_REQ}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_LEGACY}/requests/{LEGACY_REQ}.yaml"),
        &format!(
            "formatVersion: 1\nid: {LEGACY_REQ}\nrevision: {REV_1}\nmethod: get\nurl: http://127.0.0.1:8787/legacy\nquery: []\nheaders: []\nbodyKind: none\nbody: ''\npreRequestScript: null\npostResponseScript: null\ntimeoutMs: 30000\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_NODES}/collection.yaml"),
        &format!(
            "formatVersion: 1\nid: {COL_NODES}\nname: Main Collection\nrevision: {REV_2}\nauthMode: config\nauthRef: {AUTH_ID}\nnodes:\n  - kind: folder\n    id: {FOLDER_ID}\n    name: Auth Folder\n    authMode: config\n    authRef: {AUTH_ID}\n    children:\n      - kind: request\n        requestId: {RICH_REQ}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_NODES}/requests/{RICH_REQ}.yaml"),
        &format!(
            "formatVersion: 1\nid: {RICH_REQ}\nrevision: {REV_3}\nname: Create Item\nmethod: post\nurl: http://127.0.0.1:8787/items/{{id}}\nquery:\n  - key: q\n    value: one\n    enabled: true\n  - key: q\n    value: disabled\n    enabled: false\nheaders:\n  - key: X-Test\n    value: '1'\n    enabled: true\n  - key: X-Off\n    value: off\n    enabled: false\nbodyKind: json\nbody: '{{\"a\":1}}'\nformFields: []\npathParams:\n  - key: id\n    value: '42'\n    enabled: true\nmultipartFields: []\nbodyFileName: null\ngraphqlVariables: ''\ngraphqlOperationName: null\nvariables:\n  - key: disabled var\n    value: kept\n    enabled: false\npreRequestScript: pre-script\npostResponseScript: post-script\ntimeoutMs: 4500\nauthMode: config\nauthRef: {AUTH_ID}\nnetwork:\n  followRedirects: false\n  maxRedirects: 0\n  retryMaxAttempts: 2\n  proxyMode: direct\nimportSource:\n  kind: openapi\n  key: openapi:POST /items\n"
        ),
    );
    write_file(
        root,
        &format!(
            "collections/{COL_NODES}/requests/{RICH_REQ}/examples/{EXAMPLE_ID}.yaml"
        ),
        &format!(
            "formatVersion: 1\nid: {EXAMPLE_ID}\nrequestId: {RICH_REQ}\nrevision: {REV_4}\norder: 1\nname: Success\nrequest:\n  method: GET\n  url: http://127.0.0.1:8787/items/42\n  query: []\n  headers: []\n  bodyKind: none\n  body: ''\n  formFields: []\n  preRequestScript: null\n  postResponseScript: null\n  timeoutMs: 5000\n  authRef: null\nresponse:\n  status: 200\n  headers:\n    - key: Content-Type\n      value: application/json\n  body: '{{\"ok\":true}}'\n  bodyTruncated: false\n  bodyInvalidUtf8: false\n  bodyBytes: '11'\n  durationMs: '5'\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_NODES}/variables.yaml"),
        &format!(
            "formatVersion: 1\ncollectionId: {COL_NODES}\nrevision: {REV_2}\nvariables:\n  - key: collection_token\n    value: value\n    enabled: true\n"
        ),
    );
    write_file(
        root,
        &format!("environments/{ENV_DEFAULT}.yaml"),
        &format!(
            "formatVersion: 1\nid: {ENV_DEFAULT}\nrevision: {REV_1}\nname: Default\nvariables:\n  - key: base\n    enabled: true\n    value: http://127.0.0.1:8787\n"
        ),
    );
    write_file(
        root,
        &format!("environments/{ENV_STAGING}.yaml"),
        &format!(
            "formatVersion: 1\nid: {ENV_STAGING}\nrevision: {REV_2}\nname: Staging\nvariables:\n  - key: host\n    enabled: true\n    value: staging.example.test\n  - key: api_token\n    enabled: true\n    valueKind: secret\n    secretRef: {SECRET_REF}\n  - key: disabled row\n    enabled: false\n    value: kept\n"
        ),
    );
    write_file(
        root,
        &format!("authConfigs/{AUTH_ID}.yaml"),
        &format!(
            "formatVersion: 1\nid: {AUTH_ID}\nrevision: {REV_1}\nname: Bearer Auth\ntype: bearer\ntokenSecretRef: keychain://apix-rust/auth/{AUTH_ID}/token\n"
        ),
    );
    write_file(
        root,
        "globals.yaml",
        &format!(
            "formatVersion: 1\nrevision: {REV_1}\nvariables:\n  - key: global_base\n    value: http://global.test\n    enabled: true\n  - key: disabled bad\n    value: kept\n    enabled: false\n"
        ),
    );
    write_file(
        root,
        "network.yaml",
        &format!(
            "formatVersion: 1\nrevision: {REV_1}\nsettings:\n  followRedirects: true\n  maxRedirects: 7\n  preserveMethodOnRedirect: false\n  preserveAuthorizationOnCrossHost: false\n  removeRefererOnRedirect: true\n  retry:\n    maxAttempts: 2\n    backoffMs: 250\n    maxBackoffMs: 5000\n    jitter: false\n    totalDeadlineMs: null\n    allowNonIdempotent: false\n  tls:\n    insecureSkipVerify: false\n  proxy:\n    mode: none\n    url: null\n    noProxy: []\n  cookieJar:\n    enabled: true\n    domainsAllowlist: []\n"
        ),
    );
}

fn write_snapshot(root: &Path, snapshot: &BTreeMap<String, Vec<u8>>) {
    for (path, bytes) in snapshot {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(target, bytes).unwrap();
    }
}

fn write_dummy_staging(root: &Path, migration_id: &str) {
    let dir = staging_dir(root, migration_id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("dummy.txt"), b"stale").unwrap();
}

fn write_journal_from_target(
    root: &Path,
    migration_id: &str,
    workspace_id: &str,
    phase: MigrationJournalPhase,
    target_files: &BTreeMap<String, Vec<u8>>,
) {
    let files: Vec<JournalFileEntry> = target_files
        .iter()
        .map(|(path, bytes)| JournalFileEntry {
            path: path.clone(),
            sha256: sha256_hex(bytes),
        })
        .collect();
    let commit_sha256 = sha256_hex(target_files.get("apix.yaml").expect("apix.yaml target"));
    let journal = MigrationJournal {
        version: 1,
        migration_id: migration_id.to_owned(),
        phase,
        workspace_id: workspace_id.to_owned(),
        backup_dir: format!("{BACKUP_ROOT_DIR}/v1-{migration_id}"),
        staging_dir: format!("{MIGRATION_STATE_DIR}/{migration_id}/staging"),
        commit_file: "apix.yaml".to_owned(),
        commit_sha256,
        files,
    };
    let path = journal_path(root);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(&journal).unwrap()).unwrap();
}

fn assert_no_migration_artifacts(root: &Path) {
    assert!(
        !journal_path(root).exists(),
        "migration journal must be cleaned"
    );
    let backups = root.join(BACKUP_ROOT_DIR);
    if backups.is_dir() {
        assert_eq!(
            fs::read_dir(&backups).unwrap().count(),
            0,
            "no backup directory should remain after pre-apply failure/conflict"
        );
    }
    let state = root.join(MIGRATION_STATE_DIR);
    if state.is_dir() {
        assert_eq!(
            fs::read_dir(&state).unwrap().count(),
            0,
            "no migration state directory should remain after cleanup"
        );
    }
}

#[test]
fn six_step_migration_preserves_ids_order_secrets_and_manifest() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let v1_files = workspace_files(&root);
    assert_eq!(v1_files.len(), 12);
    let readonly_before = V2Workspace::open(&root).unwrap();
    assert_eq!(readonly_before.format_version(), 1);
    assert!(readonly_before.is_read_only());
    assert!(workspace_files(&root) == v1_files);

    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    assert_eq!(report.plan.source_format_version, 1);
    assert_eq!(report.plan.target_format_version, 2);
    assert_eq!(report.plan.assets.collections, 2);
    assert_eq!(report.plan.assets.folders, 1);
    assert_eq!(report.plan.assets.requests, 2);
    assert_eq!(report.plan.assets.examples, 1);
    assert_eq!(report.plan.assets.environments, 2);
    assert_eq!(report.plan.assets.auth_configs, 1);
    assert_eq!(report.plan.assets.globals, 1);
    assert_eq!(report.plan.assets.collection_variables, 1);
    assert_eq!(report.plan.assets.network, 1);
    assert_eq!(report.plan.assets.files, 12);
    assert_eq!(report.plan.files.len(), 12);
    assert_eq!(
        report.backup_dir,
        format!("{BACKUP_ROOT_DIR}/v1-{}", report.migration_id)
    );
    assert_eq!(report.migration_id.len(), 32);

    let v2_files = workspace_files(&root);
    assert_eq!(v2_files.len(), 12);
    for (path, bytes) in &v2_files {
        let value: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(std::str::from_utf8(bytes).unwrap()).unwrap();
        assert_eq!(
            value["formatVersion"].as_u64(),
            Some(2),
            "{path} must be formatVersion 2"
        );
    }
    assert!(!journal_path(&root).exists());
    assert!(!staging_dir(&root, &report.migration_id).exists());

    let manifest_path = root.join(&report.backup_dir).join(BACKUP_MANIFEST_FILE);
    let manifest: BackupManifest =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest.validate(&report.migration_id).unwrap();
    assert_eq!(manifest.workspace_id, WS_ID);
    assert_eq!(manifest.source_format_version, 1);
    assert_eq!(manifest.files.len(), 12);
    for file in &manifest.files {
        let backup_bytes = fs::read(root.join(&report.backup_dir).join(&file.path)).unwrap();
        let original = v1_files.get(&file.path).expect("source file");
        assert_eq!(&backup_bytes, original);
        assert_eq!(file.bytes, backup_bytes.len() as u64);
        assert_eq!(file.sha256, sha256_hex(&backup_bytes));
        let plan = report
            .plan
            .files
            .iter()
            .find(|entry| entry.path == file.path)
            .expect("plan file");
        assert_eq!(plan.source_sha256, file.sha256);
        assert_eq!(plan.target_sha256, sha256_hex(&v2_files[&file.path]));
    }

    let workspace = V2Workspace::open(&root).unwrap();
    assert_eq!(workspace.format_version(), 2);
    assert!(!workspace.is_read_only());
    assert!(workspace.ensure_writable().is_ok());
    let view = workspace.view();
    assert_eq!(view.workspace_id, WS_ID);
    assert_eq!(view.collections.len(), 2);
    assert_eq!(view.collections[0].id, COL_LEGACY);
    assert_eq!(view.collections[1].id, COL_NODES);
    assert_eq!(view.collections[0].request_ids, vec![LEGACY_REQ]);
    assert_eq!(view.collections[1].request_ids, vec![RICH_REQ]);
    assert_eq!(view.collections[1].nodes[0].kind(), "folder");

    let legacy_collection_yaml =
        fs::read_to_string(root.join(format!("collections/{COL_LEGACY}/collection.yaml"))).unwrap();
    let legacy_collection = parse_collection_file_v2(&legacy_collection_yaml, COL_LEGACY).unwrap();
    assert!(is_safe_revision(&legacy_collection.revision));
    assert_eq!(legacy_collection.id, COL_LEGACY);
    assert_eq!(
        legacy_collection.nodes,
        vec![CollectionNode::Request {
            request_id: LEGACY_REQ.into()
        }]
    );

    let rich = workspace.load_request(RICH_REQ).unwrap();
    assert_eq!(rich.id.0, RICH_REQ);
    assert_eq!(rich.revision, REV_3);
    assert_eq!(rich.name.as_deref(), Some("Create Item"));
    assert_eq!(rich.description, None);
    assert_eq!(
        rich.metadata.source.as_ref().unwrap().kind,
        ImportFormat::Openapi
    );
    assert_eq!(
        rich.metadata.source.as_ref().unwrap().key,
        "openapi:POST /items"
    );
    assert_eq!(rich.metadata.created_at, None);
    assert_eq!(rich.metadata.updated_at, None);
    assert_eq!(rich.metadata.updated_by, None);
    assert_eq!(
        rich.content.auth.as_ref().unwrap().mode,
        Some(AuthMode::Config)
    );
    assert_eq!(
        rich.content.auth.as_ref().unwrap().reference.as_deref(),
        Some(AUTH_ID)
    );
    assert_eq!(rich.content.variables.len(), 1);
    assert!(!rich.content.variables[0].enabled);
    assert_eq!(rich.content.variables[0].key, "disabled var");
    assert_eq!(
        rich.content.scripts.pre_request.as_deref(),
        Some("pre-script")
    );
    assert_eq!(
        rich.content.scripts.post_response.as_deref(),
        Some("post-script")
    );
    assert_eq!(rich.content.execution.timeout_ms, 4500);
    let network = rich.content.execution.network.as_ref().unwrap();
    assert_eq!(network.follow_redirects, Some(false));
    assert_eq!(network.max_redirects, Some(0));
    assert_eq!(network.retry_max_attempts, Some(2));
    assert_eq!(network.proxy_mode, Some(RequestProxyMode::Direct));
    let http = rich.http_extension().unwrap();
    assert_eq!(http.method, "POST");
    assert_eq!(http.url, "http://127.0.0.1:8787/items/{id}");
    assert_eq!(http.query.len(), 2);
    assert!(!http.query[1].enabled);
    assert_eq!(http.headers.len(), 2);
    assert_eq!(http.headers[0].key, "X-Test");
    assert!(!http.headers[1].enabled);
    assert_eq!(http.path_params[0].value, "42");

    let legacy = workspace.load_request(LEGACY_REQ).unwrap();
    assert_eq!(legacy.id.0, LEGACY_REQ);
    assert_eq!(legacy.revision, REV_1);
    assert_eq!(legacy.http_extension().unwrap().method, "GET");
    assert_eq!(
        legacy.http_extension().unwrap().url,
        "http://127.0.0.1:8787/legacy"
    );

    let example = workspace.load_example(RICH_REQ, EXAMPLE_ID).unwrap();
    assert_eq!(example.id, EXAMPLE_ID);
    assert_eq!(example.request_id, RICH_REQ);
    assert_eq!(example.revision, REV_4);
    assert_eq!(example.order, 1);
    assert_eq!(example.name, "Success");
    assert_eq!(example.request.http_extension().unwrap().method, "GET");
    assert_eq!(example.response.as_ref().unwrap().status, 200);
    assert_eq!(example.response.as_ref().unwrap().body_bytes, 11);

    let staging_env = parse_environment_file_v2(
        &fs::read_to_string(root.join(format!("environments/{ENV_STAGING}.yaml"))).unwrap(),
        ENV_STAGING,
    )
    .unwrap();
    assert_eq!(staging_env.variables.len(), 3);
    assert_eq!(staging_env.variables[1].key, "api_token");
    assert!(staging_env.variables[1].value.is_none());
    assert_eq!(
        staging_env.variables[1]
            .secret_ref
            .as_ref()
            .unwrap()
            .to_uri(),
        SECRET_REF
    );
    let staging_env_yaml =
        fs::read_to_string(root.join(format!("environments/{ENV_STAGING}.yaml"))).unwrap();
    let staging_env_value: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(&staging_env_yaml).unwrap();
    assert!(staging_env_value["variables"][1].get("value").is_none());
    assert!(staging_env_yaml.contains(SECRET_REF));

    let auth = parse_auth_config_file_v2(
        &fs::read_to_string(root.join(format!("authConfigs/{AUTH_ID}.yaml"))).unwrap(),
    )
    .unwrap();
    assert_eq!(auth.id.as_str(), AUTH_ID);
    assert_eq!(
        auth.secret_ref().unwrap().to_uri(),
        format!("keychain://apix-rust/auth/{AUTH_ID}/token")
    );
    let globals =
        parse_globals_file_v2(&fs::read_to_string(root.join("globals.yaml")).unwrap()).unwrap();
    assert_eq!(globals.variables.len(), 2);
    assert!(!globals.variables[1].enabled);
    let collection_vars = parse_collection_variables_file_v2(
        &fs::read_to_string(root.join(format!("collections/{COL_NODES}/variables.yaml"))).unwrap(),
        COL_NODES,
    )
    .unwrap();
    assert_eq!(collection_vars.variables[0].key, "collection_token");
    let network_scope =
        parse_network_file_v2(&fs::read_to_string(root.join("network.yaml")).unwrap()).unwrap();
    assert_eq!(network_scope.settings.max_redirects, 7);
    assert_eq!(network_scope.settings.retry.max_attempts, 2);
    assert_eq!(network_scope.settings.retry.backoff_ms, 250);
}

type CorruptionCase = (&'static str, fn(&Path));

#[test]
fn scan_and_plan_conflicts_return_migration_conflict_with_zero_changes() {
    let cases: Vec<CorruptionCase> = vec![
        ("corrupt request yaml", |root| {
            write_file(
                root,
                &format!("collections/{COL_NODES}/requests/{RICH_REQ}.yaml"),
                "formatVersion: [unterminated\n",
            );
        }),
        ("dangling request reference", |root| {
            fs::remove_file(root.join(format!("collections/{COL_NODES}/requests/{RICH_REQ}.yaml")))
                .unwrap();
        }),
        ("invalid network asset", |root| {
            write_file(
                root,
                "network.yaml",
                &format!("formatVersion: 1\nrevision: {REV_1}\nsettings:\n  unknownField: true\n"),
            );
        }),
        ("corrupt workspace yaml", |root| {
            write_file(root, "apix.yaml", "formatVersion: 1\ncollections: [\n");
        }),
        ("mixed formatVersion in request file", |root| {
            let path = format!("collections/{COL_NODES}/requests/{RICH_REQ}.yaml");
            let raw = fs::read_to_string(root.join(&path)).unwrap();
            write_file(
                root,
                &path,
                &raw.replacen("formatVersion: 1", "formatVersion: 2", 1),
            );
        }),
    ];
    for (name, corrupt) in cases {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("workspace");
        write_v1_fixture(&root);
        corrupt(&root);
        let before = workspace_files(&root);
        let error = migrate_workspace_v1_to_v2(&root).unwrap_err();
        assert_eq!(error.code, "MIGRATION_CONFLICT", "case: {name}");
        assert!(!error.retryable, "case: {name}");
        assert_eq!(
            error.message, "Workspace migration plan has conflicts",
            "case: {name}"
        );
        assert!(workspace_files(&root) == before, "case: {name}");
        assert_no_migration_artifacts(&root);
    }
}

#[test]
fn staging_write_failure_cleans_staging_and_backup_and_keeps_v1() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let before = workspace_files(&root);
    fs::create_dir_all(root.join(".apix")).unwrap();
    fs::write(root.join(".apix/migration"), b"block staging directory").unwrap();
    let error = migrate_workspace_v1_to_v2(&root).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == before);
    assert!(!journal_path(&root).exists());
    let backups = root.join(BACKUP_ROOT_DIR);
    assert!(!backups.exists());
}

#[test]
fn backup_failure_before_staging_keeps_v1_and_artifacts_clean() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let before = workspace_files(&root);
    fs::write(root.join(BACKUP_ROOT_DIR), b"block backup directory").unwrap();
    let error = migrate_workspace_v1_to_v2(&root).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == before);
    assert!(!journal_path(&root).exists());
    let state = root.join(MIGRATION_STATE_DIR);
    assert!(!state.exists() || fs::read_dir(state).unwrap().count() == 0);
}

#[test]
fn rollback_restores_v1_offline_and_keeps_verified_backup() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let v1_files = workspace_files(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    assert!(v2_files != v1_files);
    rollback_migration(&root, &report.migration_id).unwrap();
    assert!(workspace_files(&root) == v1_files);
    let workspace = V2Workspace::open(&root).unwrap();
    assert_eq!(workspace.format_version(), 1);
    assert!(workspace.is_read_only());
    assert!(!journal_path(&root).exists());
    assert!(!staging_dir(&root, &report.migration_id).exists());
    let backup = backup_dir(&root, &report.migration_id);
    assert!(backup.join(BACKUP_MANIFEST_FILE).is_file());
    assert!(backup
        .join(format!("collections/{COL_NODES}/requests/{RICH_REQ}.yaml"))
        .is_file());
    // Repeatable offline rollback with the retained backup.
    rollback_migration(&root, &report.migration_id).unwrap();
    assert!(workspace_files(&root) == v1_files);
}

#[test]
fn tampered_or_missing_backup_returns_storage_error_without_touching_root() {
    // Manifest tamper.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    let manifest_path = backup_dir(&root, &report.migration_id).join(BACKUP_MANIFEST_FILE);
    let mut manifest: BackupManifest =
        serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
    manifest.files[0].sha256 = "0".repeat(64);
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let error = rollback_migration(&root, &report.migration_id).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == v2_files);
    assert!(!journal_path(&root).exists());

    // Backup file tamper.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    let backup_file = backup_dir(&root, &report.migration_id).join("globals.yaml");
    let mut bytes = fs::read(&backup_file).unwrap();
    bytes.push(b'\n');
    fs::write(&backup_file, bytes).unwrap();
    let error = rollback_migration(&root, &report.migration_id).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == v2_files);

    // Missing backup.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    fs::remove_dir_all(backup_dir(&root, &report.migration_id)).unwrap();
    let error = rollback_migration(&root, &report.migration_id).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == v2_files);

    // Interrupted pre-commit state with a tampered backup: resume must not change root.
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let v1_files = workspace_files(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    write_snapshot(&root, &v1_files);
    let mut partial = v1_files.clone();
    partial.insert("globals.yaml".into(), v2_files["globals.yaml"].clone());
    write_snapshot(&root, &partial);
    write_dummy_staging(&root, &report.migration_id);
    write_journal_from_target(
        &root,
        &report.migration_id,
        WS_ID,
        MigrationJournalPhase::Applying,
        &v2_files,
    );
    let backup_globals = backup_dir(&root, &report.migration_id).join("globals.yaml");
    fs::write(&backup_globals, b"tampered").unwrap();
    let before_resume = workspace_files(&root);
    let error = resume_migration(&root).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == before_resume);
    assert!(journal_path(&root).exists());
}

#[test]
fn resume_before_commit_point_restores_v1_and_cleans_journal_staging() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let v1_files = workspace_files(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);

    write_snapshot(&root, &v1_files);
    let mut partial = v1_files.clone();
    partial.insert(
        format!("collections/{COL_NODES}/collection.yaml"),
        v2_files[&format!("collections/{COL_NODES}/collection.yaml")].clone(),
    );
    partial.insert("network.yaml".into(), v2_files["network.yaml"].clone());
    write_snapshot(&root, &partial);
    write_dummy_staging(&root, &report.migration_id);
    write_journal_from_target(
        &root,
        &report.migration_id,
        WS_ID,
        MigrationJournalPhase::Applying,
        &v2_files,
    );
    let stale_tmp = root.join(format!(".globals.yaml.{}.tmp", "a".repeat(32)));
    fs::write(&stale_tmp, b"stale temp").unwrap();
    assert!(workspace_files(&root) != v1_files);

    let outcome = resume_migration(&root).unwrap();
    assert_eq!(
        outcome,
        MigrationResumeOutcome::RolledBack {
            migration_id: report.migration_id.clone()
        }
    );
    assert!(workspace_files(&root) == v1_files);
    assert!(!journal_path(&root).exists());
    assert!(!staging_dir(&root, &report.migration_id).exists());
    assert!(!stale_tmp.exists());
    assert!(backup_dir(&root, &report.migration_id)
        .join(BACKUP_MANIFEST_FILE)
        .is_file());
    assert_eq!(
        resume_migration(&root).unwrap(),
        MigrationResumeOutcome::NothingToResume
    );
}

#[test]
fn resume_after_commit_point_cleans_only_and_keeps_v2() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    write_dummy_staging(&root, &report.migration_id);
    write_journal_from_target(
        &root,
        &report.migration_id,
        WS_ID,
        MigrationJournalPhase::Applying,
        &v2_files,
    );
    let outcome = resume_migration(&root).unwrap();
    assert_eq!(
        outcome,
        MigrationResumeOutcome::CleanedCommitted {
            migration_id: report.migration_id.clone()
        }
    );
    assert!(workspace_files(&root) == v2_files);
    assert!(!journal_path(&root).exists());
    assert!(!staging_dir(&root, &report.migration_id).exists());
    assert!(backup_dir(&root, &report.migration_id)
        .join(BACKUP_MANIFEST_FILE)
        .is_file());
    assert_eq!(V2Workspace::open(&root).unwrap().format_version(), 2);

    write_dummy_staging(&root, &report.migration_id);
    write_journal_from_target(
        &root,
        &report.migration_id,
        WS_ID,
        MigrationJournalPhase::Committed,
        &v2_files,
    );
    let outcome = resume_migration(&root).unwrap();
    assert_eq!(
        outcome,
        MigrationResumeOutcome::CleanedCommitted {
            migration_id: report.migration_id.clone()
        }
    );
    assert!(workspace_files(&root) == v2_files);
    assert!(!journal_path(&root).exists());
    assert!(!staging_dir(&root, &report.migration_id).exists());
}

#[test]
fn invalid_journal_returns_storage_error_without_modifying_root() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let before = workspace_files(&root);
    let path = journal_path(&root);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        b"{\"version\":1,\"phase\":\"applying\",\"extra\":true}",
    )
    .unwrap();
    let error = resume_migration(&root).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(workspace_files(&root) == before);
    assert!(path.exists());
    let error = rollback_migration(&root, "not-a-migration-id").unwrap_err();
    assert_eq!(error.code, "INVALID_INPUT");
    assert!(workspace_files(&root) == before);
}

struct HelperChild {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl HelperChild {
    fn spawn(root: &Path) -> Self {
        let mut command = Command::new(env::current_exe().expect("current test executable"));
        command
            .args([
                "--ignored",
                "--exact",
                "workspace_v2_migration_lock_helper_process",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("APIX_V2_MIGRATION_LOCK_ROOT", root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut child = command.spawn().expect("spawn lock helper");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("helper stdout");
        Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        }
    }

    fn wait_locked(&mut self) {
        let mut line = String::new();
        loop {
            line.clear();
            let read = self.stdout.read_line(&mut line).unwrap();
            assert!(read > 0, "helper exited before acquiring lock");
            if line.contains("HELPER_LOCKED") {
                return;
            }
        }
    }

    fn release_and_wait(mut self) {
        self.stdin.take();
        let status = self.child.wait().unwrap();
        let mut remainder = String::new();
        let _ = self.stdout.read_to_string(&mut remainder);
        assert!(status.success(), "lock helper failed: {remainder}");
    }
}

#[test]
#[ignore = "helper child-process entry invoked by migration lock test via --ignored --exact"]
fn workspace_v2_migration_lock_helper_process() {
    let Ok(root) = env::var("APIX_V2_MIGRATION_LOCK_ROOT") else {
        return;
    };
    let repo = FileWorkspaceRepository::new(PathBuf::from(root), Arc::new(UuidGenerator));
    let _guard = repo.lock().expect("helper acquires workspace lock");
    println!("HELPER_LOCKED");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

#[test]
fn held_os_lock_in_another_process_blocks_migration_until_released() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v1_fixture(&root);
    let before = workspace_files(&root);
    let mut helper = HelperChild::spawn(&root);
    helper.wait_locked();
    let error = migrate_workspace_v1_to_v2(&root).unwrap_err();
    assert_eq!(error.code, "WORKSPACE_LOCKED");
    assert!(error.retryable);
    assert_eq!(error.message, "Workspace is locked by another process");
    assert!(workspace_files(&root) == before);
    assert_no_migration_artifacts(&root);
    helper.release_and_wait();
    let report = migrate_workspace_v1_to_v2(&root).unwrap();
    let v2_files = workspace_files(&root);
    for (path, bytes) in &v2_files {
        let value: serde_yaml_ng::Value =
            serde_yaml_ng::from_str(std::str::from_utf8(bytes).unwrap()).unwrap();
        assert_eq!(value["formatVersion"].as_u64(), Some(2), "{path}");
    }
    assert!(backup_dir(&root, &report.migration_id)
        .join(BACKUP_MANIFEST_FILE)
        .is_file());
}

#[test]
fn migrated_workspace_accepts_endpoint_creation_and_keeps_request_ids() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    write_v1_fixture(root);
    let before = workspace_files(root);

    let operation = RequestContentV2 {
        protocol: ProtocolType::Http,
        auth: None,
        variables: vec![],
        scripts: ScriptsV2::default(),
        execution: ExecutionV2::default(),
        extension: ProtocolExtensionV2::Http(HttpExtensionV2 {
            method: "GET".into(),
            url: "{{base}}/ping".into(),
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
        }),
    };
    let make_draft = |operation: RequestContentV2| EndpointDraft {
        name: "Ping".into(),
        protocol: ProtocolType::Http,
        path: "/ping".into(),
        params: vec![KeyValue::enabled("id", "1")],
        operation,
        description: None,
        tags: vec!["migrated".into()],
        metadata: EndpointMetadataV2::default(),
    };

    let v1_workspace = V2Workspace::open(root).unwrap();
    assert!(v1_workspace.is_read_only());
    let v1_error = v1_workspace
        .create_endpoint(COL_NODES, None, None, make_draft(operation.clone()), None)
        .unwrap_err();
    assert_eq!(v1_error.code, "WORKSPACE_READ_ONLY");
    assert_eq!(
        v1_error.message,
        "Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing"
    );
    assert!(!root.join(".apix").exists());
    assert!(workspace_files(root) == before);

    let report = migrate_workspace_v1_to_v2(root).unwrap();
    let workspace = V2Workspace::open(root).unwrap();
    assert_eq!(workspace.format_version(), 2);
    assert!(workspace.load_endpoint_tree(COL_LEGACY).unwrap().is_none());
    assert!(workspace.load_endpoint_tree(COL_NODES).unwrap().is_none());
    assert_eq!(workspace.load_request(LEGACY_REQ).unwrap().id.0, LEGACY_REQ);
    assert_eq!(workspace.load_request(RICH_REQ).unwrap().id.0, RICH_REQ);

    let created = workspace
        .create_endpoint(COL_NODES, None, None, make_draft(operation), None)
        .unwrap();
    assert!(is_safe_endpoint_id(&created.id.0));
    assert!(is_safe_revision(&created.revision));
    assert_eq!(workspace.load_request(RICH_REQ).unwrap().id.0, RICH_REQ);

    let reopened = V2Workspace::open(root).unwrap();
    assert_eq!(reopened.list_endpoints(COL_NODES).unwrap(), vec![created]);
    assert!(reopened.load_request(LEGACY_REQ).unwrap().id.0 == LEGACY_REQ);
    assert!(backup_dir(root, &report.migration_id)
        .join(BACKUP_MANIFEST_FILE)
        .is_file());
}
