//! Tests for the `rsgain` runner, the batch planner and tag reading/writing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[cfg(feature = "rsgain")]
use std::ffi::OsString;
#[cfg(feature = "rsgain")]
use std::sync::atomic::AtomicBool;

#[cfg(feature = "rsgain")]
use lofty::file::{AudioFile, TaggedFileExt};
#[cfg(feature = "rsgain")]
use lofty::probe::Probe;
#[cfg(feature = "rsgain")]
use lofty::tag::{ItemKey, ItemValue, TagItem};

#[cfg(feature = "rsgain")]
use super::rsgain::build_rsgain_args;
use super::*;
#[cfg(feature = "rsgain")]
use crate::library::{AlbumDto, TrackDto};
use crate::models::{Album, Track, UNKNOWN_ALBUM, UNKNOWN_ARTIST};
#[cfg(feature = "rsgain")]
use crate::scanner::{PrunePolicy, ScanOptions, Scanner};
#[cfg(feature = "rsgain")]
use crate::tag_writer::{TagEdit, TagWriter};
#[cfg(feature = "rsgain")]
use crate::test_util::{TempDir, minimal_flac_bytes};

fn make_track(path: &str, album: &str) -> Track {
    Track {
        id: path.to_owned(),
        title: "T".to_owned(),
        artist: "Artist".to_owned(),
        album: album.to_owned(),
        duration: 1.0,
        file_path: path.to_owned(),
        track_number: 1,
        disc_number: 1,
        codec: "FLAC".to_owned(),
        sample_rate: 44_100,
        bits_per_sample: 16,
        channels: 2,
        bitrate_kbps: 0,
        src: None,
        replay_gain: Default::default(),
        cover_thumb_path: None,
        cover_full_path: None,
    }
}

fn make_album(name: &str, paths: &[&str]) -> Album {
    Album {
        name: name.to_owned(),
        artist: UNKNOWN_ARTIST.to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 2024,
        added_at: 1,
        tracks: paths.iter().map(|p| make_track(p, name)).collect(),
    }
}

#[test]
fn supported_extensions_cover_rsgain_formats_and_reject_aac_alac() {
    for ok in [
        "/music/a.flac",
        "/music/b.MP3",
        "/music/c.opus",
        "/music/d.m4a",
        "/music/e.ogg",
        "/music/f.wav",
        "/music/g.wv",
    ] {
        assert!(is_rsgain_supported(Path::new(ok)), "{ok}");
    }
    for bad in [
        "/music/a.aac",
        "/music/b.alac",
        "/music/c.jpg",
        "/music/noext",
    ] {
        assert!(!is_rsgain_supported(Path::new(bad)), "{bad}");
    }
}

#[cfg(feature = "rsgain")]
#[test]
fn version_parser_strips_ansi_and_extracts_version() {
    assert_eq!(
        parse_rsgain_version("rsgain 3.8 - using:\n  libebur128"),
        "rsgain 3.8"
    );
    assert_eq!(
        parse_rsgain_version("\x1b[1;32mrsgain\x1b[0m 3.8 - using:"),
        "rsgain 3.8"
    );
    assert_eq!(parse_rsgain_version(""), "rsgain");
    assert_eq!(parse_rsgain_version("unexpected banner"), "rsgain");
}

#[cfg(feature = "rsgain")]
#[test]
fn arg_builder_emits_expected_custom_flags() {
    let album_batch = ReplayGainBatch {
        files: vec![
            PathBuf::from("/music/-odd.flac"),
            PathBuf::from("/music/02.flac"),
        ],
        album_mode: true,
    };
    assert_eq!(
        build_rsgain_args(&album_batch, true),
        vec![
            OsString::from("custom"),
            OsString::from("-a"),
            OsString::from("-s"),
            OsString::from("i"),
            OsString::from("-c"),
            OsString::from("p"),
            OsString::from("-S"),
            OsString::from("--"),
            OsString::from("/music/-odd.flac"),
            OsString::from("/music/02.flac"),
        ]
    );

    let track_batch = ReplayGainBatch {
        files: vec![PathBuf::from("/music/loose.mp3")],
        album_mode: false,
    };
    assert_eq!(
        build_rsgain_args(&track_batch, false),
        vec![
            OsString::from("custom"),
            OsString::from("-s"),
            OsString::from("i"),
            OsString::from("-c"),
            OsString::from("p"),
            OsString::from("--"),
            OsString::from("/music/loose.mp3"),
        ]
    );
}

#[test]
fn planner_groups_albums_isolates_unknown_and_defers_active_playback() {
    let albums = vec![
        make_album("Real Album", &["/m/a/01.flac", "/m/a/02.flac"]),
        make_album("Playing Album", &["/m/p/01.flac", "/m/p/02.flac"]),
        make_album(
            UNKNOWN_ALBUM,
            &["/m/u/01.mp3", "/m/u/02.flac", "/m/u/03.aac"],
        ),
    ];
    let active = HashSet::from([PathBuf::from("/m/p/02.flac"), PathBuf::from("/m/u/01.mp3")]);

    // Full library plan
    let full = plan_replaygain_batches(&albums, None, &active);
    assert_eq!(full.unsupported_tracks, 1);
    assert_eq!(
        full.deferred_paths,
        vec![
            PathBuf::from("/m/p/01.flac"),
            PathBuf::from("/m/p/02.flac"),
            PathBuf::from("/m/u/01.mp3"),
        ]
    );
    assert_eq!(
        full.batches,
        vec![
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/a/02.flac")],
                album_mode: true,
            },
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/u/02.flac")],
                album_mode: false,
            },
        ]
    );

    // Incremental target targeting just track 01 of Real Album expands to full album;
    // targeting unknown track 02 runs only track 02.
    let targets = HashSet::from([PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/u/02.flac")]);
    let inc = plan_replaygain_batches(&albums, Some(&targets), &HashSet::new());
    assert_eq!(inc.unsupported_tracks, 0);
    assert!(inc.deferred_paths.is_empty());
    assert_eq!(
        inc.batches,
        vec![
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/a/01.flac"), PathBuf::from("/m/a/02.flac")],
                album_mode: true,
            },
            ReplayGainBatch {
                files: vec![PathBuf::from("/m/u/02.flac")],
                album_mode: false,
            },
        ]
    );
}

#[cfg(all(feature = "rsgain", unix))]
fn write_exec_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, body).unwrap();
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

#[cfg(feature = "rsgain")]
#[test]
fn missing_binary_returns_not_installed() {
    let batches = vec![ReplayGainBatch {
        files: vec![PathBuf::from("/nonexistent.flac")],
        album_mode: false,
    }];
    let err = run_replaygain_scan(
        &batches,
        &ReplayGainOptions {
            binary: Some("definitely-missing-rsgain-binary-xyz".to_owned()),
            ..Default::default()
        },
        None,
        None,
    )
    .unwrap_err();
    assert!(matches!(err, ReplayGainError::NotInstalled));
}

#[cfg(all(feature = "rsgain", unix))]
#[test]
fn mock_rsgain_run_refreshes_stamps_prevents_rescan_reparse_and_handles_skip_error_cancel() {
    let dir = TempDir::new("rg-runner");
    let app_dir = dir.join("app");
    let music_dir = dir.join("music");
    std::fs::create_dir_all(&music_dir).unwrap();

    let t1 = music_dir.join("01.flac");
    let t2 = music_dir.join("02.flac");
    for (p, title) in [(&t1, "One"), (&t2, "Two")] {
        std::fs::write(p, minimal_flac_bytes()).unwrap();
        TagWriter::write(
            p,
            &TagEdit {
                title: Some(title.into()),
                artist: Some("Artist".into()),
                album: Some("Mock Album".into()),
                ..Default::default()
            },
        )
        .unwrap();
    }

    // Mock rsgain that echoes version, appends a byte to target files (bumping size & mtime),
    // and records invocations.
    let calls_log = dir.join("calls.log");
    let mock_bin = dir.join("mock-rsgain");
    write_exec_script(
        &mock_bin,
        &format!(
            r#"#!/bin/sh
if [ "$1" = "--version" ]; then
echo "rsgain 3.8 - using:"
exit 0
fi
echo "$@" >> "{}"
seen_sep=0
for arg in "$@"; do
if [ "$seen_sep" = "1" ]; then
    printf '\0' >> "$arg"
elif [ "$arg" = "--" ]; then
    seen_sep=1
fi
done
echo "  Gain:     -5.00 dB"
exit 0
"#,
            calls_log.display()
        ),
    );

    crate::paths::with_test_app_dir(&app_dir, || {
        let scan_res = Scanner::scan(
            std::slice::from_ref(&music_dir),
            ScanOptions {
                prune: PrunePolicy::Safe,
                max_threads: Some(1),
                ..Default::default()
            },
            None,
            None,
        )
        .unwrap();
        assert_eq!(scan_res.added_ids.len(), 2);

        let batches = vec![ReplayGainBatch {
            files: vec![t1.clone(), t2.clone()],
            album_mode: true,
        }];
        let mut progress_events = Vec::new();
        let mut cb = |p: ReplayGainProgress| progress_events.push(p);
        let res = run_replaygain_scan(
            &batches,
            &ReplayGainOptions {
                max_threads: Some(1),
                skip_existing: true,
                binary: Some(mock_bin.to_string_lossy().into_owned()),
                report_skips_as_progress: true,
            },
            None,
            Some(&mut cb),
        )
        .unwrap();

        assert_eq!(res.tagged_tracks, 2);
        assert_eq!(res.failed_tracks, 0);
        assert_eq!(res.modified_paths.len(), 2);
        assert!(!progress_events.is_empty());
        assert_eq!(progress_events.last().unwrap().completed, 2);

        // Fast stamp sync must keep subsequent scans from re-parsing these files.
        let rescan = Scanner::scan(
            std::slice::from_ref(&music_dir),
            ScanOptions {
                prune: PrunePolicy::Safe,
                max_threads: Some(1),
                ..Default::default()
            },
            None,
            None,
        )
        .unwrap();
        assert_eq!(rescan.updated_tracks, 0);
        assert!(rescan.updated_ids.is_empty());

        // Pre-check skips already-tagged files without invoking the binary.
        let _ = std::fs::remove_file(&calls_log);
        for p in [&t1, &t2] {
            let mut tf = Probe::open(p).unwrap().read().unwrap();
            let tag = tf.primary_tag_mut().unwrap();
            tag.insert(TagItem::new(
                ItemKey::ReplayGainTrackGain,
                ItemValue::Text("-5.00 dB".to_owned()),
            ));
            tag.insert(TagItem::new(
                ItemKey::ReplayGainAlbumGain,
                ItemValue::Text("-5.00 dB".to_owned()),
            ));
            tf.save_to_path(p, lofty::config::WriteOptions::default())
                .unwrap();
        }
        let skipped = run_replaygain_scan(
            &batches,
            &ReplayGainOptions {
                max_threads: Some(1),
                skip_existing: true,
                binary: Some(mock_bin.to_string_lossy().into_owned()),
                report_skips_as_progress: false,
            },
            None,
            None,
        )
        .unwrap();
        assert_eq!(skipped.skipped_tracks, 2);
        assert_eq!(skipped.tagged_tracks, 0);
        assert!(!calls_log.exists());

        // Cancellation stops batches before spawning.
        let cancel = AtomicBool::new(true);
        let cancelled_res = run_replaygain_scan(
            &batches,
            &ReplayGainOptions {
                max_threads: Some(1),
                skip_existing: false,
                binary: Some(mock_bin.to_string_lossy().into_owned()),
                report_skips_as_progress: true,
            },
            Some(&cancel),
            None,
        )
        .unwrap();
        assert!(cancelled_res.cancelled);
        assert_eq!(cancelled_res.tagged_tracks, 0);
    });

    // Failing binary reports error cleanly.
    let fail_bin = dir.join("fail-rsgain");
    write_exec_script(
        &fail_bin,
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then
echo "rsgain 3.8"
exit 0
fi
echo "[✘] Simulated tag error" >&2
exit 2
"#,
    );
    let fail_res = run_replaygain_scan(
        &[ReplayGainBatch {
            files: vec![t1],
            album_mode: false,
        }],
        &ReplayGainOptions {
            max_threads: Some(1),
            skip_existing: false,
            binary: Some(fail_bin.to_string_lossy().into_owned()),
            report_skips_as_progress: true,
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(fail_res.failed_tracks, 1);
    assert_eq!(fail_res.errors, vec!["[✘] Simulated tag error".to_owned()]);
    let _ = (AlbumDto::default(), TrackDto::default());
}
