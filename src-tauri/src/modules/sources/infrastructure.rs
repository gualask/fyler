//! What the sources module reads about a file from disk.

use std::fs;

use super::application::SourceImport;

/// Reads a source's name and size from the filesystem.
#[derive(Clone, Copy, Default)]
pub(crate) struct DiskSourceMetadata;

impl SourceImport for DiskSourceMetadata {
    fn source_file_name(&self, path: &str) -> String {
        std::path::Path::new(path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    }

    fn source_byte_size(&self, path: &str) -> u64 {
        fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
    }
}
