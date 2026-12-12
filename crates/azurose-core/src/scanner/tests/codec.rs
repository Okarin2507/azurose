use std::collections::HashSet;
use std::path::Path;

use lofty::file::FileType;

use super::super::grouping::merge_split_albums;
use super::super::metadata::codec_name;
use crate::library::{AlbumDto, LibraryMap, TrackDto};

#[test]
fn alac_in_an_m4a_is_told_apart_from_aac() {
    let m4a = Path::new("/m/song.m4a");
    assert_eq!(codec_name(FileType::Mp4, m4a, Some(16)), "ALAC");
    assert_eq!(codec_name(FileType::Mp4, m4a, Some(24)), "ALAC");
    assert_eq!(
        codec_name(FileType::Mp4, m4a, Some(0)),
        "AAC",
        "bit_depth > 0 is the ALAC signal"
    );
    assert_eq!(codec_name(FileType::Mp4, m4a, None), "AAC");
    assert_eq!(
        codec_name(FileType::Mp4, Path::new("/m/song.alac"), None),
        "ALAC"
    );
    assert_eq!(codec_name(FileType::Flac, m4a, Some(16)), "FLAC");
    assert_eq!(
        codec_name(FileType::Aac, Path::new("/m/a.aac"), None),
        "AAC"
    );
    assert_eq!(
        codec_name(FileType::Aiff, Path::new("/m/a.aiff"), Some(16)),
        "AIFF"
    );
    assert_eq!(
        crate::models::normalize_codec("ALAC", "/m/song.m4a"),
        "ALAC"
    );
}

#[test]
fn merge_split_albums_still_merges_within_one_folder() {
    let mut lib = LibraryMap::new();
    for (key, artist, path) in [
        ("EP", "Artist A", "/music/ep/01.flac"),
        ("EP (Artist B)", "Artist B", "/music/ep/02.flac"),
    ] {
        lib.insert(
            key.to_owned(),
            AlbumDto {
                name: Some(key.to_owned()),
                artist: Some(artist.to_owned()),
                album_artist: Some(artist.to_owned()),
                tracks: Some(vec![TrackDto {
                    file_path: Some(path.to_owned()),
                    artist: Some(artist.to_owned()),
                    ..TrackDto::default()
                }]),
                ..AlbumDto::default()
            },
        );
    }
    let mut touched = HashSet::new();
    let mut mixed = HashSet::new();
    let mut detached = Vec::new();
    assert_eq!(
        merge_split_albums(&mut lib, &mut touched, &mut mixed, &mut detached),
        1
    );
    assert!(lib.contains_key("EP") && !lib.contains_key("EP (Artist B)"));
    assert_eq!(lib["EP"].tracks.as_ref().unwrap().len(), 2);
    assert!(mixed.contains("EP"));
}
