use std::collections::{HashMap, HashSet};
use std::fs;

use super::super::prune::{collect_missing, prune_tracks};
use super::super::source::{DirectoryWalker, KeyCase, TrackSource};
use crate::library::{AlbumDto, LibraryMap, TrackDto};
use crate::test_util::TempDir;

#[test]
fn prune_removes_each_gone_track_once_per_album() {
    let mut library: LibraryMap = serde_json::from_str(
        r#"{"A":{"name":"A","tracks":[{"filePath":"/m/1.flac"},{"filePath":"/m/2.flac"},{"filePath":"/m/3.flac"}]},
            "B":{"name":"B","tracks":[{"filePath":"/m/9.flac"}]}}"#,
    )
    .unwrap();
    let gone = vec![
        ("/m/1.flac".to_owned(), "A".to_owned()),
        ("/m/3.flac".to_owned(), "A".to_owned()),
        ("/m/nope.flac".to_owned(), "Missing".to_owned()),
    ];
    let mut touched = HashSet::new();
    assert_eq!(
        prune_tracks(&mut library, &gone, &mut touched, &|id: &str| id.to_owned()),
        2
    );
    assert_eq!(library["A"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(library["B"].tracks.as_ref().unwrap().len(), 1);
    assert_eq!(touched, HashSet::from(["A".to_owned()]));
}

#[test]
fn missing_collection_ignores_unscanned_roots() {
    let base = TempDir::new("missing-unscanned");
    let root = base.join("music");
    fs::create_dir_all(&root).unwrap();
    let seen_path = root.join("01.flac");
    fs::write(&seen_path, b"").unwrap();
    let gone_path = root.join("02.flac");
    let outside = base.join("elsewhere/03.flac");

    let mut library = LibraryMap::new();
    library.insert(
        "A".to_owned(),
        AlbumDto {
            tracks: Some(vec![TrackDto {
                file_path: Some(gone_path.to_string_lossy().into_owned()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        },
    );
    library.insert(
        "Outside".to_owned(),
        AlbumDto {
            tracks: Some(vec![TrackDto {
                file_path: Some(outside.to_string_lossy().into_owned()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        },
    );
    let walker = DirectoryWalker::with_key_case(vec![root], KeyCase::Sensitive);
    let walks = [walker.walk(&|| false)];
    let sources: [&dyn TrackSource; 1] = [&walker];
    let by_path: HashMap<String, (String, usize)> = library
        .iter()
        .flat_map(|(key, album)| {
            album
                .tracks
                .iter()
                .flatten()
                .enumerate()
                .filter_map(|(idx, t)| {
                    let fp = t.file_path.as_deref()?;
                    Some((walker.key(fp), (key.clone(), idx)))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let seen: HashSet<String> = walks[0]
        .entries
        .iter()
        .map(|entry| walker.key(&entry.id))
        .collect();
    let missing = collect_missing(&library, &by_path, &sources, &walks, &seen);
    assert_eq!(
        missing
            .safe
            .iter()
            .map(|(_, k)| k.as_str())
            .collect::<Vec<_>>(),
        vec!["A"]
    );
    assert!(missing.suspect.is_empty());
}
