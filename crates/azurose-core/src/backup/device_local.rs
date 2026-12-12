//! The settings keys that never travel in a backup.

use crate::settings;

/// Device-local settings keys: never exported and never overwritten by an import.
///
/// These are the JSON key names as serialized in `native-settings.json` (PascalCase typed fields
/// and the Android keys kept in `extra`). `LibraryFolders` is deliberately absent: it travels in
/// the backup as a path-mapping hint only and is never written to the importing device's settings.
/// `KEY_BACKUP_SOURCE_ROOTS` is never copied either, but an import appends the backup's path hints
/// to the local list used by the post-scan remap.
pub const DEVICE_LOCAL_SETTINGS_KEYS: [&str; 21] = [
    "AudioDevice",
    "DirectVolumeBridge",
    "GpuPreference",
    "DisplayBackend",
    "MiniX",
    "MiniY",
    "MinimizeToTray",
    "EnableTray",
    "ShowTitlebar",
    "WatchFolders",
    "DiscogsToken",
    "TheaudiodbKey",
    "FanartKey",
    settings::KEY_SAF_TREES,
    settings::KEY_USE_MEDIA_STORE,
    settings::KEY_USB_BIT_PERFECT,
    settings::KEY_USB_DSD_MODE,
    settings::KEY_USB_WARMUP_MS,
    settings::KEY_USB_KEEP_ALIVE,
    settings::KEY_BACKUP_SOURCE_ROOTS,
    settings::KEY_KNOWN_VOLUME_ROOTS,
];
