use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum OpenError {
    #[error("The file is not a readable document.")]
    Invalid,
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LoadError {
    #[error("The address is empty.")]
    Empty,
    #[error("Only web addresses and local file paths are supported.")]
    Unsupported,
    #[error("{0}")]
    Failed(String),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RenderError {
    #[error("That page is out of range.")]
    PageOutOfRange,
    #[error("{0}")]
    Failed(String),
}

/// Page storage read or write failure for the browser datasheet cache.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PageStoreError {
    #[error("{0}")]
    Message(String),
}

/// Why a browser datasheet cache operation failed.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum BrowserCacheError {
    #[error(transparent)]
    Store(#[from] PageStoreError),
    #[error("That datasheet link cannot be saved in the cache.")]
    LinkNotStorable,
    #[error("{0}")]
    RejectedPdf(String),
    #[error("That PDF is too large to cache (limit about {raw_max} bytes of PDF).")]
    PdfTooLarge { raw_max: u64 },
    #[error("That PDF does not fit in the datasheet cache with the other saved files.")]
    DoesNotFitInCache,
    #[error("Could not encode the datasheet index.")]
    EncodeIndex,
    #[error("Could not free space in the datasheet cache.")]
    FreeSpaceFailed,
    #[error("Could not store the datasheet bytes.")]
    BlobWriteFailed,
    #[error("Could not update the datasheet index.")]
    IndexUpdateFailed,
    #[error("Cached datasheet bytes are not valid.")]
    InvalidCachedBytes,
    #[error("The open design is too large to keep a saved datasheet copy in page storage.")]
    CannotPersistWithRecovery,
}
