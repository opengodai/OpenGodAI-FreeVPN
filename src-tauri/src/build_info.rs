//! Non-sensitive, immutable provenance for diagnostics and artifact verification.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuildInfo {
    version: &'static str,
    build_id: &'static str,
    source_commit: &'static str,
    profile: &'static str,
    source_epoch: &'static str,
}
#[tauri::command]
pub(crate) fn get_build_info() -> BuildInfo {
    BuildInfo {
        version: env!("CARGO_PKG_VERSION"),
        build_id: env!("OPENGODAI_BUILD_ID"),
        source_commit: env!("OPENGODAI_SOURCE_COMMIT"),
        profile: env!("OPENGODAI_BUILD_PROFILE"),
        source_epoch: env!("OPENGODAI_BUILD_EPOCH"),
    }
}
