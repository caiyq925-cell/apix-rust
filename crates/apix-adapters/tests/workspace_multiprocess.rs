//! A1: real two-OS-process tests for the workspace repository lock.
//!
//! The helper entry `workspace_lock_helper_process` is an `#[ignore]` test function that these
//! tests invoke explicitly in child processes with `--ignored --exact`, so the competing lock
//! holders are genuine separate OS processes (not threads in one process).

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::ids::UuidGenerator;
use apix_adapters::workspace::{FileWorkspaceRepository, DEFAULT_LOCK_TIMEOUT};
use apix_core::domain::{error_codes, BodyKind, RequestDraft, RequestHooks, RequestId};
use apix_core::ports::WorkspaceRepository;
use tempfile::TempDir;

const HELPER_TEST: &str = "workspace_lock_helper_process";
const HELPER_MODE: &str = "APIX_M003_HELPER_MODE";
const HELPER_WORKSPACE: &str = "APIX_M003_WORKSPACE";
const HELPER_TIMEOUT_MS: &str = "APIX_M003_LOCK_TIMEOUT_MS";
const HELPER_REQUEST_ID: &str = "APIX_M003_REQUEST_ID";
const HELPER_BASE_REVISION: &str = "APIX_M003_BASE_REVISION";
const HELPER_URL: &str = "APIX_M003_URL";

fn repository(root: &Path, timeout: Duration) -> FileWorkspaceRepository {
    FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
        .with_lock_timeout(timeout)
}

fn draft(id: Option<RequestId>, base_revision: Option<String>, url: &str) -> RequestDraft {
    RequestDraft {
        id,
        name: None,
        method: "GET".to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision,
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    }
}

fn request_path(root: &Path, request_id: &str) -> PathBuf {
    root.join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{request_id}.yaml"))
}

fn collection_path(root: &Path) -> PathBuf {
    root.join("collections")
        .join("col-default")
        .join("collection.yaml")
}

async fn seed_request(root: &Path) -> apix_core::domain::RequestDefinition {
    let repo = repository(root, Duration::from_secs(2));
    repo.open().await.expect("initial workspace open");
    repo.save_request(draft(None, None, "http://127.0.0.1:1/seed-for-lock"))
        .await
        .expect("seed request save")
}

struct HelperChild {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl HelperChild {
    fn spawn(mode: &str, root: &Path, timeout: Duration, extra: &[(&str, &str)]) -> Self {
        let mut command = Command::new(env::current_exe().expect("current test executable"));
        command
            .args([
                "--ignored",
                "--exact",
                HELPER_TEST,
                "--nocapture",
                "--test-threads=1",
            ])
            .env(HELPER_MODE, mode)
            .env(HELPER_WORKSPACE, root)
            .env(HELPER_TIMEOUT_MS, timeout.as_millis().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        for (key, value) in extra {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("spawn helper process");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("helper stdout");
        Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        }
    }

    fn wait_for_line(&mut self, prefix: &str) -> String {
        let mut line = String::new();
        loop {
            line.clear();
            let read = self.stdout.read_line(&mut line).expect("read helper line");
            assert!(
                read > 0,
                "helper exited before printing {prefix}; remaining output: {line}"
            );
            // libtest with `--nocapture` may print its progress prefix on the same line as the
            // helper marker, so match the marker anywhere in the line.
            if let Some(index) = line.find(prefix) {
                return line[index + prefix.len()..].trim().to_owned();
            }
        }
    }

    fn send_line(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("helper stdin still open");
        stdin
            .write_all(line.as_bytes())
            .expect("write helper stdin");
        stdin.flush().expect("flush helper stdin");
    }

    fn close_stdin(&mut self) {
        self.stdin.take();
    }

    fn wait(mut self) -> std::process::ExitStatus {
        self.stdin.take();
        let status = self.child.wait().expect("wait helper process");
        let mut remainder = String::new();
        let _ = self.stdout.read_to_string(&mut remainder);
        assert!(
            status.success(),
            "helper process failed ({status}); output: {remainder}"
        );
        status
    }

    fn kill_and_wait(mut self) {
        self.stdin.take();
        self.child.kill().expect("kill helper process");
        let status = self.child.wait().expect("reap killed helper process");
        assert!(
            !status.success(),
            "killed helper unexpectedly exited cleanly"
        );
    }
}

fn json_field<'a>(json: &'a serde_json::Value, key: &str) -> &'a str {
    json.get(key).and_then(|value| value.as_str()).unwrap_or("")
}

#[tokio::test]
#[ignore = "helper child-process entry invoked by workspace_multiprocess tests via --ignored --exact"]
async fn workspace_lock_helper_process() {
    let Ok(mode) = env::var(HELPER_MODE) else {
        return;
    };
    let root = PathBuf::from(env::var(HELPER_WORKSPACE).expect("helper workspace env"));
    let timeout_ms: u64 = env::var(HELPER_TIMEOUT_MS)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3_000);
    let repository = repository(&root, Duration::from_millis(timeout_ms));
    match mode.as_str() {
        "hold-until-eof" => {
            let _guard = repository.lock().expect("helper acquires workspace lock");
            println!("HELPER_LOCKED");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            // Dropping `_guard` at scope end releases the OS lock; then the process exits.
        }
        "hold-until-killed" => {
            let _guard = repository.lock().expect("helper acquires workspace lock");
            println!("HELPER_LOCKED");
            let _ = std::io::stdout().flush();
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
        }
        "save" => {
            let mut go = String::new();
            let _ = std::io::stdin().read_line(&mut go);
            let request_id = env::var(HELPER_REQUEST_ID).expect("request id env");
            let base_revision = env::var(HELPER_BASE_REVISION).expect("base revision env");
            let url = env::var(HELPER_URL).expect("url env");
            let result = repository
                .save_request(draft(
                    Some(RequestId(request_id)),
                    Some(base_revision),
                    &url,
                ))
                .await;
            let payload = match result {
                Ok(definition) => serde_json::json!({
                    "ok": true,
                    "revision": definition.revision,
                }),
                Err(error) => serde_json::json!({
                    "ok": false,
                    "code": error.code,
                    "message": error.message,
                }),
            };
            println!("HELPER_RESULT {payload}");
            let _ = std::io::stdout().flush();
        }
        other => panic!("unknown helper mode: {other}"),
    }
}

#[test]
fn default_lock_timeout_is_two_seconds_and_overridable() {
    assert_eq!(DEFAULT_LOCK_TIMEOUT, Duration::from_secs(2));
    let temp = TempDir::new().unwrap();
    assert_eq!(
        FileWorkspaceRepository::new(temp.path().to_path_buf(), Arc::new(UuidGenerator))
            .lock_timeout(),
        DEFAULT_LOCK_TIMEOUT
    );
    assert_eq!(
        repository(temp.path(), Duration::from_millis(60)).lock_timeout(),
        Duration::from_millis(60)
    );
}

#[tokio::test]
async fn held_lock_in_another_os_process_blocks_save_without_touching_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let created = seed_request(&root).await;
    let request_file = request_path(&root, &created.id.0);
    let request_before = fs::read(&request_file).unwrap();
    let collection_before = fs::read(collection_path(&root)).unwrap();
    let requests_dir = root
        .join("collections")
        .join("col-default")
        .join("requests");
    let requests_before = fs::read_dir(&requests_dir).unwrap().count();

    let mut holder = HelperChild::spawn("hold-until-eof", &root, Duration::from_secs(5), &[]);
    assert_eq!(holder.wait_for_line("HELPER_LOCKED"), "");

    let contender = repository(&root, Duration::from_millis(150));
    let error = contender
        .save_request(draft(
            Some(created.id.clone()),
            Some(created.revision.clone()),
            "http://127.0.0.1:1/blocked-edit",
        ))
        .await
        .expect_err("save must be rejected while another OS process holds the lock");
    assert_eq!(error.code, error_codes::WORKSPACE_LOCKED);
    assert!(error.retryable);
    assert_eq!(error.message, "Workspace is locked by another process");
    assert!(
        !error.message.contains(&root.to_string_lossy().into_owned()),
        "lock error must not leak the workspace path: {}",
        error.message
    );

    // No file may be modified or created by the rejected save.
    assert_eq!(fs::read(&request_file).unwrap(), request_before);
    assert_eq!(fs::read(collection_path(&root)).unwrap(), collection_before);
    assert_eq!(
        fs::read_dir(&requests_dir).unwrap().count(),
        requests_before
    );
    assert!(!root.join(".apix").join("pending-tx.json").exists());
    assert!(root.join(".apix").join("workspace.lock").exists());

    // `open` also needs the write lock, while the read-only `load_request` path stays available.
    assert_eq!(
        contender.open().await.unwrap_err().code,
        error_codes::WORKSPACE_LOCKED
    );
    let loaded = repository(&root, Duration::from_millis(150))
        .load_request(&created.id)
        .await
        .expect("read-only load_request must not block on the write lock");
    assert_eq!(loaded.revision, created.revision);

    // Normal process exit (stdin EOF) releases the OS lock.
    holder.close_stdin();
    holder.wait();

    let saved = repository(&root, Duration::from_millis(1_000))
        .save_request(draft(
            Some(created.id.clone()),
            Some(created.revision.clone()),
            "http://127.0.0.1:1/after-release",
        ))
        .await
        .expect("save succeeds after the holder process exits");
    assert_ne!(saved.revision, created.revision);
    assert_eq!(saved.url, "http://127.0.0.1:1/after-release");
    let reloaded = repository(&root, Duration::from_millis(1_000))
        .load_request(&created.id)
        .await
        .unwrap();
    assert_eq!(reloaded.revision, saved.revision);
    assert_eq!(reloaded.url, "http://127.0.0.1:1/after-release");
}

#[tokio::test]
async fn killed_lock_holder_releases_os_lock_automatically() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let created = seed_request(&root).await;

    let mut holder = HelperChild::spawn("hold-until-killed", &root, Duration::from_secs(5), &[]);
    assert_eq!(holder.wait_for_line("HELPER_LOCKED"), "");

    let contender = repository(&root, Duration::from_millis(120));
    let error = contender
        .save_request(draft(
            Some(created.id.clone()),
            Some(created.revision.clone()),
            "http://127.0.0.1:1/while-alive",
        ))
        .await
        .expect_err("held lock must reject saves");
    assert_eq!(error.code, error_codes::WORKSPACE_LOCKED);

    // Simulate a crashed holder: kill the OS process without releasing anything gracefully.
    holder.kill_and_wait();

    let saved = repository(&root, Duration::from_millis(1_000))
        .save_request(draft(
            Some(created.id.clone()),
            Some(created.revision.clone()),
            "http://127.0.0.1:1/after-crash",
        ))
        .await
        .expect("OS releases the lock when the holder process dies");
    assert_ne!(saved.revision, created.revision);
    assert_eq!(saved.url, "http://127.0.0.1:1/after-crash");
}

#[tokio::test]
async fn two_os_processes_saving_same_base_revision_yield_exactly_one_winner() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let mut current = seed_request(&root).await;

    for round in 0..3 {
        let url_a = format!("http://127.0.0.1:1/writer-a-{round}");
        let url_b = format!("http://127.0.0.1:1/writer-b-{round}");
        let mut left = HelperChild::spawn(
            "save",
            &root,
            Duration::from_secs(5),
            &[
                (HELPER_REQUEST_ID, current.id.0.as_str()),
                (HELPER_BASE_REVISION, current.revision.as_str()),
                (HELPER_URL, url_a.as_str()),
            ],
        );
        let mut right = HelperChild::spawn(
            "save",
            &root,
            Duration::from_secs(5),
            &[
                (HELPER_REQUEST_ID, current.id.0.as_str()),
                (HELPER_BASE_REVISION, current.revision.as_str()),
                (HELPER_URL, url_b.as_str()),
            ],
        );

        // Release both child processes at once so they genuinely compete for the OS lock.
        left.send_line("GO\n");
        right.send_line("GO\n");
        let left_payload: serde_json::Value =
            serde_json::from_str(&left.wait_for_line("HELPER_RESULT ")).expect("left result json");
        let right_payload: serde_json::Value =
            serde_json::from_str(&right.wait_for_line("HELPER_RESULT "))
                .expect("right result json");
        left.wait();
        right.wait();

        let left_ok = left_payload.get("ok").and_then(|v| v.as_bool()).unwrap();
        let right_ok = right_payload.get("ok").and_then(|v| v.as_bool()).unwrap();
        assert_ne!(
            left_ok, right_ok,
            "exactly one concurrent save must win; left={left_payload} right={right_payload}"
        );
        let loser = if left_ok {
            &right_payload
        } else {
            &left_payload
        };
        assert_eq!(json_field(loser, "code"), error_codes::SAVE_CONFLICT);

        let reloaded = repository(&root, Duration::from_millis(1_000))
            .load_request(&current.id)
            .await
            .expect("workspace file remains valid YAML after concurrent saves");
        assert_ne!(reloaded.revision, current.revision);
        let expected_url = if left_ok { &url_a } else { &url_b };
        assert_eq!(&reloaded.url, expected_url);
        let winner = if left_ok {
            &left_payload
        } else {
            &right_payload
        };
        assert_eq!(reloaded.revision, json_field(winner, "revision"));

        // No recovery record or temp artifacts are left behind by the contention.
        assert!(!root.join(".apix").join("pending-tx.json").exists());
        let leftovers: Vec<String> = fs::read_dir(
            root.join("collections")
                .join("col-default")
                .join("requests"),
        )
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect();
        assert!(leftovers.is_empty(), "unexpected temp files: {leftovers:?}");

        // The stale base revision still loses on the next save (conflict semantics preserved).
        let stale = repository(&root, Duration::from_millis(1_000))
            .save_request(draft(
                Some(current.id.clone()),
                Some(current.revision.clone()),
                "http://127.0.0.1:1/stale-retry",
            ))
            .await
            .expect_err("stale base revision must still conflict");
        assert_eq!(stale.code, error_codes::SAVE_CONFLICT);

        let view = repository(&root, Duration::from_millis(1_000))
            .open()
            .await
            .expect("workspace opens cleanly after contention");
        assert!(view.requests.iter().any(|summary| summary.id == current.id));

        current = reloaded;
    }
}
