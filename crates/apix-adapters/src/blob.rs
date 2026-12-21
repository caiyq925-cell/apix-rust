//! Per-execution response body files. SQLite only stores the opaque blob reference.

use std::path::PathBuf;

use apix_core::domain::{is_safe_local_id, AppError, ExecutionId};
use apix_core::ports::{BlobStore, BlobWriter};
use async_trait::async_trait;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

pub struct FileBlobStore {
    root: PathBuf,
}

impl FileBlobStore {
    pub fn new(root: PathBuf) -> Result<Self, AppError> {
        std::fs::create_dir_all(root.join("executions"))
            .map_err(|_| AppError::storage("Failed to initialize blob storage"))?;
        Ok(Self { root })
    }

    fn resolve(&self, blob_ref: &str) -> Result<PathBuf, AppError> {
        let file_name = blob_ref
            .strip_prefix("executions/")
            .and_then(|rest| rest.strip_suffix(".bin"))
            .ok_or_else(|| AppError::storage("Invalid blob reference"))?;
        if !is_safe_local_id(file_name) || !file_name.starts_with("exec-") {
            return Err(AppError::storage("Invalid blob reference"));
        }
        Ok(self
            .root
            .join("executions")
            .join(format!("{file_name}.bin")))
    }

    fn blob_ref(execution_id: &ExecutionId) -> Result<String, AppError> {
        if !is_safe_local_id(execution_id.as_str()) || !execution_id.as_str().starts_with("exec-") {
            return Err(AppError::storage("Invalid execution id for blob storage"));
        }
        Ok(format!("executions/{}.bin", execution_id.as_str()))
    }
}

struct FileBlobWriter {
    file: tokio::fs::File,
}

#[async_trait]
impl BlobWriter for FileBlobWriter {
    async fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), AppError> {
        self.file
            .write_all(chunk)
            .await
            .map_err(|_| AppError::storage("Failed to write response body blob"))
    }

    async fn finish(&mut self) -> Result<(), AppError> {
        self.file
            .flush()
            .await
            .map_err(|_| AppError::storage("Failed to flush response body blob"))?;
        self.file
            .sync_all()
            .await
            .map_err(|_| AppError::storage("Failed to sync response body blob"))
    }
}

#[async_trait]
impl BlobStore for FileBlobStore {
    async fn create_blob(
        &self,
        execution_id: &ExecutionId,
    ) -> Result<(String, Box<dyn BlobWriter>), AppError> {
        let blob_ref = Self::blob_ref(execution_id)?;
        let path = self.resolve(&blob_ref)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|_| AppError::storage("Failed to create blob directory"))?;
        }
        let file = tokio::fs::File::create(&path)
            .await
            .map_err(|_| AppError::storage("Failed to create response body blob"))?;
        Ok((blob_ref, Box::new(FileBlobWriter { file })))
    }

    async fn size(&self, blob_ref: &str) -> Result<Option<u64>, AppError> {
        let path = self.resolve(blob_ref)?;
        match tokio::fs::metadata(&path).await {
            Ok(metadata) => Ok(Some(metadata.len())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(AppError::storage("Failed to inspect response body blob")),
        }
    }

    async fn read_range(
        &self,
        blob_ref: &str,
        offset: u64,
        length: u64,
    ) -> Result<Option<Vec<u8>>, AppError> {
        let path = self.resolve(blob_ref)?;
        let mut file = match tokio::fs::File::open(&path).await {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(AppError::storage("Failed to open response body blob")),
        };
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|_| AppError::storage("Failed to seek response body blob"))?;
        let mut buffer = Vec::new();
        file.take(length)
            .read_to_end(&mut buffer)
            .await
            .map_err(|_| AppError::storage("Failed to read response body blob"))?;
        Ok(Some(buffer))
    }

    async fn remove(&self, blob_ref: &str) -> Result<(), AppError> {
        let path = self.resolve(blob_ref)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(AppError::storage("Failed to remove response body blob")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apix_core::domain::error_codes;
    use tempfile::TempDir;

    #[tokio::test]
    async fn writes_reads_ranges_and_rejects_path_traversal_refs() {
        let temp = TempDir::new().unwrap();
        let store = FileBlobStore::new(temp.path().to_path_buf()).unwrap();
        let execution_id = ExecutionId("exec-abc123".into());
        let (blob_ref, mut writer) = store.create_blob(&execution_id).await.unwrap();
        writer.write_chunk(b"hello ").await.unwrap();
        writer.write_chunk(&[0xff, 0x00, b'w']).await.unwrap();
        writer.finish().await.unwrap();
        assert_eq!(store.size(&blob_ref).await.unwrap(), Some(9));
        let slice = store.read_range(&blob_ref, 6, 3).await.unwrap().unwrap();
        assert_eq!(slice, vec![0xff, 0x00, b'w']);
        assert_eq!(
            store.read_range(&blob_ref, 99, 3).await.unwrap(),
            Some(vec![])
        );
        let missing_ref = "executions/exec-missing.bin";
        assert_eq!(store.size(missing_ref).await.unwrap(), None);
        for bad in [
            "../apix.yaml",
            "executions/../../apix.yaml",
            "executions/evil.bin",
            "other/exec-a.bin",
        ] {
            let error = store.size(bad).await.unwrap_err();
            assert_eq!(error.code, error_codes::STORAGE_ERROR);
        }
        let invalid = store
            .create_blob(&ExecutionId("../bad".into()))
            .await
            .err()
            .unwrap();
        assert_eq!(invalid.code, error_codes::STORAGE_ERROR);
    }
}
