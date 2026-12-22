use std::io::Write;
use std::path::Path;

use crate::shared::filesystem::{ExistingDestination, write_through_sibling};

use super::application::TextFileWriter;

/// Filesystem implementation of support's text-writer port.
#[derive(Clone, Copy, Default)]
pub(crate) struct TextFileOutput;

impl TextFileWriter for TextFileOutput {
    fn write(&self, path: &Path, content: &str) -> anyhow::Result<()> {
        write_through_sibling(path, ExistingDestination::Replace, |file| {
            file.write_all(content.as_bytes())?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{TextFileOutput, TextFileWriter};

    #[test]
    fn text_output_replaces_an_existing_file_and_leaves_nothing_else_behind() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("diagnostics.txt");
        fs::write(&path, "an older and longer report").expect("create existing report");

        TextFileOutput
            .write(&path, "diagnostic details")
            .expect("support text should be written");

        assert_eq!(
            fs::read_to_string(&path).expect("read support text"),
            "diagnostic details"
        );
        let files = fs::read_dir(directory.path()).expect("read directory");
        assert_eq!(files.count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_text_output_leaves_the_existing_file_as_it_is() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("diagnostics.txt");
        fs::write(&path, "older report").expect("create existing report");
        let mode = |bits| fs::set_permissions(directory.path(), fs::Permissions::from_mode(bits));
        mode(0o500).expect("make the directory read-only");

        let result = TextFileOutput.write(&path, "diagnostic details");
        mode(0o700).expect("make the directory writable again");

        assert!(result.is_err());
        assert_eq!(
            fs::read_to_string(&path).expect("read support text"),
            "older report"
        );
    }
}
