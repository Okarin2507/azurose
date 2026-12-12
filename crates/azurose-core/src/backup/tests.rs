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

// ---------------------------------------------------------------------------------------------
// Ported Android backup/tests.rs
// ---------------------------------------------------------------------------------------------

#[test]
fn merge_is_idempotent_and_preserves_device_local_settings() {
    let _env = TestEnv::new("backup-merge");
    let albums = vec![mk_album(
        "A",
        vec![
            mk_track(
                "/storage/0/Music/A/01.flac",
                "/storage/0/Music/A/01.flac",
                "A",
            ),
            mk_track(
                "/storage/0/Music/A/02.flac",
                "/storage/0/Music/A/02.flac",
                "A",
            ),
        ],
    )];
    let mut local_settings = AppSettings {
        audio_device: "hw:local".to_owned(),
        gpu_preference: GpuPreference::Dgpu,
        display_backend: DisplayBackend::X11,
        direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
        mini_x: Some(3),
        mini_y: Some(4),
        minimize_to_tray: Some(true),
        enable_tray: false,
        show_titlebar: false,
        watch_folders: false,
        discogs_token: "secret-discogs".to_owned(),
        theaudiodb_key: "secret-tadb".to_owned(),
        fanart_key: "secret-fanart".to_owned(),
        library_folders: vec!["/android/local".to_owned()],
        ..AppSettings::default()
    };
    local_settings.extra.insert(
        KEY_SAF_TREES.to_owned(),
        Value::Array(vec![Value::String("content://tree/1".to_owned())]),
    );
    local_settings
        .extra
        .insert("AndroidUseMediaStore".to_owned(), Value::Bool(false));
    local_settings
        .extra
        .insert("AndroidUsbBitPerfect".to_owned(), Value::Bool(true));
    local_settings.try_save().unwrap();
    let mut local_stats = PlayStats::default();
    local_stats.record_at("/storage/0/Music/A/01.flac", 100);
    local_stats.try_save().unwrap();

    let mk_bundle = || BackupBundle {
        collections_json: Some(
            r#"{
                "liked": ["/home/okarin/Music/A/01.flac", "/home/okarin/Music/Missing/99.flac"],
                "playlists": [{
                    "id": 77,
                    "name": "Favorites Mix",
                    "trackIds": ["/home/okarin/Music/A/01.flac", "/home/okarin/Music/A/02.flac"]
                }],
                "smart": null
            }"#
            .to_owned(),
        ),
        stats_json: Some(
            r#"{"Tracks":{"/home/okarin/Music/A/01.flac":{"Count":5,"Last":500}}}"#.to_owned(),
        ),
        settings_json: Some(
            r#"{
                "Volume": 0.85,
                "LibrarySort": "plays_desc",
                "ReplayGain": "album",
                "CrossfadeSeconds": 6,
                "EqEnabled": true,
                "EqPreset": "BASS",
                "EqGains": [4, 3, 0, 0, 0, 0, 0, 0, 0, 0],
                "AccentFromCover": false,
                "LibraryFolders": ["/home/okarin/Music"],
                "AudioDevice": "evil",
                "DiscogsToken": "evil",
                "AndroidSafTrees": ["content://tree/evil"],
                "AndroidUseMediaStore": true,
                "AndroidUsbBitPerfect": false,
                "DiscordClientId": "12345"
            }"#
            .to_owned(),
        ),
        playlist_covers: Vec::new(),
        listen_files: Vec::new(),
    };
    let r1 = import_bundle(mk_bundle(), &albums, &opts());
    assert!(r1.collections_imported && r1.stats_imported && r1.settings_imported);
    assert_eq!(r1.tracks_remapped, 2);
    assert_eq!(r1.tracks_unmatched, 1);
    // Re-importing the exact same backup must be idempotent (counts do NOT become 10!).
    let _r2 = import_bundle(mk_bundle(), &albums, &opts());
    let stats = PlayStats::load();
    assert_eq!(stats.get("/storage/0/Music/A/01.flac").unwrap().count, 5);
    assert_eq!(stats.get("/storage/0/Music/A/01.flac").unwrap().last, 500);
    let col = CollectionsStore::load();
    assert_eq!(
        col.liked,
        vec![
            "/storage/0/Music/A/01.flac".to_owned(),
            "/home/okarin/Music/Missing/99.flac".to_owned(),
        ]
    );
    assert_eq!(col.playlists.len(), 1);
    assert_eq!(col.playlists[0].track_ids.len(), 2);
    let s = AppSettings::load();
    assert_eq!(s.library_folders, vec!["/android/local".to_owned()]);
    assert_eq!(s.audio_device, "hw:local");
    assert_eq!(s.gpu_preference, GpuPreference::Dgpu);
    assert_eq!(s.display_backend, DisplayBackend::X11);
    assert_eq!(s.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
    assert_eq!((s.mini_x, s.mini_y), (Some(3), Some(4)));
    assert_eq!(s.minimize_to_tray, Some(true));
    assert!(!s.enable_tray && !s.show_titlebar && !s.watch_folders);
    assert_eq!(s.discogs_token, "secret-discogs");
    assert_eq!(s.theaudiodb_key, "secret-tadb");
    assert_eq!(s.fanart_key, "secret-fanart");
    assert_eq!(s.crossfade_seconds, 6);
    assert!(s.eq_enabled && s.eq_preset == "BASS");
    assert_eq!(s.replay_gain, "album");
    assert!(!s.accent_from_cover);
    assert_eq!(
        s.discord_client_id, "12345",
        "typed portable preferences travel too"
    );
    assert_eq!(
        s.extra.get("AndroidSafTrees"),
        Some(&Value::Array(vec![Value::String(
            "content://tree/1".to_owned()
        )]))
    );
    assert_eq!(
        s.extra.get("AndroidUseMediaStore"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        s.extra.get("AndroidUsbBitPerfect"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        saved_backup_source_roots(&s),
        vec!["/home/okarin/Music".to_owned()]
    );
}

#[test]
fn merge_carries_color_scheme_and_normalises_unknown_values() {
    let _env = TestEnv::new("backup-theme");
    let import = |json: &str| {
        let bundle = BackupBundle {
            settings_json: Some(json.to_owned()),
            ..Default::default()
        };
        import_bundle(bundle, &[], &opts());
        AppSettings::load()
    };
    let s = import(r#"{"UiTheme":"legacy-dark","ColorScheme":"light"}"#);
    assert_eq!(s.color_scheme, ColorSchemePref::Light);
    assert_eq!(
        s.extra.get("UiTheme"),
        Some(&Value::String("legacy-dark".to_owned())),
        "legacy theme key rides harmlessly in extra"
    );
    let s = import(r#"{"ColorScheme":"sepia"}"#);
    assert_eq!(s.color_scheme, ColorSchemePref::System);
}

#[test]
fn merge_settings_carries_lyrics_providers() {
    let mut dst = AppSettings::default();
    let src = AppSettings {
        lyrics_lrclib: false,
        lyrics_netease: false,
        lyrics_kugou: true,
        lyrics_ovh: false,
        ..AppSettings::default()
    };
    merge_settings(&mut dst, src, false);
    assert!(!dst.lyrics_lrclib);
    assert!(!dst.lyrics_netease);
    assert!(dst.lyrics_kugou);
    assert!(!dst.lyrics_ovh);
}

#[test]
fn merge_settings_peq_profiles_respects_replace() {
    let mk_profile = |name: &str, freq: f64| PeqProfile {
        name: name.to_owned(),
        preamp: -3.0,
        auto_preamp: true,
        bands: vec![PeqBand {
            enabled: true,
            filter_type: PeqFilterType::Pk,
            freq,
            gain: 2.0,
            q: 1.41,
            extra: serde_json::Map::new(),
        }],
        extra: serde_json::Map::new(),
    };
    // Merge mode unions local + incoming profiles, with incoming winning on collision.
    let mut dst = AppSettings {
        peq_profiles: vec![mk_profile("LocalOnly", 120.0), mk_profile("HD600", 100.0)],
        ..AppSettings::default()
    };
    let src = AppSettings {
        peq_profiles: vec![mk_profile("hd600", 250.0), mk_profile("FromBackup", 400.0)],
        ..AppSettings::default()
    };
    merge_settings(&mut dst, src, false);
    let names: Vec<&str> = dst.peq_profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["LocalOnly", "hd600", "FromBackup"]);
    assert_eq!(dst.peq_profiles[1].bands[0].freq, 250.0);
    // Merge mode with empty src.peq_profiles (older/desktop backup) preserves local profiles.
    merge_settings(&mut dst, AppSettings::default(), false);
    assert_eq!(dst.peq_profiles.len(), 3);
    // Replace mode overwrites local profiles with incoming backup profiles.
    let src_replace = AppSettings {
        peq_profiles: vec![mk_profile("Replaced", 1000.0)],
        ..AppSettings::default()
    };
    merge_settings(&mut dst, src_replace, true);
    assert_eq!(dst.peq_profiles.len(), 1);
    assert_eq!(dst.peq_profiles[0].name, "Replaced");
}

#[test]
fn large_stats_merge_is_fast_linear_time() {
    let _env = TestEnv::new("backup-large-stats");
    let mut tracks = serde_json::Map::new();
    for i in 0..5_000 {
        tracks.insert(
            format!("/home/okarin/Music/Album{}/track_{i}.flac", i / 10),
            serde_json::json!({"Count": (i % 20) + 1, "Last": 1000 + i}),
        );
    }
    let stats_json = Value::Object({
        let mut map = serde_json::Map::new();
        map.insert("Tracks".to_owned(), Value::Object(tracks));
        map
    })
    .to_string();
    let bundle = BackupBundle {
        stats_json: Some(stats_json),
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.stats_track_count, 5_000);
    assert!(report.stats_imported);
}

#[test]
fn backup_round_trip_preserves_and_sanitizes_peq_settings_and_profiles() {
    let _env = TestEnv::new("backup-peq");
    let bundle = BackupBundle {
        settings_json: Some(
            r#"{
                "EqEnabled": true,
                "EqGains": [4, 99, -99],
                "PeqProfile": {
                    "Name": "Oratory",
                    "Preamp": -99.0,
                    "AutoPreamp": false,
                    "Bands": [{"Enabled": true, "FilterType": "PK", "Freq": 50.0, "Gain": 9.0, "Q": 99.0}]
                },
                "PeqProfiles": [
                    {"Name": "Oratory", "Preamp": -5.5, "AutoPreamp": true, "Bands": [{"Enabled": true, "FilterType": "LP", "Freq": 50000.0, "Gain": 9.0, "Q": 99.0}]}
                ]
            }"#
            .to_owned(),
        ),
        ..Default::default()
    };
    import_bundle(bundle, &[], &opts());
    let s = AppSettings::load();
    assert!(s.eq_enabled);
    assert_eq!(s.eq_gains, vec![4.0, 12.0, -12.0]);
    assert_eq!(s.peq_profile.preamp, -24.0);
    assert!(!s.peq_profile.auto_preamp);
    assert_eq!(s.peq_profile.bands[0].freq, 50.0);
    assert_eq!(s.peq_profile.bands[0].gain, 9.0);
    assert_eq!(s.peq_profile.bands[0].q, 20.0);
    assert_eq!(s.peq_profiles.len(), 1);
    assert_eq!(s.peq_profiles[0].name, "Oratory");
    let exported = export_backup_bundle(
        &CollectionsStore::load(),
        &PlayStats::load(),
        &s,
        &ListenStore::new(),
    )
    .unwrap();
    let raw = exported.settings_json.unwrap();
    assert!(raw.contains("\"PeqProfile\""));
    assert!(raw.contains("\"PeqProfiles\""));
    assert!(!raw.contains("\"PeqPreampDb\""));
    assert!(!raw.contains("\"PeqBands\""));
}

#[test]
fn merging_playlists_with_the_largest_id_does_not_panic() {
    let mk = |id: i64, name: &str| PlaylistData {
        id,
        name: name.to_owned(),
        ..Default::default()
    };
    let mut existing = vec![mk(i64::MAX, "max")];
    let mut replaced = Vec::new();
    merge_playlists(
        &mut existing,
        vec![mk(7, "seven"), mk(0, "zero")],
        &mut replaced,
    );
    let ids: HashSet<i64> = existing.iter().map(|p| p.id).collect();
    assert_eq!(ids.len(), 3);
    let mut smart = vec![SmartPlaylistData {
        id: i64::MAX,
        ..Default::default()
    }];
    merge_smart_playlists(
        &mut smart,
        vec![SmartPlaylistData {
            id: 0,
            ..Default::default()
        }],
    );
    assert_eq!(smart.len(), 2);
}

#[test]
fn merge_playlists_avoids_merging_unrelated_playlists_with_colliding_id() {
    let mk = |id: i64, name: &str, tracks: &[&str]| PlaylistData {
        id,
        name: name.to_owned(),
        track_ids: tracks.iter().map(|s| (*s).to_owned()).collect(),
        ..Default::default()
    };
    let mut existing = vec![mk(1, "Gym", &["/a.flac"]), mk(2, "   ", &["/d.flac"])];
    let mut replaced = Vec::new();
    merge_playlists(
        &mut existing,
        vec![
            mk(1, "Chill", &["/b.flac"]),
            mk(1, "gym", &["/c.flac"]),
            mk(2, "Adopted Name", &["/e.flac"]),
        ],
        &mut replaced,
    );
    assert_eq!(existing.len(), 3);
    let gym = existing.iter().find(|p| p.id == 1).unwrap();
    assert_eq!(gym.name, "Gym");
    assert_eq!(gym.track_ids, vec!["/a.flac", "/c.flac"]);
    let chill = existing.iter().find(|p| p.name == "Chill").unwrap();
    assert_ne!(chill.id, 1);
    assert_ne!(chill.id, 2);
    assert_eq!(chill.track_ids, vec!["/b.flac"]);
    let adopted = existing.iter().find(|p| p.id == 2).unwrap();
    assert_eq!(adopted.name, "Adopted Name");
    assert_eq!(adopted.track_ids, vec!["/d.flac", "/e.flac"]);
}

#[test]
fn merge_mode_deletes_replaced_old_playlist_cover_after_save() {
    let env = TestEnv::new("backup-merge-cover");
    let old_img = env.root.join("cover_old.png");
    let new_img = env.root.join("cover_new.png");
    write_png(&old_img, [40, 200, 120]);
    write_png(&new_img, [220, 40, 120]);
    let old_url = PlaylistCovers::save(&old_img).unwrap();
    let old_full = local_cover_path(&old_url);
    CollectionsStore::try_save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 10,
            name: "P".to_owned(),
            cover_art: Some(old_url),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let new_url = PlaylistCovers::save(&new_img).unwrap();
    let new_full = local_cover_path(&new_url);
    let new_name = new_full.file_name().unwrap().to_str().unwrap().to_owned();
    let new_bytes = fs::read(&new_full).unwrap();
    PlaylistCovers::delete(Some(&new_url));
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{"playlists":[{{"id":10,"name":"P","coverArt":"/home/x/.rustygrade/covers/{new_name}"}}]}}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: new_name.clone(),
            bytes: new_bytes,
        }],
        ..Default::default()
    };
    import_bundle(bundle, &[], &opts());
    assert!(!old_full.exists(), "replaced old cover deleted");
    assert!(CoverPaths::cover_dir().join(&new_name).exists());
}

#[test]
fn replace_mode_replaces_collections_stats_and_prunes_old_covers() {
    let env = TestEnv::new("backup-replace");
    let albums = vec![mk_album(
        "A",
        vec![mk_track("/m/A/01.flac", "/m/A/01.flac", "A")],
    )];
    let old_img = env.root.join("cover_old.png");
    let new_img = env.root.join("cover_new.png");
    write_png(&old_img, [40, 200, 120]);
    write_png(&new_img, [10, 90, 220]);
    let old_url = PlaylistCovers::save(&old_img).unwrap();
    let old_full = local_cover_path(&old_url);
    assert!(old_full.exists());
    CollectionsStore::try_save(&CollectionsData {
        liked: vec!["/m/A/01.flac".to_owned()],
        playlists: vec![PlaylistData {
            id: 10,
            name: "Old".to_owned(),
            cover_art: Some(old_url),
            track_ids: vec!["/m/A/01.flac".to_owned()],
            ..Default::default()
        }],
        smart: Some(SmartPlaylists::examples()),
        ..Default::default()
    })
    .unwrap();
    let mut old_stats = PlayStats::default();
    old_stats.record_at("/m/A/01.flac", 10);
    old_stats.try_save().unwrap();
    let new_url = PlaylistCovers::save(&new_img).unwrap();
    let new_full = local_cover_path(&new_url);
    let new_name = new_full.file_name().unwrap().to_str().unwrap().to_owned();
    let new_bytes = fs::read(&new_full).unwrap();
    fs::remove_file(&new_full).unwrap();
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "liked": [],
                "playlists": [{{"id": 20, "name": "New", "coverArt": "/home/user/.azurose/covers/{new_name}", "trackIds": ["/m/A/01.flac"]}}],
                "smart": []
            }}"#
        )),
        stats_json: Some(r#"{"Tracks":{}}"#.to_owned()),
        playlist_covers: vec![BackupCoverFile {
            name: new_name.clone(),
            bytes: new_bytes,
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &albums, &replace_opts());
    assert_eq!(report.covers_restored, 1);
    assert!(!old_full.exists(), "orphaned old cover pruned");
    assert!(CoverPaths::cover_dir().join(&new_name).exists());
    let col = CollectionsStore::load();
    assert!(col.liked.is_empty());
    assert_eq!(col.playlists.len(), 1);
    assert_eq!(col.playlists[0].name, "New");
    assert_eq!(
        CoverPaths::to_local_path(col.playlists[0].cover_art.as_deref()),
        Some(CoverPaths::cover_dir().join(&new_name))
    );
    assert!(PlayStats::load().tracks.is_empty());
}

#[test]
fn replace_mode_preserves_content_cover_shared_with_album() {
    let _env = TestEnv::new("backup-replace-album-shared");
    let shared_img = crate::test_util::solid_png(32, 32, [15, 160, 225]);
    let shared_path = save_cover_bytes(&shared_img).unwrap();
    let shared_url = CoverPaths::to_file_url(&shared_path);
    let mut library = LibraryMap::new();
    library.insert(
        "Album Shared".to_owned(),
        AlbumDto {
            name: Some("Album Shared".to_owned()),
            cover_art: Some(shared_url.clone()),
            cover_art_full: Some(shared_url.clone()),
            ..Default::default()
        },
    );
    {
        let _guard = LibraryStore::write_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        LibraryStore::save_raw(&library).unwrap();
    }
    CollectionsStore::try_save(&CollectionsData {
        playlists: vec![PlaylistData {
            id: 1,
            name: "Old".to_owned(),
            cover_art: Some(shared_url),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let bundle = bundle_with_collections(r#"{"liked": [], "playlists": []}"#);
    import_bundle(bundle, &[], &replace_opts());
    assert!(
        shared_path.exists(),
        "cover referenced by an album must survive replace import"
    );
}

#[test]
fn desktop_content_addressed_covers_keep_their_name_and_are_pruned_safely() {
    let env = TestEnv::new("backup-content-covers");
    let img = env.root.join("cover.png");
    write_png(&img, [30, 140, 210]);
    let cover_bytes = fs::read(&img).unwrap();
    let ref_hash = "0123456789abcdef01234567";
    let orphan_hash = "fedcba9876543210fedcba98";
    let raw_ref_name = format!("c_{ref_hash}.JPG");
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [{{
                    "id": 42,
                    "name": "Desktop Mix",
                    "coverArt": "file:///home/okarin/.azurose/covers/{raw_ref_name}",
                    "trackIds": ["/home/okarin/Music/01.flac"]
                }}]
            }}"#
        )),
        playlist_covers: vec![
            BackupCoverFile {
                name: raw_ref_name.clone(),
                bytes: cover_bytes.clone(),
            },
            BackupCoverFile {
                name: format!("c_{orphan_hash}.png"),
                bytes: cover_bytes.clone(),
            },
        ],
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.covers_restored, 1);
    assert_eq!(report.covers_rejected, 0);
    assert!(CoverPaths::cover_dir().join(&raw_ref_name).is_file());
    assert!(
        !CoverPaths::cover_dir()
            .join(format!("c_{orphan_hash}.png"))
            .exists(),
        "an unreferenced cover is not written"
    );
    let col = CollectionsStore::load();
    let cover_url = col.playlists[0].cover_art.as_deref().unwrap();
    assert!(cover_url.starts_with("file://"), "{cover_url}");
    assert_eq!(
        CoverPaths::to_local_path(Some(cover_url)),
        Some(CoverPaths::cover_dir().join(&raw_ref_name))
    );
    for bad_name in [
        "c_0123456789abcdef0123456.jpg",
        "c_0123456789ABCDEF01234567.jpg",
        "c_0123456789abcdef01234567.gif",
        "../c_0123456789abcdef01234567.jpg",
        "album_thumb.jpg",
    ] {
        let bad = BackupBundle {
            collections_json: Some("{}".to_owned()),
            playlist_covers: vec![BackupCoverFile {
                name: bad_name.to_owned(),
                bytes: cover_bytes.clone(),
            }],
            ..Default::default()
        };
        let prepared = prepare_backup_import(bad, &[], &opts()).expect("bad cover is dropped");
        assert_eq!(prepared.covers_rejected, 1, "expected rejected {bad_name}");
    }
}

#[test]
fn relative_desktop_cover_path_shared_cover_protection_and_smart_collision_safety() {
    let env = TestEnv::new("backup-rel-cover-shared");
    let img1 = env.root.join("c1.png");
    let img2 = env.root.join("c2.png");
    write_png(&img1, [10, 120, 200]);
    write_png(&img2, [220, 40, 40]);
    let bytes1 = fs::read(&img1).unwrap();
    let bytes2 = fs::read(&img2).unwrap();
    let hash1 = "111111111111111111111111";
    let hash2 = "222222222222222222222222";
    let rel_name1 = format!("c_{hash1}.png");
    let initial_bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [
                    {{"id": 10, "name": "One", "coverArt": "covers/{rel_name1}", "trackIds": []}},
                    {{"id": 20, "name": "Two", "coverArt": "covers/{rel_name1}", "trackIds": []}}
                ],
                "smart": [
                    {{"id": 5, "name": "Local Smart", "matchAll": true, "rules": [], "sort": "album", "limit": 0}}
                ]
            }}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: rel_name1.clone(),
            bytes: bytes1.clone(),
        }],
        ..Default::default()
    };
    import_bundle(initial_bundle, &[], &opts());
    let path1 = CoverPaths::cover_dir().join(&rel_name1);
    assert!(path1.is_file());
    let second_bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{
                "playlists": [
                    {{"id": 10, "name": "One", "coverArt": "covers/c_{hash2}.png", "trackIds": []}},
                    {{"id": 20, "name": "Two", "coverArt": "covers/{rel_name1}", "trackIds": []}}
                ],
                "smart": [
                    {{"id": 5, "name": "Foreign Smart", "matchAll": true, "rules": [], "sort": "title", "limit": 10}}
                ]
            }}"#
        )),
        playlist_covers: vec![
            BackupCoverFile {
                name: format!("c_{hash2}.png"),
                bytes: bytes2,
            },
            BackupCoverFile {
                name: format!("c_{hash1}.png"),
                bytes: fs::read(&img2).unwrap(),
            },
        ],
        ..Default::default()
    };
    import_bundle(second_bundle, &[], &opts());
    assert!(
        path1.is_file(),
        "shared cover still referenced by playlist 20 must remain"
    );
    assert_eq!(
        fs::read(&path1).unwrap(),
        bytes1,
        "existing content cover must not be overwritten"
    );
    assert!(
        CoverPaths::cover_dir()
            .join(format!("c_{hash2}.png"))
            .is_file()
    );
    let col = CollectionsStore::load();
    let smart = col.smart.unwrap();
    assert!(smart.iter().any(|s| s.id == 5 && s.name == "Local Smart"));
    assert!(smart.iter().any(|s| s.id != 5 && s.name == "Foreign Smart"));
}

#[test]
fn export_bundle_captures_json_and_local_playlist_covers() {
    let env = TestEnv::new("backup-export");
    let img = env.root.join("pl.png");
    write_png(&img, [255, 100, 10]);
    let cover_url = PlaylistCovers::save(&img).unwrap();
    let cover_path = local_cover_path(&cover_url);
    let cover_name = cover_path.file_name().unwrap().to_str().unwrap().to_owned();
    let collections = CollectionsData {
        liked: vec!["/m/01.flac".to_owned()],
        playlists: vec![PlaylistData {
            id: 1,
            name: "Test".to_owned(),
            cover_art: Some(cover_url),
            track_ids: vec!["/m/01.flac".to_owned()],
            ..Default::default()
        }],
        smart: Some(SmartPlaylists::examples()),
        ..Default::default()
    };
    let mut stats = PlayStats::default();
    stats.record_at("/m/01.flac", 12345);
    let settings = AppSettings::default();
    let bundle =
        export_backup_bundle(&collections, &stats, &settings, &ListenStore::new()).unwrap();
    assert!(bundle.collections_json.is_some());
    assert!(bundle.stats_json.is_some());
    assert!(bundle.settings_json.is_some());
    assert_eq!(
        bundle.playlist_covers.len(),
        1,
        "single content-addressed cover exported"
    );
    assert_eq!(bundle.playlist_covers[0].name, cover_name);
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert_eq!(
        parsed.playlists[0].cover_art.as_deref(),
        Some(format!("covers/{cover_name}").as_str())
    );
}

#[test]
fn export_playlist_backup_bundle_exports_only_that_playlist_and_its_cover() {
    let _env = TestEnv::new("backup-single-pl-export");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let cover_name = "c_0123456789abcdef01234567.png";
    let cover_path = CoverPaths::cover_dir().join(cover_name);
    write_png(&cover_path, [90, 200, 110]);
    let playlist = PlaylistData {
        id: 55,
        name: "Single Export".to_owned(),
        cover_art: Some(CoverPaths::to_file_url(&cover_path)),
        track_ids: vec!["/m/01.flac".to_owned(), "/m/02.flac".to_owned()],
        ..Default::default()
    };
    let bundle = export_playlist_backup_bundle(&playlist).unwrap();
    assert!(bundle.stats_json.is_none());
    assert!(bundle.settings_json.is_none());
    assert!(bundle.listen_files.is_empty());
    assert_eq!(bundle.playlist_covers.len(), 1);
    assert_eq!(bundle.playlist_covers[0].name, cover_name);
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert!(parsed.liked.is_empty());
    assert!(parsed.smart.is_none());
    assert_eq!(parsed.playlists.len(), 1);
    assert_eq!(parsed.playlists[0].id, 55);
    assert_eq!(parsed.playlists[0].name, "Single Export");
    assert_eq!(
        parsed.playlists[0].track_ids,
        vec!["/m/01.flac", "/m/02.flac"]
    );
    assert_eq!(
        parsed.playlists[0].cover_art.as_deref(),
        Some(format!("covers/{cover_name}").as_str())
    );
}

#[test]
fn import_rejects_bad_json_and_empty_but_drops_bad_covers() {
    let _env = TestEnv::new("backup-validation");
    assert!(matches!(
        prepare_backup_import(BackupBundle::default(), &[], &opts()),
        Err(BackupError::EmptyBackup)
    ));
    CollectionsStore::try_save(&CollectionsData {
        liked: vec!["keep-me".to_owned()],
        ..Default::default()
    })
    .unwrap();
    let corrupt = BackupBundle {
        collections_json: Some("{not valid json".to_owned()),
        stats_json: Some(r#"{"Tracks":{"x":{"Count":1,"Last":1}}}"#.to_owned()),
        ..Default::default()
    };
    assert!(matches!(
        import_backup_bundle(corrupt, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "native-collections.json",
            ..
        })
    ));
    assert_eq!(CollectionsStore::load().liked, vec!["keep-me".to_owned()]);
    assert!(PlayStats::load().tracks.is_empty());
    let corrupt_stats = BackupBundle {
        stats_json: Some("{not valid json".to_owned()),
        ..Default::default()
    };
    assert!(matches!(
        prepare_backup_import(corrupt_stats, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "native-stats.json",
            ..
        })
    ));
    let bad_listen_name = BackupBundle {
        listen_files: vec![BackupListenFile {
            name: "../2026.jsonl".to_owned(),
            bytes: Vec::new(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        prepare_backup_import(bad_listen_name, &[], &opts()),
        Err(BackupError::InvalidJson {
            file: "listens/",
            ..
        })
    ));
    // A bad cover only drops that playlist's cover (owner decision 3); the data still imports.
    let traversal = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":1,"name":"P","coverArt":"covers/../native_pl_1_1_full.jpg","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "../native_pl_1_1_full.jpg".to_owned(),
            bytes: vec![1, 2, 3],
        }],
        ..Default::default()
    };
    let report = import_bundle(traversal, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(CollectionsStore::load().playlists[0].cover_art.is_none());
    let bad_img = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":2,"name":"Q","coverArt":"covers/native_pl_2_2_full.jpg","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "native_pl_2_2_full.jpg".to_owned(),
            bytes: b"not an image".to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bad_img, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(
        !CoverPaths::cover_dir()
            .join("native_pl_2_2_full.jpg")
            .exists()
    );
}

#[test]
fn oversized_json_payloads_and_cover_counts_are_rejected_cleanly() {
    let big = format!(
        "{{\"liked\":[\"{}\"]}}",
        "a".repeat(crate::playlist_io::MAX_BACKUP_JSON_BYTES)
    );
    for bundle in [
        BackupBundle {
            collections_json: Some(big.clone()),
            ..Default::default()
        },
        BackupBundle {
            stats_json: Some(big.clone()),
            ..Default::default()
        },
    ] {
        let err = prepare_backup_import(bundle, &[], &opts())
            .err()
            .expect("too large");
        assert!(matches!(err, BackupError::TooLarge { .. }), "{err}");
        assert!(err.to_string().contains("too large"), "{err}");
    }
    // Oversized settings are skipped (and reported), never fatal.
    let prepared = prepare_backup_import(
        BackupBundle {
            settings_json: Some(big),
            ..Default::default()
        },
        &[],
        &opts(),
    )
    .expect("oversized settings skipped");
    assert!(
        prepared
            .report(&CollectionsData::default(), &PlayStats::default())
            .settings_skipped
    );
    let covers: Vec<BackupCoverFile> = (0..=crate::playlist_io::MAX_BACKUP_COVER_COUNT)
        .map(|i| BackupCoverFile {
            name: format!("native_pl_{i}_1_full.jpg"),
            bytes: vec![0],
        })
        .collect();
    let bundle = BackupBundle {
        collections_json: Some("{}".to_owned()),
        playlist_covers: covers,
        ..Default::default()
    };
    let err = prepare_backup_import(bundle, &[], &opts())
        .err()
        .expect("too many covers");
    assert!(matches!(err, BackupError::TooLarge { .. }), "{err}");
    let ok = BackupBundle {
        collections_json: Some("{}".to_owned()),
        ..Default::default()
    };
    assert!(prepare_backup_import(ok, &[], &opts()).is_ok());
}

#[test]
fn post_scan_remap_resolves_unmatched_desktop_ids() {
    let _env = TestEnv::new("backup-post-remap");
    let desktop_bundle = BackupBundle {
        collections_json: Some(
            r#"{
                "liked": ["/home/okarin/Music/flat.flac", "/home/okarin/Music/Alb/01.flac"],
                "playlists": [{
                    "id": 1,
                    "name": "Mix",
                    "trackIds": ["/home/okarin/Music/Alb/01.flac", "/home/okarin/Music/flat.flac"]
                }]
            }"#
            .to_owned(),
        ),
        stats_json: Some(
            r#"{"Tracks":{"/home/okarin/Music/flat.flac":{"Count":8,"Last":200}}}"#.to_owned(),
        ),
        ..Default::default()
    };
    // Import BEFORE scanning: 0 albums -> all IDs stored as raw desktop paths.
    let r1 = import_bundle(
        desktop_bundle,
        &[],
        &BackupImportOptions {
            replace: false,
            source_root_override: Some("/home/okarin/Music".to_owned()),
        },
    );
    assert_eq!(r1.tracks_unmatched, 2);
    let albums = vec![mk_album(
        "Alb",
        vec![
            mk_track(
                "/saf/primary:Music/flat.flac",
                "/saf/primary:Music/flat.flac",
                "Alb",
            ),
            mk_track(
                "/saf/primary:Music/Alb/01.flac",
                "/saf/primary:Music/Alb/01.flac",
                "Alb",
            ),
        ],
    )];
    let settings = AppSettings::load();
    let mapper = TrackPathMapper::from_albums(&albums, &saved_backup_source_roots(&settings));
    let mut col = CollectionsStore::load();
    let remapped_col = remap_stored_collections(&mut col, &mapper);
    assert_eq!(remapped_col, 4);
    assert_eq!(
        col.liked,
        vec![
            "/saf/primary:Music/flat.flac".to_owned(),
            "/saf/primary:Music/Alb/01.flac".to_owned(),
        ]
    );
    assert_eq!(
        col.playlists[0].track_ids,
        vec![
            "/saf/primary:Music/Alb/01.flac".to_owned(),
            "/saf/primary:Music/flat.flac".to_owned(),
        ]
    );
    let mut stats = PlayStats::load();
    let remapped_stats = remap_stored_stats(&mut stats, &mapper);
    assert_eq!(remapped_stats, 1);
    assert_eq!(stats.get("/saf/primary:Music/flat.flac").unwrap().count, 8);
    assert!(stats.get("/home/okarin/Music/flat.flac").is_none());
}

#[test]
fn remapping_stats_keeps_case_insensitive_lookup_fresh() {
    let mut stats = PlayStats::default();
    stats.record_at("/old/Song.flac", 5);
    assert!(stats.get("/old/song.flac").is_some()); // builds the lookup index
    let albums = vec![mk_album(
        "A",
        vec![mk_track("/new/Song.flac", "/new/Song.flac", "A")],
    )];
    let mapper = TrackPathMapper::from_albums(&albums, &["/old".to_owned()]);
    assert_eq!(remap_stored_stats(&mut stats, &mapper), 1);
    assert!(stats.get("/NEW/song.FLAC").is_some());
    assert!(stats.get("/old/song.flac").is_none());
}

// ---------------------------------------------------------------------------------------------
// Owner decision coverage: full backups, device-local settings, raw covers, partial archives
// ---------------------------------------------------------------------------------------------

#[test]
fn device_local_settings_are_not_exported_and_stay_local_on_import() {
    let _env = TestEnv::new("backup-device-local");
    let mut settings = AppSettings {
        audio_device: "hw:local".to_owned(),
        gpu_preference: GpuPreference::Dgpu,
        display_backend: DisplayBackend::X11,
        direct_volume_bridge: DirectVolumeBridge::HardwareOnly,
        mini_x: Some(11),
        mini_y: Some(12),
        minimize_to_tray: Some(true),
        enable_tray: false,
        show_titlebar: false,
        watch_folders: false,
        discogs_token: "secret-discogs".to_owned(),
        theaudiodb_key: "secret-tadb".to_owned(),
        fanart_key: "secret-fanart".to_owned(),
        library_folders: vec!["/home/user/Music".to_owned()],
        ..AppSettings::default()
    };
    settings.extra.insert(
        KEY_SAF_TREES.to_owned(),
        Value::Array(vec![Value::String("content://tree/local".to_owned())]),
    );
    settings
        .extra
        .insert("AndroidUsbDsdMode".to_owned(), Value::from("dop"));
    settings.extra.insert(
        "AndroidBackupSourceRoots".to_owned(),
        Value::from(vec!["/old"]),
    );
    let bundle = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &settings,
        &ListenStore::new(),
    )
    .unwrap();
    let exported: Value = serde_json::from_str(bundle.settings_json.as_deref().unwrap()).unwrap();
    let object = exported.as_object().unwrap();
    for key in DEVICE_LOCAL_SETTINGS_KEYS {
        assert!(
            !object.contains_key(key),
            "{key} must not be exported: {object:?}"
        );
    }
    assert_eq!(
        object.get("LibraryFolders"),
        Some(&Value::Array(vec![Value::String(
            "/home/user/Music".to_owned()
        )])),
        "LibraryFolders travels as a path hint"
    );
    assert_eq!(object.get("Volume"), Some(&Value::from(0.5)));

    // Import a foreign backup that tries to set every device-local key: local values win.
    settings.try_save().unwrap();
    let foreign_settings = r#"{
        "Volume": 0.9,
        "AudioDevice": "evil",
        "GpuPreference": "igpu",
        "DisplayBackend": "wayland",
        "DirectVolumeBridge": "virtual-sink",
        "MiniX": 1, "MiniY": 2,
        "MinimizeToTray": false,
        "EnableTray": true,
        "ShowTitlebar": true,
        "WatchFolders": true,
        "DiscogsToken": "evil-discogs",
        "TheaudiodbKey": "evil-tadb",
        "FanartKey": "evil-fanart",
        "LibraryFolders": ["/foreign/Music"],
        "AndroidSafTrees": ["content://tree/evil"],
        "AndroidUseMediaStore": true,
        "AndroidUsbBitPerfect": true,
        "AndroidUsbDsdMode": "pcm",
        "AndroidUsbWarmupMs": 999,
        "AndroidUsbKeepAlive": true,
        "AndroidBackupSourceRoots": ["/foreign"]
    }"#;
    let report = import_bundle(
        BackupBundle {
            settings_json: Some(foreign_settings.to_owned()),
            ..Default::default()
        },
        &[],
        &opts(),
    );
    assert!(report.settings_imported);
    let s = AppSettings::load();
    assert_eq!(s.volume, 0.9, "the portable value is imported");
    assert_eq!(s.audio_device, "hw:local");
    assert_eq!(s.gpu_preference, GpuPreference::Dgpu);
    assert_eq!(s.display_backend, DisplayBackend::X11);
    assert_eq!(s.direct_volume_bridge, DirectVolumeBridge::HardwareOnly);
    assert_eq!((s.mini_x, s.mini_y), (Some(11), Some(12)));
    assert_eq!(s.minimize_to_tray, Some(true));
    assert!(!s.enable_tray && !s.show_titlebar && !s.watch_folders);
    assert_eq!(s.discogs_token, "secret-discogs");
    assert_eq!(s.theaudiodb_key, "secret-tadb");
    assert_eq!(s.fanart_key, "secret-fanart");
    assert_eq!(s.library_folders, vec!["/home/user/Music".to_owned()]);
    assert_eq!(
        s.extra.get("AndroidSafTrees"),
        Some(&Value::Array(vec![Value::String(
            "content://tree/local".to_owned()
        )]))
    );
    assert_eq!(s.extra.get("AndroidUsbDsdMode"), Some(&Value::from("dop")));
    // Decision 5: the backup's source roots are appended to the local remap list (the one
    // device-local exception) while every other device-local value stays local.
    assert_eq!(
        s.extra.get("AndroidBackupSourceRoots"),
        Some(&Value::from(vec!["/old", "/foreign/Music", "/foreign"]))
    );
}

#[test]
fn corrupt_cover_is_dropped_and_counted() {
    let _env = TestEnv::new("backup-corrupt-cover");
    let bundle = BackupBundle {
        collections_json: Some(
            r#"{"liked":[],"playlists":[{"id":1,"name":"P","coverArt":"covers/c_0123456789abcdef01234567.png","trackIds":[]}]}"#
                .to_owned(),
        ),
        playlist_covers: vec![BackupCoverFile {
            name: "c_0123456789abcdef01234567.png".to_owned(),
            bytes: b"not an image".to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert_eq!(report.covers_rejected, 1);
    assert_eq!(report.covers_restored, 0);
    assert!(CollectionsStore::load().playlists[0].cover_art.is_none());
}

#[test]
fn settings_stats_and_listens_only_backups_import_and_inspect_agrees() {
    let _env = TestEnv::new("backup-partial");
    let cases = [
        (
            BackupBundle {
                settings_json: Some(r#"{"Volume":0.8}"#.to_owned()),
                ..Default::default()
            },
            true,
            false,
            0,
        ),
        (
            BackupBundle {
                stats_json: Some(r#"{"Tracks":{"/x.flac":{"Count":1,"Last":1}}}"#.to_owned()),
                ..Default::default()
            },
            false,
            true,
            0,
        ),
        (
            BackupBundle {
                listen_files: vec![BackupListenFile {
                    name: "2026.jsonl".to_owned(),
                    bytes: b"{\"Ts\":1780000000000,\"Title\":\"Only\",\"Artist\":\"A\"}\n".to_vec(),
                }],
                ..Default::default()
            },
            false,
            false,
            1,
        ),
    ];
    for (bundle, has_settings, has_stats, listens) in cases {
        let zip = zip_of(&bundle);
        let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip.clone()))
            .expect("inspect partial archive");
        assert_eq!(summary.has_settings, has_settings);
        assert_eq!(summary.has_stats, has_stats);
        assert_eq!(summary.listen_files, listens);
        assert!(!summary.has_collections);
        let read = read_zip(zip);
        let report = import_bundle(read, &[], &opts());
        assert_eq!(report.settings_imported, has_settings);
        assert_eq!(report.stats_imported, has_stats);
        assert_eq!(report.listens_in_backup, listens);
        assert_eq!(report.listens_added, listens);
        assert!(!report.collections_imported);
    }
}

#[test]
fn corrupt_settings_are_skipped_and_reported() {
    let _env = TestEnv::new("backup-bad-settings");
    let bundle = BackupBundle {
        collections_json: Some(r#"{"liked":["keep"]}"#.to_owned()),
        settings_json: Some("{not json".to_owned()),
        ..Default::default()
    };
    let report = import_bundle(bundle, &[], &opts());
    assert!(report.collections_imported);
    assert!(!report.settings_imported);
    assert!(report.settings_skipped);
    assert_eq!(CollectionsStore::load().liked, vec!["keep".to_owned()]);
    assert_eq!(AppSettings::load().volume, 0.5);
}

#[test]
fn replace_import_creates_default_smart_playlists_when_absent() {
    let _env = TestEnv::new("backup-default-smart");
    CollectionsStore::try_save(&CollectionsData {
        smart: None,
        ..Default::default()
    })
    .unwrap();
    import_bundle(
        bundle_with_collections(r#"{"liked":[],"playlists":[],"smart":null}"#),
        &[],
        &replace_opts(),
    );
    let smart = CollectionsStore::load().smart.expect("defaults created");
    assert_eq!(smart.len(), SmartPlaylists::examples().len());
    assert!(smart.iter().any(|playlist| playlist.name == "On Repeat"));
}

#[test]
fn smart_playlist_merge_keeps_local_unknown_keys() {
    let _env = TestEnv::new("backup-smart-extra");
    let mut extra = serde_json::Map::new();
    extra.insert("Pinned".to_owned(), Value::Bool(true));
    CollectionsStore::try_save(&CollectionsData {
        smart: Some(vec![SmartPlaylistData {
            id: 5,
            name: "On Repeat".to_owned(),
            sort: "plays_desc".to_owned(),
            extra,
            ..Default::default()
        }]),
        ..Default::default()
    })
    .unwrap();
    let bundle = bundle_with_collections(
        r#"{"liked":[],"playlists":[],"smart":[{"id":5,"name":"on repeat","matchAll":true,"rules":[],"sort":"title","limit":10,"Incoming":1}]}"#,
    );
    import_bundle(bundle, &[], &opts());
    let col = CollectionsStore::load();
    let playlist = col.smart.unwrap().into_iter().find(|p| p.id == 5).unwrap();
    assert_eq!(playlist.sort, "title");
    assert_eq!(playlist.extra.get("Pinned"), Some(&Value::Bool(true)));
    assert_eq!(playlist.extra.get("Incoming"), Some(&Value::from(1)));
}

// ---------------------------------------------------------------------------------------------
// Remap details (case-only IDs, source-root window)
// ---------------------------------------------------------------------------------------------

#[test]
fn case_only_remap_rewrites_to_the_local_spelling() {
    let albums = vec![mk_album(
        "A",
        vec![mk_track(
            "/Music/Album/Song.flac",
            "/Music/Album/Song.flac",
            "A",
        )],
    )];
    let mapper = TrackPathMapper::from_albums(&albums, &[]);
    let mut collections = CollectionsData {
        liked: vec![
            "/music/album/song.FLAC".to_owned(),
            "/Music/Album/Song.flac".to_owned(),
        ],
        playlists: vec![PlaylistData {
            id: 1,
            name: "P".to_owned(),
            track_ids: vec!["/MUSIC/ALBUM/SONG.FLAC".to_owned()],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(remap_stored_collections(&mut collections, &mapper), 2);
    assert_eq!(collections.liked, vec!["/Music/Album/Song.flac".to_owned()]);
    assert_eq!(
        collections.playlists[0].track_ids,
        vec!["/Music/Album/Song.flac".to_owned()]
    );
    let mut stats = PlayStats::default();
    stats.record_at("/MUSIC/ALBUM/SONG.FLAC", 1);
    assert_eq!(remap_stored_stats(&mut stats, &mapper), 1);
    assert!(stats.tracks.contains_key("/Music/Album/Song.flac"));
}

#[test]
fn source_roots_are_capped_at_32_keeping_the_newest() {
    let mut settings = AppSettings::default();
    let roots: Vec<String> = (0..32).map(|i| format!("/old/{i}")).collect();
    append_backup_source_roots(&mut settings, &roots);
    assert_eq!(saved_backup_source_roots(&settings).len(), 32);
    append_backup_source_roots(&mut settings, &["/new".to_owned(), "/new".to_owned()]);
    let saved = saved_backup_source_roots(&settings);
    assert_eq!(saved.len(), 32);
    assert_eq!(saved[0], "/old/1");
    assert_eq!(saved[31], "/new");
}

// ---------------------------------------------------------------------------------------------
// Listening history and the full ZIP round trip
// ---------------------------------------------------------------------------------------------

#[test]
fn listens_round_trip_through_zip_and_import_in_replace_and_merge_mode() {
    let _env = TestEnv::new("backup-listens-round-trip");
    let mut store = ListenStore::new();
    let report = store.merge(vec![listen(1_780_000_000_000, "Song One")]);
    store
        .save_years(&ListenStore::dir(), &report.years)
        .unwrap();
    let bundle = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &AppSettings::default(),
        &store,
    )
    .unwrap();
    assert_eq!(bundle.listen_files.len(), 1);
    assert!(bundle.listen_files[0].name.ends_with(".jsonl"));
    let zip = zip_of(&bundle);
    let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip.clone())).unwrap();
    assert_eq!(summary.listen_files, 1);
    let read = read_zip(zip);
    let replace = import_bundle(read, &[], &replace_opts());
    assert_eq!((replace.listens_in_backup, replace.listens_added), (1, 1));
    let loaded = ListenStore::load();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.iter().next().unwrap().title, "Song One");
    // Merging the same backup again is idempotent.
    let read = read_zip(zip_of(&bundle));
    let merge = import_bundle(read, &[], &opts());
    assert_eq!((merge.listens_in_backup, merge.listens_added), (1, 0));
    assert_eq!(ListenStore::load().len(), 1);
}

#[test]
fn listens_are_remapped_with_the_same_mapper_as_collections() {
    let _env = TestEnv::new("backup-listens-remap");
    let albums = vec![mk_album(
        "Album",
        vec![mk_track(
            "/storage/0/Music/Artist/Album/01.flac",
            "/storage/0/Music/Artist/Album/01.flac",
            "Album",
        )],
    )];
    let bundle = BackupBundle {
        settings_json: Some(r#"{"LibraryFolders":["/home/okarin/Music"]}"#.to_owned()),
        listen_files: vec![BackupListenFile {
            name: "2026.jsonl".to_owned(),
            bytes: br#"{"Ts":1780000000000,"Title":"Song","Artist":"Artist","Id":"/home/okarin/Music/Artist/Album/01.flac"}
"#
            .to_vec(),
        }],
        ..Default::default()
    };
    let report = import_bundle(bundle, &albums, &replace_opts());
    assert_eq!(report.tracks_remapped, 1);
    assert_eq!(report.listens_added, 1);
    let loaded = ListenStore::load();
    let stored = loaded.iter().next().unwrap();
    assert_eq!(
        stored.id.as_deref(),
        Some("/storage/0/Music/Artist/Album/01.flac")
    );
}

#[test]
fn android_fixture_backup_imports() {
    let _env = TestEnv::new("backup-android-fixture");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/android-1.0.1/exports/backup.zip");
    let bundle = read_backup_zip(std::fs::File::open(path).unwrap()).unwrap();
    let report = import_bundle(bundle, &[], &replace_opts());
    assert!(report.collections_imported);
    assert!(report.stats_imported);
    assert!(report.settings_imported);
    assert!(!report.settings_skipped);
    assert_eq!(report.covers_restored, 2);
    assert_eq!(report.covers_rejected, 0);
    assert_eq!(report.listens_in_backup, 57);
    assert_eq!(report.listens_added, 57);
    let collections = CollectionsStore::load();
    assert_eq!(collections.liked.len(), 5);
    assert_eq!(collections.playlists.len(), 2);
    for playlist in &collections.playlists {
        let url = playlist.cover_art.as_deref().expect("cover restored");
        assert!(local_cover_path(url).is_file());
    }
    let settings = AppSettings::load();
    assert_eq!(settings.audio_device, AppSettings::default().audio_device);
    assert_eq!(
        settings.library_folders,
        AppSettings::default().library_folders
    );
    assert!(
        settings.extra.get(KEY_SAF_TREES).is_none(),
        "device-local Android keys are ignored on import"
    );
    assert!(
        settings.peq_profiles.is_empty(),
        "ADR 0001 C1 drops Android-shaped PEQ profiles"
    );
    assert_eq!(settings.peq_profile, PeqProfile::flat());
    assert_eq!(ListenStore::load().len(), 57);
}

#[test]
fn full_export_writes_all_four_parts() {
    let _env = TestEnv::new("backup-full-export");
    let mut store = ListenStore::new();
    let report = store.merge(vec![listen(1_770_000_000_000, "History")]);
    store
        .save_years(&ListenStore::dir(), &report.years)
        .unwrap();
    let bundle = export_backup_bundle(
        &CollectionsData::default(),
        &PlayStats::default(),
        &AppSettings::default(),
        &store,
    )
    .unwrap();
    assert!(bundle.collections_json.is_some());
    assert!(bundle.stats_json.is_some());
    assert!(bundle.settings_json.is_some());
    assert_eq!(bundle.listen_files.len(), 1);
    let zip = zip_of(&bundle);
    let summary = crate::playlist_io::inspect_backup_zip(Cursor::new(zip)).unwrap();
    assert!(summary.has_collections && summary.has_stats && summary.has_settings);
    assert_eq!(summary.listen_files, 1);
}

/// `native_pl_*` covers are valid backup names and stay untouched by the export renamer.
#[test]
fn export_keeps_legacy_android_cover_names() {
    let _env = TestEnv::new("backup-legacy-export-name");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let name = "native_pl_mix.png".to_owned();
    let path = CoverPaths::cover_dir().join(&name);
    write_png(&path, [1, 2, 3]);
    let playlist = PlaylistData {
        id: 1,
        name: "Legacy".to_owned(),
        cover_art: Some(CoverPaths::to_file_url(&path)),
        ..Default::default()
    };
    let bundle = export_playlist_backup_bundle(&playlist).unwrap();
    assert_eq!(bundle.playlist_covers[0].name, name);
}

#[test]
fn export_enforces_the_json_size_limits() {
    let big = "x".repeat(crate::playlist_io::MAX_BACKUP_JSON_BYTES);
    let collections = CollectionsData {
        liked: vec![big.clone()],
        ..Default::default()
    };
    assert!(matches!(
        export_backup_bundle(
            &collections,
            &PlayStats::default(),
            &AppSettings::default(),
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-collections.json",
            ..
        })
    ));
    let mut stats = PlayStats::default();
    stats
        .extra
        .insert("Future".to_owned(), Value::String(big.clone()));
    assert!(matches!(
        export_backup_bundle(
            &CollectionsData::default(),
            &stats,
            &AppSettings::default(),
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-stats.json",
            ..
        })
    ));
    let mut settings = AppSettings::default();
    settings
        .extra
        .insert("Future".to_owned(), Value::String(big));
    assert!(matches!(
        export_backup_bundle(
            &CollectionsData::default(),
            &PlayStats::default(),
            &settings,
            &ListenStore::new(),
        ),
        Err(BackupError::TooLarge {
            what: "native-settings.json",
            ..
        })
    ));
}

#[test]
fn replace_gc_protects_pinned_playlist_covers() {
    let _env = TestEnv::new("backup-gc-pinned");
    let pinned = save_cover_bytes(&crate::test_util::solid_png(32, 32, [10, 20, 30])).unwrap();
    let unpinned = save_cover_bytes(&crate::test_util::solid_png(32, 32, [200, 10, 30])).unwrap();
    let pinned_set = HashSet::from([pinned.clone()]);
    gc_after_import(true, &[], &CollectionsData::default(), &pinned_set);
    assert!(
        pinned.exists(),
        "a pinned playlist cover survives the sweep"
    );
    assert!(
        !unpinned.exists(),
        "an unreferenced, unpinned playlist cover is swept"
    );
}

#[test]
fn write_covers_pins_written_and_existing_paths() {
    let _env = TestEnv::new("backup-pins");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let existing = CoverPaths::cover_dir().join("c_222222222222222222222222.png");
    fs::write(&existing, b"existing").unwrap();
    let cover_name = "c_0123456789abcdef01234567.png";
    let bundle = BackupBundle {
        collections_json: Some(format!(
            r#"{{"playlists":[{{"id":1,"name":"P","coverArt":"covers/{cover_name}","trackIds":[]}}]}}"#
        )),
        playlist_covers: vec![BackupCoverFile {
            name: cover_name.to_owned(),
            bytes: crate::test_util::solid_png(32, 32, [1, 2, 3]),
        }],
        ..Default::default()
    };
    let live = std::sync::Mutex::new(HashSet::from([existing.clone()]));
    let pending = std::sync::Mutex::new(HashSet::new());
    let mut prepared = prepare_backup_import(bundle, &[], &opts()).unwrap();
    assert_eq!(
        prepared.write_covers(Some(&live), Some(&pending)).unwrap(),
        1
    );
    let written = CoverPaths::cover_dir().join(cover_name);
    assert!(prepared.pinned_paths().contains(&existing));
    assert!(prepared.pinned_paths().contains(&written));
    assert!(live.lock().unwrap().contains(&written));
    assert!(pending.lock().unwrap().contains(&written));
}

#[test]
fn export_zip_file_helpers_write_readable_archives() {
    let env = TestEnv::new("backup-file-helpers");
    let dest = env.root.join("backup.zip");
    let collections = CollectionsData {
        liked: vec!["/m/01.flac".to_owned()],
        ..Default::default()
    };
    let covers = export_backup_zip_file(
        &dest,
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .unwrap();
    assert_eq!(covers, 0);
    let bundle = read_backup_zip(std::fs::File::open(&dest).unwrap()).unwrap();
    assert!(bundle.collections_json.is_some());

    let single_dest = env.root.join("single.zip");
    let playlist = PlaylistData {
        id: 7,
        name: "One".to_owned(),
        ..Default::default()
    };
    export_playlist_zip_file(&single_dest, &playlist).unwrap();
    let single = read_backup_zip(std::fs::File::open(&single_dest).unwrap()).unwrap();
    let parsed: CollectionsData =
        serde_json::from_str(single.collections_json.as_deref().unwrap()).unwrap();
    assert_eq!(parsed.playlists[0].id, 7);
    assert!(single.stats_json.is_none() && single.settings_json.is_none());
}

#[test]
fn export_drops_a_corrupt_playlist_cover() {
    let _env = TestEnv::new("backup-export-bad-cover");
    fs::create_dir_all(CoverPaths::cover_dir()).unwrap();
    let name = "c_0123456789abcdef01234567.png";
    let path = CoverPaths::cover_dir().join(name);
    fs::write(&path, b"not an image").unwrap();
    let collections = CollectionsData {
        playlists: vec![PlaylistData {
            id: 1,
            name: "Bad".to_owned(),
            cover_art: Some(CoverPaths::to_file_url(&path)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let bundle = export_backup_bundle(
        &collections,
        &PlayStats::default(),
        &AppSettings::default(),
        &ListenStore::new(),
    )
    .unwrap();
    assert!(bundle.playlist_covers.is_empty());
    let parsed: CollectionsData =
        serde_json::from_str(bundle.collections_json.as_deref().unwrap()).unwrap();
    assert!(parsed.playlists[0].cover_art.is_none());
}
