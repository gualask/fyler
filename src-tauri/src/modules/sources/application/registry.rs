//! In-memory registry of imported sources.
//!
//! Reservations, registrations, previews, pending-password paths and removals change under one
//! lock, so a source is never half-visible to its consumers.

mod source_format;
mod state;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub(crate) use source_format::{IMAGE_EXTENSIONS, detect_kind_from_ext};

use super::ports::{ImagePreviewBytes, RegisteredSource, SourceLookup, SourceRegistration};
use state::RegistryState;

static REGISTRY_LOCK_POISON_LOGGED: AtomicBool = AtomicBool::new(false);

/// What became of the paths an import asked for. A path in neither list is being read already, or
/// waits for its password.
#[derive(Debug, Default)]
pub(in crate::modules::sources) struct ImportReservation {
    /// The paths this import has to read.
    pub(in crate::modules::sources) paths: Vec<String>,
    /// The IDs of the sources the other paths are registered as.
    pub(in crate::modules::sources) already_open: Vec<String>,
}

#[derive(Clone)]
/// Thread-safe in-memory registry of imported sources.
///
/// It is kept as managed state: the source commands drive it and the export workflows look
/// sources up in it.
pub(crate) struct SourceRegistry {
    state: Arc<RwLock<RegistryState>>,
}

impl SourceRegistry {
    fn read_state(&self) -> RwLockReadGuard<'_, RegistryState> {
        match self.state.read() {
            Ok(guard) => guard,
            Err(poisoned) => {
                if !REGISTRY_LOCK_POISON_LOGGED.swap(true, Ordering::Relaxed) {
                    eprintln!(
                        "[fyler] SourceRegistry lock poisoned (read); continuing best-effort"
                    );
                }
                poisoned.into_inner()
            }
        }
    }

    fn write_state(&self) -> RwLockWriteGuard<'_, RegistryState> {
        match self.state.write() {
            Ok(guard) => guard,
            Err(poisoned) => {
                if !REGISTRY_LOCK_POISON_LOGGED.swap(true, Ordering::Relaxed) {
                    eprintln!(
                        "[fyler] SourceRegistry lock poisoned (write); continuing best-effort"
                    );
                }
                poisoned.into_inner()
            }
        }
    }

    #[cfg(test)]
    pub(in crate::modules::sources) fn insert_one(
        &self,
        file_id: String,
        registered: RegisteredSource,
    ) {
        let mut state = self.write_state();
        state.insert_source(file_id, registered);
    }

    #[cfg(test)]
    pub(in crate::modules::sources) fn contains_original_path(&self, path: &str) -> bool {
        self.read_state().id_by_original_path.contains_key(path)
    }
}

impl SourceLookup for SourceRegistry {
    fn get(&self, file_id: &str) -> Option<RegisteredSource> {
        self.read_state().sources_by_id.get(file_id).cloned()
    }

    fn get_image_preview(&self, file_id: &str) -> Option<ImagePreviewBytes> {
        self.read_state().image_previews_by_id.get(file_id).cloned()
    }
}

impl SourceRegistry {
    /// Registers a source another workflow generated, together with its preview, as one change.
    ///
    /// The registry owns the generated file from then on: releasing the source deletes it.
    pub(crate) fn register_generated_source(
        &self,
        registration: SourceRegistration,
        preview: ImagePreviewBytes,
    ) {
        let id = registration.source.id;
        let mut state = self.write_state();
        state.insert_source(id.clone(), registration.registered);
        state.image_previews_by_id.insert(id.clone(), preview);
        state.generated_source_ids.insert(id);
    }
}

/// The lifecycle of a source: reserved while it is read, registered, held for its password,
/// released. Only this module drives it.
impl SourceRegistry {
    pub(in crate::modules::sources) fn reserve_import_paths(
        &self,
        paths: impl IntoIterator<Item = String>,
    ) -> ImportReservation {
        let mut state = self.write_state();
        let mut reservation = ImportReservation::default();
        let mut seen = HashSet::new();

        for path in paths {
            if !seen.insert(path.clone())
                || state.paths_in_progress.contains(&path)
                || state.password_required_paths.contains(&path)
            {
                continue;
            }
            if let Some(file_id) = state.id_by_original_path.get(&path) {
                reservation.already_open.push(file_id.clone());
                continue;
            }
            state.paths_in_progress.insert(path.clone());
            reservation.paths.push(path);
        }

        reservation
    }

    pub(in crate::modules::sources) fn cancel_import_paths(&self, paths: &[String]) {
        let mut state = self.write_state();
        for path in paths {
            state.paths_in_progress.remove(path);
        }
    }

    pub(in crate::modules::sources) fn finish_import_batch(
        &self,
        reserved_paths: &[String],
        entries: Vec<SourceRegistration>,
        previews: Vec<(String, ImagePreviewBytes)>,
        password_required_paths: &[String],
    ) {
        let mut state = self.write_state();
        for path in reserved_paths {
            state.paths_in_progress.remove(path);
        }
        for path in password_required_paths {
            if !state.id_by_original_path.contains_key(path) {
                state.password_required_paths.insert(path.clone());
            }
        }
        for entry in entries {
            state.insert_source(entry.source.id, entry.registered);
        }
        for (file_id, preview) in previews {
            if state.sources_by_id.contains_key(&file_id) {
                state.image_previews_by_id.insert(file_id, preview);
            }
        }
    }

    pub(in crate::modules::sources) fn begin_unlock(&self, path: &str) -> bool {
        let mut state = self.write_state();
        if !state.password_required_paths.remove(path) {
            return false;
        }
        state.paths_in_progress.insert(path.to_string());
        true
    }

    pub(in crate::modules::sources) fn restore_pending_unlock(&self, path: &str) {
        let mut state = self.write_state();
        state.paths_in_progress.remove(path);
        if !state.id_by_original_path.contains_key(path) {
            state.password_required_paths.insert(path.to_string());
        }
    }

    pub(in crate::modules::sources) fn finish_unlock(
        &self,
        path: &str,
        registration: SourceRegistration,
    ) {
        let mut state = self.write_state();
        state.paths_in_progress.remove(path);
        state.password_required_paths.remove(path);
        state.insert_source(registration.source.id, registration.registered);
    }

    pub(in crate::modules::sources) fn discard_pending_paths(&self, paths: &[String]) {
        let mut state = self.write_state();
        for path in paths {
            state.password_required_paths.remove(path);
        }
    }

    pub(in crate::modules::sources) fn remove_many(&self, file_ids: &[String]) {
        let mut state = self.write_state();
        let generated_paths: Vec<_> = file_ids
            .iter()
            .filter_map(|file_id| state.remove_source(file_id))
            .collect();
        drop(state);
        for path in generated_paths {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl Default for SourceRegistry {
    fn default() -> Self {
        Self {
            state: Arc::new(RwLock::new(RegistryState::default())),
        }
    }
}
