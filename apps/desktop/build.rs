fn main() {
    // The app's only command is `api` (ADR 0003); `capabilities/default.json` grants it.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["api"])),
    )
    .expect("tauri build");
}
