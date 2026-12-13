//! GAP-B2/GAP-B3 pure helpers: the 1.0 artist-key invariant, custom picture change/reset, the
//! miss forget, and the album-cover store — all against a temp app dir, never the network.

use azurose_core::artist_images::{
    ArtistImageMisses, custom_artist_image_path, resolve_artist_image_path,
};
use azurose_core::{CoverPaths, LibraryStore};

use super::{
    canonical_artist_key, change_artist_picture, clear_artist_miss, reset_artist_picture,
    resolve_album_name_artist, set_album_cover_from_bytes,
};
use crate::test_util;

/// A valid 1x1 red PNG (the smallest decodable image the cover/artist stores accept).
const PNG_1X1: [u8; 69] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 0, 0, 3, 1,
    1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 73, 78, 68, 174, 66, 96, 130,
];

#[test]
fn artist_key_canonicalization_is_lowercase_only_never_folded() {
    // The WP5.16b invariant: diacritics and kana width survive, case and outer space do not.
    assert_eq!(canonical_artist_key("Beyoncé"), "beyoncé");
    assert_eq!(canonical_artist_key("  Beyoncé  "), "beyoncé");
    assert_eq!(canonical_artist_key("beyonce"), "beyonce");
    assert_ne!(canonical_artist_key("Beyoncé"), canonical_artist_key("Beyonce"));
    assert_eq!(canonical_artist_key("サクラ"), "サクラ");
    assert_ne!(canonical_artist_key("サクラ"), canonical_artist_key("さくら"));
    assert_eq!(canonical_artist_key(""), "unknown artist");
}

#[test]
fn change_and_reset_use_the_custom_picture_under_the_1_0_key() {
    let (_guard, dir) = test_util::app_dir("artist-change-reset");
    let image = dir.path().join("pic.png");
    std::fs::write(&image, PNG_1X1).expect("image fixture");
    // A stale miss for the same artist is forgotten by the change.
    ArtistImageMisses::record("beyoncé", 1_000).expect("record miss");

    let info = change_artist_picture("Beyoncé", &image).expect("custom picture saves");
    assert_eq!(info.artist_key, "beyoncé");
    assert!(info.custom);
    assert_eq!(info.path, custom_artist_image_path("beyoncé").to_string_lossy());
    assert_eq!(
        resolve_artist_image_path("beyoncé"),
        Some((custom_artist_image_path("beyoncé"), true))
    );
    assert!(
        !ArtistImageMisses::load().is_fresh("beyoncé", 1_005),
        "the change forgets the cached miss"
    );

    // Resetting by the display name (not the key) removes the same file.
    let after = reset_artist_picture("  Beyoncé ").expect("reset runs");
    assert_eq!(after, None);
    assert!(!custom_artist_image_path("beyoncé").exists());
    assert_eq!(resolve_artist_image_path("beyoncé"), None);
}

#[test]
fn change_rejects_an_unreadable_or_non_image_path() {
    let (_guard, dir) = test_util::app_dir("artist-change-rejects");
    let bogus = dir.path().join("notes.txt");
    std::fs::write(&bogus, b"not an image").expect("bogus fixture");
    assert!(change_artist_picture("Ado", &bogus).is_err());
    assert!(change_artist_picture("Ado", &dir.path().join("missing.png")).is_err());
    assert!(!custom_artist_image_path("ado").exists());
}

#[test]
fn clear_artist_miss_forgets_only_that_artist() {
    let (_guard, _dir) = test_util::app_dir("artist-miss-clear");
    ArtistImageMisses::record_many(&["ado".to_owned(), "beyoncé".to_owned()], 1_000)
        .expect("record misses");
    assert!(clear_artist_miss("Ado").expect("miss forgets"));
    assert!(!ArtistImageMisses::load().is_fresh("ado", 1_005));
    assert!(ArtistImageMisses::load().is_fresh("beyoncé", 1_005));
    assert!(!clear_artist_miss("Ado").expect("second forget"));
}

#[test]
fn set_album_cover_from_bytes_stores_and_assigns_the_cover() {
    let (_guard, dir) = test_util::app_dir("album-cover-set");
    let json = serde_json::json!({
        "Album A": {
            "name": "Album A",
            "artist": "Artist A",
            "year": 2001,
            "addedAt": 1,
            "tracks": [{
                "id": "/m/a1.flac",
                "title": "One",
                "artist": "Artist A",
                "album": "Album A",
                "filePath": "/m/a1.flac",
                "duration": 60.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("seed library");

    let saved = set_album_cover_from_bytes("Album A", "Artist A", &PNG_1X1)
        .expect("cover stores")
        .expect("album known");
    assert!(saved.starts_with(CoverPaths::cover_dir()));
    let library = LibraryStore::load_raw().expect("library reloads");
    let album = library.get("Album A").expect("album present");
    assert_eq!(
        album.cover_art.as_deref(),
        Some(CoverPaths::to_file_url(&saved).as_str())
    );

    // An unknown album name stores the file but assigns nothing (core contract).
    assert_eq!(
        set_album_cover_from_bytes("No Such Album", "Nobody", &PNG_1X1).expect("stores"),
        None
    );
    // Non-image bytes are rejected by the decode/sanity check.
    assert!(set_album_cover_from_bytes("Album A", "Artist A", b"not an image").is_err());
}

#[test]
fn cover_for_the_second_same_title_album_leaves_the_first_untouched() {
    let (_guard, dir) = test_util::app_dir("album-cover-duplicate-title");
    // Two albums named "Greatest Hits" by different artists. In `library.json` the second
    // album's map key is suffixed, but its DTO name is still "Greatest Hits" — a name-only
    // store would always overwrite Artist A's entry.
    let json = serde_json::json!({
        "Greatest Hits": {
            "name": "Greatest Hits",
            "artist": "Artist A",
            "year": 2001,
            "addedAt": 1,
            "coverArt": "file:///cover-a.jpg",
            "coverArtFull": "file:///cover-a.jpg",
            "tracks": [{
                "id": "/m/a1.flac", "title": "One", "artist": "Artist A",
                "album": "Greatest Hits", "filePath": "/m/a1.flac", "duration": 60.0
            }]
        },
        "Greatest Hits (Artist B)": {
            "name": "Greatest Hits",
            "artist": "Artist B",
            "year": 2002,
            "addedAt": 2,
            "tracks": [{
                "id": "/m/b1.flac", "title": "Two", "artist": "Artist B",
                "album": "Greatest Hits", "filePath": "/m/b1.flac", "duration": 60.0
            }]
        }
    });
    std::fs::write(
        dir.path().join("library.json"),
        serde_json::to_vec(&json).expect("library json"),
    )
    .expect("seed library");

    // The command path resolves the opaque key to (name, artist) — both halves.
    let albums = LibraryStore::load().expect("library loads");
    assert_eq!(albums.len(), 2, "both same-title albums load: {albums:?}");
    let (name_b, artist_b) =
        resolve_album_name_artist(&albums, "Greatest Hits\u{1f}Artist B").expect("B resolves");
    assert_eq!((name_b.as_str(), artist_b.as_str()), ("Greatest Hits", "Artist B"));
    let (name_a, artist_a) =
        resolve_album_name_artist(&albums, "Greatest Hits\u{1f}Artist A").expect("A resolves");
    assert_eq!((name_a.as_str(), artist_a.as_str()), ("Greatest Hits", "Artist A"));
    assert_eq!(resolve_album_name_artist(&albums, "Greatest Hits"), None);

    let saved = set_album_cover_from_bytes(&name_b, &artist_b, &PNG_1X1)
        .expect("cover stores")
        .expect("album known");
    let library = LibraryStore::load_raw().expect("library reloads");
    assert_eq!(
        library["Greatest Hits (Artist B)"].cover_art.as_deref(),
        Some(CoverPaths::to_file_url(&saved).as_str()),
        "Artist B's album gets the new cover"
    );
    assert_eq!(
        library["Greatest Hits"].cover_art.as_deref(),
        Some("file:///cover-a.jpg"),
        "Artist A's same-title album keeps its cover"
    );
}
