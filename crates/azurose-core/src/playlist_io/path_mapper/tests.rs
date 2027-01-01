use super::*;
use crate::models::Track;
use crate::paths::{CoverPaths, decode_file_uri};

fn track(id: &str) -> Track {
    Track {
        id: id.to_owned(),
        file_path: id.to_owned(),
        ..Default::default()
    }
}

fn mapper_for(ids: &[&str], source_roots: &[&str]) -> TrackPathMapper {
    let album = Album {
        name: "Album".to_owned(),
        artist: "Artist".to_owned(),
        cover_thumb_path: None,
        cover_full_path: None,
        year: 0,
        added_at: 0,
        tracks: ids.iter().map(|id| track(id)).collect(),
    };
    let roots: Vec<String> = source_roots.iter().map(|root| (*root).to_owned()).collect();
    TrackPathMapper::from_albums(&[album], &roots)
}

#[test]
fn non_ascii_relative_paths_do_not_panic() {
    for raw in [
        "Кино/01.flac",
        "音楽/01.flac",
        "音楽カバー",
        "ééééééé",
        "ééé/x",
    ] {
        assert!(!is_http_url(raw));
        assert!(decode_file_uri(raw).is_none());
        assert!(!is_absolute_or_drive(raw));
        assert!(CoverPaths::to_local_path(Some(raw)).is_some());
    }
    assert_eq!(
        decode_file_uri("file:///a/%E9%9F%B3.flac").as_deref(),
        Some("/a/音.flac")
    );
}

// Ported from the Android `backup/tests.rs` mapper suite.
#[test]
fn remaps_linux_windows_and_saf_paths_without_false_bare_filename_matches() {
    let mapper = mapper_for(
        &[
            "/storage/emulated/0/Music/Rock/Alpha/01.flac",
            "/saf/primary:Music/Jazz/Beta/01.flac",
            "/storage/emulated/0/Music/flat_unique.flac",
        ],
        &["/home/okarin/MyLibrary"],
    );

    assert_eq!(
        mapper.map_id("/storage/emulated/0/Music/Rock/Alpha/01.flac"),
        MapOutcome::Exact("/storage/emulated/0/Music/Rock/Alpha/01.flac".to_owned())
    );
    // Linux -> Android MediaStore via auto suffix (>= 2 trailing segments).
    assert_eq!(
        mapper.map_id("/home/okarin/Music/Rock/Alpha/01.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/Rock/Alpha/01.flac".to_owned())
    );
    // Linux -> Android SAF path.
    assert_eq!(
        mapper.map_id("/home/okarin/Music/Jazz/Beta/01.flac"),
        MapOutcome::Remapped("/saf/primary:Music/Jazz/Beta/01.flac".to_owned())
    );
    // Windows backslash path -> Android SAF path.
    assert_eq!(
        mapper.map_id(r"D:\Tunes\Jazz\Beta\01.flac"),
        MapOutcome::Remapped("/saf/primary:Music/Jazz/Beta/01.flac".to_owned())
    );
    // Ambiguous bare filename in an unrelated folder must NOT falsely guess.
    assert_eq!(
        mapper.map_id("/tmp/OtherAlbum/01.flac"),
        MapOutcome::Unmatched("/tmp/OtherAlbum/01.flac".to_owned())
    );
    // Flat file directly under an explicit source_root remaps uniquely.
    assert_eq!(
        mapper.map_id("/home/okarin/MyLibrary/flat_unique.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/flat_unique.flac".to_owned())
    );
    // Flat file NOT under source_root has only 1 matching segment, so it stays unmatched.
    assert_eq!(
        mapper.map_id("/elsewhere/flat_unique.flac"),
        MapOutcome::Unmatched("/elsewhere/flat_unique.flac".to_owned())
    );
}

// Ported from the Android `backup/tests.rs` mapper suite.
#[test]
fn generic_disc_folder_requires_album_parent_match() {
    let mapper = mapper_for(&["/storage/0/Music/Z/AlbumW/CD1/01.flac"], &[]);

    // Only CD1/01.flac matches (2 segments), parent AlbumY != AlbumW -> must NOT match.
    assert_eq!(
        mapper.map_id("/home/okarin/Music/X/AlbumY/CD1/01.flac"),
        MapOutcome::Unmatched("/home/okarin/Music/X/AlbumY/CD1/01.flac".to_owned())
    );
    // Same for "Disc 1".
    assert_eq!(
        mapper.map_id("/home/okarin/Music/X/AlbumY/Disc 1/01.flac"),
        MapOutcome::Unmatched("/home/okarin/Music/X/AlbumY/Disc 1/01.flac".to_owned())
    );
    // AlbumW/CD1/01.flac matches 3 segments -> remapped.
    assert_eq!(
        mapper.map_id("/home/okarin/Music/X/AlbumW/CD1/01.flac"),
        MapOutcome::Remapped("/storage/0/Music/Z/AlbumW/CD1/01.flac".to_owned())
    );
}

// Ported from the Android `backup/tests.rs` mapper suite, plus the relative-path case where
// the colon used to be stripped as a volume prefix.
#[test]
fn colon_in_linux_folder_name_is_not_treated_as_drive_or_saf_prefix() {
    let mapper = mapper_for(&["/storage/emulated/0/Music/Re:Zero/01.flac"], &[]);

    assert_eq!(
        mapper.map_id("/Re:Zero/01.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/Re:Zero/01.flac".to_owned())
    );
    assert_eq!(
        normalize_path_segments("Re:Zero/01.flac"),
        ["re:zero", "01.flac"]
    );
    assert_eq!(
        mapper.map_id("Re:Zero/01.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/Re:Zero/01.flac".to_owned())
    );
}

#[test]
fn drive_and_saf_prefix_rules_are_unchanged() {
    assert_eq!(
        normalize_path_segments(r"C:\Users\u\Music"),
        ["users", "u", "music"]
    );
    assert_eq!(normalize_path_segments("c:Music/A"), ["music", "a"]);
    assert_eq!(
        normalize_path_segments("/saf/primary:Music/A/01.flac"),
        ["music", "a", "01.flac"]
    );
    assert_eq!(normalize_path_segments("/saf"), Vec::<String>::new());
    // Multi-letter colon prefixes are folder names, not drive letters.
    assert_eq!(normalize_path_segments("AB:cd/01.flac"), ["ab:cd", "01.flac"]);
}

// ADR 0002: Linux <-> Windows.
#[test]
fn maps_linux_and_windows_paths_both_ways() {
    let windows_local = mapper_for(&[r"C:\Users\u\Music\A\01.flac"], &[]);
    assert_eq!(
        windows_local.map_id(r"C:\Users\u\Music\A\01.flac"),
        MapOutcome::Exact(r"C:\Users\u\Music\A\01.flac".to_owned())
    );
    assert_eq!(
        windows_local.map_id("/home/u/Music/A/01.flac"),
        MapOutcome::Remapped(r"C:\Users\u\Music\A\01.flac".to_owned())
    );

    let linux_local = mapper_for(&["/home/u/Music/A/01.flac"], &[]);
    assert_eq!(
        linux_local.map_id(r"C:\Users\u\Music\A\01.flac"),
        MapOutcome::Remapped("/home/u/Music/A/01.flac".to_owned())
    );
}

// ADR 0002: Android MediaStore and `/saf/` IDs <-> Linux.
#[test]
fn maps_between_android_mediastore_saf_and_linux() {
    let android_local = mapper_for(&["/storage/emulated/0/Music/A/01.flac"], &[]);
    assert_eq!(
        android_local.map_id("/home/u/Music/A/01.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/A/01.flac".to_owned())
    );
    assert_eq!(
        android_local.map_id("/saf/primary:Music/A/01.flac"),
        MapOutcome::Remapped("/storage/emulated/0/Music/A/01.flac".to_owned())
    );

    let linux_local = mapper_for(&["/home/u/Music/A/01.flac"], &[]);
    assert_eq!(
        linux_local.map_id("/storage/emulated/0/Music/A/01.flac"),
        MapOutcome::Remapped("/home/u/Music/A/01.flac".to_owned())
    );
    assert_eq!(
        linux_local.map_id("/saf/primary:Music/A/01.flac"),
        MapOutcome::Remapped("/home/u/Music/A/01.flac".to_owned())
    );

    let saf_local = mapper_for(&["/saf/primary:Music/A/01.flac"], &[]);
    assert_eq!(
        saf_local.map_id("/home/u/Music/A/01.flac"),
        MapOutcome::Remapped("/saf/primary:Music/A/01.flac".to_owned())
    );
    assert_eq!(
        saf_local.map_id("/storage/emulated/0/Music/A/01.flac"),
        MapOutcome::Remapped("/saf/primary:Music/A/01.flac".to_owned())
    );
}

// ADR 0002: `root:` IDs map to other platforms and survive a root reinstall (new root id).
#[test]
fn maps_root_ids_across_roots_and_other_platforms() {
    let root_local = mapper_for(&["root:r1/A/01.flac"], &[]);
    assert_eq!(
        root_local.map_id("root:r1/A/01.flac"),
        MapOutcome::Exact("root:r1/A/01.flac".to_owned())
    );
    assert_eq!(
        root_local.map_id("root:r1/a/01.flac"),
        MapOutcome::Exact("root:r1/A/01.flac".to_owned())
    );
    // Reinstall: same relPath under a new root id is matched by trailing segments.
    assert_eq!(
        root_local.map_id("root:r2/A/01.flac"),
        MapOutcome::Remapped("root:r1/A/01.flac".to_owned())
    );
    assert_eq!(
        root_local.map_id("/home/u/Music/A/01.flac"),
        MapOutcome::Remapped("root:r1/A/01.flac".to_owned())
    );
    assert_eq!(
        root_local.map_id(r"C:\Users\u\Music\A\01.flac"),
        MapOutcome::Remapped("root:r1/A/01.flac".to_owned())
    );

    let linux_local = mapper_for(&["/home/u/Music/A/01.flac"], &[]);
    assert_eq!(
        linux_local.map_id("root:r1/A/01.flac"),
        MapOutcome::Remapped("/home/u/Music/A/01.flac".to_owned())
    );
}

// ADR 0002: a `root:<id>` source-root hint and a `root:<id>/…` track ID share the leading
// root segment, so the prefix tier can strip it before the suffix match.
#[test]
fn root_source_hint_prefix_matches_root_track_ids() {
    assert_eq!(normalize_path_segments("root:r1"), ["r1"]);
    assert_eq!(
        normalize_path_segments("root:r1/A/01.flac"),
        ["r1", "a", "01.flac"]
    );
    // The marker itself is matched case-insensitively.
    assert_eq!(normalize_path_segments("ROOT:R1/A/01.flac"), ["r1", "a", "01.flac"]);

    let mapper = mapper_for(&["/home/u/Music/Album/01.flac"], &["root:r1"]);
    assert_eq!(
        mapper.map_id("root:r1/Album/01.flac"),
        MapOutcome::Remapped("/home/u/Music/Album/01.flac".to_owned())
    );
}

// ADR 0002: exact matching is case-insensitive on every ID form.
#[test]
fn exact_matching_is_case_insensitive_on_every_id_form() {
    for id in [
        "/home/u/Music/A/01.flac",
        r"C:\Users\u\Music\A\01.flac",
        "/storage/emulated/0/Music/A/01.flac",
        "/saf/primary:Music/A/01.flac",
        "root:r1/A/01.flac",
    ] {
        let mapper = mapper_for(&[id], &[]);
        let differently_cased = id.to_uppercase();

        assert_eq!(
            mapper.map_id(&differently_cased),
            MapOutcome::Exact(id.to_owned()),
            "{differently_cased}"
        );
        assert!(mapper.is_exact(id), "{id}");
        assert!(mapper.is_exact(&differently_cased), "{differently_cased}");
    }

    let mapper = mapper_for(&["/home/u/Music/A/01.flac"], &[]);
    assert!(!mapper.is_exact("/elsewhere/01.flac"));
}

// Desktop `..` handling: pop the previous segment; a root id is not a folder and is kept.
#[test]
fn dotdot_pops_a_segment_and_never_pops_a_root_id() {
    assert_eq!(
        normalize_path_segments("/X/Album/CD1/../01.flac"),
        ["x", "album", "01.flac"]
    );
    assert_eq!(normalize_path_segments("a/../../b"), ["b"]);

    let mapper = mapper_for(&["/home/u/Music/A/01.flac"], &[]);
    assert_eq!(
        mapper.map_id("/home/u/Music/A/sub/../01.flac"),
        MapOutcome::Remapped("/home/u/Music/A/01.flac".to_owned())
    );

    assert_eq!(
        normalize_path_segments("root:r1/A/../01.flac"),
        ["r1", "01.flac"]
    );
    assert_eq!(
        normalize_path_segments("root:r1/../A/01.flac"),
        ["r1", "a", "01.flac"]
    );
}

// A track directly at an iOS root has a single relPath segment, below the auto tier's
// minimum of two; ADR 0002 leaves this to P9. Documented limitation, not a regression.
#[test]
fn track_directly_at_a_root_needs_a_second_segment() {
    let mapper = mapper_for(&["root:r1/01.flac"], &[]);
    assert_eq!(
        normalize_path_segments("root:r1/01.flac"),
        ["r1", "01.flac"]
    );
    assert_eq!(
        mapper.map_id("/home/u/Music/01.flac"),
        MapOutcome::Unmatched("/home/u/Music/01.flac".to_owned())
    );
    assert_eq!(
        mapper.map_id("root:r2/01.flac"),
        MapOutcome::Unmatched("root:r2/01.flac".to_owned())
    );
}

#[test]
fn verbatim_and_unc_windows_paths_normalize_and_remap() {
    assert_eq!(
        normalize_path_segments(r"\\?\C:\Users\Okarin\Music\Artist\Album\01.flac"),
        ["users", "okarin", "music", "artist", "album", "01.flac"]
    );
    assert_eq!(
        normalize_path_segments(r"\\?\UNC\NAS\Music\Artist\Album\01.flac"),
        ["nas", "music", "artist", "album", "01.flac"]
    );

    let win_local = mapper_for(
        &[r"C:\Users\Okarin\Music\Artist\Album\01.flac"],
        &["/home/okarin/Music"],
    );
    // Exact match ignores `\\?\`, drive/path casing, and slash direction.
    assert_eq!(
        win_local.map_id(r"\\?\c:\users\okarin\music\artist\album\01.FLAC"),
        MapOutcome::Exact(r"C:\Users\Okarin\Music\Artist\Album\01.flac".to_owned())
    );
    assert_eq!(
        win_local.map_id("c:/Users/okarin/Music/Artist/Album/01.flac"),
        MapOutcome::Exact(r"C:\Users\Okarin\Music\Artist\Album\01.flac".to_owned())
    );
    // Verbatim source path maps to Linux library via suffix segments too.
    let linux_local = mapper_for(
        &["/home/okarin/Music/Artist/Album/01.flac"],
        &[r"\\?\C:\Users\Okarin\Music"],
    );
    assert_eq!(
        linux_local.map_id(r"\\?\C:\Users\Okarin\Music\Artist\Album\01.flac"),
        MapOutcome::Remapped("/home/okarin/Music/Artist/Album/01.flac".to_owned())
    );
}
