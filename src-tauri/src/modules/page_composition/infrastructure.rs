//! Page composition's adapters: generated rasters and the output writer.

use lopdf::Document as PdfDoc;

use crate::modules::sources::{
    DocKind, RegisteredSource, SourceFile, SourceRegistration, SourceRegistry,
};
use crate::shared::filesystem::{AtomicOutputWriter, write_atomically};
use crate::shared::pdf::optimization;

use super::application::{GeneratedRasterStore, PageCompositionOutputWriter};

/// PDF and JPEG outputs are written into a sibling temporary file, which replaces the destination
/// only after the complete output has been written.
impl PageCompositionOutputWriter for AtomicOutputWriter {
    fn write_pdf(&self, output_path: &str, document: &mut PdfDoc) -> anyhow::Result<()> {
        write_atomically(output_path, |file| {
            optimization::save_document(document, file)
        })
    }

    fn write_bytes(&self, output_path: &str, bytes: &[u8]) -> anyhow::Result<()> {
        write_atomically(output_path, |file| {
            use std::io::Write;
            file.write_all(bytes)?;
            Ok(())
        })
    }
}

/// A generated raster is a temporary file registered as a source, which the registry deletes
/// when the source is released.
impl GeneratedRasterStore for SourceRegistry {
    fn register_generated_raster(&self, jpeg_bytes: &[u8]) -> anyhow::Result<SourceFile> {
        anyhow::ensure!(!jpeg_bytes.is_empty(), "generated raster is empty");
        let id = uuid::Uuid::new_v4().to_string();
        let path = std::env::temp_dir().join(format!("fyler-page-composition-{id}.jpg"));
        std::fs::write(&path, jpeg_bytes)?;
        let path_string = path.to_string_lossy().to_string();
        let source = SourceFile {
            id,
            original_path: path_string.clone(),
            name: "PDF page raster.jpg".to_string(),
            byte_size: jpeg_bytes.len() as u64,
            page_count: Some(1),
            kind: DocKind::Image,
        };
        let registered = RegisteredSource {
            original_path: path_string,
            kind: DocKind::Image,
            password: None,
        };
        // PDF.js already produced a bounded display-ready JPEG; decoding and re-encoding it here
        // would delay confirmation without improving the composition preview.
        self.register_generated_source(
            SourceRegistration {
                source: source.clone(),
                registered,
            },
            jpeg_bytes.to_vec(),
        );
        Ok(source)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        AtomicOutputWriter, GeneratedRasterStore, PageCompositionOutputWriter, SourceRegistry,
    };
    use crate::modules::sources::SourceLookup;

    #[test]
    fn page_composition_writer_persists_encoded_bytes_atomically() {
        let path = std::env::temp_dir().join(format!(
            "fyler-atomic-page-composition-{}.jpg",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"old").expect("create destination");

        PageCompositionOutputWriter::write_bytes(
            &AtomicOutputWriter,
            path.to_str().expect("utf8 path"),
            b"jpeg-bytes",
        )
        .expect("write bytes");

        assert_eq!(fs::read(&path).expect("read destination"), b"jpeg-bytes");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn generated_raster_reuses_confirmed_jpeg_as_its_preview() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../public/fixtures/sample-image.jpg");
        let jpeg_bytes = std::fs::read(fixture).expect("JPEG fixture");
        let registry = SourceRegistry::default();

        let source = registry
            .register_generated_raster(&jpeg_bytes)
            .expect("register raster");

        assert_eq!(
            registry.get_image_preview(&source.id),
            Some(jpeg_bytes.clone())
        );
        assert_eq!(
            std::fs::read(&source.original_path).expect("stored raster"),
            jpeg_bytes
        );
        let _ = std::fs::remove_file(&source.original_path);
    }
}
