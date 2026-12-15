//! Workflow-neutral PDF capabilities.

pub(crate) mod composition;
pub(crate) mod image_embedding;
pub(crate) mod metadata;
pub(crate) mod optimization;

#[cfg(test)]
#[path = "tests/preservation.rs"]
pub(crate) mod preservation_tests;
