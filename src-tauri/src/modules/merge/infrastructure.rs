//! Merge's adapters.

use lopdf::Document as PdfDoc;

use crate::shared::filesystem::{AtomicOutputWriter, write_atomically};
use crate::shared::pdf::optimization;

use super::application::OutputWriter;

/// Merge output is serialized into a sibling temporary file, which replaces the destination only
/// after the complete PDF has been written.
impl OutputWriter for AtomicOutputWriter {
    fn write(&self, output_path: &str, document: &mut PdfDoc) -> anyhow::Result<()> {
        write_atomically(output_path, |file| {
            optimization::save_document(document, file)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{AtomicOutputWriter, OutputWriter};

    #[test]
    fn writer_serializes_through_atomic_output() {
        let path = std::env::temp_dir().join(format!(
            "fyler-atomic-output-port-{}.txt",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"old").expect("create destination");

        let writer = AtomicOutputWriter;
        let mut document = lopdf::Document::new();
        let result = writer.write(path.to_str().expect("utf8 path"), &mut document);

        result.expect("serialize document");
        let bytes = fs::read(&path).expect("read destination");
        assert_ne!(bytes, b"old");
        lopdf::Document::load_mem(&bytes).expect("written PDF should be readable");
        let _ = fs::remove_file(path);
    }
}
