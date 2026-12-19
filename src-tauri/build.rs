fn main() {
    // Without the updater its plugins are not compiled, so their permissions do not exist.
    let capabilities = if std::env::var_os("CARGO_FEATURE_UPDATER").is_some() {
        "./capabilities/**/*"
    } else {
        "./capabilities/default.json"
    };
    let attributes = tauri_build::Attributes::new().capabilities_path_pattern(capabilities);

    tauri_build::try_build(attributes).expect("failed to run the Tauri build script");
}
