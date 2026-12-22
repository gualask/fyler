//! Imported sources: their registry and lifecycle, the reads from disk and the commands.

mod application;
mod infrastructure;
pub(crate) mod interfaces;

#[cfg(test)]
pub(crate) use application::ImagePreviewBytes;
pub(crate) use application::{
    DocKind, ImportProgress, RegisteredSource, SkippedFile, SkippedFileReason, SourceFile,
    SourceLookup, SourceRegistration, SourceRegistry,
};

#[cfg(test)]
mod tests;
