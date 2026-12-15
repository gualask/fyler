//! Batch compression workflow: its inspection, run and session, its adapters and its commands.

mod application;
mod infrastructure;
pub(crate) mod interfaces;

pub(crate) use application::BatchCompressionSession;
pub(crate) use infrastructure::{BatchDestinationAuthorizations, NativeBatchFileSystem};

#[cfg(test)]
mod tests;
