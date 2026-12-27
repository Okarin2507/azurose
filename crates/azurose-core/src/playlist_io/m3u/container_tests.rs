use super::tests::{mk_album, mk_track, temp_dir};
use super::*;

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
            mk_track(
                &root_decoy_id,
                &root_decoy_id,
                "Decoy Root",
                "D",
                "Mix",
                40.0,
            ),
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
        assert!(
            is_absolute_or_container(raw),
            "{raw} must not resolve relatively"
        );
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
