use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputCommitMode {
    CreateNew,
    ReplaceOwned,
}

/// Why a source could not be read: the two cases its owner acts on differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceReadError {
    TooLarge,
    Unreadable,
}

pub(crate) trait BatchFileSystem: Send + Sync {
    fn is_directory(&self, path: &Path) -> bool;
    fn exists(&self, path: &Path) -> bool;
    /// The size of a file, told without reading it.
    fn source_size(&self, path: &Path) -> Result<u64, SourceReadError>;
    /// Reads at most `max_bytes` from the start of a file.
    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>>;
    /// Reads a whole file, unless it is larger than `max_bytes`.
    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError>;
    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()>;
    fn remove_owned(&self, path: &Path) -> anyhow::Result<()>;
}
