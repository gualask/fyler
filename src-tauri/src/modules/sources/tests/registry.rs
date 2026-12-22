use std::sync::{Arc, Barrier};
use std::thread;

use super::super::application::{
    DocKind, RegisteredSource, SourceFile, SourceLookup, SourceRegistration, SourceRegistry,
    release_sources,
};
use super::temp_path;

fn registered_source(path: &str) -> RegisteredSource {
    RegisteredSource {
        original_path: path.to_string(),
        kind: DocKind::Image,
        password: None,
    }
}

#[test]
fn concurrent_path_reservations_have_exactly_one_winner() {
    const WORKERS: usize = 8;
    let registry = SourceRegistry::default();
    let barrier = Arc::new(Barrier::new(WORKERS));
    let handles = (0..WORKERS)
        .map(|_| {
            let registry = registry.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                barrier.wait();
                registry
                    .reserve_import_paths(["/tmp/shared-source.png".to_string()])
                    .paths
            })
        })
        .collect::<Vec<_>>();

    let winners = handles
        .into_iter()
        .map(|handle| handle.join().expect("reservation worker"))
        .filter(|paths| !paths.is_empty())
        .count();

    assert_eq!(winners, 1);
    registry.cancel_import_paths(&["/tmp/shared-source.png".to_string()]);
}

#[test]
fn replacing_a_path_cannot_leave_an_orphan_that_breaks_dedupe() {
    let registry = SourceRegistry::default();
    let path = "/tmp/replaced-source.png";
    registry.insert_one("first".to_string(), registered_source(path));
    registry.insert_one("second".to_string(), registered_source(path));

    assert!(registry.get("first").is_none());
    assert!(registry.get("second").is_some());
    registry.remove_many(&["first".to_string()]);
    assert!(registry.contains_original_path(path));
}

#[test]
fn a_generated_source_is_registered_with_its_preview_and_its_file_goes_when_released() {
    let path = temp_path("generated-source", "jpg");
    std::fs::write(&path, b"generated").expect("generated file");
    let path = path.to_string_lossy().to_string();
    let registry = SourceRegistry::default();

    registry.register_generated_source(
        SourceRegistration {
            source: SourceFile {
                id: "generated".to_string(),
                original_path: path.clone(),
                name: "generated.jpg".to_string(),
                byte_size: 9,
                page_count: Some(1),
                kind: DocKind::Image,
            },
            registered: registered_source(&path),
        },
        b"preview".to_vec(),
    );

    assert!(registry.get("generated").is_some());
    assert_eq!(
        registry.get_image_preview("generated"),
        Some(b"preview".to_vec())
    );

    release_sources(&registry, &["generated".to_string()]);

    assert!(registry.get("generated").is_none());
    assert!(!std::path::Path::new(&path).exists());
}

#[test]
fn releasing_an_imported_source_leaves_its_file_in_place() {
    let path = temp_path("imported-source", "png");
    std::fs::write(&path, b"imported").expect("imported file");
    let path_string = path.to_string_lossy().to_string();
    let registry = SourceRegistry::default();
    registry.insert_one("imported".to_string(), registered_source(&path_string));

    release_sources(&registry, &["imported".to_string()]);

    assert!(registry.get("imported").is_none());
    assert!(path.exists());
    let _ = std::fs::remove_file(path);
}
