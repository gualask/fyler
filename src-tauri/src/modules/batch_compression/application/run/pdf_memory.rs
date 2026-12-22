//! The size that PDFs being compressed together share.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use crate::modules::batch_compression::application::pdf::MAX_PDF_SOURCE_BYTES;

/// Lets PDFs be compressed together as long as they weigh no more than the largest one accepted:
/// a PDF stays in memory as a whole, with its objects and with its output.
#[derive(Default)]
pub(super) struct PdfMemory {
    load: Mutex<PdfLoad>,
    freed: Condvar,
}

#[derive(Default)]
struct PdfLoad {
    pdfs: usize,
    bytes: u64,
}

impl PdfLoad {
    fn fits(&self, bytes: u64) -> bool {
        self.pdfs == 0 || self.bytes.saturating_add(bytes) <= MAX_PDF_SOURCE_BYTES
    }
}

impl PdfMemory {
    /// Waits until a PDF of this size can be read.
    ///
    /// Never call it from a thread of the compression pool. Such a thread takes other work while
    /// it waits for its own, so it could wait here for a PDF that only itself can finish.
    pub(super) fn admit(&self, bytes: u64) -> PdfPermit<'_> {
        let mut load = self
            .freed
            .wait_while(lock(&self.load), |load| !load.fits(bytes))
            .unwrap_or_else(PoisonError::into_inner);
        load.pdfs += 1;
        load.bytes += bytes;
        PdfPermit {
            memory: self,
            bytes,
        }
    }
}

/// The share a PDF takes, given back when dropped.
pub(super) struct PdfPermit<'memory> {
    memory: &'memory PdfMemory,
    bytes: u64,
}

impl Drop for PdfPermit<'_> {
    fn drop(&mut self) {
        let mut load = lock(&self.memory.load);
        load.pdfs -= 1;
        load.bytes -= self.bytes;
        self.memory.freed.notify_all();
    }
}

fn lock(load: &Mutex<PdfLoad>) -> MutexGuard<'_, PdfLoad> {
    load.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{MAX_PDF_SOURCE_BYTES, PdfMemory};

    #[test]
    fn pdfs_are_admitted_together_up_to_the_largest_size_accepted() {
        let memory = PdfMemory::default();
        let first = memory.admit(MAX_PDF_SOURCE_BYTES / 2);
        let _second = memory.admit(MAX_PDF_SOURCE_BYTES / 2);

        std::thread::scope(|scope| {
            let (admitted, admission) = mpsc::channel();
            let memory = &memory;
            scope.spawn(move || {
                let _permit = memory.admit(1);
                let _ = admitted.send(());
            });

            let early = admission.recv_timeout(Duration::from_millis(50));
            drop(first);
            assert!(early.is_err(), "admitted beside PDFs it does not fit with");
            assert!(
                admission.recv_timeout(Duration::from_secs(10)).is_ok(),
                "never admitted"
            );
        });
    }

    #[test]
    fn the_largest_pdf_is_admitted_alone() {
        let memory = PdfMemory::default();

        let _permit = memory.admit(MAX_PDF_SOURCE_BYTES);
    }
}
