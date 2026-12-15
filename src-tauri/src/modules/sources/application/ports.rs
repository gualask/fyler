use super::contracts::{DocKind, SourceFile};

/// Backend-only representation of an imported source.
#[derive(Clone)]
pub struct RegisteredSource {
    /// Original filesystem path for this source.
    pub original_path: String,
    /// `"pdf"` or `"image"`.
    pub kind: DocKind,
    /// Password for encrypted PDFs, kept only in process memory.
    pub password: Option<String>,
}

/// Compressed JPEG display preview bytes retained for an imported image.
pub type ImagePreviewBytes = Vec<u8>;

/// A source registration committed atomically with its path reservation.
#[derive(Clone)]
pub struct SourceRegistration {
    pub source: SourceFile,
    pub registered: RegisteredSource,
}

/// What import and unlock read about a file from where it is stored.
pub trait SourceImport: Send + Sync {
    fn source_file_name(&self, path: &str) -> String;
    fn source_byte_size(&self, path: &str) -> u64;
}

/// Consumer-facing source lookup port.
///
/// Merge and later workflows resolve source IDs through this port instead of depending on the
/// in-memory registry implementation. Preview bytes are part of the source lookup boundary
/// because they are indexed by the same workflow-owned source ID.
pub trait SourceLookup: Send + Sync {
    fn get(&self, file_id: &str) -> Option<RegisteredSource>;
    fn get_image_preview(&self, file_id: &str) -> Option<ImagePreviewBytes>;
}
