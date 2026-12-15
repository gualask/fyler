use std::fs::{self, File};
use std::path::Path;

use anyhow::Context;
use tempfile::{Builder, NamedTempFile};

/// The filesystem writer each export workflow implements its output port for.
///
/// Serialization happens into a sibling temporary file and the destination is replaced only
/// after the complete output has been written successfully.
#[derive(Clone, Copy, Default)]
pub(crate) struct AtomicOutputWriter;

/// What a write does when its destination already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExistingDestination {
    /// The new file takes its place.
    Replace,
    /// The write fails and the existing file stays as it is.
    Refuse,
}

/// Writes an export to its destination, creating the destination's directory when it is missing
/// and replacing a file that is already there.
pub(crate) fn write_atomically<F>(output_path: &str, write: F) -> anyhow::Result<()>
where
    F: FnOnce(&mut File) -> anyhow::Result<()>,
{
    let destination = Path::new(output_path);
    if let Some(parent) = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    write_through_sibling(destination, ExistingDestination::Replace, write)
}

/// The one way a file reaches its destination: it is written whole into a temporary file in the
/// same directory, which then takes the destination in a single step, on every platform.
///
/// A failed write removes the temporary file and leaves an existing destination untouched. The
/// temporary name is unique, so concurrent writes cannot share a partially written file. The
/// destination's directory must exist.
pub(crate) fn write_through_sibling<F>(
    destination: &Path,
    existing: ExistingDestination,
    write: F,
) -> anyhow::Result<()>
where
    F: FnOnce(&mut File) -> anyhow::Result<()>,
{
    let mut temporary = sibling_file(destination)?;
    write(temporary.as_file_mut())?;
    temporary
        .as_file()
        .sync_all()
        .context("Failed to flush the temporary file")?;
    let moved = match existing {
        ExistingDestination::Replace => temporary.persist(destination),
        ExistingDestination::Refuse => temporary.persist_noclobber(destination),
    };
    // Dropping the error drops the temporary file it carries, which removes it.
    moved
        .map(|_| ())
        .map_err(|error| anyhow::Error::new(error.error))
        .with_context(|| format!("Failed to move the output to {}", destination.display()))
}

fn sibling_file(destination: &Path) -> anyhow::Result<NamedTempFile> {
    let directory = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("output");
    let prefix = format!(".{name}.");
    let mut builder = Builder::new();
    builder.prefix(&prefix).suffix(".partial");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // A temporary file is private to its owner by default, and the output would stay so. An
        // output gets the permissions of any file the user creates: these bits, less the umask.
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    builder
        .tempfile_in(directory)
        .context("Failed to create the temporary file next to the destination")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::Path;

    use super::{ExistingDestination, write_atomically, write_through_sibling};

    fn names_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("read directory")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn failed_write_preserves_existing_destination_and_leaves_no_temporary_file() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("output.txt");
        fs::write(&path, b"old").expect("create existing destination");

        let result = write_through_sibling(&path, ExistingDestination::Replace, |file| {
            file.write_all(b"new")?;
            anyhow::bail!("simulated serialization failure");
        });

        assert!(result.is_err());
        assert_eq!(fs::read(&path).expect("read destination"), b"old");
        assert_eq!(names_in(directory.path()), ["output.txt"]);
    }

    #[test]
    fn successful_write_replaces_the_destination_and_leaves_no_temporary_file() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("output.txt");
        fs::write(&path, b"old").expect("create existing destination");

        write_through_sibling(&path, ExistingDestination::Replace, |file| {
            file.write_all(b"new")?;
            Ok(())
        })
        .expect("write");

        assert_eq!(fs::read(&path).expect("read destination"), b"new");
        assert_eq!(names_in(directory.path()), ["output.txt"]);
    }

    #[test]
    fn a_write_that_must_not_replace_fails_on_an_existing_file_and_leaves_it_as_it_is() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("output.txt");
        fs::write(&path, b"old").expect("create existing destination");

        let result = write_through_sibling(&path, ExistingDestination::Refuse, |file| {
            file.write_all(b"new")?;
            Ok(())
        });

        assert!(result.is_err());
        assert_eq!(fs::read(&path).expect("read destination"), b"old");
        assert_eq!(names_in(directory.path()), ["output.txt"]);
    }

    #[test]
    fn a_write_that_must_not_replace_creates_a_file_that_is_not_there() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("output.txt");

        write_through_sibling(&path, ExistingDestination::Refuse, |file| {
            file.write_all(b"new")?;
            Ok(())
        })
        .expect("write");

        assert_eq!(fs::read(&path).expect("read destination"), b"new");
        assert_eq!(names_in(directory.path()), ["output.txt"]);
    }

    #[test]
    fn an_export_creates_the_directory_its_destination_is_in() {
        let directory = tempfile::tempdir().expect("directory");
        let path = directory.path().join("missing").join("output.txt");

        write_atomically(path.to_str().expect("utf8 path"), |file| {
            file.write_all(b"new")?;
            Ok(())
        })
        .expect("write");

        assert_eq!(fs::read(&path).expect("read destination"), b"new");
    }

    #[cfg(unix)]
    #[test]
    fn a_written_file_gets_the_permissions_of_any_file_the_user_creates() {
        use std::os::unix::fs::PermissionsExt;

        let mode = |path: &Path| fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        let directory = tempfile::tempdir().expect("directory");
        let plain = directory.path().join("plain.txt");
        fs::write(&plain, b"plain").expect("plain file");

        for (name, existing) in [
            ("replaced.txt", ExistingDestination::Replace),
            ("created.txt", ExistingDestination::Refuse),
        ] {
            let path = directory.path().join(name);

            write_through_sibling(&path, existing, |file| {
                file.write_all(b"new")?;
                Ok(())
            })
            .expect("write");

            assert_eq!(mode(&path), mode(&plain), "{name}");
        }
    }
}
