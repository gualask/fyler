use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::modules::batch_compression::application::image::{
    RASTER_SIGNATURE_BYTES, RasterFileFormat, StandaloneImageOutputMode, output_format,
};
use crate::modules::batch_compression::application::pdf::PDF_EXTENSION;
use crate::modules::batch_compression::application::session::RelevantSettings;
use crate::modules::batch_compression::application::{
    BatchCompressionRequest, BatchCompressionSession, BatchCompressionSettings, BatchFileResult,
    BatchFileSystem, BatchSkipReason, OutputCommitMode,
};
use crate::shared::filesystem::file_name;

use super::processing::skipped_result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceKind {
    Pdf,
    Image { source_format: RasterFileFormat },
    Unsupported,
}

#[derive(Clone)]
pub(super) struct WorkPlan {
    pub(super) source_id: String,
    pub(super) source_path: String,
    pub(super) kind: SourceKind,
    pub(super) settings: RelevantSettings,
    pub(super) output_slots: Vec<OutputSlot>,
    pub(super) previous_output: Option<PathBuf>,
    pub(super) request_settings: BatchCompressionSettings,
}

#[derive(Clone)]
pub(super) struct OutputSlot {
    pub(super) path: PathBuf,
    pub(super) mode: OutputCommitMode,
}

pub(super) enum PlannedItem {
    Ready(WorkPlan),
    Immediate {
        result: BatchFileResult,
        settings: RelevantSettings,
        record: bool,
    },
}

pub(super) fn plan_run<F: BatchFileSystem>(
    session: &BatchCompressionSession,
    filesystem: &F,
    request: &BatchCompressionRequest,
) -> Vec<PlannedItem> {
    let destination = Path::new(&request.destination_path);
    let mut reserved_names = session
        .owned_outputs()
        .into_iter()
        .filter(|path| path.parent() == Some(destination))
        .filter_map(|path| normalized_file_name(&path))
        .collect::<HashSet<_>>();

    request
        .files
        .iter()
        .map(|file| {
            let source_path = Path::new(&file.source_path);
            if let Some((result, settings)) = session.cached_result(
                &file.source_id,
                &file.source_path,
                request.settings,
                destination,
            ) {
                return PlannedItem::Immediate {
                    result,
                    settings,
                    record: false,
                };
            }
            let kind = classify_source(filesystem, source_path);
            let settings = relevant_settings(kind, request.settings);
            if kind == SourceKind::Unsupported {
                return PlannedItem::Immediate {
                    result: skipped_result(
                        &file.source_id,
                        &file.source_path,
                        BatchSkipReason::UnsupportedFormat,
                        None,
                    ),
                    settings,
                    record: true,
                };
            }

            let previous_output = session.owned_output(&file.source_id);
            let output_slots =
                desired_extensions(kind, request.settings.image_output_mode, source_path)
                    .into_iter()
                    .map(|desired_extension| {
                        let can_replace = previous_output.as_ref().is_some_and(|previous| {
                            previous.parent() == Some(destination)
                                && extension_matches(previous, &desired_extension)
                        });
                        let path = if can_replace {
                            previous_output.clone().expect("checked owned output")
                        } else {
                            allocate_output(
                                filesystem,
                                destination,
                                source_path,
                                &desired_extension,
                                &mut reserved_names,
                            )
                        };
                        if let Some(name) = normalized_file_name(&path) {
                            reserved_names.insert(name);
                        }
                        OutputSlot {
                            path,
                            mode: if can_replace {
                                OutputCommitMode::ReplaceOwned
                            } else {
                                OutputCommitMode::CreateNew
                            },
                        }
                    })
                    .collect();
            PlannedItem::Ready(WorkPlan {
                source_id: file.source_id.clone(),
                source_path: file.source_path.clone(),
                kind,
                settings,
                output_slots,
                previous_output,
                request_settings: request.settings,
            })
        })
        .collect()
}

pub(crate) fn lowercase_extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The name admits a file as a PDF or as an image; an image's content says which format it is.
///
/// The name's format stands in only when the content cannot be read or is none of the supported
/// formats, so that processing reports that file by itself.
fn classify_source<F: BatchFileSystem>(filesystem: &F, path: &Path) -> SourceKind {
    let extension = lowercase_extension(path);
    if extension == PDF_EXTENSION {
        return SourceKind::Pdf;
    }
    let Some(named_format) = RasterFileFormat::from_extension(&extension) else {
        return SourceKind::Unsupported;
    };
    let source_format = filesystem
        .read_prefix(path, RASTER_SIGNATURE_BYTES)
        .ok()
        .and_then(|prefix| RasterFileFormat::from_content(&prefix))
        .unwrap_or(named_format);
    SourceKind::Image { source_format }
}

/// The image format a run will work with for a source; `None` when its name is not an image's.
pub(crate) fn source_raster_format<F: BatchFileSystem>(
    filesystem: &F,
    path: &Path,
) -> Option<RasterFileFormat> {
    match classify_source(filesystem, path) {
        SourceKind::Image { source_format } => Some(source_format),
        SourceKind::Pdf | SourceKind::Unsupported => None,
    }
}

fn relevant_settings(kind: SourceKind, settings: BatchCompressionSettings) -> RelevantSettings {
    match kind {
        SourceKind::Pdf => RelevantSettings::pdf(settings),
        SourceKind::Image { source_format } => {
            let jpeg_output =
                output_format(source_format, settings.image_output_mode) == RasterFileFormat::Jpeg;
            let background_relevant = jpeg_output
                && matches!(
                    source_format,
                    RasterFileFormat::Png | RasterFileFormat::WebP
                );
            RelevantSettings::image(settings, jpeg_output, background_relevant)
        }
        SourceKind::Unsupported => RelevantSettings::Unsupported,
    }
}

fn desired_extensions(
    kind: SourceKind,
    mode: StandaloneImageOutputMode,
    source: &Path,
) -> Vec<String> {
    let named_extension = lowercase_extension(source);
    match kind {
        SourceKind::Pdf => vec![PDF_EXTENSION.to_string()],
        SourceKind::Image { source_format } => {
            let output = output_format(source_format, mode);
            // A name that already says the output format keeps its own spelling, as in `.jpeg`.
            if RasterFileFormat::from_extension(&named_extension) == Some(output) {
                vec![named_extension]
            } else {
                vec![output.extension().to_string()]
            }
        }
        SourceKind::Unsupported => vec![named_extension],
    }
}

/// Picks a name that is free in the destination. The user chose only the folder and confirmed no
/// replacement, and the folder can be the one of the sources: a file that was already there is
/// never replaced. The other workflows replace the file the user named in the save dialog.
fn allocate_output<F: BatchFileSystem>(
    filesystem: &F,
    destination: &Path,
    source: &Path,
    desired_extension: &str,
    reserved_names: &mut HashSet<String>,
) -> PathBuf {
    let stem = source
        .file_stem()
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| std::ffi::OsStr::new("output"))
        .to_string_lossy();
    let extension = desired_extension;
    let initial_name = if lowercase_extension(source) == desired_extension {
        file_name(source)
    } else {
        format!("{stem}.{extension}")
    };
    for suffix in 1usize.. {
        let name = if suffix == 1 {
            initial_name.clone()
        } else {
            format!("{stem}-{suffix}.{extension}")
        };
        let candidate = destination.join(&name);
        if !reserved_names.contains(&name.to_ascii_lowercase()) && !filesystem.exists(&candidate) {
            reserved_names.insert(name.to_ascii_lowercase());
            return candidate;
        }
    }
    unreachable!("progressive output suffixes are unbounded")
}

fn normalized_file_name(path: &Path) -> Option<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
}

fn extension_matches(path: &Path, desired: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(desired))
}
