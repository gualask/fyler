//! Workflow-neutral PDF capabilities.

pub(crate) mod composition;
pub(crate) mod image_embedding;
mod image_xobject;
pub(crate) mod metadata;
pub(crate) mod optimization;
pub(crate) mod resolution;
pub(crate) mod signature;

#[cfg(test)]
#[path = "tests/preservation.rs"]
pub(crate) mod preservation_tests;
