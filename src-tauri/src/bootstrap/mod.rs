//! Tauri composition root.
//!
//! Runtime plugins, managed state, and the stable inbound command list are wired here.  The
//! modules and the shared group remain unaware of this composition root.

use ::tauri::Emitter;

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
use ::tauri::Manager;

use crate::modules::{batch_compression, merge, page_composition, settings, sources, support};
use crate::shared::filesystem;

/// Boots the Tauri app and registers all commands/plugins.
pub(crate) fn run() {
    let builder = ::tauri::Builder::default();

    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));

    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::default().build());

    #[cfg(feature = "updater")]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());

    builder
        .manage(sources::SourceRegistry::default())
        .manage(filesystem::OutputPathAuthorizations::default())
        .manage(batch_compression::BatchDestinationAuthorizations::default())
        .manage(batch_compression::BatchCompressionSession::default())
        .manage(batch_compression::NativeBatchFileSystem)
        .manage(filesystem::AtomicOutputWriter)
        .setup(|app| {
            let handle = app.handle().clone();
            std::panic::set_hook(Box::new(move |info| {
                let _ = handle.emit("app-error", info.to_string());
            }));
            Ok(())
        })
        .invoke_handler(::tauri::generate_handler![
            batch_compression::interfaces::pick_batch_compression_sources,
            batch_compression::interfaces::inspect_batch_compression_sources,
            batch_compression::interfaces::pick_batch_compression_destination,
            batch_compression::interfaces::compress_batch,
            sources::interfaces::open_files_dialog,
            sources::interfaces::open_files_from_paths,
            sources::interfaces::unlock_pdf_source,
            sources::interfaces::discard_pending_sources,
            sources::interfaces::release_sources,
            sources::interfaces::get_image_preview,
            merge::interfaces::save_pdf_dialog,
            page_composition::interfaces::save_export_dialog,
            support::interfaces::save_text_file,
            merge::interfaces::merge_pdfs,
            support::interfaces::get_app_metadata,
            support::interfaces::open_new_issue,
            support::interfaces::open_latest_release,
            merge::interfaces::get_image_export_preview_layout,
            page_composition::interfaces::register_pdf_page_raster,
            page_composition::interfaces::get_page_composition_preview_layout,
            page_composition::interfaces::export_page_composition,
            settings::interfaces::load_settings,
            settings::interfaces::save_settings,
        ])
        .run(::tauri::generate_context!())
        .expect("error while running tauri application");
}
