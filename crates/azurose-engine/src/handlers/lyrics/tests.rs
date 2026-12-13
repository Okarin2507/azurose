//! GAP-B2 single-track apply: the sidecar and cache save targets, fixture-only (a temp app dir,
//! never `~/.azurose`, no network).

use azurose_core::LyricsLoader;

use super::apply_fetched_lyrics;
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
