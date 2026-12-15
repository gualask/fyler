use super::support::*;
use super::*;

fn produced_an_output(status: BatchFileStatus) -> bool {
    matches!(
        status,
        BatchFileStatus::Compressed | BatchFileStatus::AlreadyOptimized
    )
}

fn remove_source(filesystem: &MemoryFileSystem, path: &str) {
    filesystem
        .state
        .lock()
        .unwrap()
        .files
        .remove(Path::new(path));
}

#[test]
fn kept_format_is_named_after_the_content_not_the_source_name() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/scan.jpg", png(3));

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[("scan", "source/scan.jpg")],
            StandaloneImageOutputMode::KeepSourceFormat,
        ),
    )
    .unwrap();

    assert!(
        produced_an_output(result.files[0].status),
        "{:?}",
        result.files[0]
    );
    assert_eq!(
        result.files[0].output_path.as_deref(),
        Some("destination/scan.png")
    );
    let output = filesystem.get("destination/scan.png").unwrap();
    assert_eq!(
        image::guess_format(&output).unwrap(),
        image::ImageFormat::Png
    );
}

#[test]
fn output_names_are_allocated_on_the_real_formats() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("first/scan.jpg", png(1));
    filesystem.put("second/scan.png", png(2));

    let result = compress_batch(
        &BatchCompressionSession::default(),
        &filesystem,
        request(
            &[("first", "first/scan.jpg"), ("second", "second/scan.png")],
            StandaloneImageOutputMode::KeepSourceFormat,
        ),
    )
    .unwrap();

    let outputs = result
        .files
        .iter()
        .map(|file| file.output_path.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        outputs,
        [Some("destination/scan.png"), Some("destination/scan-2.png")]
    );
}

#[test]
fn identical_request_for_a_misnamed_source_is_answered_without_reading_it() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    filesystem.put("source/scan.jpg", png(4));
    let session = BatchCompressionSession::default();
    let request = request(
        &[("scan", "source/scan.jpg")],
        StandaloneImageOutputMode::KeepSourceFormat,
    );
    let first = compress_batch(&session, &filesystem, request.clone()).unwrap();
    remove_source(&filesystem, "source/scan.jpg");

    let second = compress_batch(&session, &filesystem, request).unwrap();

    assert!(
        produced_an_output(first.files[0].status),
        "{:?}",
        first.files[0]
    );
    assert_eq!(second, first);
}

#[test]
fn jpeg_background_matters_by_content_not_by_name() {
    let filesystem = MemoryFileSystem::with_destination("destination");
    // PNG content under a JPEG name: converting it to JPEG flattens it on the background.
    filesystem.put("source/scan.jpg", png(5));
    // JPEG content under a PNG name: there is nothing to flatten.
    filesystem.put("source/photo.png", jpeg());
    let session = BatchCompressionSession::default();
    let files = [("scan", "source/scan.jpg"), ("photo", "source/photo.png")];
    let first = compress_batch(
        &session,
        &filesystem,
        request(&files, StandaloneImageOutputMode::ConvertToJpeg),
    )
    .unwrap();
    remove_source(&filesystem, "source/scan.jpg");
    remove_source(&filesystem, "source/photo.png");
    let mut darker = request(&files, StandaloneImageOutputMode::ConvertToJpeg);
    darker.settings.jpeg_background = [0, 0, 0];

    let second = compress_batch(&session, &filesystem, darker).unwrap();

    // The first had to run again, and its source is gone; the second is answered from its record.
    assert_eq!(second.files[0].status, BatchFileStatus::Failed);
    assert_eq!(second.files[1], first.files[1]);
}
