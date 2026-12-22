//! Batch compression's adapters: the native filesystem and the authorized destinations.

use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::Context;

use crate::shared::filesystem::{ExistingDestination, write_through_sibling};

use super::application::{BatchFileSystem, OutputCommitMode, SourceReadError};

/// Filesystem adapter for size-limited reads and for output commits, which go through the shared
/// write-then-replace routine.
#[derive(Clone, Copy, Default)]
pub(crate) struct NativeBatchFileSystem;

impl BatchFileSystem for NativeBatchFileSystem {
    fn is_directory(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        let file = fs::File::open(path)
            .with_context(|| format!("Failed to open source {}", path.display()))?;
        let mut prefix = Vec::with_capacity(max_bytes);
        file.take(u64::try_from(max_bytes).unwrap_or(u64::MAX))
            .read_to_end(&mut prefix)
            .with_context(|| format!("Failed to read source {}", path.display()))?;
        Ok(prefix)
    }

    fn source_size(&self, path: &Path) -> Result<u64, SourceReadError> {
        fs::metadata(path)
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|metadata| metadata.len())
            .ok_or(SourceReadError::Unreadable)
    }

    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError> {
        if self.source_size(path)? > max_bytes {
            return Err(SourceReadError::TooLarge);
        }
        fs::read(path).map_err(|_| SourceReadError::Unreadable)
    }

    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()> {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .context("Output path has no parent directory")?;
        anyhow::ensure!(parent.is_dir(), "Output directory does not exist");
        let existing = match mode {
            OutputCommitMode::CreateNew => ExistingDestination::Refuse,
            OutputCommitMode::ReplaceOwned => ExistingDestination::Replace,
        };
        write_through_sibling(path, existing, |file| {
            file.write_all(bytes).context("Failed to write the output")
        })
    }

    fn remove_owned(&self, path: &Path) -> anyhow::Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => {
                Err(error).with_context(|| format!("Failed to remove output {}", path.display()))
            }
        }
    }
}

/// Exact directories selected through the native batch destination picker.
#[derive(Clone, Default)]
pub(crate) struct BatchDestinationAuthorizations {
    paths: Arc<Mutex<HashSet<String>>>,
}

impl BatchDestinationAuthorizations {
    fn paths(&self) -> MutexGuard<'_, HashSet<String>> {
        self.paths
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn authorize(&self, path: String) {
        self.paths().insert(path);
    }

    pub(crate) fn contains(&self, path: &str) -> bool {
        self.paths().contains(path)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn first_commit_never_clobbers_an_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("output.bin");
        fs::write(&output, b"existing").unwrap();

        let result = NativeBatchFileSystem.commit(&output, b"new", OutputCommitMode::CreateNew);

        assert!(result.is_err());
        assert_eq!(fs::read(&output).unwrap(), b"existing");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn authorized_replacement_commits_complete_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("output.bin");
        fs::write(&output, b"existing").unwrap();

        NativeBatchFileSystem
            .commit(&output, b"replacement", OutputCommitMode::ReplaceOwned)
            .unwrap();

        assert_eq!(fs::read(&output).unwrap(), b"replacement");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_source_is_read_whole_up_to_the_limit_and_refused_as_too_large_past_it() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.bin");
        fs::write(&source, b"12345").unwrap();

        assert_eq!(
            NativeBatchFileSystem.read_limited(&source, 5).unwrap(),
            b"12345"
        );
        assert_eq!(
            NativeBatchFileSystem.read_limited(&source, 4),
            Err(SourceReadError::TooLarge)
        );
    }

    #[test]
    fn a_source_that_is_missing_or_not_a_file_is_unreadable() {
        let directory = tempfile::tempdir().unwrap();

        assert_eq!(
            NativeBatchFileSystem.read_limited(&directory.path().join("missing.bin"), 5),
            Err(SourceReadError::Unreadable)
        );
        assert_eq!(
            NativeBatchFileSystem.read_limited(directory.path(), u64::MAX),
            Err(SourceReadError::Unreadable)
        );
    }

    #[test]
    fn batch_destination_authorization_survives_reruns() {
        let authorizations = BatchDestinationAuthorizations::default();
        authorizations.authorize("/tmp/batch".to_string());

        assert!(authorizations.contains("/tmp/batch"));
        assert!(authorizations.contains("/tmp/batch"));
    }
}
