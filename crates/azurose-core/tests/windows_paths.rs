//! End-to-end tests for WP8.4 (Windows paths, `\\?\` long paths, case-insensitive Track IDs,
//! and restoring a Linux 1.0.0 backup ZIP onto a local/Windows library).
//!
//! Runs on both Linux and Windows CI; on `windows-latest`, exercises real NTFS drive paths,
//! `> 260`-character extended-length paths, and restoring Linux backups (both the frozen
//! `desktop-1.0.0/exports/backup.zip` and a full collections + stats + settings + listens ZIP)
//! onto freshly scanned Windows `C:\...` track IDs.

use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use azurose_core::listens::{Listen, ListenStore};
use azurose_core::paths::{CoverPaths, canonicalize_clean, os_fs_path};
use azurose_core::scanner::{
    DirectoryWalker, Gone, PrunePolicy, ScanOptions, Scanner, TrackSource,
};
use azurose_core::{
    Album, AppSettings, BackupBundle, BackupImportOptions, BackupListenFile, CollectionsData,
    CollectionsStore, LibraryStore, LyricsLoader, PlayStats, TagEdit, TagWriter, Track,
    TrackPathMapper, export_m3u8_file, import_backup_bundle, import_m3u_file,
    prepare_backup_import, read_backup_zip, remap_stored_collections, remap_stored_listens,
    remap_stored_stats, saved_backup_source_roots, write_backup_zip,
};

static APP_DIR_LOCK: Mutex<()> = Mutex::new(());
static SEQ: AtomicU64 = AtomicU64::new(0);

struct ScratchEnv {
    _lock: MutexGuard<'static, ()>,
    root: PathBuf,
    app_dir: PathBuf,
    music_dir: PathBuf,
}

impl ScratchEnv {
    fn new(tag: &str) -> Self {
        let lock = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let raw_root = std::env::temp_dir().join(format!(
            "azurose-wp84-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&raw_root);
        fs::create_dir_all(&raw_root).expect("create scratch root");
        let root = canonicalize_clean(&raw_root).unwrap_or(raw_root);
        let app_dir = root.join("app");
        let music_dir = root.join("Music");
        fs::create_dir_all(&app_dir).expect("create app_dir");
        fs::create_dir_all(&music_dir).expect("create music_dir");
        CoverPaths::set_app_dir(app_dir.clone());
        Self {
            _lock: lock,
            root,
            app_dir,
            music_dir,
        }
    }
}

impl Drop for ScratchEnv {
    fn drop(&mut self) {
        // Long directories on Windows require `os_fs_path` when cleaning up recursively.
        fn remove_tree(dir: &Path) {
            let fs_dir = os_fs_path(dir);
            if let Ok(entries) = fs::read_dir(fs_dir.as_ref()) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if entry.file_type().is_ok_and(|t| t.is_dir()) {
                        remove_tree(&path);
                    } else {
                        let _ = fs::remove_file(os_fs_path(&path).as_ref());
                    }
                }
            }
            let _ = fs::remove_dir(fs_dir.as_ref());
        }
        remove_tree(&self.root);
    }
}

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/desktop-1.0.0")
        .join(rel)
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(os_fs_path(dst).as_ref()).expect("create dst dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir_recursive(&src_path, &dst_path);
        } else {
            fs::copy(&src_path, os_fs_path(&dst_path).as_ref()).expect("copy fixture audio");
        }
    }
}

fn read_desktop_backup_zip() -> BackupBundle {
    let bytes = fs::read(fixture("exports/backup.zip")).expect("read desktop backup.zip");
    read_backup_zip(Cursor::new(bytes)).expect("parse desktop backup.zip")
}

/// Builds a full Linux backup ZIP (collections + stats + settings + listens + fixture covers)
/// referencing the 3 real audio files present in `contracts/fixtures/desktop-1.0.0/audio/`, then
/// round-trips it through `write_backup_zip` / `read_backup_zip` to test the real ZIP path.
fn full_linux_backup_zip_for_present_fixtures() -> BackupBundle {
    let fixture_zip = read_desktop_backup_zip();
    let linux_tracks = [
        "/home/user/Music/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus",
        "/home/user/Music/Sine Wave Collective/Square Roots/01 - Root Note.mp3",
        "/home/user/Music/Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac",
    ];
    let cover_name = fixture_zip
        .playlist_covers
        .first()
        .map(|c| format!("covers/{}", c.name));
    let bundle = BackupBundle {
        collections_json: Some(
            serde_json::json!({
                "liked": [linux_tracks[0], linux_tracks[2]],
                "playlists": [{
                    "id": 1,
                    "name": "Linux Mix",
                    "coverArt": cover_name,
                    "trackIds": linux_tracks,
                }],
            })
            .to_string(),
        ),
        stats_json: Some(
            serde_json::json!({
                "Tracks": {
                    linux_tracks[0]: { "Count": 4, "Last": 1780000001000i64 },
                    linux_tracks[1]: { "Count": 7, "Last": 1780000002000i64 },
                    linux_tracks[2]: { "Count": 12, "Last": 1780000003000i64 },
                }
            })
            .to_string(),
        ),
        settings_json: Some(
            serde_json::json!({
                "LibraryFolders": ["/home/user/Music"],
                "AudioDevice": "hw:0,0",
                "GpuPreference": "dgpu",
                "CrossfadeSeconds": 4,
            })
            .to_string(),
        ),
        listen_files: vec![BackupListenFile {
            name: "2026.jsonl".to_owned(),
            bytes: format!(
                "{{\"Ts\":1780000003000,\"Title\":\"A440 Sine\",\"Artist\":\"Synthetic Ensemble\",\"Id\":\"{}\"}}\n",
                linux_tracks[2]
            )
            .into_bytes(),
        }],
        playlist_covers: fixture_zip.playlist_covers,
    };
    let zip_bytes = write_backup_zip(Cursor::new(Vec::new()), &bundle)
        .expect("write full Linux backup zip")
        .into_inner();
    read_backup_zip(Cursor::new(zip_bytes)).expect("read back full Linux backup zip")
}

/// Minimal valid 1×1 PNG (67 bytes) for folder-cover and `TagWriter` long-path tests.
fn tiny_png() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([0x33, 0x66, 0xCC, 0xFF]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("encode png");
    out.into_inner()
}

#[test]
fn frozen_desktop_backup_zip_remaps_all_present_fixture_tracks() {
    let env = ScratchEnv::new("frozen-zip-restore");
    copy_dir_recursive(&fixture("audio"), &env.music_dir);

    let scan = Scanner::scan(
        std::slice::from_ref(&env.music_dir),
        ScanOptions {
            force: true,
            prune: PrunePolicy::Safe,
            ..ScanOptions::default()
        },
        None,
        None,
    )
    .expect("scan local fixture audio");
    assert_eq!(scan.added_tracks, 3);

    let albums = LibraryStore::load().expect("load library");
    let local_ids: HashSet<String> = albums
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    assert_eq!(local_ids.len(), 3);
    for id in &local_ids {
        assert!(
            !id.starts_with(r"\\?\"),
            "scanned Track.id must never carry a \\\\?\\ prefix (ADR 0002): {id}"
        );
    }

    // The frozen desktop-1.0.0 `backup.zip` has 8 tracks in `native-collections.json` (3 present
    // in `audio/` + 5 absent) and 2 playlist covers.
    let bundle = read_desktop_backup_zip();
    let report = import_backup_bundle(
        bundle,
        &albums,
        &BackupImportOptions {
            replace: true,
            source_root_override: Some("/home/user/Music".to_owned()),
        },
    )
    .expect("import frozen desktop backup.zip");
    assert_eq!(report.tracks_remapped, 3, "{report:?}");
    assert_eq!(report.tracks_unmatched, 5, "{report:?}");
    assert_eq!(report.covers_restored, 2, "{report:?}");

    let collections = CollectionsStore::load();
    let matched_in_collections: HashSet<&String> = collections
        .liked
        .iter()
        .chain(collections.playlists.iter().flat_map(|p| &p.track_ids))
        .filter(|id| local_ids.contains(*id))
        .collect();
    assert_eq!(matched_in_collections.len(), 3);
}

#[test]
fn full_linux_backup_zip_restores_onto_scanned_local_library() {
    let env = ScratchEnv::new("restore-after-scan");
    copy_dir_recursive(&fixture("audio"), &env.music_dir);

    let scan = Scanner::scan(
        std::slice::from_ref(&env.music_dir),
        ScanOptions {
            force: true,
            prune: PrunePolicy::Safe,
            ..ScanOptions::default()
        },
        None,
        None,
    )
    .expect("scan local fixture audio");
    assert_eq!(scan.added_tracks, 3);

    let albums = LibraryStore::load().expect("load library");
    let local_ids: HashSet<String> = albums
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    assert_eq!(local_ids.len(), 3);

    // Save local Windows-style device-local settings before restoring the Linux backup.
    let local_settings = AppSettings {
        audio_device: "wasapi-exclusive/usb-dac".to_owned(),
        library_folders: vec![env.music_dir.to_string_lossy().into_owned()],
        ..AppSettings::default()
    };
    local_settings.try_save().expect("save local settings");

    let bundle = full_linux_backup_zip_for_present_fixtures();
    let report = import_backup_bundle(
        bundle,
        &albums,
        &BackupImportOptions {
            replace: true,
            source_root_override: None,
        },
    )
    .expect("import full Linux backup zip");

    assert_eq!(report.tracks_remapped, 3, "{report:?}");
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    assert_eq!(report.listens_added, 1, "{report:?}");
    assert!(report.covers_restored >= 1, "{report:?}");

    let collections = CollectionsStore::load();
    assert_eq!(collections.liked.len(), 2);
    for id in &collections.liked {
        assert!(local_ids.contains(id), "liked track ID not remapped: {id}");
    }
    assert_eq!(collections.playlists.len(), 1);
    for id in &collections.playlists[0].track_ids {
        assert!(
            local_ids.contains(id),
            "playlist track ID not remapped: {id}"
        );
    }

    let stats = PlayStats::load();
    assert_eq!(stats.tracks.len(), 3);
    for id in stats.tracks.keys() {
        assert!(local_ids.contains(id), "stat track ID not remapped: {id}");
    }

    let listens = ListenStore::load();
    let listen = listens.iter().next().expect("restored listen");
    assert!(
        listen
            .id
            .as_ref()
            .is_some_and(|id| local_ids.contains(id)),
        "listen ID not remapped: {:?}",
        listen.id
    );

    // Portable settings import, while device-local settings stay untouched.
    let reloaded = AppSettings::load();
    assert_eq!(reloaded.crossfade_seconds, 4);
    assert_eq!(reloaded.audio_device, "wasapi-exclusive/usb-dac");
    assert_eq!(
        reloaded.library_folders,
        vec![env.music_dir.to_string_lossy().into_owned()]
    );
}

#[test]
fn full_linux_backup_zip_restores_before_scan_and_remaps_after_scan() {
    let env = ScratchEnv::new("restore-before-scan");
    let bundle = full_linux_backup_zip_for_present_fixtures();

    // Import into an empty library first (common when setting up a new Windows PC before adding
    // the music folder).
    let report = import_backup_bundle(
        bundle,
        &[],
        &BackupImportOptions {
            replace: true,
            source_root_override: None,
        },
    )
    .expect("import before scan");
    assert_eq!(report.tracks_unmatched, 3);

    // Now populate and scan the local music folder.
    copy_dir_recursive(&fixture("audio"), &env.music_dir);
    Scanner::scan(
        std::slice::from_ref(&env.music_dir),
        ScanOptions {
            force: true,
            prune: PrunePolicy::Safe,
            ..ScanOptions::default()
        },
        None,
        None,
    )
    .expect("scan local fixture audio");

    let albums = LibraryStore::load().expect("load library");
    let local_ids: HashSet<String> = albums
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    let settings = AppSettings::load();
    let saved_roots = saved_backup_source_roots(&settings);
    assert!(
        saved_roots.iter().any(|r| r == "/home/user/Music"),
        "expected Linux LibraryFolders saved as backup source root: {saved_roots:?}"
    );
    let mapper = TrackPathMapper::from_albums(&albums, &saved_roots);

    let mut collections = CollectionsStore::load();
    let col_remapped = remap_stored_collections(&mut collections, &mapper);
    assert_eq!(col_remapped, 5); // 2 liked + 3 playlist tracks
    for id in collections
        .liked
        .iter()
        .chain(collections.playlists.iter().flat_map(|p| &p.track_ids))
    {
        assert!(
            local_ids.contains(id),
            "post-scan collection ID still unmapped: {id}"
        );
    }

    let mut stats = PlayStats::load();
    let stats_remapped = remap_stored_stats(&mut stats, &mapper);
    assert_eq!(stats_remapped, 3);
    for id in stats.tracks.keys() {
        assert!(
            local_ids.contains(id),
            "post-scan stat ID still unmapped: {id}"
        );
    }

    let mut listens: Vec<Listen> = ListenStore::load().iter().cloned().collect();
    let listens_remapped = remap_stored_listens(&mut listens, &mapper);
    assert_eq!(listens_remapped, 1);
    assert!(
        listens[0]
            .id
            .as_ref()
            .is_some_and(|id| local_ids.contains(id)),
        "post-scan listen ID still unmapped: {:?}",
        listens[0].id
    );
}

#[test]
fn linux_backup_remaps_to_synthetic_windows_drive_paths() {
    let _env = ScratchEnv::new("synthetic-win-remap");
    let win_ids = [
        r"C:\Users\Okarin\Music\Noise Lab\Opus Sampler\01 - Quiet Carrier.opus",
        r"C:\Users\Okarin\Music\Sine Wave Collective\Square Roots\01 - Root Note.mp3",
        r"C:\Users\Okarin\Music\Synthetic Ensemble\Test Tones Vol. 1\01 - A440 Sine.flac",
    ];
    let target = vec![Album {
        name: "Fixtures".to_owned(),
        artist: "Various".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2026,
        added_at: 0,
        tracks: win_ids
            .iter()
            .map(|id| Track {
                id: (*id).to_owned(),
                file_path: (*id).to_owned(),
                ..Default::default()
            })
            .collect(),
    }];

    let bundle = full_linux_backup_zip_for_present_fixtures();
    let mut prepared = prepare_backup_import(
        bundle,
        &target,
        &BackupImportOptions {
            replace: true,
            source_root_override: None,
        },
    )
    .expect("prepare Windows import");
    let mut col = CollectionsData::default();
    prepared.apply_collections(&mut col);
    let mut stats = PlayStats::default();
    prepared.apply_stats(&mut stats);
    let report = prepared.report(&col, &stats);

    assert_eq!(report.tracks_remapped, 3, "{report:?}");
    assert_eq!(report.tracks_unmatched, 0, "{report:?}");
    let win_set: HashSet<&str> = win_ids.into_iter().collect();
    for id in col
        .liked
        .iter()
        .chain(col.playlists.iter().flat_map(|p| &p.track_ids))
        .chain(stats.tracks.keys())
    {
        assert!(
            win_set.contains(id.as_str()),
            "expected canonical Windows Track ID, got: {id}"
        );
    }
}

#[test]
fn long_path_over_260_chars_scans_covers_reads_writes_tags_lyrics_and_m3u() {
    let env = ScratchEnv::new("long-path");
    // Build a nested path well past Windows MAX_PATH (260 chars).
    let mut deep_dir = env.music_dir.clone();
    for i in 0..8 {
        deep_dir = deep_dir.join(format!("NestedLongAudioDirectorySegment_{i:02}_0123456789"));
    }
    fs::create_dir_all(os_fs_path(&deep_dir).as_ref()).expect("create deep directory");

    let src_flac = fixture("audio/Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac");
    let dst_flac = deep_dir.join("01 - A440 Sine Long Path Track.flac");
    assert!(
        dst_flac.to_string_lossy().len() > 275,
        "test path must exceed Windows MAX_PATH (260): {}",
        dst_flac.display()
    );
    fs::copy(&src_flac, os_fs_path(&dst_flac).as_ref()).expect("copy flac to deep path");

    // Place a folder cover next to the track so `folder_image_files` + `cover_extract` are also
    // exercised on >260-char paths.
    let cover_png = deep_dir.join("cover.png");
    fs::write(os_fs_path(&cover_png).as_ref(), tiny_png()).expect("write deep cover.png");

    // Also test scanning when the root is passed with a `\\?\` / lowercase-drive prefix on Windows.
    let scan_input = {
        #[cfg(windows)]
        {
            let raw = env.music_dir.to_string_lossy();
            let b = raw.as_bytes();
            if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
                let lower_drive = (b[0] as char).to_ascii_lowercase();
                PathBuf::from(format!(r"\\?\{lower_drive}{}", &raw[1..]))
            } else {
                env.music_dir.clone()
            }
        }
        #[cfg(not(windows))]
        {
            env.music_dir.clone()
        }
    };

    let scan = Scanner::scan(
        std::slice::from_ref(&scan_input),
        ScanOptions {
            force: true,
            prune: PrunePolicy::Safe,
            ..ScanOptions::default()
        },
        None,
        None,
    )
    .expect("scan long-path directory");
    assert_eq!(
        scan.added_tracks, 1,
        "expected 1 track under >260-char path: {scan:?}"
    );

    let albums = LibraryStore::load().expect("load library");
    let album = albums.first().expect("scanned album");
    assert!(
        album.cover_thumb_path.is_some(),
        "expected folder cover extracted from >260-char path"
    );
    let track = album.tracks.first().expect("scanned track");
    assert!(
        track.id.len() > 260,
        "expected >260-char Track.id, got len {}",
        track.id.len()
    );
    assert!(
        !track.id.starts_with(r"\\?\"),
        "long Track.id must still omit \\\\?\\ prefix (ADR 0002): {}",
        track.id
    );
    #[cfg(windows)]
    {
        let b = track.id.as_bytes();
        assert!(
            b.len() >= 2 && b[0].is_ascii_uppercase() && b[1] == b':',
            "Windows Track.id must have canonical uppercase drive letter: {}",
            track.id
        );
    }

    // DirectoryWalker operations must succeed on the unprefixed long Track.id.
    let walker = DirectoryWalker::new(vec![env.music_dir.clone()]);
    assert!(walker.open(&track.id).is_some(), "open long-path track");
    assert_eq!(walker.confirm_gone(&track.id), Gone::Present);
    assert!(walker.stamp(&track.id).is_some(), "stamp long-path track");

    // Sidecar .lrc write + read must succeed on >260-char paths.
    let track_path = Path::new(&track.id);
    LyricsLoader::write_lrc(track_path, "[00:01.00] Deep Path Lyric\n")
        .expect("write sidecar lrc at long path");
    let doc = LyricsLoader::load(track_path).expect("load sidecar lrc at long path");
    assert_eq!(doc.source, "LRC");
    assert_eq!(doc.lines.len(), 1);
    assert_eq!(doc.lines[0].text, "Deep Path Lyric");

    // TagWriter::write (including cover_image from >260-char path) must succeed.
    TagWriter::write(
        track_path,
        &TagEdit {
            title: Some("Long Path Edited Title".to_owned()),
            cover_image: Some(cover_png.clone()),
            ..TagEdit::default()
        },
    )
    .expect("write tag + cover to long-path flac");
    let (title, _, _, _) = LyricsLoader::probe_track_metadata(track_path);
    assert_eq!(title, "Long Path Edited Title");

    // M3U8 export + import on >260-char path must succeed.
    let m3u_path = deep_dir.join("long-playlist.m3u8");
    export_m3u8_file(&m3u_path, "Long Path Playlist", std::slice::from_ref(track))
        .expect("export m3u8 at long path");
    let m3u = import_m3u_file(&m3u_path, &albums, &[]).expect("import m3u8 at long path");
    assert_eq!(m3u.track_ids, vec![track.id.clone()]);

    // Ensure scratch app_dir was actually used.
    assert!(env.app_dir.join("library.json").is_file());
}
