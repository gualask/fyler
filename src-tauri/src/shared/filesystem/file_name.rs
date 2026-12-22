use std::path::Path;

/// The name of a file as text, empty for a path that ends in none. A name that is not valid Unicode
/// stays readable, with a mark in place of what cannot be shown.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
