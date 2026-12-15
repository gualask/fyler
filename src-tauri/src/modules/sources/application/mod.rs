//! Source contracts, the registry and the import, unlock and release use cases.

mod contracts;
mod import;
mod import_candidates;
mod ports;
mod registry;
mod release;
mod unlock;

pub(crate) use contracts::{DocKind, OpenFilesResult, SkippedFile, SkippedFileReason, SourceFile};
pub(crate) use import::{files_from_paths_with_progress, FilesFromPathsResult, ImportProgress};
#[cfg(test)]
pub(crate) use ports::ImagePreviewBytes;
pub(crate) use ports::{RegisteredSource, SourceImport, SourceLookup, SourceRegistration};
pub(crate) use registry::{SourceRegistry, IMAGE_EXTENSIONS};
pub(crate) use release::{
    discard_pending_sources, image_preview, image_preview_for_path, release_sources,
};
pub(crate) use unlock::unlock_pdf_source;
