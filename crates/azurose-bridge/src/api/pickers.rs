//! Native file pickers (WP5.8): the XDG Desktop Portal dialogs from
//! `azurose-platform-linux` behind the bridge, for the Settings flows that used typed paths
//! until a platform picker existed (library folders/files, backup import/export, listening
//! history import/export, PEQ import/export).
//!
//! Cancelling a dialog is not an error: multi-select pickers return an empty list and
//! single-file pickers return `None`. A portal failure of any kind (no FileChooser portal,
//! a build without portal support, another platform) maps to
//! [`BridgeErrorCode::FolderPickerUnavailable`] so the UI can fall back to typing the path
//! instead of surfacing a retry that cannot succeed here; the message keeps the platform's
//! own words for the log. ([`super::library::pick_music_folders`] keeps its finer
//! unavailable-vs-internal split for the onboarding screen.)

use flutter_rust_bridge::frb;

use crate::api::engine::{BridgeError, BridgeErrorCode};

fn picker_error(error: String) -> BridgeError {
    BridgeError::new(BridgeErrorCode::FolderPickerUnavailable, error)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn opt_string(path: Option<std::path::PathBuf>) -> Option<String> {
    path.map(|path| path.to_string_lossy().into_owned())
}

/// Opens the native music-file picker and returns the chosen file paths (empty = cancelled).
#[frb]
pub async fn pick_music_files() -> Result<Vec<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_music_files()
            .await
            .map(path_strings)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_music_files()
            .await
            .map(path_strings)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native image picker for a cover / artist picture (JPEG, PNG, WebP; `None` =
/// cancelled). WP5.6 cover and artist-picture pickers.
#[frb]
pub async fn pick_cover_image() -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_cover_image()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_cover_image()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native import picker for a playlist / backup file (`.m3u`, `.m3u8`, `.zip`;
/// `None` = cancelled).
#[frb]
pub async fn pick_playlist_import_file() -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_playlist_import_file()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_playlist_import_file()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native save dialog for a backup ZIP export (`None` = cancelled).
#[frb]
pub async fn pick_backup_export_file(suggested_name: String) -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_playlist_export_file(suggested_name, true)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_playlist_export_file(suggested_name, true)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = suggested_name;
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native listening-history import picker (multi-select; empty = cancelled).
#[frb]
pub async fn pick_listen_history_files() -> Result<Vec<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_listen_history_files()
            .await
            .map(path_strings)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_listen_history_files()
            .await
            .map(path_strings)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native save dialog for a playlist export (`None` = cancelled).
///
/// [is_zip] selects the ZIP filter and title (a playlist ZIP vs an M3U8 file); the portal
/// returns the granted destination path, which the caller passes back unchanged so the
/// sandboxed portal grant stays valid.
#[frb]
pub async fn pick_playlist_export_file(
    suggested_name: String,
    is_zip: bool,
) -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_playlist_export_file(suggested_name, is_zip)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_playlist_export_file(suggested_name, is_zip)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (suggested_name, is_zip);
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native save dialog for a listening-history export (`None` = cancelled).
#[frb]
pub async fn pick_listen_export_file(
    suggested_name: String,
    csv: bool,
) -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_listen_export_file(suggested_name, csv)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_listen_export_file(suggested_name, csv)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (suggested_name, csv);
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native PEQ import picker (Equalizer APO `.txt` or PEQ `.json`; `None` = cancelled).
#[frb]
pub async fn pick_peq_import_file() -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_peq_import_file()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_peq_import_file()
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}

/// Opens the native save dialog for a PEQ export (`None` = cancelled).
#[frb]
pub async fn pick_peq_export_file(suggested_name: String) -> Result<Option<String>, BridgeError> {
    #[cfg(target_os = "linux")]
    {
        azurose_platform_linux::pick_peq_export_file(suggested_name)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(target_os = "windows")]
    {
        azurose_platform_windows::pick_peq_export_file(suggested_name)
            .await
            .map(opt_string)
            .map_err(picker_error)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = suggested_name;
        Err(picker_error(
            "no file picker on this platform".to_owned(),
        ))
    }
}
