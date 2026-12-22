use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use super::support::*;
use super::*;

#[derive(Default)]
struct CollectedProgress(Mutex<Vec<String>>);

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

/// Tells how many sources were being read at the same time. A read waits for a second one for as
/// long as `patience` says.
struct WatchedReads {
    files: MemoryFileSystem,
    patience: Duration,
    running: Mutex<usize>,
    started: Condvar,
    most: AtomicUsize,
}

impl WatchedReads {
    fn new(files: MemoryFileSystem, patience: Duration) -> Self {
        Self {
            files,
            patience,
            running: Mutex::new(0),
            started: Condvar::new(),
            most: AtomicUsize::new(0),
        }
    }
}

impl BatchFileSystem for WatchedReads {
    fn is_directory(&self, path: &Path) -> bool {
        self.files.is_directory(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.exists(path)
    }

    fn source_size(&self, path: &Path) -> Result<u64, SourceReadError> {
        self.files.source_size(path)
    }

    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        self.files.read_prefix(path, max_bytes)
    }

    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError> {
        let mut running = self.running.lock().unwrap();
        *running += 1;
        self.most.fetch_max(*running, Ordering::SeqCst);
        self.started.notify_all();
        let (mut running, _) = self
            .started
            .wait_timeout_while(running, self.patience, |_| {
                self.most.load(Ordering::SeqCst) < 2
            })
            .unwrap();
        *running -= 1;
        drop(running);
        self.files.read_limited(path, max_bytes)
    }

    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()> {
        self.files.commit(path, bytes, mode)
    }

    fn remove_owned(&self, path: &Path) -> anyhow::Result<()> {
        self.files.remove_owned(path)
    }
}

/// How many sources were read at once at most, in a run over all of `paths` that must succeed.
fn most_read_together(files: MemoryFileSystem, paths: &[String], patience: Duration) -> usize {
    let filesystem = WatchedReads::new(files, patience);
    let sources: Vec<_> = paths
        .iter()
        .map(|path| (path.as_str(), path.as_str()))
        .collect();

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(&sources, StandaloneImageOutputMode::ConvertToJpeg),
    )
    .unwrap();

    assert_eq!(result.files.len(), paths.len());
    for (file, path) in result.files.iter().zip(paths) {
        assert_eq!(&file.source_id, path);
        assert_eq!(file.failure_reason, None, "{path}");
    }
    filesystem.most.into_inner()
}

const A_MOMENT: Duration = Duration::from_millis(20);
const LONG_ENOUGH: Duration = Duration::from_secs(10);

#[test]
fn an_image_is_read_only_when_its_turn_to_be_decoded_comes() {
    let paths = ["one", "two", "three", "four"].map(|name| format!("source/{name}.png"));
    let files = MemoryFileSystem::with_destination("destination");
    for (seed, path) in (0..).zip(&paths) {
        files.put(path, png(seed));
    }

    assert_eq!(most_read_together(files, &paths, A_MOMENT), 1);
}

#[test]
fn pdfs_are_compressed_together_only_when_they_fit_in_the_limit_of_one() {
    const MIB: u64 = 1024 * 1024;
    for (size, patience, expected) in [(256 * MIB, LONG_ENOUGH, 2), (257 * MIB, A_MOMENT, 1)] {
        let paths = ["one", "two", "three", "four"].map(|name| format!("source/{name}.pdf"));
        let files = MemoryFileSystem::with_destination("destination");
        for path in &paths {
            files.put(path, pdf_with_images(3));
            files.report_size(path, size);
        }

        assert_eq!(
            most_read_together(files, &paths, patience),
            expected,
            "{size} bytes each"
        );
    }
}

#[test]
fn a_pdf_says_how_many_of_its_images_could_not_be_optimized() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/damaged.pdf", pdf_with_damaged_images(2));
    filesystem.put("source/sound.pdf", pdf_with_images(2));

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[
                ("damaged", "source/damaged.pdf"),
                ("sound", "source/sound.pdf"),
            ],
            StandaloneImageOutputMode::ConvertToJpeg,
        ),
    )
    .unwrap();

    assert_eq!(result.files[0].images_not_optimized, Some(2));
    assert!(result.files[0].output_path.is_some());
    assert_eq!(result.files[1].images_not_optimized, None);
}
