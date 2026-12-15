//! Filesystem primitives the workflows share.

mod atomic_output;
mod output_authorization;

pub(crate) use atomic_output::{
    AtomicOutputWriter, ExistingDestination, write_atomically, write_through_sibling,
};
pub(crate) use output_authorization::OutputPathAuthorizations;
