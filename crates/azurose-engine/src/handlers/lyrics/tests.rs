//! GAP-B2 single-track apply: the sidecar and cache save targets, fixture-only (a temp app dir,
//! never `~/.azurose`, no network).

use azurose_core::LyricsLoader;

use super::{apply_fetched_lyrics, is_sidecar_target_path};
use crate::protocol::types::LyricsSaveTarget;
use crate::test_util;

#[test]
fn sidecar_target_writes_the_lrc_beside_the_audio_file() {
    let (_guard, dir) = test_util::app_dir("lyrics-apply-sidecar");
    let music = dir.path().join("music");
    std::fs::create_dir_all(&music).expect("music dir");
    let audio = music.join("song.flac");
    std::fs::write(&audio, b"fake audio").expect("audio placeholder");

    let doc = apply_fetched_lyrics(
        "/music/song.flac",
        "[00:01.00]hello\n[00:03.50]world",
        LyricsSaveTarget::Sidecar,
        Some(&audio),
    )
    .expect("sidecar applies")
    .expect("synced doc");
    assert!(doc.is_synced);
    assert_eq!(doc.source, "LRC");
    assert_eq!(doc.lines.len(), 2);

    let lrc = LyricsLoader::lrc_path(&audio);
    assert_eq!(
        std::fs::read_to_string(&lrc).expect("sidecar read back"),
        "[00:01.00]hello\n[00:03.50]world"
    );
    // The normal loader path finds it again, like the next ReloadCurrent.
    let loaded = LyricsLoader::load(&audio).expect("reload finds the sidecar");
    assert_eq!(loaded.lines.len(), 2);
}

#[test]
fn cache_target_writes_the_app_private_lyrics_cache() {
    let (_guard, dir) = test_util::app_dir("lyrics-apply-cache");
    let track_id = "/music/song.flac";

    let doc = apply_fetched_lyrics(
        track_id,
        "  plain words  ",
        LyricsSaveTarget::Cache,
        None,
    )
    .expect("cache applies")
    .expect("plain doc");
    assert!(!doc.is_synced);
    assert_eq!(doc.source, "CACHE");

    let cached = LyricsLoader::load_raw_cached(track_id).expect("cache read back");
    assert_eq!(cached, "plain words");
    assert!(
        LyricsLoader::cache_path(track_id).starts_with(dir.path().join("lyrics_cache")),
        "cache lives under lyrics_cache/"
    );
}

#[test]
fn sidecar_target_rejects_non_local_and_missing_paths_without_writing() {
    let (_guard, dir) = test_util::app_dir("lyrics-sidecar-guard");
    let text = "[00:01.00]hello";

    // Non-local track ids masquerading as paths: never written beside, no dirs created.
    for raw in [
        "content://media/42.flac",
        "root:music/song.flac",
        "/saf/primary:Music/song.flac",
    ] {
        let path = std::path::PathBuf::from(raw);
        assert!(!is_sidecar_target_path(&path), "{raw} rejected");
        assert!(
            apply_fetched_lyrics(raw, text, LyricsSaveTarget::Sidecar, Some(&path)).is_err(),
            "{raw} rejected"
        );
        assert!(!path.exists(), "{raw} created nothing");
    }
    assert!(
        !std::path::Path::new("content:/media").exists(),
        "no stray content: directory"
    );

    // Relative paths are rejected before any write (and create nothing relative to cwd).
    let relative = std::path::PathBuf::from("azurose-wp516c-sidecar-rel/song.flac");
    assert!(!is_sidecar_target_path(&relative));
    assert!(
        apply_fetched_lyrics("rel", text, LyricsSaveTarget::Sidecar, Some(&relative)).is_err()
    );
    assert!(
        !relative.exists() && !std::path::Path::new("azurose-wp516c-sidecar-rel").exists(),
        "relative sidecar created nothing"
    );

    // A missing absolute file is rejected; its would-be sidecar stays absent.
    let missing = dir.path().join("music").join("gone.flac");
    assert!(!is_sidecar_target_path(&missing));
    assert!(
        apply_fetched_lyrics("gone", text, LyricsSaveTarget::Sidecar, Some(&missing)).is_err()
    );
    assert!(!missing.exists());
    assert!(!LyricsLoader::lrc_path(&missing).exists());

    // Control: an existing local file is accepted (the guard is not a blanket refusal).
    std::fs::create_dir_all(dir.path().join("music")).expect("music dir");
    let real = dir.path().join("music").join("real.flac");
    std::fs::write(&real, b"fake audio").expect("audio placeholder");
    assert!(is_sidecar_target_path(&real));
}

#[test]
fn apply_rejects_empty_text_and_a_sidecar_without_an_audio_path() {
    let (_guard, _dir) = test_util::app_dir("lyrics-apply-rejects");
    assert!(
        apply_fetched_lyrics("t", "  \n ", LyricsSaveTarget::Cache, None).is_err(),
        "empty text never saves"
    );
    assert!(
        apply_fetched_lyrics("t", "words", LyricsSaveTarget::Sidecar, None).is_err(),
        "a sidecar needs the audio path"
    );
}
