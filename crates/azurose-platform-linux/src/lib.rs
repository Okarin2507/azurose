//! Linux desktop integration for the engine's [`azurose_core::platform::PlatformServices`].
//!
//! [`LinuxPlatform`] is the `PlatformServices` implementation (MPRIS2 media session, tray,
//! power-profiles-daemon tier, XDG colour scheme, single instance). The other modules are its
//! building blocks and stay usable on their own: [`mpris`], [`tray`], [`portal`],
//! [`power_profile`], [`single_instance`], plus [`gpu_policy`] and [`malloc_tuning`] for the
//! desktop launcher.

pub mod gpu_policy;
pub mod linux_platform;
pub mod malloc_tuning;
pub mod mpris;
pub mod portal;
pub mod power_profile;
pub mod single_instance;
pub mod tray;

pub use azurose_core::platform::{TrayAction, TrayToggles};
pub use gpu_policy::{
    GraphicsEnvPlan, GraphicsPolicyReport, PCI_VENDOR_AMD, PCI_VENDOR_INTEL, PCI_VENDOR_NVIDIA,
    apply_startup_graphics_policy, detect_drm_vendors, find_egl_vendor_files,
    find_vulkan_icd_files, resolve_graphics_env, resolve_graphics_env_with_egl,
};
pub use linux_platform::LinuxPlatform;
pub use malloc_tuning::limit_malloc_arenas;
pub use mpris::MprisService;
pub use portal::{
    FolderPickError, pick_cookies_file, pick_cover_image, pick_listen_export_file,
    pick_listen_history_files, pick_music_files, pick_music_folders, pick_peq_export_file,
    pick_peq_import_file, pick_playlist_export_file, pick_playlist_import_file,
};
pub use power_profile::{PowerProfile, PowerProfileMonitor, RenderTier};
pub use single_instance::{
    SingleInstance, SingleInstanceCommand, SingleInstanceGuard, SingleInstanceOutcome,
};
pub use tray::TrayService;

pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
