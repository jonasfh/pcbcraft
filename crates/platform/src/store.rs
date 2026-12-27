//! Logical file storage behind one trait.

use crate::path::{MAX_FILE_BYTES, check_logical_path};

/// Why a store operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Failed(String),
    #[error("{0}")]
    InvalidPath(String),
    #[error("no file at {0}")]
    NotFound(String),
}

/// Metadata for one stored file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMetadata {
    pub len: usize,
    pub modified_secs: u64,
}

/// Read and write project files by logical path, not by OS path.
///
/// # Implementations
/// - crates/platform/src/memfs.rs (`MemFs`)
///
/// # Do not
/// - Accept OS absolute paths; validate with [`check_logical_path`] first.
pub trait FileStore: Send + Sync {
    fn read(&self, path: &str) -> Result<Vec<u8>, StoreError>;
    fn write_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), StoreError>;
    fn list(&self, directory: &str) -> Result<Vec<String>, StoreError>;
    fn exists(&self, path: &str) -> Result<bool, StoreError>;
    fn remove(&self, path: &str) -> Result<(), StoreError>;
    fn rename(&self, from: &str, to: &str) -> Result<(), StoreError>;
    fn metadata(&self, path: &str) -> Result<FileMetadata, StoreError>;
}

/// Reject oversize content before a write.
pub(crate) fn check_file_bytes(bytes: &[u8]) -> Result<(), StoreError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(StoreError::Failed(
            "the file is too large to store".into(),
        ));
    }
    Ok(())
}

/// Validate `path` then run `op`.
pub(crate) fn with_logical_path<T, F>(path: &str, op: F) -> Result<T, StoreError>
where
    F: FnOnce(&str) -> Result<T, StoreError>,
{
    check_logical_path(path)?;
    op(path)
}