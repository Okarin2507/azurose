//! Windows desktop integration for [`azurose_core::platform::PlatformServices`].
//!
//! [`WindowsPlatform`] implements `PlatformServices` (SMTC via `ISystemMediaTransportControlsInterop`,
//! Win32 system tray via `Shell_NotifyIconW`, Registry light/dark theme watcher, and single-instance
//! named mutex + named pipe). All Win32/WinRT modules are gated behind `#[cfg(target_os = "windows")]`
//! so the workspace still compiles and runs pure protocol tests on Linux CI.

pub mod protocol;

#[cfg(target_os = "windows")]
mod hwnd;
#[cfg(target_os = "windows")]
pub mod pickers;
#[cfg(target_os = "windows")]
pub mod single_instance;
#[cfg(target_os = "windows")]
mod smtc;
#[cfg(target_os = "windows")]
pub mod theme;
#[cfg(target_os = "windows")]
mod tray;
#[cfg(target_os = "windows")]
pub mod windows_platform;

pub use azurose_core::platform::{TrayAction, TrayToggles};
pub use protocol::SingleInstanceCommand;

#[cfg(target_os = "windows")]
pub use hwnd::{main_hwnd, register_main_hwnd};
#[cfg(target_os = "windows")]
pub use pickers::{
    FolderPickError, pick_cover_image, pick_listen_export_file, pick_listen_history_files,
    pick_music_files, pick_music_folders, pick_peq_export_file, pick_peq_import_file,
    pick_playlist_export_file, pick_playlist_import_file,
};
#[cfg(target_os = "windows")]
pub use single_instance::{SingleInstance, SingleInstanceGuard, SingleInstanceOutcome};
#[cfg(target_os = "windows")]
pub use theme::prefers_dark_from_registry;
#[cfg(target_os = "windows")]
pub use windows_platform::WindowsPlatform;
