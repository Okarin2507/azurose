use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::library::{AlbumDto, LibraryMap};
use crate::models::{VARIOUS_ARTISTS, split_artists};

use super::collect_album_cover_candidates;
use super::metadata::Parsed;
use super::path_key;

static DISC_FOLDER_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(cd|disc|disk|dvd|vol|volume)[\s._-]*\d+").unwrap());
static SPLIT_ALBUM_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?P<base>.+) \((?P<who>[^()]+)\)(?: \d+)?$").unwrap());

pub(crate) fn is_disc_folder(name: &str) -> bool {
    DISC_FOLDER_RX.is_match(name.trim())
}

#[derive(Default)]
pub(super) struct AlbumFolders {
    own: HashSet<String>,
    parents: HashSet<String>,
}

impl AlbumFolders {
    pub(super) fn from_album(album: &AlbumDto) -> Self {
        let mut f = Self::default();
        if let Some(tracks) = &album.tracks {
            for t in tracks {
                if let Some(fp) = &t.file_path {
                    f.add(fp);
                }
            }
        }
        f
    }

    pub(super) fn add(&mut self, file_path: &str) {
        let folder = album_folder(file_path);
        let key = folder.to_lowercase();
        if self.own.insert(key)
            && let Some(parent) = Path::new(&folder).parent()
        {
            let p = parent.to_string_lossy().to_lowercase();
            if !p.is_empty() {
                self.parents.insert(p);
            }
        }
    }

    /// Case-folded folder key computed once by the caller (`same_album` probes the same file
    /// against every candidate album).
    fn is_same_folder_key(&self, folder_key: &str) -> bool {
        self.own.contains(folder_key)
    }

    fn is_near_key(&self, folder_key: &str, parent: Option<&Path>) -> bool {
        if self.own.contains(folder_key) || self.parents.contains(folder_key) {
            return true;
        }
        if let Some(parent) = parent {
            let pk = parent.to_string_lossy().to_lowercase();
            return !pk.is_empty() && (self.parents.contains(&pk) || self.own.contains(&pk));
        }
        false
    }
}

pub(super) fn album_folder(file_path: &str) -> String {
    let p = Path::new(file_path);
    let Some(dir) = p.parent() else {
        return String::new();
    };
    if let Some(name) = dir.file_name().and_then(|n| n.to_str())
        && is_disc_folder(name)
        && let Some(parent) = dir.parent()
    {
        let ps = parent.to_string_lossy();
        if !ps.is_empty() {
            return ps.into_owned();
        }
    }
    dir.to_string_lossy().into_owned()
}

pub(super) fn same_artist(a: &str, b: &str) -> bool {
    normalize_artist(a) == normalize_artist(b)
}

pub(super) fn normalize_artist(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub(super) fn common_artist<'a>(
    track_artists: impl IntoIterator<Item = Option<&'a str>>,
) -> String {
    let mut artists = track_artists.into_iter();
    let Some(first) = artists.next() else {
        return VARIOUS_ARTISTS.to_owned();
    };
    // Keep each display spelling next to its folded key, so later intersections are O(1) per
    // artist instead of re-normalizing the surviving names again for every track.
    let mut common: Vec<(&str, String)> = split_artists(first.unwrap_or(""))
        .into_iter()
        .map(|name| (name, normalize_artist(name)))
        .collect();
    if common.is_empty() {
        return VARIOUS_ARTISTS.to_owned();
    }
    for artist in artists {
        if common.is_empty() {
            break;
        }
        let keys: HashSet<String> = split_artists(artist.unwrap_or(""))
            .into_iter()
            .map(normalize_artist)
            .collect();
        common.retain(|(_, key)| keys.contains(key));
    }
    common
        .first()
        .map(|(name, _)| (*name).to_owned())
        .unwrap_or_else(|| VARIOUS_ARTISTS.to_owned())
}

pub(super) fn merge_split_albums(
    library: &mut LibraryMap,
    touched: &mut HashSet<String>,
    mixed: &mut HashSet<String>,
    detached_covers: &mut Vec<PathBuf>,
) -> usize {
    let mut merged = 0usize;
    let keys: Vec<String> = library.keys().cloned().collect();
    for key in keys {
        let Some(cap) = SPLIT_ALBUM_RX.captures(&key) else {
            continue;
        };
        let base_key = cap["base"].to_owned();
        let who = cap["who"].to_owned();
        if base_key == key || !library.contains_key(&base_key) {
            continue;
        }
        let shares_and_matches = {
            let Some(split) = library.get(&key) else {
                continue;
            };
            let Some(split_tracks) = split.tracks.as_deref().filter(|t| !t.is_empty()) else {
                continue;
            };
            let matches_who = split
                .album_artist
                .as_deref()
                .is_some_and(|a| same_artist(&who, a))
                || split
                    .artist
                    .as_deref()
                    .is_some_and(|a| same_artist(&who, a));
            if !matches_who {
                false
            } else {
                let target_folders: HashSet<String> = library
                    .get(&base_key)
                    .and_then(|a| a.tracks.as_ref())
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.file_path.as_deref())
                    .map(|fp| album_folder(fp).to_lowercase())
                    .collect();
                !target_folders.is_empty()
                    && split_tracks
                        .iter()
                        .filter_map(|t| t.file_path.as_deref())
                        .any(|fp| target_folders.contains(&album_folder(fp).to_lowercase()))
            }
        };
        if !shares_and_matches {
            continue;
        }

        let Some(mut split_owned) = library.shift_remove(&key) else {
            continue;
        };
        let Some(target) = library.get_mut(&base_key) else {
            library.insert(key, split_owned);
            continue;
        };
        if let Some(tracks) = &mut split_owned.tracks {
            let target_tracks = target.tracks.get_or_insert_with(Vec::new);
            for mut t in tracks.drain(..) {
                t.album = Some(base_key.clone());
                target_tracks.push(t);
            }
        }
        if target.cover_art.as_deref().unwrap_or("").is_empty()
            && !split_owned.cover_art.as_deref().unwrap_or("").is_empty()
        {
            target.cover_art = split_owned.cover_art;
            target.cover_art_full = split_owned.cover_art_full;
        } else {
            collect_album_cover_candidates(&key, &split_owned, detached_covers);
        }
        if target.year == 0 {
            target.year = split_owned.year;
        }
        let t_at = if target.added_at == 0 {
            i64::MAX
        } else {
            target.added_at
        };
        let s_at = if split_owned.added_at == 0 {
            i64::MAX
        } else {
            split_owned.added_at
        };
        let min_at = t_at.min(s_at);
        target.added_at = if min_at == i64::MAX { 0 } else { min_at };

        let s_aa = split_owned
            .album_artist
            .as_deref()
            .or(split_owned.artist.as_deref())
            .unwrap_or("");
        let t_aa = target
            .album_artist
            .as_deref()
            .or(target.artist.as_deref())
            .unwrap_or("");
        if !same_artist(s_aa, t_aa) {
            mixed.insert(base_key.clone());
        }
        touched.insert(base_key);
        merged += 1;
    }
    merged
}

fn same_album(
    cache: &mut HashMap<String, AlbumFolders>,
    key: &str,
    album: &AlbumDto,
    r: &Parsed,
) -> bool {
    if album.tracks.as_ref().is_none_or(|t| t.is_empty()) {
        return true;
    }
    let folders = cache
        .entry(key.to_owned())
        .or_insert_with(|| AlbumFolders::from_album(album));
    // One folder-key computation for both folder probes below.
    let folder = album_folder(&r.file_path);
    let folder_key = folder.to_lowercase();
    if folders.is_same_folder_key(&folder_key) {
        return true;
    }
    if let Some(aa) = album
        .album_artist
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        && let Some(ra) = r.album_artist.as_deref().filter(|s| !s.trim().is_empty())
    {
        return same_artist(aa, ra);
    }
    if folders.is_near_key(&folder_key, Path::new(&folder).parent()) {
        return true;
    }
    let candidate = r.album_artist.as_deref().unwrap_or(&r.artist);
    album
        .artist
        .as_deref()
        .is_some_and(|a| same_artist(a, candidate))
        || album
            .album_artist
            .as_deref()
            .is_some_and(|a| same_artist(a, &r.artist))
}

/// Whether a stored album key still represents the parsed album tag. A key that was made unique
/// with a `" (Artist)"` (or `" (Artist) 2"`) suffix keeps matching when its base is the tag.
/// True when `key` is the album key the scanner would have produced for this tag: the tag itself,
/// or a collision key `Album (Who)[ n]` whose `Who` is the track's album artist or artist (so a
/// real album titled `Album (Deluxe)` does not capture a track retagged to plain `Album`).
fn album_key_matches_tag(key: &str, r: &Parsed) -> bool {
    key == r.album
        || SPLIT_ALBUM_RX.captures(key).is_some_and(|cap| {
            cap["base"] == *r.album
                && (same_artist(&cap["who"], &r.artist)
                    || r.album_artist.as_deref().is_some_and(|aa| same_artist(&cap["who"], aa)))
        })
}

pub(super) fn resolve_album(
    library: &mut LibraryMap,
    cache: &mut HashMap<String, AlbumFolders>,
    by_path: &HashMap<String, (String, usize)>,
    r: &Parsed,
    now_ms: i64,
) -> (String, bool) {
    // Album-key stability: a track that is already known keeps its album key while its album tag is
    // unchanged, even if the plain key now looks free (a 1.x `Album (Artist)` collision key).
    if let Some((old_key, _)) = by_path.get(&path_key(&r.file_path))
        && album_key_matches_tag(old_key, r)
        && library.contains_key(old_key)
    {
        return (old_key.clone(), false);
    }

    let artist = r
        .album_artist
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&r.artist)
        .to_owned();

    for attempt in 0..=20 {
        let key = match attempt {
            0 => r.album.clone(),
            1 => format!("{} ({})", r.album, artist),
            n => format!("{} ({}) {}", r.album, artist, n),
        };
        if !library.contains_key(&key) {
            library.insert(
                key.clone(),
                AlbumDto {
                    name: Some(key.clone()),
                    artist: Some(artist),
                    album_artist: r
                        .album_artist
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_owned),
                    year: 0,
                    added_at: now_ms,
                    tracks: Some(Vec::new()),
                    ..AlbumDto::default()
                },
            );
            return (key, true);
        }
        if attempt >= 20 {
            return (key, false);
        }
        let existing = &library[&key];
        if same_album(cache, &key, existing, r) {
            return (key, false);
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::TrackDto;

    #[test]
    fn common_artist_splits_separators() {
        assert_eq!(
            common_artist([
                Some("Cö shu Nie & Wuthering Waves"),
                Some("Wuthering Waves, SoYeon")
            ]),
            "Wuthering Waves"
        );
        assert_eq!(common_artist([Some("Alice"), Some("Bob")]), VARIOUS_ARTISTS);
    }

    #[test]
    fn common_artist_keeps_whitelisted_band_names() {
        // `models::split_artists` knows names whose comma/ampersand is part of the band name.
        for name in ["Earth, Wind & Fire", "Simon & Garfunkel"] {
            assert_eq!(common_artist([Some(name), Some(name)]), name);
        }
        assert_eq!(
            common_artist([
                Some("Earth, Wind & Fire; Someone"),
                Some("Someone / Earth, Wind & Fire")
            ]),
            "Earth, Wind & Fire"
        );
    }

    #[test]
    fn album_key_matches_a_collision_suffixed_key() {
        let parsed = |album: &str, artist: &str, aa: Option<&str>| Parsed {
            album: album.to_owned(),
            artist: artist.to_owned(),
            album_artist: aa.map(str::to_owned),
            ..Parsed::default()
        };
        assert!(album_key_matches_tag("Album", &parsed("Album", "X", None)));
        assert!(album_key_matches_tag("Album (Artist)", &parsed("Album", "Artist", None)));
        assert!(album_key_matches_tag("Album (Artist) 2", &parsed("Album", "Y", Some("artist"))));
        assert!(!album_key_matches_tag("Album (Artist)", &parsed("Other", "Artist", None)));
        // A real album titled "Album (Deluxe)" does not keep a track retagged to "Album".
        assert!(!album_key_matches_tag("Album (Deluxe)", &parsed("Album", "Artist", None)));
    }

    #[test]
    fn disc_folders_match_with_suffixes() {
        for name in [
            "CD1",
            "CD1 (Bonus)",
            "Disc 2 - Remaster",
            "disk_03",
            "DVD2",
            "Volume 4",
        ] {
            assert!(is_disc_folder(name), "{name} should be a disc folder");
        }
        assert!(!is_disc_folder("CDBonus"));
        assert!(!is_disc_folder("Discography"));
        assert_eq!(
            album_folder("/music/Album/CD1 (Bonus)/01.flac"),
            "/music/Album"
        );
    }

    #[test]
    fn folder_keys_match_case_insensitively_and_cover_disc_dirs() {
        let album = AlbumDto {
            name: Some("Album".to_owned()),
            tracks: Some(vec![TrackDto {
                file_path: Some("/Music/Album/CD1/01.flac".to_owned()),
                ..TrackDto::default()
            }]),
            ..AlbumDto::default()
        };
        let folders = AlbumFolders::from_album(&album);
        assert!(folders.is_same_folder_key("/music/album"));
        assert!(folders.is_near_key("/music/album/disc2", Some(Path::new("/Music/Album"))));
        assert!(folders.is_near_key("/music/other", Some(Path::new("/Music"))));
        assert!(!folders.is_near_key("/elsewhere/album", Some(Path::new("/elsewhere"))));
    }

    #[test]
    fn merges_split_albums_in_same_folder() {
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
}
