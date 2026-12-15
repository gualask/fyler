use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

/// One-shot output paths granted by a native save dialog.
///
/// The authorization is deliberately scoped to an exact path string and consumed before an
/// export starts.  Keeping this state out of the command adapters lets every export workflow
/// share the same boundary.
#[derive(Clone, Default)]
pub(crate) struct OutputPathAuthorizations {
    paths: Arc<Mutex<HashSet<String>>>,
}

impl OutputPathAuthorizations {
    fn paths(&self) -> MutexGuard<'_, HashSet<String>> {
        self.paths
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn authorize(&self, path: String) {
        self.paths().insert(path);
    }

    pub(crate) fn consume(&self, path: &str) -> bool {
        self.paths().remove(path)
    }
}

#[cfg(test)]
mod tests {
    use super::OutputPathAuthorizations;

    #[test]
    fn output_path_authorizations_are_single_use() {
        let authorizations = OutputPathAuthorizations::default();
        authorizations.authorize("/tmp/export.pdf".to_string());

        assert!(authorizations.consume("/tmp/export.pdf"));
        assert!(!authorizations.consume("/tmp/export.pdf"));
    }
}
