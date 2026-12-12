//! Backup tests: ports of Android 1.0.1 `backup/tests.rs` adapted to the merged core, plus the
//! 2.0 owner decisions (full backups, device-local settings, raw covers, partial archives,
//! remap, default smart playlists, smart extras, GC, listens, and the Android fixture).

use super::*;

use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use serde_json::Value;

use super::merge::{merge_playlists, merge_settings, merge_smart_playlists};
use super::remap::{append_backup_source_roots, saved_backup_source_roots};
use crate::collections::{CollectionsData, CollectionsStore, PlaylistData, SmartPlaylistData};
use crate::covers::{PlaylistCovers, save_cover_bytes};
use crate::library::{AlbumDto, LibraryMap, LibraryStore};
use crate::listens::{Listen, ListenStore};
use crate::models::{Album, ReplayGain, Track};
use crate::paths::CoverPaths;
use crate::peq::{PeqBand, PeqFilterType, PeqProfile};
use crate::playlist_io::{TrackPathMapper, read_backup_zip, write_backup_zip};
use crate::settings::{
    AppSettings, ColorSchemePref, DirectVolumeBridge, DisplayBackend, GpuPreference, KEY_SAF_TREES,
};
use crate::smart::SmartPlaylists;
use crate::stats::PlayStats;
use crate::test_util::{TestEnv, write_png};

fn mk_track(id: &str, file_path: &str, album: &str) -> Track {
    Track {
        id: id.to_owned(),
        title: id.to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration: 180.0,
        file_path: file_path.to_owned(),
        src: None,
        replay_gain: ReplayGain::default(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        cover_thumb_path: None,
        cover_full_path: None,
    }
}

fn mk_album(name: &str, tracks: Vec<Track>) -> Album {
    Album {
        name: name.to_owned(),
        artist: "Artist".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2024,
        added_at: 1,
        tracks,
    }
}

fn opts() -> BackupImportOptions {
    BackupImportOptions::default()
}

fn replace_opts() -> BackupImportOptions {
    BackupImportOptions {
        replace: true,
        source_root_override: None,
    }
}

fn bundle_with_collections(json: &str) -> BackupBundle {
    BackupBundle {
        collections_json: Some(json.to_owned()),
        ..Default::default()
    }
}

fn zip_of(bundle: &BackupBundle) -> Vec<u8> {
    write_backup_zip(Cursor::new(Vec::new()), bundle)
        .expect("write backup zip")
        .into_inner()
}

fn read_zip(bytes: Vec<u8>) -> BackupBundle {
    read_backup_zip(Cursor::new(bytes)).expect("read backup zip")
}

fn import_bundle(
    bundle: BackupBundle,
    albums: &[Album],
    options: &BackupImportOptions,
) -> BackupImportReport {
    import_backup_bundle(bundle, albums, options).expect("import backup")
}

fn local_cover_path(url: &str) -> std::path::PathBuf {
    CoverPaths::to_local_path(Some(url)).expect("local cover path")
}

fn listen(ts: i64, title: &str) -> Listen {
    Listen {
        ts,
        title: title.to_owned(),
        artist: "Artist".to_owned(),
        ..Listen::default()
    }
}

/// The JSON keys a serialized settings value carries (for direct `merge_settings` calls).
fn settings_fields(settings: &AppSettings) -> serde_json::Map<String, Value> {
    serde_json::to_value(settings)
        .expect("serialize settings")
        .as_object()
        .expect("settings object")
        .clone()
}

// ---------------------------------------------------------------------------------------------
// Ported Android backup/tests.rs
// ---------------------------------------------------------------------------------------------

mod export;
mod gc;
mod import;
mod merge;
mod remap;
