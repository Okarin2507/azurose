//! End-to-end tests for WP8.4 (Windows paths, `\\?\` long paths, case-insensitive Track IDs,
//! and restoring a Linux 1.0.0 backup ZIP onto a local/Windows library).
//!
//! Runs on both Linux and Windows CI; on `windows-latest`, exercises real NTFS drive paths,
//! `> 260`-character extended-length paths, and restoring the real Linux `desktop-1.0.0` backup
//! ZIP onto freshly scanned Windows `C:\...` track IDs.

use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use azurose_core::paths::{CoverPaths, canonicalize_clean, os_fs_path};
use azurose_core::scanner::{
    DirectoryWalker, Gone, PrunePolicy, ScanOptions, Scanner, TrackSource,
};
use azurose_core::{
    Album, AppSettings, BackupImportOptions, CollectionsStore, LibraryStore, LyricsLoader,
    PlayStats, TagEdit, TagWriter, Track, TrackPathMapper, import_backup_bundle,
    prepare_backup_import, read_backup_zip, remap_stored_collections, remap_stored_stats,
    saved_backup_source_roots,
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

fn read_desktop_backup_zip() -> azurose_core::BackupBundle {
    let bytes = fs::read(fixture("exports/backup.zip")).expect("read desktop backup.zip");
    read_backup_zip(Cursor::new(bytes)).expect("parse desktop backup.zip")
}

#[test]
fn linux_backup_zip_restores_onto_scanned_local_library() {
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
    assert!(scan.added >= 3, "expected 3 fixture tracks, got {scan:?}");

    let albums = LibraryStore::load();
    let local_ids: HashSet<String> = albums
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    assert!(local_ids.len() >= 3);
    for id in &local_ids {
        assert!(
            !id.starts_with(r"\\?\"),
            "scanned Track.id must never carry a \\\\?\\ prefix (ADR 0002): {id}"
        );
    }

    // Save local Windows-style device-local settings before restoring the Linux backup.
    let local_settings = AppSettings {
        audio_device: "wasapi-exclusive/usb-dac".to_owned(),
        library_folders: vec![env.music_dir.to_string_lossy().into_owned()],
        ..AppSettings::default()
    };
    local_settings.try_save().expect("save local settings");

    let bundle = read_desktop_backup_zip();
    let report = import_backup_bundle(
        bundle,
        &albums,
        &BackupImportOptions {
            replace: true,
            source_root_override: None,
        },
    )
    .expect("import Linux backup zip");

    assert!(
        report.tracks_remapped > 0,
        "expected Linux track IDs to remap onto local paths: {report:?}"
    );
    assert_eq!(
        report.tracks_unmatched, 0,
        "every Linux backup track should remap cleanly: {report:?}"
    );

    let collections = CollectionsStore::load();
    assert!(!collections.liked.is_empty());
    for id in &collections.liked {
        assert!(
            local_ids.contains(id),
            "liked track ID not remapped to local library: {id}"
        );
    }
    assert!(!collections.playlists.is_empty());
    for playlist in &collections.playlists {
        for id in &playlist.track_ids {
            assert!(
                local_ids.contains(id),
                "playlist track ID not remapped to local library: {id}"
            );
        }
    }

    let stats = PlayStats::load();
    assert!(!stats.tracks.is_empty());
    for id in stats.tracks.keys() {
        assert!(
            local_ids.contains(id),
            "stat track ID not remapped to local library: {id}"
        );
    }

    // Device-local settings must stay untouched by the Linux backup.
    let reloaded = AppSettings::load();
    assert_eq!(reloaded.audio_device, "wasapi-exclusive/usb-dac");
    assert_eq!(
        reloaded.library_folders,
        vec![env.music_dir.to_string_lossy().into_owned()]
    );
}

#[test]
fn linux_backup_zip_restores_before_scan_and_remaps_after_scan() {
    let env = ScratchEnv::new("restore-before-scan");
    let bundle = read_desktop_backup_zip();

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
    assert!(report.tracks_unmatched > 0);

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

    let albums = LibraryStore::load();
    let local_ids: HashSet<String> = albums
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.id.clone()))
        .collect();
    let settings = AppSettings::load();
    let mapper = TrackPathMapper::from_albums(&albums, &saved_backup_source_roots(&settings));

    let mut collections = CollectionsStore::load();
    let col_remapped = remap_stored_collections(&mut collections, &mapper);
    assert!(col_remapped > 0);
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
    assert!(stats_remapped > 0);
    for id in stats.tracks.keys() {
        assert!(
            local_ids.contains(id),
            "post-scan stat ID still unmapped: {id}"
        );
    }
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

    let bundle = read_desktop_backup_zip();
    let mut prepared = prepare_backup_import(
        bundle,
        &target,
        &BackupImportOptions {
            replace: true,
            source_root_override: None,
        },
    )
    .expect("prepare Windows import");
    let mut col = azurose_core::CollectionsData::default();
    prepared.apply_collections(&mut col);
    let mut stats = PlayStats::default();
    prepared.apply_stats(&mut stats);
    let report = prepared.report(&col, &stats);

    assert!(report.tracks_remapped > 0);
    assert_eq!(report.tracks_unmatched, 0);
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
fn long_path_over_260_chars_scans_reads_writes_tags_and_lyrics() {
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
    .expect("scan long-path directory");
    assert_eq!(scan.added, 1, "expected 1 track under >260-char path: {scan:?}");

    let albums = LibraryStore::load();
    let track = albums
        .iter()
        .flat_map(|a| a.tracks.iter())
        .next()
        .expect("scanned track");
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

    // TagWriter::write must succeed on >260-char paths.
    TagWriter::write(
        track_path,
        &TagEdit {
            title: Some("Long Path Edited Title".to_owned()),
            ..TagEdit::default()
        },
    )
    .expect("write tag to long-path flac");
    let (title, _, _, _) = LyricsLoader::probe_track_metadata(track_path);
    assert_eq!(title, "Long Path Edited Title");

    // Ensure scratch app_dir was actually used.
    assert!(env.app_dir.join("library.json").is_file());
}
