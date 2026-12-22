use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::support::*;
use super::*;

#[derive(Default)]
struct CollectedProgress(std::sync::Mutex<Vec<String>>);

impl BatchProgressSink for CollectedProgress {
    fn file_completed(
        &self,
        result: &crate::modules::batch_compression::application::BatchFileResult,
    ) {
        self.0.lock().unwrap().push(result.source_id.clone());
    }
}

#[test]
fn reports_each_file_as_it_completes() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/photo.png", png(8));
    filesystem.put("source/archive.gif", b"gif".to_vec());
    let progress = CollectedProgress::default();

    let result = compress_batch_with_progress(
        &progress,
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[("photo", "source/photo.png"), ("gif", "source/archive.gif")],
            StandaloneImageOutputMode::ConvertToJpeg,
        ),
    )
    .unwrap();

    let mut completed = progress.0.into_inner().unwrap();
    completed.sort();
    assert_eq!(completed, vec!["gif", "photo"]);
    assert_eq!(result.files.len(), 2);
}

#[test]
fn unsupported_input_isolated_from_supported_file() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/photo.png", png(8));
    filesystem.put("source/archive.gif", b"gif".to_vec());

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[("gif", "source/archive.gif"), ("photo", "source/photo.png")],
            StandaloneImageOutputMode::ConvertToJpeg,
        ),
    )
    .unwrap();

    assert_eq!(result.files[0].status, BatchFileStatus::Skipped);
    assert_eq!(
        result.files[0].skip_reason,
        Some(BatchSkipReason::UnsupportedFormat)
    );
    assert_eq!(result.files[1].status, BatchFileStatus::Compressed);
}

#[test]
fn signed_pdf_is_skipped_without_stopping_a_mixed_batch() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/signed.pdf", pdf(true));
    let plain_pdf = pdf(false);
    filesystem.put("source/plain.pdf", plain_pdf.clone());
    filesystem.put("source/photo.png", png(10));

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[
                ("signed", "source/signed.pdf"),
                ("plain", "source/plain.pdf"),
                ("photo", "source/photo.png"),
            ],
            StandaloneImageOutputMode::ConvertToJpeg,
        ),
    )
    .unwrap();

    assert_eq!(result.files[0].status, BatchFileStatus::Skipped);
    assert_eq!(
        result.files[0].skip_reason,
        Some(BatchSkipReason::DigitallySignedPdf)
    );
    assert!(result.files[0].output_path.is_none());
    assert_eq!(result.files[1].status, BatchFileStatus::AlreadyOptimized);
    assert_eq!(filesystem.get("destination/plain.pdf").unwrap(), plain_pdf);
    assert_eq!(result.files[2].status, BatchFileStatus::Compressed);
}

/// Tells how many sources were being read at the same time.
struct WatchedReads {
    files: MemoryFileSystem,
    running: AtomicUsize,
    most: AtomicUsize,
}

impl BatchFileSystem for WatchedReads {
    fn is_directory(&self, path: &Path) -> bool {
        self.files.is_directory(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.exists(path)
    }

    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        self.files.read_prefix(path, max_bytes)
    }

    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError> {
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(running, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        self.running.fetch_sub(1, Ordering::SeqCst);
        self.files.read_limited(path, max_bytes)
    }

    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()> {
        self.files.commit(path, bytes, mode)
    }

    fn remove_owned(&self, path: &Path) -> anyhow::Result<()> {
        self.files.remove_owned(path)
    }
}

#[test]
fn an_image_is_read_only_when_its_turn_to_be_decoded_comes() {
    let names = ["one", "two", "three", "four"];
    let paths = names.map(|name| format!("source/{name}.png"));
    let files = MemoryFileSystem::with_destination("destination");
    for (seed, path) in (0..).zip(&paths) {
        files.put(path, png(seed));
    }
    let filesystem = WatchedReads {
        files,
        running: AtomicUsize::new(0),
        most: AtomicUsize::new(0),
    };
    let sources: Vec<_> = names
        .into_iter()
        .zip(paths.iter().map(String::as_str))
        .collect();

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(&sources, StandaloneImageOutputMode::ConvertToJpeg),
    )
    .unwrap();

    assert!(
        result
            .files
            .iter()
            .all(|file| file.failure_reason.is_none())
    );
    assert_eq!(filesystem.most.into_inner(), 1);
}
