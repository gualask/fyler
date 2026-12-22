use super::support::*;
use super::*;

fn run_one(
    filesystem: &MemoryFileSystem,
    session: &BatchCompressionSession,
    path: &str,
    mode: StandaloneImageOutputMode,
) -> BatchFileResult {
    compress_batch(session, filesystem, request(&[("source", path)], mode))
        .unwrap()
        .files
        .remove(0)
}

fn first_run(filesystem: &MemoryFileSystem, path: &str) -> BatchFileResult {
    run_one(
        filesystem,
        &BatchCompressionSession::default(),
        path,
        StandaloneImageOutputMode::ConvertToJpeg,
    )
}

#[test]
fn a_source_that_cannot_be_read_fails_as_unreadable() {
    let filesystem = MemoryFileSystem::with_destination("destination");

    let result = first_run(&filesystem, "source/missing.png");

    assert_eq!(result.status, BatchFileStatus::Failed);
    assert_eq!(
        result.failure_reason,
        Some(BatchFailureReason::SourceUnreadable)
    );
}

#[test]
fn a_source_over_the_size_limit_fails_as_too_large() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/huge.pdf", pdf(false));
    filesystem.report_as_oversized("source/huge.pdf");

    let result = first_run(&filesystem, "source/huge.pdf");

    assert_eq!(result.status, BatchFileStatus::Failed);
    assert_eq!(
        result.failure_reason,
        Some(BatchFailureReason::SourceTooLarge)
    );
}

/// The selection refuses such an image for its size, and a file can change after it is selected.
#[test]
fn an_image_with_too_many_pixels_fails_for_the_reason_its_selection_gives() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    let mut huge = std::io::Cursor::new(Vec::new());
    image::GrayImage::new(32_769, 1)
        .write_to(&mut huge, image::ImageFormat::Png)
        .expect("PNG sample");
    filesystem.put("source/huge.png", huge.into_inner());

    let result = first_run(&filesystem, "source/huge.png");

    assert_eq!(result.status, BatchFileStatus::Failed);
    assert_eq!(
        result.failure_reason,
        Some(BatchFailureReason::SourceTooLarge)
    );
}

#[test]
fn each_kind_of_source_is_read_up_to_its_own_size_limit() {
    const MIB: u64 = 1024 * 1024;
    let webp = webpx::EncoderConfig::new()
        .encode_rgb(&[0; 12], 2, 2, webpx::Unstoppable)
        .expect("WebP sample");

    for (path, content, limit) in [
        ("source/scan.pdf", pdf(false), 512 * MIB),
        ("source/scan.png", png(1), 256 * MIB),
        ("source/scan.webp", webp, 64 * MIB),
    ] {
        let filesystem = MemoryFileSystem::with_destination("destination");
        filesystem.put(path, content);

        filesystem.report_size(path, limit);
        let at_the_limit = first_run(&filesystem, path);
        assert_ne!(
            at_the_limit.failure_reason,
            Some(BatchFailureReason::SourceTooLarge),
            "{path}"
        );

        filesystem.report_size(path, limit + 1);
        let over_the_limit = first_run(&filesystem, path);
        assert_eq!(
            over_the_limit.failure_reason,
            Some(BatchFailureReason::SourceTooLarge),
            "{path}"
        );
    }
}

#[test]
fn a_source_that_cannot_be_compressed_fails_as_compression_failed() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/broken.pdf", b"%PDF-1.7\ninvalid".to_vec());
    filesystem.put("source/broken.png", b"\x89PNG\r\n\x1a\ncorrupt".to_vec());

    for path in ["source/broken.pdf", "source/broken.png"] {
        let result = first_run(&filesystem, path);

        assert_eq!(result.status, BatchFileStatus::Failed, "{path}");
        assert_eq!(
            result.failure_reason,
            Some(BatchFailureReason::CompressionFailed),
            "{path}"
        );
    }
}

#[test]
fn an_output_that_cannot_be_written_fails_as_not_written() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/photo.png", png(4));
    filesystem.occupy_on_create("destination/photo.jpg");

    let result = first_run(&filesystem, "source/photo.png");

    assert_eq!(result.status, BatchFileStatus::Failed);
    assert_eq!(
        result.failure_reason,
        Some(BatchFailureReason::OutputNotWritten)
    );
}

#[test]
fn a_prior_output_that_cannot_be_removed_fails_as_not_written_and_stays_the_only_output() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/photo.png", png(7));
    let session = BatchCompressionSession::default();
    let first = run_one(
        &filesystem,
        &session,
        "source/photo.png",
        StandaloneImageOutputMode::KeepSourceFormat,
    );
    assert_eq!(first.output_path.as_deref(), Some("destination/photo.png"));
    filesystem.refuse_to_remove("destination/photo.png");

    let second = run_one(
        &filesystem,
        &session,
        "source/photo.png",
        StandaloneImageOutputMode::ConvertToJpeg,
    );

    assert_eq!(second.status, BatchFileStatus::Failed);
    assert_eq!(
        second.failure_reason,
        Some(BatchFailureReason::OutputNotWritten)
    );
    assert_eq!(second.output_path.as_deref(), Some("destination/photo.png"));
    assert!(filesystem.get("destination/photo.png").is_some());
    assert!(filesystem.get("destination/photo.jpg").is_none());
}

#[test]
fn only_a_failed_file_carries_a_failure_reason() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/photo.png", png(8));
    filesystem.put("source/archive.gif", b"gif".to_vec());

    let compressed = first_run(&filesystem, "source/photo.png");
    let skipped = first_run(&filesystem, "source/archive.gif");

    assert_eq!(compressed.status, BatchFileStatus::Compressed);
    assert_eq!(compressed.failure_reason, None);
    assert_eq!(skipped.status, BatchFileStatus::Skipped);
    assert_eq!(skipped.failure_reason, None);
}

#[test]
fn a_failed_file_goes_out_with_the_name_of_its_reason_and_no_free_text() {
    let filesystem = MemoryFileSystem::with_destination("destination");

    let result = first_run(&filesystem, "source/missing.png");
    let wire = serde_json::to_value(&result).unwrap();

    assert_eq!(wire["status"], "failed");
    assert_eq!(wire["failureReason"], "sourceUnreadable");
    assert!(wire.get("message").is_none());
}
