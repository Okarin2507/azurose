use super::*;

#[test]
fn parses_multi_stamp_offset_and_enhanced_lrc() {
    let lrc = "\
[ti:Test]
[offset:500]
[00:01.00][00:10.50]<00:01.10>Hello <00:01.50>world
[00:05.00]Second line
";
    let doc = LyricsLoader::parse(lrc, "LRC").unwrap();
    assert!(doc.is_synced);
    assert_eq!(doc.lines.len(), 3);
    assert!((doc.lines[0].time - 0.5).abs() < 1e-6);
    assert_eq!(doc.lines[0].text, "Hello world");
    assert!((doc.lines[1].time - 4.5).abs() < 1e-6);
    assert_eq!(doc.lines[1].text, "Second line");
    assert!((doc.lines[2].time - 10.0).abs() < 1e-6);
}

#[test]
fn sidecar_wins_over_the_tag_and_a_reader_gets_the_tag() {
    use crate::test_util::{Fixture, TestEnv, set_lyrics, write_flac};
    let env = TestEnv::new("lyrics-load");
    let song = env.music.join("a.flac");
    write_flac(&song, &Fixture::new("A", "X", "Alb", 1));
    set_lyrics(&song, "[00:01.00]from the tag\n[00:02.00]second");

    let doc = LyricsLoader::load(&song).expect("tag lyrics");
    assert_eq!(
        (doc.source, doc.is_synced, doc.lines.len()),
        ("TAG", true, 2)
    );

    // A reader (what a SAF document gives us) reads the same embedded lyrics.
    let bytes = std::fs::read(&song).unwrap();
    let from_reader =
        LyricsLoader::load_embedded(std::io::Cursor::new(bytes), Path::new("x.flac")).unwrap();
    assert_eq!(from_reader.lines, doc.lines);

    std::fs::write(song.with_extension("lrc"), "[00:05.00]from the sidecar").unwrap();
    let doc = LyricsLoader::load(&song).unwrap();
    assert_eq!(
        (doc.source, doc.lines[0].text.as_str()),
        ("LRC", "from the sidecar")
    );
}

#[test]
fn non_finite_and_huge_offsets_are_ignored_or_clamped() {
    for bad in ["NaN", "inf", "-inf", "Infinity"] {
        let doc =
            LyricsLoader::parse(&format!("[offset:{bad}]\n[00:10.00]line"), "LRC").unwrap();
        assert!(
            (doc.lines[0].time - 10.0).abs() < 1e-9,
            "{bad}: {}",
            doc.lines[0].time
        );
    }
    let doc = LyricsLoader::parse("[offset:99999999]\n[05:00.00]line", "LRC").unwrap();
    assert_eq!(
        doc.lines[0].time, 0.0,
        "clamped to 10 minutes, then floored at 0"
    );
    let doc = LyricsLoader::parse("[offset:-99999999]\n[00:10.00]line", "LRC").unwrap();
    assert!(
        (doc.lines[0].time - 610.0).abs() < 1e-9,
        "{}",
        doc.lines[0].time
    );
    assert!(doc.lines[0].time.is_finite());
}

#[test]
fn only_leading_timestamps_stamp_a_line() {
    let doc = LyricsLoader::parse(
        "[00:01.00]\n[00:02.00] [00:03.00]sung twice\n[00:04.00]before [00:05.00] after",
        "LRC",
    )
    .unwrap();
    let got: Vec<(i64, &str)> = doc
        .lines
        .iter()
        .map(|l| (l.time as i64, l.text.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (1, ""),
            (2, "sung twice"),
            (3, "sung twice"),
            (4, "before [00:05.00] after")
        ]
    );
    // Text before a mid-line stamp is never dropped: without leading stamps the line is plain.
    let plain = LyricsLoader::parse("Hello [00:05.00] world", "TAG").unwrap();
    assert!(!plain.is_synced);
    assert_eq!(plain.lines[0].text, "Hello [00:05.00] world");
}

#[test]
fn byte_order_marks_are_stripped_in_files_and_tags() {
    let lrc = "[00:01.00]hello\n[00:02.00]wörld";
    let mut utf8 = vec![0xEF, 0xBB, 0xBF];
    utf8.extend_from_slice(lrc.as_bytes());
    let mut le = vec![0xFF, 0xFE];
    le.extend(lrc.encode_utf16().flat_map(u16::to_le_bytes));
    let mut be = vec![0xFE, 0xFF];
    be.extend(lrc.encode_utf16().flat_map(u16::to_be_bytes));
    for bytes in [&utf8, &le, &be] {
        let doc = LyricsLoader::parse(&decode_text(bytes), "LRC").unwrap();
        assert_eq!(doc.lines.len(), 2);
        assert_eq!(doc.lines[1].text, "wörld");
    }
    // A BOM that survived into tag text must not hide the first timestamp.
    let doc = LyricsLoader::parse("\u{feff}[00:01.00]first", "TAG").unwrap();
    assert!(doc.is_synced);
    // An odd trailing byte in UTF-16 is dropped, not a panic.
    let mut odd = vec![0xFF, 0xFE];
    odd.extend("[00:01.00]x".encode_utf16().flat_map(u16::to_le_bytes));
    odd.push(0x41);
    assert!(LyricsLoader::parse(&decode_text(&odd), "LRC").is_some());
}

#[test]
fn an_oversized_sidecar_is_ignored() {
    use crate::test_util::{Fixture, TestEnv, write_flac};
    let env = TestEnv::new("lyrics-big-lrc");
    let song = env.music.join("a.flac");
    write_flac(&song, &Fixture::new("A", "X", "Alb", 1));
    let mut big = String::from("[00:01.00]line\n");
    big.push_str(&"x".repeat(MAX_LRC_BYTES as usize));
    std::fs::write(song.with_extension("lrc"), big).unwrap();
    assert!(
        LyricsLoader::load(&song).is_none(),
        "neither a sidecar nor a tag: no lyrics"
    );
}

#[test]
fn garbage_audio_reads_as_no_lyrics() {
    assert!(
        LyricsLoader::load_embedded(std::io::Cursor::new(vec![0u8; 64]), Path::new("x.flac"))
            .is_none()
    );
    assert!(
        LyricsLoader::load_embedded(
            std::io::Cursor::new(b"fLaC\xff\xff\xff".to_vec()),
            Path::new("x.flac")
        )
        .is_none()
    );
    assert!(
        LyricsLoader::load_embedded(std::io::Cursor::new(Vec::new()), Path::new("noext"))
            .is_none()
    );
}

#[cfg(feature = "dsd")]
#[test]
fn dsd_embedded_lyrics_are_read_from_the_id3_tag() {
    use lofty::config::WriteOptions;
    use lofty::tag::{Tag, TagExt, TagType};

    let mut tag = Tag::new(TagType::Id3v2);
    tag.insert_text(ItemKey::UnsyncLyrics, "[00:01.00]from the dsd tag".to_owned());
    let mut blob = Vec::new();
    tag.dump_to(&mut blob, WriteOptions::default()).expect("dump id3");
    let bytes = crate::dsd_file::fixtures::dsf(2_822_400, 2, 4096 * 8, 4096, 1, Some(&blob));

    let text = LyricsLoader::load_raw_embedded(
        std::io::Cursor::new(bytes),
        Path::new("x.dsf"),
    );
    assert_eq!(text.as_deref(), Some("[00:01.00]from the dsd tag"));

    let doc = LyricsLoader::load_embedded(
        std::io::Cursor::new(crate::dsd_file::fixtures::dsf(
            2_822_400,
            2,
            4096 * 8,
            4096,
            1,
            Some(&blob),
        )),
        Path::new("x.dff"),
    )
    .expect("parsed lyrics");
    assert!(doc.is_synced && doc.source == "TAG");
}

#[test]
fn write_lrc_roundtrips_and_probes_track_metadata() {
    let dir = crate::test_util::TempDir::new("lyrics-write");
    let audio = dir.join("song-name.flac");
    fs::write(&audio, crate::test_util::minimal_flac_bytes()).unwrap();
    assert!(!LyricsLoader::has_lyrics(&audio));

    let lrc_dest = LyricsLoader::write_lrc(&audio, "[00:02.50]Line one\n").unwrap();
    assert_eq!(lrc_dest, LyricsLoader::lrc_path(&audio));
    assert!(LyricsLoader::has_lyrics(&audio));
    let loaded = LyricsLoader::load(&audio).unwrap();
    assert!(loaded.is_synced);
    assert_eq!(loaded.source, "LRC");
    assert_eq!(loaded.lines[0].text, "Line one");

    let (title, artist, album, _dur) = LyricsLoader::probe_track_metadata(&audio);
    assert_eq!(title, "song-name");
    assert!(artist.is_empty());
    assert!(album.is_empty());
}

#[test]
fn index_at_reports_the_line_being_sung() {
    let doc =
        LyricsLoader::parse("[00:01.00]a\n[00:05.00]b\n[00:09.00]c", "LRC").unwrap();
    assert!(doc.is_synced);
    assert_eq!(doc.index_at(0.5), None, "before the first line");
    assert_eq!(doc.index_at(1.0), Some(0), "exactly on the first stamp");
    assert_eq!(doc.index_at(3.0), Some(0), "between the first two lines");
    assert_eq!(doc.index_at(5.0), Some(1), "exactly on the second stamp");
    assert_eq!(doc.index_at(100.0), Some(2), "past the last line");

    let plain = LyricsLoader::parse("just words\nmore words", "TAG").unwrap();
    assert!(!plain.is_synced);
    assert_eq!(plain.index_at(3.0), None, "unsynced lyrics have no index");

    let empty = LyricsDoc {
        lines: Vec::new(),
        is_synced: true,
        source: "LRC",
    };
    assert_eq!(empty.index_at(1.0), None, "an empty synced doc has no index");
}

#[test]
fn cached_lyrics_roundtrip_under_the_app_dir() {
    let env = crate::test_util::TestEnv::new("lyrics-cache-roundtrip");
    let id = "track-roundtrip";
    let text = "[00:01.00]a\n[00:05.00]b\n";

    let saved = LyricsLoader::save_cached(id, text).unwrap().expect("synced");
    assert_eq!(saved.source, "CACHE");
    assert!(saved.is_synced);

    let path = LyricsLoader::cache_path(id);
    assert!(
        path.starts_with(&env.app_dir),
        "{} not under {}",
        path.display(),
        env.app_dir.display()
    );
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("lrc"));

    assert_eq!(LyricsLoader::load_raw_cached(id).unwrap(), text.trim());

    let loaded = LyricsLoader::load_cached(id).unwrap();
    assert_eq!(loaded.source, "CACHE");
    assert_eq!(loaded.lines, saved.lines);
}

#[test]
fn saving_blank_text_clears_an_existing_cache_entry() {
    let _env = crate::test_util::TestEnv::new("lyrics-cache-blank");
    let id = "track-blank";
    LyricsLoader::save_cached(id, "[00:01.00]a").unwrap();
    assert!(LyricsLoader::load_raw_cached(id).is_some());

    let saved = LyricsLoader::save_cached(id, "  \n\t \r\n ").unwrap();
    assert!(saved.is_none());
    assert!(!LyricsLoader::cache_path(id).exists());
    assert!(LyricsLoader::load_raw_cached(id).is_none());
}

#[test]
fn clear_cached_removes_the_entry_and_is_a_noop_when_absent() {
    let _env = crate::test_util::TestEnv::new("lyrics-cache-clear");
    let id = "track-clear";
    LyricsLoader::clear_cached(id); // absent: must not panic

    LyricsLoader::save_cached(id, "[00:01.00]a").unwrap();
    let path = LyricsLoader::cache_path(id);
    assert!(path.exists());
    LyricsLoader::clear_cached(id);
    assert!(!path.exists());
    assert!(LyricsLoader::load_raw_cached(id).is_none());

    LyricsLoader::clear_cached(id); // already gone: still a no-op
}

#[test]
fn an_oversized_cache_file_is_ignored() {
    let _env = crate::test_util::TestEnv::new("lyrics-cache-big");
    let id = "track-huge";
    let path = LyricsLoader::cache_path(id);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![b'x'; MAX_LRC_BYTES as usize + 1]).unwrap();

    assert!(LyricsLoader::load_raw_cached(id).is_none());
    assert!(LyricsLoader::load_cached(id).is_none());

    // Exactly at the limit still loads.
    fs::write(&path, vec![b'x'; MAX_LRC_BYTES as usize]).unwrap();
    assert!(LyricsLoader::load_raw_cached(id).is_some());
}

#[test]
fn write_lrc_twice_overwrites_and_leaves_no_temp_files() {
    let dir = crate::test_util::TempDir::new("lyrics-write-twice");
    let audio = dir.join("track.flac");
    let dest = LyricsLoader::write_lrc(&audio, "[00:01.00]first\n").unwrap();
    assert_eq!(dest, audio.with_extension("lrc"));
    assert_eq!(fs::read_to_string(&dest).unwrap(), "[00:01.00]first\n");

    let dest = LyricsLoader::write_lrc(&audio, "[00:02.00]second\n").unwrap();
    assert_eq!(fs::read_to_string(&dest).unwrap(), "[00:02.00]second\n");

    let leftovers: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
}
