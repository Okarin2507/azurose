use super::*;

fn mk_track(
    id: &str,
    file_path: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
) -> Track {
    Track {
        id: id.to_owned(),
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration,
        file_path: file_path.to_owned(),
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

fn temp_playlist(tag: &str, ext: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "azurose-m3u-{tag}-{}-{:?}.{}",
        std::process::id(),
        std::thread::current().id(),
        ext
    ));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "azurose-m3u-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn utf8_m3u8_entries_decode() {
    let parsed = parse_m3u(
        "#EXTM3U\n#EXTINF:123,Beyonc\u{00E9} - D\u{00E9}j\u{00E0} Vu\n/music/Beyonc\u{00E9}.flac\n",
    );
    assert_eq!(parsed.entries.len(), 1);
    let entry = &parsed.entries[0];
    assert_eq!(entry.artist.as_deref(), Some("Beyonc\u{00E9}"));
    assert_eq!(entry.title.as_deref(), Some("D\u{00E9}j\u{00E0} Vu"));
    assert_eq!(entry.raw_path, "/music/Beyonc\u{00E9}.flac");
}

#[test]
fn export_m3u8_formats_headers_extinf_extalb_and_fallbacks() {
    let t1 = mk_track(
        "/saf/primary:Music/Ado/Zanmu/01.flac",
        "",
        "Show\nLive",
        "Ado\r\n",
        "Zanmu\r",
        213.6,
    );
    let t2 = mk_track(
        "id2",
        "/storage/0/Music/Solo.mp3",
        "Instrumental",
        "",
        "",
        0.0,
    );
    let t3 = mk_track("id3", "C:\\Music\\line\nbreak.flac", "", "", "", 10.0);
    let text = format_m3u8("Road\nTrip\r", &[t1, t2, t3]);
    assert!(!text.contains('\r'));
    let expected = "\
#EXTM3U
#PLAYLIST:Road Trip
#EXTINF:214,Ado - Show Live
#EXTALB:Zanmu
/saf/primary:Music/Ado/Zanmu/01.flac
#EXTINF:-1,Instrumental
/storage/0/Music/Solo.mp3
#EXTINF:10,
C:\\Music\\line break.flac
";
    assert_eq!(text, expected);
}

#[test]
fn suggest_export_filename_strips_unsafe_chars_and_falls_back() {
    // Android `sanitize_export_filename`, merged into `playlist_io::suggest_export_filename`
    // (80 code points, owner decision for 2.0; the function itself lives in `mod.rs`).
    use crate::playlist_io::suggest_export_filename;

    assert_eq!(
        suggest_export_filename("  My / Best: Mix? *2025*  ", "m3u8"),
        "My _ Best_ Mix_ _2025.m3u8"
    );
    assert_eq!(suggest_export_filename("...___...", "zip"), "playlist.zip");
    assert_eq!(
        suggest_export_filename(&"\u{97F3}".repeat(100), "m3u8")
            .chars()
            .count(),
        80 + 5
    );
}

#[test]
fn parse_m3u_handles_bom_crlf_comments_non_ascii_and_name_fallbacks() {
    let raw = "\u{FEFF}#EXTM3U\r\n# 音楽コメント\r\n\r\n#EXTINF:180.4,Artist - Title\r\n#EXTALB:Album\r\n/music/01.flac\r\n#EXTINF:-1,Solo\r\n/music/02.flac\r\n";
    let parsed = parse_m3u(raw);
    // Desktop `parse_m3u` leaves the name to the caller; `import_m3u_str` applies the same
    // fallback order as Android (`#PLAYLIST:`, then hint stem, then "Imported Playlist").
    assert_eq!(parsed.playlist_name, None);
    assert_eq!(parsed.entries.len(), 2);
    assert_eq!(
        parsed.entries[0],
        M3uEntry {
            raw_path: "/music/01.flac".to_owned(),
            // Desktop keeps the fractional duration; only finite `> 0` values survive.
            duration_secs: Some(180.4),
            artist: Some("Artist".to_owned()),
            title: Some("Title".to_owned()),
            album: Some("Album".to_owned()),
        }
    );
    assert_eq!(
        parsed.entries[1],
        M3uEntry {
            raw_path: "/music/02.flac".to_owned(),
            duration_secs: None,
            artist: None,
            title: Some("Solo".to_owned()),
            album: None,
        }
    );

    let albums = vec![mk_album(
        "A",
        vec![mk_track(
            "/music/01.flac",
            "/music/01.flac",
            "Title",
            "Artist",
            "Album",
            180.0,
        )],
    )];
    // `.M3U8` is stripped case-insensitively by `Path::file_stem`.
    let hinted = import_m3u_str(
        "/music/01.flac\n",
        Some(Path::new("/tmp/Road Trip.M3U8")),
        &albums,
        &[],
    )
    .unwrap();
    assert_eq!(hinted.name, "Road Trip");

    let fallback = import_m3u_str("/music/01.flac\n", None, &albums, &[]).unwrap();
    assert_eq!(fallback.name, "Imported Playlist");

    // Desktop enforces the 16 MiB cap in `import_m3u_str`, not in the infallible `parse_m3u`.
    let oversized = "a".repeat(MAX_M3U_BYTES + 1);
    assert!(matches!(
        import_m3u_str(&oversized, None, &albums, &[]),
        Err(PlaylistIoError::TooLarge { .. })
    ));
}

#[test]
fn nul_byte_in_imported_text_is_rejected() {
    // Android `readBoundedText` rejects NUL as binary data; the merged error enum has no
    // dedicated variant, so it reuses the invalid-text error (owner decision).
    let albums = vec![mk_album(
        "A",
        vec![mk_track(
            "/music/01.flac",
            "/music/01.flac",
            "One",
            "Art",
            "A",
            100.0,
        )],
    )];
    let result = import_m3u_str("#EXTM3U\n/music/01.flac\0\n", None, &albums, &[]);
    assert!(
        matches!(result, Err(PlaylistIoError::BinaryData)),
        "NUL bytes must be rejected, got {result:?}"
    );
}

#[test]
fn nul_byte_in_legacy_m3u_file_is_rejected_before_cp1252_fallback() {
    // NUL is valid Windows-1252, so the check must run before the legacy fallback decode.
    let bytes: &[u8] = b"#EXTM3U\n/music/01.flac\0\n";
    let path = temp_playlist("nul-m3u", "m3u", bytes);
    let result = import_m3u_file(&path, &[], &[]);
    let _ = std::fs::remove_file(&path);
    assert!(
        matches!(result, Err(PlaylistIoError::BinaryData)),
        "NUL bytes in a .m3u file must be rejected, got {result:?}"
    );
}

#[test]
fn cp1252_m3u_file_decodes_legacy_bytes() {
    // 0xE9 is "e-acute" and 0x93/0x94 are curly quotes in CP1252; neither is valid UTF-8 here.
    let bytes: &[u8] = b"#EXTM3U\n#EXTINF:10,Caf\xE9 \x93Live\x94\n/music/caf\xE9.flac\n";
    let path = temp_playlist("cp1252", "m3u", bytes);
    let album = mk_album(
        "Live",
        vec![mk_track(
            "/music/caf\u{00E9}.flac",
            "/music/caf\u{00E9}.flac",
            "Caf\u{00E9} \u{201C}Live\u{201D}",
            "",
            "Live",
            10.0,
        )],
    );
    let result = import_m3u_file(&path, &[album], &[]);
    let _ = std::fs::remove_file(&path);
    let result = result.expect("legacy .m3u CP1252 bytes must decode");
    assert_eq!(result.total_entries, 1);
    assert_eq!(result.exact, 1);
    assert_eq!(result.track_ids, vec!["/music/caf\u{00E9}.flac"]);
    assert_eq!(
        decode_cp1252_bytes(&[0x43, 0x61, 0x66, 0xE9, 0x20, 0x93, 0x94]),
        "Caf\u{00E9} \u{201C}\u{201D}"
    );
}

#[test]
fn cp1252_bytes_in_m3u8_are_rejected() {
    let bytes: &[u8] = b"#EXTM3U\n#EXTINF:10,Caf\xE9\n/music/caf\xE9.flac\n";
    let path = temp_playlist("cp1252-8", "m3u8", bytes);
    let result = import_m3u_file(&path, &[], &[]);
    let _ = std::fs::remove_file(&path);
    assert!(
        matches!(result, Err(PlaylistIoError::InvalidUtf8)),
        "invalid UTF-8 in .m3u8 must be rejected, got {result:?}"
    );
}

#[test]
fn match_m3u_resolves_exact_file_url_remapped_disc_and_metadata() {
    let albums = vec![mk_album(
        "Alpha",
        vec![
            mk_track(
                "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
                "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
                "Opening",
                "Band",
                "Alpha",
                200.0,
            ),
            mk_track(
                "/saf/primary:Music/Box/CD1/02.flac",
                "/saf/primary:Music/Box/CD1/02.flac",
                "Encore",
                "Band",
                "Box",
                150.0,
            ),
            mk_track(
                "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
                "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
                "Hidden Gem",
                "Indie Artist",
                "Debut",
                242.0,
            ),
            // Two tracks with the same artist + title in different albums / durations.
            mk_track(
                "/storage/emulated/0/Music/V1/dup.flac",
                "/storage/emulated/0/Music/V1/dup.flac",
                "Echo",
                "Synth",
                "Single",
                120.0,
            ),
            mk_track(
                "/storage/emulated/0/Music/V2/dup.flac",
                "/storage/emulated/0/Music/V2/dup.flac",
                "Echo",
                "Synth",
                "Live",
                310.0,
            ),
        ],
    )];

    let m3u = "\
#EXTM3U
#PLAYLIST:Cross Platform Mix
#EXTINF:200,Band - Opening
file://localhost/storage/emulated/0/music/rock/alpha/01%20Track.flac
#EXTINF:150,Band - Encore
D:\\DesktopMusic\\Box\\CD1\\02.flac
#EXTINF:241,  indie   artist  -  hidden gem
#EXTALB:Debut
/completely/different/path/unknown.mp3
#EXTINF:311,Synth - Echo
/missing/echo_live.flac
#EXTINF:200,Band - Opening
/storage/emulated/0/Music/Rock/Alpha/01 Track.flac
#EXTINF:150,Other Band - Encore
/other/WrongAlbum/CD1/02.flac
#EXTINF:200,Synth - Echo
/missing/ambiguous_no_match.flac
#EXTINF:241,Indie Artist - Hidden Gem
#EXTALB:Wrong Album
/missing/wrong_album.flac
";

    let res = import_m3u_str(m3u, Some(Path::new("fallback.m3u8")), &albums, &[]).unwrap();
    assert_eq!(res.name, "Cross Platform Mix");
    assert_eq!(
        res.track_ids,
        vec![
            "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
            "/saf/primary:Music/Box/CD1/02.flac",
            "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
            "/storage/emulated/0/Music/V2/dup.flac",
        ]
    );
    assert_eq!(res.exact, 1);
    assert_eq!(res.remapped, 1);
    assert_eq!(res.metadata, 2);
    // Duplicate exact entry deduplicated without counting as unmatched; 3 genuinely unmatched:
    // WrongAlbum/CD1/02.flac, Echo @ 200s (ambiguous), and Hidden Gem with Wrong Album.
    assert_eq!(res.unmatched, 3);
    assert_eq!(res.total_entries, 8);
}

#[test]
fn match_m3u_rejects_empty_and_zero_matches() {
    let albums = vec![mk_album(
        "A",
        vec![mk_track(
            "/m/01.flac",
            "/m/01.flac",
            "One",
            "Art",
            "A",
            100.0,
        )],
    )];

    assert!(matches!(
        import_m3u_str("#EXTM3U\n#PLAYLIST:Empty\n", None, &albums, &[]),
        Err(PlaylistIoError::EmptyPlaylist)
    ));

    assert!(matches!(
        import_m3u_str(
            "#EXTM3U\n#EXTINF:90,Unknown - Nope\n/nope/missing.flac\n",
            None,
            &albums,
            &[]
        ),
        Err(PlaylistIoError::NoMatchingTracks { total: 1 })
    ));
}

#[test]
fn match_m3u_handles_artistless_tracks_album_fallback_http_urls_and_file_fragments() {
    let albums = vec![mk_album(
        "Fallback Album",
        vec![
            mk_track(
                "/storage/0/Music/Solo.flac",
                "/storage/0/Music/Solo.flac",
                "Solo Instrumental",
                "",
                "",
                180.0,
            ),
            mk_track(
                "/storage/0/Music/Artist/Song #1.flac",
                "/storage/0/Music/Artist/Song #1.flac",
                "Song #1",
                "Some Band",
                "",
                205.0,
            ),
        ],
    )];

    // Title-only entry without `#EXTALB` must NOT match even an artist-less track,
    // while adding `#EXTALB:<album>` disambiguates and matches the artist-less track.
    // A track with empty `track.album` matches `#EXTALB:<album.name>`.
    // An HTTP(S) URL does not get remapped via trailing segments (`Artist/Song #1.flac`).
    // A `file://` URL strips `#fragment` while decoding `%23`.
    let m3u = "\
#EXTM3U
#EXTINF:180,Solo Instrumental
/other/path/solo_no_album.mp3
#EXTINF:180,Solo Instrumental
#EXTALB:Fallback Album
/other/path/solo_with_album.mp3
#EXTINF:180,Song #1
/other/path/no_artist_for_band_track.mp3
#EXTINF:205,Some Band - Song #1
#EXTALB:Fallback Album
/other/path/by_album_fallback.mp3
https://stream.example.com/Artist/Song%20%231.flac
file:///storage/0/Music/Artist/Song%20%231.flac#t=10
";
    let res = import_m3u_str(m3u, None, &albums, &[]).unwrap();
    assert_eq!(
        res.track_ids,
        vec![
            "/storage/0/Music/Solo.flac",
            "/storage/0/Music/Artist/Song #1.flac",
        ]
    );
    assert_eq!(res.metadata, 2);
    // `file://...Song%20%231.flac#t=10` resolves Exact (deduped into track_ids), while
    // `Solo Instrumental` without album/artist, `Song #1` without artist, and the `https://`
    // URL stay unmatched.
    assert_eq!(res.exact, 0);
    assert_eq!(res.unmatched, 3);
}

#[test]
fn parse_and_match_m3u_handles_lone_cr_line_endings_and_empty_artist() {
    let content = concat!(
        "#EXTM3U\r",
        "#PLAYLIST:CR Mix\r",
        "#EXTINF:180,Intro\r",
        "/missing/intro.flac\r",
        "#EXTINF:205,Some Band - Song #1\r",
        "/missing/song1.flac\r",
    );
    let parsed = parse_m3u(content);
    assert_eq!(parsed.playlist_name.as_deref(), Some("CR Mix"));
    assert_eq!(parsed.entries.len(), 2);
    assert_eq!(parsed.entries[0].title.as_deref(), Some("Intro"));
    assert_eq!(parsed.entries[0].artist, None);
    assert_eq!(parsed.entries[1].artist.as_deref(), Some("Some Band"));
    assert_eq!(parsed.entries[1].title.as_deref(), Some("Song #1"));

    let albums = vec![mk_album(
        "Album",
        vec![
            mk_track("/m/intro.flac", "/m/intro.flac", "Intro", "", "Other", 180.0),
            mk_track(
                "/m/song1.flac",
                "/m/song1.flac",
                "Song #1",
                "Some Band",
                "Album",
                205.0,
            ),
        ],
    )];
    let res = import_m3u_str(content, None, &albums, &[]).unwrap();
    assert_eq!(res.track_ids, vec!["/m/song1.flac"]);
    assert_eq!(res.metadata, 1);
    assert_eq!(res.unmatched, 1);
}

#[test]
fn container_ids_are_not_resolved_or_probed_against_the_playlist_dir() {
    // Decoy track IDs equal the exact paths a buggy relative resolution would produce. They
    // need no file on disk: `map_exact` runs before any probe, so matching a decoy means the
    // playlist directory won. Probing itself is covered by `container_ids_are_absolute_and_never_probed`.
    let dir = temp_dir("container-ids");
    let root_decoy_id = dir.join("root:r1/A/01.flac").to_string_lossy().into_owned();
    let content_decoy_id = dir
        .join("content:/media/external/audio/media/7")
        .to_string_lossy()
        .into_owned();

    let albums = vec![mk_album(
        "Mix",
        vec![
            mk_track(
                "root:r1/A/01.flac",
                "root:r1/A/01.flac",
                "Root Song",
                "R",
                "Mix",
                10.0,
            ),
            mk_track(
                "/saf/primary:Music/x.flac",
                "/saf/primary:Music/x.flac",
                "Saf Song",
                "S",
                "Mix",
                20.0,
            ),
            mk_track(
                "content://media/external/audio/media/7",
                "content://media/external/audio/media/7",
                "Content Song",
                "C",
                "Mix",
                30.0,
            ),
            mk_track(&root_decoy_id, &root_decoy_id, "Decoy Root", "D", "Mix", 40.0),
            mk_track(
                &content_decoy_id,
                &content_decoy_id,
                "Decoy Content",
                "D",
                "Mix",
                50.0,
            ),
        ],
    )];

    let playlist = dir.join("list.m3u8");
    let content = "\
root:r1/A/01.flac
/saf/primary:Music/x.flac
content://media/external/audio/media/7
";
    let res = import_m3u_str(content, Some(&playlist), &albums, &[]).expect("container ids map");
    assert_eq!(
        res.track_ids,
        vec![
            "root:r1/A/01.flac".to_owned(),
            "/saf/primary:Music/x.flac".to_owned(),
            "content://media/external/audio/media/7".to_owned(),
        ]
    );
    assert_eq!(res.exact, 3);
    assert_eq!(res.remapped, 0);
    assert_eq!(res.metadata, 0);
    assert_eq!(res.unmatched, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn container_ids_are_absolute_and_never_probed() {
    for raw in [
        "/saf/primary:Music/x.flac",
        "/saf",
        "content://media/external/audio/media/7",
        "content:media/1",
        "root:r1/A/01.flac",
        "ROOT:r1/A/01.flac",
    ] {
        assert!(is_container_id(raw), "{raw} is a container id");
        assert!(is_absolute_or_container(raw), "{raw} must not resolve relatively");
        assert!(!should_probe_entry(raw), "{raw} must never be probed");
    }
    assert!(should_probe_entry("/music/a.flac"));
    assert!(should_probe_entry("C:\\Music\\a.flac"));
    assert!(!should_probe_entry("relative/a.flac"));
    assert!(!should_probe_entry("https://example.com/a.flac"));
    assert!(!is_absolute_or_container("relative/a.flac"));
}

#[test]
fn relative_entries_still_resolve_against_the_playlist_dir() {
    // Desktop behaviour kept (owner decision 2): a relative entry resolves against the
    // playlist's directory before any suffix or metadata matching.
    let dir = temp_dir("relative");
    std::fs::create_dir_all(dir.join("Album")).unwrap();
    let real = dir.join("Album/01.flac");
    std::fs::write(&real, b"real").unwrap();
    let real_id = real.to_string_lossy().into_owned();

    let albums = vec![mk_album(
        "Mix",
        vec![
            mk_track(&real_id, &real_id, "Local File", "L", "Mix", 60.0),
            mk_track(
                "/library/Album/01.flac",
                "/library/Album/01.flac",
                "Library File",
                "L",
                "Mix",
                61.0,
            ),
        ],
    )];
    let playlist = dir.join("list.m3u8");
    let res = import_m3u_str("Album/01.flac\n", Some(&playlist), &albums, &[]).unwrap();
    assert_eq!(res.track_ids, vec![real_id]);
    assert_eq!(res.exact, 1);
    let _ = std::fs::remove_dir_all(&dir);
}
