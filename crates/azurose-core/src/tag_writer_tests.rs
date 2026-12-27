use super::*;
use crate::test_util::{TempDir, TestEnv, minimal_flac_bytes, write_png};

#[test]
fn write_batch_preserves_untouched_fields_and_reports_errors() {
    let dir = TempDir::new("tag-batch");
    let a = dir.join("a.flac");
    let b = dir.join("b.flac");
    let missing = dir.join("missing.flac");
    std::fs::write(&a, minimal_flac_bytes()).unwrap();
    std::fs::write(&b, minimal_flac_bytes()).unwrap();

    for (p, title, artist) in [(&a, "Track One", "Artist A"), (&b, "Track Two", "Artist B")] {
        TagWriter::write(
            p,
            &TagEdit {
                title: Some(title.into()),
                artist: Some(artist.into()),
                album: Some("Old Album".into()),
                year: Some(2020),
                ..Default::default()
            },
        )
        .unwrap();
    }

    let batch = TagEdit {
        album: Some("New Album".into()),
        year: Some(2024),
        ..Default::default()
    };
    let (written, errs) =
        TagWriter::write_batch(&[a.clone(), missing.clone(), b.clone()], &batch);
    assert_eq!(written, 2);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].0, missing);

    for (p, title, artist) in [(&a, "Track One", "Artist A"), (&b, "Track Two", "Artist B")] {
        let tf = Probe::open(p).unwrap().read().unwrap();
        let tag = tf.primary_tag().unwrap();
        assert_eq!(tag.title().as_deref(), Some(title));
        assert_eq!(tag.artist().as_deref(), Some(artist));
        assert_eq!(tag.album().as_deref(), Some("New Album"));
    }
}

#[test]
fn writes_and_clears_embedded_lyrics_tag() {
    let dir = TempDir::new("tag-lyrics");
    let p = dir.join("track.flac");
    std::fs::write(&p, minimal_flac_bytes()).unwrap();

    let edit = TagEdit {
        lyrics: Some("[00:01.00]Hello\n[00:03.00]World".into()),
        ..Default::default()
    };
    assert!(!edit.is_empty());
    TagWriter::write(&p, &edit).unwrap();
    let doc = crate::lyrics::LyricsLoader::load(&p).unwrap();
    assert_eq!(doc.source, "TAG");
    assert!(doc.is_synced);
    assert_eq!(doc.lines[1].text, "World");

    TagWriter::write(
        &p,
        &TagEdit {
            lyrics: Some(String::new()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(crate::lyrics::LyricsLoader::load(&p).is_none());
}

#[test]
fn opus_gets_r128_only_and_stale_replaygain_is_removed() {
    let dir = TempDir::new("tag-opus-r128");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/desktop-1.0.0/audio/Noise Lab/Opus Sampler/01 - Quiet Carrier.opus");
    let song = dir.join("song.opus");
    std::fs::copy(&src, &song).unwrap();
    // The 1.0.0 fixture carries REPLAYGAIN_* (rsgain wrote them into Opus).
    assert!(crate::replaygain::read_replaygain_tags(&song).track_gain_db.is_some());

    let rg = ReplayGainTags {
        track_gain_db: Some(-7.25),
        track_peak: Some(0.9),
        album_gain_db: Some(-6.5),
        album_peak: Some(0.95),
    };
    TagWriter::write(&song, &TagEdit { replay_gain: Some(rg), ..Default::default() }).unwrap();

    let tf = Probe::open(&song).unwrap().read().unwrap();
    let tag = tf.primary_tag().unwrap();
    assert_eq!(tag.get_string(ItemKey::R128TrackGain), Some("-3136"));
    assert_eq!(tag.get_string(ItemKey::R128AlbumGain), Some("-2944"));
    for key in [
        ItemKey::ReplayGainTrackGain,
        ItemKey::ReplayGainTrackPeak,
        ItemKey::ReplayGainAlbumGain,
        ItemKey::ReplayGainAlbumPeak,
    ] {
        assert!(tag.get_string(key).is_none(), "{key:?} left in an Opus file");
    }
    let back = crate::replaygain::read_replaygain_tags(&song);
    assert!((back.track_gain_db.unwrap() - -7.25).abs() <= 1.0 / 256.0);
    assert!((back.album_gain_db.unwrap() - -6.5).abs() <= 1.0 / 256.0);
    assert_eq!(back.track_peak, None);
}

// ---- ported from the Android core's tag_writer tests ----

/// A stream-less FLAC plus some trailing "audio": lofty rewrites one unreliably when a tag
/// grows or shrinks without bytes after the metadata.
pub(super) fn flac_bytes() -> Vec<u8> {
    let mut bytes = minimal_flac_bytes();
    bytes.extend(std::iter::repeat_n(0xFFu8, 4096));
    bytes
}

pub(super) fn write_flac_file(path: &Path) {
    fs::write(path, flac_bytes()).unwrap();
}

fn flac_in(name: &str) -> (TestEnv, PathBuf) {
    let env = TestEnv::new(name);
    let song = env.music.join("song.flac");
    write_flac_file(&song);
    let seed = TagEdit {
        title: Some("Old".into()),
        artist: Some("Old Artist".into()),
        album: Some("Old Album".into()),
        track: Some(3),
        ..Default::default()
    };
    TagWriter::write(&song, &seed).unwrap();
    (env, song)
}

pub(super) fn read_tag(path: &Path) -> Tag {
    Probe::open(path)
        .unwrap()
        .read()
        .unwrap()
        .primary_tag()
        .cloned()
        .expect("tag")
}

pub(super) fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/fixtures/desktop-1.0.0/audio")
        .join(rel)
}

pub(super) fn assert_no_tmp_files(dir: &Path) {
    let strays: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".tmp"))
        .collect();
    assert!(strays.is_empty(), "temp copies left behind: {strays:?}");
}

#[cfg(feature = "fd-io")]
pub(super) fn assert_dir_empty(dir: &Path) {
    let names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.is_empty(), "directory not empty: {names:?}");
}

#[test]
fn empty_strings_and_zero_numbers_clear_fields() {
    let (_env, song) = flac_in("tag-clear");
    TagWriter::write(
        &song,
        &TagEdit {
            album_artist: Some("AA".into()),
            year: Some(1999),
            disc: Some(2),
            ..Default::default()
        },
    )
    .unwrap();
    let t = read_tag(&song);
    assert_eq!(
        (t.title().as_deref(), t.artist().as_deref()),
        (Some("Old"), Some("Old Artist"))
    );
    assert_eq!(t.date().map(|d| d.year), Some(1999));
    assert_eq!(t.disk(), Some(2));
    TagWriter::write(
        &song,
        &TagEdit {
            title: Some("  ".into()),
            artist: Some(String::new()),
            album: Some(" New ".into()),
            album_artist: Some(String::new()),
            year: Some(0),
            track: Some(0),
            disc: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    let t = read_tag(&song);
    assert_eq!(t.title(), None);
    assert_eq!(t.artist(), None);
    assert_eq!(t.album().as_deref(), Some("New"));
    assert_eq!(t.get_string(ItemKey::AlbumArtist), None);
    assert_eq!((t.date(), t.track(), t.disk()), (None, None, None));
}

#[test]
fn cover_can_be_embedded_and_removed() {
    let (env, song) = flac_in("tag-cover");
    let img = env.music.join("cover.png");
    write_png(&img, [10, 20, 30]);
    TagWriter::write(
        &song,
        &TagEdit {
            cover_image: Some(img),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(read_tag(&song).pictures().len(), 1);
    TagWriter::write(
        &song,
        &TagEdit {
            remove_cover: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(read_tag(&song).pictures().is_empty());
}

#[test]
fn a_huge_or_bogus_cover_is_refused_and_the_file_is_untouched() {
    let (env, song) = flac_in("tag-bad-cover");
    let before = fs::read(&song).unwrap();
    let huge = env.music.join("huge.png");
    let f = File::create(&huge).unwrap();
    f.set_len(MAX_TAG_COVER_BYTES + 1).unwrap();
    let junk = env.music.join("junk.png");
    fs::write(&junk, b"definitely not an image").unwrap();
    for cover in [huge, junk, env.music.join("missing.png"), env.music.clone()] {
        let edit = TagEdit {
            title: Some("Changed".into()),
            cover_image: Some(cover),
            ..Default::default()
        };
        assert!(TagWriter::write(&song, &edit).is_err());
    }
    assert_eq!(
        fs::read(&song).unwrap(),
        before,
        "a refused edit changes nothing"
    );
    assert_no_tmp_files(&env.music);
}

#[test]
fn a_failed_write_keeps_the_original_and_cleans_up() {
    let env = TestEnv::new("tag-garbage");
    let bad = env.music.join("bad.flac");
    fs::write(&bad, b"this is not audio at all").unwrap();
    assert!(
        TagWriter::write(
            &bad,
            &TagEdit {
                title: Some("x".into()),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert_eq!(fs::read(&bad).unwrap(), b"this is not audio at all");
    assert_eq!(fs::read_dir(&env.music).unwrap().count(), 1);
    // A missing file is an error too, not a panic.
    assert!(TagWriter::write(&env.music.join("nope.flac"), &TagEdit::default()).is_err());
}

#[cfg(unix)]
#[test]
fn write_goes_through_a_symlink_to_the_real_file() {
    let (env, song) = flac_in("tag-symlink");
    let link = env.music.join("link.flac");
    std::os::unix::fs::symlink(&song, &link).unwrap();
    TagWriter::write(
        &link,
        &TagEdit {
            title: Some("Via link".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link survives"
    );
    assert_eq!(read_tag(&song).title().as_deref(), Some("Via link"));
}

#[test]
fn dsd_files_are_refused_untouched() {
    let dir = TempDir::new("tag-dsd");
    let edit = TagEdit {
        title: Some("x".into()),
        ..Default::default()
    };
    let bytes = b"arbitrary dsd bytes, never parsed by the tag writer".to_vec();
    for name in ["a.dsf", "b.DFF"] {
        let path = dir.join(name);
        fs::write(&path, &bytes).unwrap();
        let err = TagWriter::write(&path, &edit);
        assert!(
            matches!(err.as_ref(), Err(TagWriteError::ReadOnly)),
            "{name}: {err:?}"
        );
        assert_eq!(err.unwrap_err().to_string(), "DSD tags are read-only");
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    assert_no_tmp_files(&dir);

    #[cfg(feature = "fd-io")]
    {
        let scratch = dir.join("scratch");
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(dir.join("a.dsf"))
            .unwrap();
        let err = TagWriter::write_fd(&mut file, "dsf", &scratch, &edit);
        assert!(
            matches!(err.as_ref(), Err(TagWriteError::ReadOnly)),
            "{err:?}"
        );
        assert!(
            !scratch.exists(),
            "the fd backend must not touch scratch for DSD"
        );
    }
}

// ---- ReplayGain ----

pub(super) fn rg_all() -> ReplayGainTags {
    ReplayGainTags {
        track_gain_db: Some(-7.25),
        track_peak: Some(0.9),
        album_gain_db: Some(1.5),
        album_peak: Some(0.95),
    }
}

pub(super) fn assert_rg_close(back: &ReplayGainTags) {
    assert!((back.track_gain_db.unwrap() + 7.25).abs() <= 0.005);
    assert!((back.album_gain_db.unwrap() - 1.5).abs() <= 0.005);
    assert!((back.track_peak.unwrap() - 0.9).abs() <= 1e-6);
    assert!((back.album_peak.unwrap() - 0.95).abs() <= 1e-6);
}

#[test]
fn replaygain_roundtrips_and_formats_on_flac_and_mp3() {
    let dir = TempDir::new("tag-rg-path");
    let cases = [
        (
            "Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac",
            "flac",
        ),
        ("Sine Wave Collective/Square Roots/01 - Root Note.mp3", "mp3"),
    ];
    for (rel, ext) in cases {
        let song = dir.join(format!("song.{ext}"));
        fs::copy(fixture(rel), &song).unwrap();
        TagWriter::write(
            &song,
            &TagEdit {
                replay_gain: Some(rg_all()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_rg_close(&crate::replaygain::read_replaygain_tags(&song));

        if ext == "flac" {
            let tf = Probe::open(&song).unwrap().read().unwrap();
            let tag = tf.primary_tag().unwrap();
            assert_eq!(
                tag.get_string(ItemKey::ReplayGainTrackGain),
                Some("-7.25 dB")
            );
            assert_eq!(
                tag.get_string(ItemKey::ReplayGainAlbumGain),
                Some("+1.50 dB")
            );
            assert_eq!(
                tag.get_string(ItemKey::ReplayGainTrackPeak),
                Some("0.900000")
            );
            assert_eq!(
                tag.get_string(ItemKey::ReplayGainAlbumPeak),
                Some("0.950000")
            );
        }
    }
}

#[test]
fn non_finite_replaygain_values_are_not_written() {
    let dir = TempDir::new("tag-rg-nonfinite");
    let song = dir.join("song.flac");
    write_flac_file(&song);
    TagWriter::write(
        &song,
        &TagEdit {
            replay_gain: Some(ReplayGainTags {
                track_gain_db: Some(f64::NAN),
                track_peak: Some(-0.5),
                album_gain_db: Some(f64::INFINITY),
                album_peak: Some(-1.0),
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let tf = Probe::open(&song).unwrap().read().unwrap();
    for key in [
        ItemKey::ReplayGainTrackGain,
        ItemKey::ReplayGainTrackPeak,
        ItemKey::ReplayGainAlbumGain,
        ItemKey::ReplayGainAlbumPeak,
    ] {
        let got: Vec<String> = tf
            .tags()
            .iter()
            .flat_map(|t| t.get_strings(key))
            .map(str::to_owned)
            .collect();
        assert!(got.is_empty(), "{key:?} was written: {got:?}");
    }
    assert_eq!(
        crate::replaygain::read_replaygain_tags(&song),
        ReplayGainTags::default()
    );
}

#[test]
fn r128_q78_converts_and_clamps() {
    assert_eq!(r128_q78(0.0), Some(-1280));
    assert_eq!(r128_q78(5.0), Some(0));
    assert_eq!(r128_q78(1.0e9), Some(i16::MAX));
    assert_eq!(r128_q78(-1.0e9), Some(i16::MIN));
    assert_eq!(r128_q78(f64::NAN), None);
    assert_eq!(r128_q78(f64::INFINITY), None);
    assert_eq!(r128_q78(f64::NEG_INFINITY), None);
}

// ---- fd backend ----

#[cfg(feature = "fd-io")]
#[test]
fn fd_write_roundtrips_flac_mp3_and_opus() {
    let dir = TempDir::new("tag-fd-roundtrip");
    let scratch = dir.join("scratch");
    let cases = [
        (
            "Synthetic Ensemble/Test Tones Vol. 1/01 - A440 Sine.flac",
            "flac",
            false,
        ),
        (
            "Sine Wave Collective/Square Roots/01 - Root Note.mp3",
            "mp3",
            false,
        ),
        (
            "Noise Lab/Opus Sampler/01 - Quiet Carrier.opus",
            "opus",
            true,
        ),
    ];
    for (rel, ext, is_opus) in cases {
        let song = dir.join(format!("song.{ext}"));
        fs::copy(fixture(rel), &song).unwrap();
        let title = format!("FD {ext}");
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&song)
            .unwrap();
        TagWriter::write_fd(
            &mut file,
            ext,
            &scratch,
            &TagEdit {
                title: Some(title.clone()),
                replay_gain: Some(rg_all()),
                ..Default::default()
            },
        )
        .unwrap();
        drop(file);

        let tf = Probe::open(&song).unwrap().read().unwrap();
        let tag = tf.primary_tag().unwrap();
        assert_eq!(tag.title().as_deref(), Some(title.as_str()));
        if is_opus {
            assert_eq!(tag.get_string(ItemKey::R128TrackGain), Some("-3136"));
            assert_eq!(tag.get_string(ItemKey::R128AlbumGain), Some("-896"));
            for key in [
                ItemKey::ReplayGainTrackGain,
                ItemKey::ReplayGainTrackPeak,
                ItemKey::ReplayGainAlbumGain,
                ItemKey::ReplayGainAlbumPeak,
            ] {
                assert!(tag.get_string(key).is_none(), "{key:?} left in Opus");
            }
            let back = crate::replaygain::read_replaygain_tags(&song);
            assert!((back.track_gain_db.unwrap() + 7.25).abs() <= 1.0 / 256.0);
            assert!((back.album_gain_db.unwrap() - 1.5).abs() <= 1.0 / 256.0);
            assert_eq!((back.track_peak, back.album_peak), (None, None));
        } else {
            assert_rg_close(&crate::replaygain::read_replaygain_tags(&song));
        }
        assert_dir_empty(&scratch);
    }
}

