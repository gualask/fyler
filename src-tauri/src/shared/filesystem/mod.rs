//! Filesystem primitives the workflows share.

mod atomic_output;
mod output_authorization;

pub(crate) use atomic_output::{
    write_atomically, write_through_sibling, AtomicOutputWriter, ExistingDestination,
};
pub(crate) use output_authorization::OutputPathAuthorizations;
