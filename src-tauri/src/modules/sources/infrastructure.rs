//! What the sources module reads about a file from disk.

use std::fs;
use std::path::Path;

use super::application::SourceImport;
use crate::shared::filesystem::file_name;

/// Reads a source's name and size from the filesystem.
#[derive(Clone, Copy, Default)]
pub(crate) struct DiskSourceMetadata;

impl SourceImport for DiskSourceMetadata {
    fn source_file_name(&self, path: &str) -> String {
        file_name(Path::new(path))
    }

    fn source_byte_size(&self, path: &str) -> u64 {
        fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
    }
}
