//! SQLite execution metadata store: WAL, busy timeout, versioned migrations and
//! cursor-paginated bounded history. Large response bodies never enter SQLite.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use apix_core::domain::{
    error_codes, AppError, ExecutionId, ExecutionRecord, ExecutionStatus, FieldIssue, HistoryPage,
    KeyValue, RequestDigest, RequestId, Timestamp,
};
use apix_core::ports::HistoryRepository;
use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

pub const BUSY_TIMEOUT_MS: u32 = 5_000;
pub const LATEST_SCHEMA_VERSION: u32 = 1;

pub const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    r#"
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY NOT NULL,
    applied_at TEXT NOT NULL
);
CREATE TABLE executions (
    id TEXT PRIMARY KEY NOT NULL,
    request_id TEXT,
    request_method TEXT NOT NULL,
    request_url TEXT NOT NULL,
    request_headers_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('success', 'httpError', 'transportFailed', 'cancelled')),
    http_status INTEGER,
    error_code TEXT,
    error_message TEXT,
    started_at TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    duration_ms TEXT NOT NULL,
    body_size_bytes TEXT NOT NULL,
    blob_ref TEXT,
    preview_truncated INTEGER NOT NULL CHECK (preview_truncated IN (0, 1))
);
CREATE INDEX idx_executions_started_id ON executions (started_at DESC, id DESC);
INSERT INTO schema_migrations (version, applied_at)
VALUES (1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
"#,
)];

const SELECT_COLUMNS: &str = "id, request_id, request_method, request_url, request_headers_json, \
status, http_status, error_code, error_message, started_at, finished_at, duration_ms, \
body_size_bytes, blob_ref, preview_truncated";

pub struct SqliteHistoryRepository {
    connection: Mutex<Connection>,
}

impl SqliteHistoryRepository {
    pub fn open(db_path: PathBuf) -> Result<Self, AppError> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|_| storage_error("Failed to create state directory"))?;
        }
        let mut connection = Connection::open(&db_path)
            .map_err(|_| storage_error("Failed to open history database"))?;
        connection
            .busy_timeout(Duration::from_millis(u64::from(BUSY_TIMEOUT_MS)))
            .map_err(|_| storage_error("Failed to configure busy timeout"))?;
        connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
            .map_err(|_| storage_error("Failed to configure SQLite pragmas"))?;
        let journal_mode: String = connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(|_| storage_error("Failed to enable WAL"))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(storage_error("SQLite WAL mode could not be enabled"));
        }
        migrate(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AppError> {
        self.connection
            .lock()
            .map_err(|_| storage_error("History database lock is unavailable"))
    }

    /// Returns every blob reference referenced by a persisted history row. Used by startup
    /// orphan cleanup; if this fails, cleanup must not delete any blob.
    pub fn referenced_blob_refs(&self) -> Result<BTreeSet<String>, AppError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT DISTINCT blob_ref FROM executions WHERE blob_ref IS NOT NULL")
            .map_err(|_| storage_error("Failed to read history blob references"))?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|_| storage_error("Failed to read history blob references"))?;
        let mut refs = BTreeSet::new();
        for row in rows {
            let value = row.map_err(|_| storage_error("Failed to read history blob references"))?;
            refs.insert(value);
        }
        Ok(refs)
    }
}

fn storage_error(message: &str) -> AppError {
    AppError::storage(message)
}

fn migrate(connection: &mut Connection) -> Result<(), AppError> {
    let current: u32 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| storage_error("Failed to read schema version"))?;
    if current > LATEST_SCHEMA_VERSION {
        return Err(AppError::new(
            error_codes::UNSUPPORTED_FORMAT,
            "History database schema version is newer than this build",
            false,
        ));
    }
    for (version, sql) in MIGRATIONS {
        if *version > current {
            let transaction = connection
                .transaction()
                .map_err(|_| storage_error("Failed to start migration transaction"))?;
            transaction
                .execute_batch(sql)
                .map_err(|_| storage_error("Failed to apply history migration"))?;
            transaction
                .pragma_update(None, "user_version", version)
                .map_err(|_| storage_error("Failed to update schema version"))?;
            transaction
                .commit()
                .map_err(|_| storage_error("Failed to commit history migration"))?;
        }
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredHeader {
    key: String,
    value: String,
    enabled: bool,
}

impl From<&KeyValue> for StoredHeader {
    fn from(value: &KeyValue) -> Self {
        Self {
            key: value.key.clone(),
            value: value.value.clone(),
            enabled: value.enabled,
        }
    }
}

impl From<StoredHeader> for KeyValue {
    fn from(value: StoredHeader) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

struct RawRow {
    id: String,
    request_id: Option<String>,
    request_method: String,
    request_url: String,
    request_headers_json: String,
    status: String,
    http_status: Option<i64>,
    error_code: Option<String>,
    error_message: Option<String>,
    started_at: String,
    finished_at: String,
    duration_ms: String,
    body_size_bytes: String,
    blob_ref: Option<String>,
    preview_truncated: i64,
}

impl RawRow {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            request_id: row.get(1)?,
            request_method: row.get(2)?,
            request_url: row.get(3)?,
            request_headers_json: row.get(4)?,
            status: row.get(5)?,
            http_status: row.get(6)?,
            error_code: row.get(7)?,
            error_message: row.get(8)?,
            started_at: row.get(9)?,
            finished_at: row.get(10)?,
            duration_ms: row.get(11)?,
            body_size_bytes: row.get(12)?,
            blob_ref: row.get(13)?,
            preview_truncated: row.get(14)?,
        })
    }

    fn into_record(self) -> Result<ExecutionRecord, AppError> {
        let status = ExecutionStatus::parse_wire(&self.status)
            .ok_or_else(|| storage_error("History row has an invalid status"))?;
        let parsed_headers: Vec<StoredHeader> = serde_json::from_str(&self.request_headers_json)
            .map_err(|_| storage_error("History row has invalid header summary"))?;
        let http_status = match self.http_status {
            Some(status) => Some(
                u16::try_from(status)
                    .map_err(|_| storage_error("History row has an invalid HTTP status"))?,
            ),
            None => None,
        };
        Ok(ExecutionRecord {
            execution_id: ExecutionId(self.id),
            request_id: self.request_id.map(RequestId),
            request: RequestDigest {
                method: self.request_method,
                url: self.request_url,
                headers: parsed_headers.into_iter().map(Into::into).collect(),
            },
            status,
            http_status,
            error_code: self.error_code,
            error_message: self.error_message,
            started_at: Timestamp::parse_rfc3339(&self.started_at)
                .map_err(|_| storage_error("History row has an invalid start timestamp"))?,
            finished_at: Timestamp::parse_rfc3339(&self.finished_at)
                .map_err(|_| storage_error("History row has an invalid finish timestamp"))?,
            duration_ms: self
                .duration_ms
                .parse::<u64>()
                .map_err(|_| storage_error("History row has an invalid duration"))?,
            body_size_bytes: self
                .body_size_bytes
                .parse::<u64>()
                .map_err(|_| storage_error("History row has an invalid body size"))?,
            blob_ref: self.blob_ref,
            preview_truncated: self.preview_truncated != 0,
        })
    }
}

fn encode_cursor(started_at: &str, execution_id: &str) -> String {
    URL_SAFE_NO_PAD.encode(format!("{started_at}\n{execution_id}"))
}

fn decode_cursor(raw: &str) -> Result<(String, String), AppError> {
    let invalid = || {
        AppError::validation(
            "Invalid history cursor",
            vec![FieldIssue::new("cursor", "History cursor is not valid")],
        )
    };
    let bytes = URL_SAFE_NO_PAD.decode(raw).map_err(|_| invalid())?;
    let text = String::from_utf8(bytes).map_err(|_| invalid())?;
    let (started_at, id) = text.split_once('\n').ok_or_else(invalid)?;
    if started_at.is_empty() || id.is_empty() {
        return Err(invalid());
    }
    Ok((started_at.to_owned(), id.to_owned()))
}

#[async_trait]
impl HistoryRepository for SqliteHistoryRepository {
    async fn insert(&self, record: ExecutionRecord) -> Result<(), AppError> {
        let connection = self.lock()?;
        let headers_json = serde_json::to_string(
            &record
                .request
                .headers
                .iter()
                .map(StoredHeader::from)
                .collect::<Vec<_>>(),
        )
        .map_err(|_| storage_error("Failed to serialize history summary"))?;
        connection
            .execute(
                "INSERT INTO executions (
                    id, request_id, request_method, request_url, request_headers_json, status,
                    http_status, error_code, error_message, started_at, finished_at, duration_ms,
                    body_size_bytes, blob_ref, preview_truncated
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    record.execution_id.0,
                    record.request_id.map(|id| id.0),
                    record.request.method,
                    record.request.url,
                    headers_json,
                    record.status.as_wire_str(),
                    record.http_status.map(i64::from),
                    record.error_code,
                    record.error_message,
                    record.started_at.to_rfc3339(),
                    record.finished_at.to_rfc3339(),
                    record.duration_ms.to_string(),
                    record.body_size_bytes.to_string(),
                    record.blob_ref,
                    i64::from(record.preview_truncated),
                ],
            )
            .map_err(|_| storage_error("Failed to store execution metadata"))?;
        Ok(())
    }

    async fn list(&self, cursor: Option<&str>, limit: u32) -> Result<HistoryPage, AppError> {
        let connection = self.lock()?;
        let fetch_limit = i64::from(limit) + 1;
        let mut raw_rows = Vec::new();
        match cursor {
            Some(raw) => {
                let (started_at, id) = decode_cursor(raw)?;
                let sql = format!(
                    "SELECT {SELECT_COLUMNS} FROM executions \
                     WHERE started_at < ?1 OR (started_at = ?1 AND id < ?2) \
                     ORDER BY started_at DESC, id DESC LIMIT ?3"
                );
                let mut statement = connection
                    .prepare(&sql)
                    .map_err(|_| storage_error("Failed to prepare history query"))?;
                let rows = statement
                    .query_map(params![started_at, id, fetch_limit], RawRow::from_row)
                    .map_err(|_| storage_error("Failed to query history"))?;
                for row in rows {
                    raw_rows.push(row.map_err(|_| storage_error("Failed to read history row"))?);
                }
            }
            None => {
                let sql = format!(
                    "SELECT {SELECT_COLUMNS} FROM executions \
                     ORDER BY started_at DESC, id DESC LIMIT ?1"
                );
                let mut statement = connection
                    .prepare(&sql)
                    .map_err(|_| storage_error("Failed to prepare history query"))?;
                let rows = statement
                    .query_map(params![fetch_limit], RawRow::from_row)
                    .map_err(|_| storage_error("Failed to query history"))?;
                for row in rows {
                    raw_rows.push(row.map_err(|_| storage_error("Failed to read history row"))?);
                }
            }
        }
        let has_more = raw_rows.len() > limit as usize;
        if has_more {
            raw_rows.truncate(limit as usize);
        }
        let mut items = Vec::with_capacity(raw_rows.len());
        for raw in raw_rows {
            items.push(raw.into_record()?);
        }
        let next_cursor = if has_more {
            items
                .last()
                .map(|item| encode_cursor(&item.started_at.to_rfc3339(), &item.execution_id.0))
        } else {
            None
        };
        Ok(HistoryPage { items, next_cursor })
    }

    async fn get(&self, execution_id: &ExecutionId) -> Result<Option<ExecutionRecord>, AppError> {
        let connection = self.lock()?;
        let sql = format!("SELECT {SELECT_COLUMNS} FROM executions WHERE id = ?1");
        let raw = connection
            .query_row(&sql, params![execution_id.0], RawRow::from_row)
            .optional()
            .map_err(|_| storage_error("Failed to read execution metadata"))?;
        match raw {
            Some(raw) => Ok(Some(raw.into_record()?)),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    use apix_core::domain::RequestDigest;

    fn record(
        id: &str,
        status: ExecutionStatus,
        started_at: &str,
        body_size: u64,
    ) -> ExecutionRecord {
        ExecutionRecord {
            execution_id: ExecutionId(id.to_owned()),
            request_id: None,
            request: RequestDigest {
                method: "GET".into(),
                url: "http://127.0.0.1:8787/ok".into(),
                headers: vec![KeyValue::enabled("Authorization", "[REDACTED]")],
            },
            status,
            http_status: Some(200),
            error_code: None,
            error_message: None,
            started_at: Timestamp::parse_rfc3339(started_at).unwrap(),
            finished_at: Timestamp::parse_rfc3339(started_at).unwrap(),
            duration_ms: 12,
            body_size_bytes: body_size,
            blob_ref: None,
            preview_truncated: body_size > 65_536,
        }
    }

    #[tokio::test]
    async fn opens_with_wal_busy_timeout_and_versioned_migration_idempotently() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("state.sqlite3");
        let repository = SqliteHistoryRepository::open(db_path.clone()).unwrap();
        {
            let connection = repository.lock().unwrap();
            let mode: String = connection
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(mode.to_ascii_lowercase(), "wal");
            let busy: u32 = connection
                .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
                .unwrap();
            assert_eq!(busy, BUSY_TIMEOUT_MS);
            let version: u32 = connection
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap();
            assert_eq!(version, LATEST_SCHEMA_VERSION);
            let migrations: u32 = connection
                .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(migrations, 1);
        }
        drop(repository);
        let reopened = SqliteHistoryRepository::open(db_path.clone()).unwrap();
        {
            let connection = reopened.lock().unwrap();
            let migrations: u32 = connection
                .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(migrations, 1);
        }
        drop(reopened);

        let connection = Connection::open(&db_path).unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
        drop(connection);
        let error = SqliteHistoryRepository::open(db_path).err().unwrap();
        assert_eq!(error.code, error_codes::UNSUPPORTED_FORMAT);
    }

    #[tokio::test]
    async fn stores_four_terminal_statuses_and_paginates_with_cursor() {
        let temp = TempDir::new().unwrap();
        let repository = SqliteHistoryRepository::open(temp.path().join("state.sqlite3")).unwrap();
        let statuses = [
            ExecutionStatus::Success,
            ExecutionStatus::HttpError,
            ExecutionStatus::TransportFailed,
            ExecutionStatus::Cancelled,
        ];
        for index in 0..12_u32 {
            let started = format!("2026-12-21T00:00:{index:02}Z");
            let id = format!("exec-{index:02}");
            let status = statuses[(index as usize) % statuses.len()];
            repository
                .insert(record(&id, status, &started, u64::from(index) * 100))
                .await
                .unwrap();
        }

        let first = repository.list(None, 5).await.unwrap();
        assert_eq!(first.items.len(), 5);
        assert_eq!(first.items[0].execution_id.0, "exec-11");
        assert_eq!(first.items[4].execution_id.0, "exec-07");
        assert!(first.next_cursor.is_some());

        let second = repository
            .list(first.next_cursor.as_deref(), 5)
            .await
            .unwrap();
        assert_eq!(second.items.len(), 5);
        assert_eq!(second.items[0].execution_id.0, "exec-06");
        assert_eq!(second.items[4].execution_id.0, "exec-02");

        let third = repository
            .list(second.next_cursor.as_deref(), 5)
            .await
            .unwrap();
        assert_eq!(third.items.len(), 2);
        assert_eq!(third.items[0].execution_id.0, "exec-01");
        assert_eq!(third.items[1].execution_id.0, "exec-00");
        assert!(third.next_cursor.is_none());

        let mut seen = std::collections::BTreeSet::new();
        for index in 0..12_u32 {
            let id = ExecutionId(format!("exec-{index:02}"));
            let stored = repository.get(&id).await.unwrap().unwrap();
            assert!(seen.insert(stored.execution_id.0));
        }
        assert_eq!(seen.len(), 12);

        let error = repository.list(Some("not-a-cursor"), 5).await.unwrap_err();
        assert_eq!(error.code, error_codes::INVALID_INPUT);
    }

    #[tokio::test]
    async fn database_has_no_body_column_and_stores_decimal_string_sizes() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("state.sqlite3");
        let repository = SqliteHistoryRepository::open(db_path.clone()).unwrap();
        let mut entry = record(
            "exec-large",
            ExecutionStatus::Success,
            "2026-12-21T00:00:00Z",
            9_007_199_254_740_993,
        );
        entry.blob_ref = Some("executions/exec-large.bin".into());
        repository.insert(entry).await.unwrap();
        let connection = Connection::open(&db_path).unwrap();
        let mut statement = connection.prepare("PRAGMA table_info(executions)").unwrap();
        let columns: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(!columns.iter().any(|column| column == "body"));
        let stored_size: String = connection
            .query_row(
                "SELECT body_size_bytes FROM executions WHERE id = 'exec-large'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored_size, "9007199254740993");
    }
}
