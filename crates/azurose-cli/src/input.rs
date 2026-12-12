//! Input validation, library selection and source descriptors for `play`.
//!
//! Inputs keep their command-line order: a folder contributes its tracks sorted by disc, track
//! number, then natural path order (`2` before `10`), a file contributes exactly itself. The
//! stored library may hold tracks whose files disappeared while the app was not running; those are
//! never queued.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use azurose_core::{LibraryStore, PlayableTrack, Scanner, Track};
use azurose_engine::protocol::types::{SourceDescriptor, SourceKind};

use crate::error::CliError;

pub(crate) fn validate_inputs(paths: &[PathBuf]) -> Result<(), CliError> {
    for path in paths {
        let metadata = std::fs::metadata(path)
            .map_err(|err| CliError::usage(format!("{}: {err}", path.display())))?;
        if metadata.is_file() && !Scanner::is_audio_file(path) {
            return Err(CliError::usage(format!(
                "{} is not a supported audio file",
                path.display()
            )));
        }
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(CliError::usage(format!(
                "{} is neither a file nor a folder",
                path.display()
            )));
        }
    }
    Ok(())
}

pub(crate) fn load_tracks(inputs: &[PathBuf]) -> Result<Vec<PlayableTrack>, CliError> {
    let albums = LibraryStore::load().map_err(|err| CliError::engine(format!("library: {err}")))?;
    // Resolve every stored track once; a missing file is stale library state, not an input error.
    let mut library: Vec<(PathBuf, Track)> = Vec::new();
    for album in albums {
        for track in album.tracks {
            let stored = Path::new(&track.file_path);
            if !stored.is_file() {
                continue;
            }
            let canonical = std::fs::canonicalize(stored).unwrap_or_else(|_| stored.to_path_buf());
            library.push((canonical, track));
        }
    }

    let mut seen = HashSet::new();
    let mut tracks: Vec<Track> = Vec::new();
    for input in inputs {
        let canonical = std::fs::canonicalize(input).unwrap_or_else(|_| input.clone());
        if canonical.is_dir() {
            let mut folder: Vec<&(PathBuf, Track)> = library
                .iter()
                .filter(|(path, _)| path.starts_with(&canonical))
                .collect();
            folder.sort_by(|(_, a), (_, b)| {
                a.disc_number
                    .cmp(&b.disc_number)
                    .then(a.track_number.cmp(&b.track_number))
                    .then_with(|| natural_cmp(&a.file_path, &b.file_path))
                    .then_with(|| a.file_path.cmp(&b.file_path))
            });
            for (_, track) in folder {
                push_track(&mut tracks, &mut seen, track);
            }
        } else if let Some((_, track)) = library.iter().find(|(path, _)| *path == canonical) {
            push_track(&mut tracks, &mut seen, track);
        }
    }
    Ok(tracks.into_iter().map(PlayableTrack::Local).collect())
}

fn push_track(tracks: &mut Vec<Track>, seen: &mut HashSet<String>, track: &Track) {
    if seen.insert(track.id.clone()) {
        tracks.push(track.clone());
    }
}

/// Natural order: digit runs compare by value, so `track2` sorts before `track10`.
pub(crate) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (a_bytes, b_bytes) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a_bytes.len() && j < b_bytes.len() {
        if a_bytes[i].is_ascii_digit() && b_bytes[j].is_ascii_digit() {
            let a_start = i;
            while i < a_bytes.len() && a_bytes[i].is_ascii_digit() {
                i += 1;
            }
            let b_start = j;
            while j < b_bytes.len() && b_bytes[j].is_ascii_digit() {
                j += 1;
            }
            let a_digits = trim_zeros(&a_bytes[a_start..i]);
            let b_digits = trim_zeros(&b_bytes[b_start..j]);
            let order = a_digits
                .len()
                .cmp(&b_digits.len())
                .then(a_digits.cmp(b_digits));
            if order != std::cmp::Ordering::Equal {
                return order;
            }
        } else {
            match a_bytes[i].cmp(&b_bytes[j]) {
                std::cmp::Ordering::Equal => {}
                order => return order,
            }
            i += 1;
            j += 1;
        }
    }
    a_bytes.len().cmp(&b_bytes.len()).then_with(|| a.cmp(b))
}

fn trim_zeros(digits: &[u8]) -> &[u8] {
    let start = digits
        .iter()
        .position(|digit| *digit != b'0')
        .unwrap_or(digits.len());
    &digits[start..]
}

pub(crate) fn source_descriptor(inputs: &[PathBuf], tracks: &[PlayableTrack]) -> SourceDescriptor {
    if inputs.len() == 1 && inputs[0].is_dir() {
        let title = common_album(tracks).unwrap_or_else(|| {
            std::fs::canonicalize(&inputs[0])
                .ok()
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .unwrap_or("azurose-cli")
                .to_owned()
        });
        let key = std::fs::canonicalize(&inputs[0])
            .unwrap_or_else(|_| inputs[0].clone())
            .to_string_lossy()
            .into_owned();
        SourceDescriptor {
            kind: SourceKind::Album,
            title: Some(title),
            key: Some(key),
        }
    } else {
        SourceDescriptor {
            kind: SourceKind::Unknown,
            title: Some("azurose-cli".to_owned()),
            key: None,
        }
    }
}

fn common_album(tracks: &[PlayableTrack]) -> Option<String> {
    let mut albums = tracks.iter().map(|track| track.album());
    let first = albums.next()?.to_owned();
    if first.is_empty() || albums.any(|album| album != first) {
        return None;
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use azurose_core::CoverPaths;

    /// The app dir is process-global in `azurose-core`; the two `load_tracks` tests serialize.
    static APP_DIR_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn album(album: &str) -> PlayableTrack {
        PlayableTrack::Local(Track {
            id: album.to_owned(),
            album: album.to_owned(),
            ..Track::default()
        })
    }

    fn tagged(path: &str, disc: i32, track: i32) -> Track {
        Track {
            id: path.to_owned(),
            file_path: path.to_owned(),
            disc_number: disc,
            track_number: track,
            ..Track::default()
        }
    }

    #[test]
    fn common_album_needs_one_shared_name() {
        assert_eq!(
            common_album(&[album("A"), album("A")]),
            Some("A".to_owned())
        );
        assert_eq!(common_album(&[album("A"), album("B")]), None);
        assert_eq!(common_album(&[album("")]), None);
    }

    #[test]
    fn natural_order_puts_2_before_10() {
        assert_eq!(
            natural_cmp("2-two.wav", "10-ten.wav"),
            std::cmp::Ordering::Less
        );
        assert_eq!(natural_cmp("track2", "track02"), std::cmp::Ordering::Less);
        assert_eq!(natural_cmp("a2b", "a2b"), std::cmp::Ordering::Equal);
        assert_eq!(natural_cmp("abc", "abd"), std::cmp::Ordering::Less);
    }

    #[test]
    fn folder_order_is_disc_then_track_then_natural_path() {
        // Path order would put `a-later.wav` first; the tags must win.
        let mut folder = [
            tagged("/m/a-later.wav", 1, 2),
            tagged("/m/z-first.wav", 1, 1),
            tagged("/m/disc2.wav", 2, 0),
            tagged("/m/untagged/10-ten.wav", 1, 0),
            tagged("/m/untagged/2-two.wav", 1, 0),
        ];
        folder.sort_by(|a, b| {
            a.disc_number
                .cmp(&b.disc_number)
                .then(a.track_number.cmp(&b.track_number))
                .then_with(|| natural_cmp(&a.file_path, &b.file_path))
        });
        let order: Vec<_> = folder.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            order,
            vec![
                "/m/untagged/2-two.wav",
                "/m/untagged/10-ten.wav",
                "/m/z-first.wav",
                "/m/a-later.wav",
                "/m/disc2.wav",
            ]
        );
    }

    #[test]
    fn load_tracks_skips_stored_tracks_whose_files_are_gone() {
        let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let root = std::env::temp_dir().join(format!(
            "azurose-cli-input-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let app = root.join("app");
        let music = root.join("music");
        std::fs::create_dir_all(&app).expect("app dir");
        std::fs::create_dir_all(&music).expect("music dir");
        let present = music.join("present.wav");
        std::fs::write(&present, b"fixture").expect("present file");
        let missing = music.join("missing.wav");
        let library = serde_json::json!({
            "Album": {
                "name": "Album",
                "artist": "Artist",
                "tracks": [
                    {"id": present.to_string_lossy(), "filePath": present.to_string_lossy()},
                    {"id": missing.to_string_lossy(), "filePath": missing.to_string_lossy()}
                ]
            }
        });
        std::fs::write(
            app.join("library.json"),
            serde_json::to_vec(&library).expect("library json"),
        )
        .expect("write library");
        CoverPaths::set_app_dir(app.clone());

        let tracks = load_tracks(std::slice::from_ref(&music)).expect("load tracks");
        assert_eq!(tracks.len(), 1, "the missing file must not be queued");
        assert_eq!(
            tracks[0].local_id(),
            Some(present.to_string_lossy().as_ref())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_tracks_orders_a_folder_by_disc_then_track_number() {
        let _guard = APP_DIR_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let root = std::env::temp_dir().join(format!(
            "azurose-cli-input-order-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let app = root.join("app");
        let music = root.join("music");
        std::fs::create_dir_all(&app).expect("app dir");
        std::fs::create_dir_all(&music).expect("music dir");
        let later = music.join("a-later.wav");
        let first = music.join("m-first.wav");
        let disc_two = music.join("z-disc2.wav");
        for path in [&later, &first, &disc_two] {
            std::fs::write(path, b"fixture").expect("fixture");
        }
        let library = serde_json::json!({
            "Album": {
                "name": "Album",
                "artist": "Artist",
                "tracks": [
                    {"id": later.to_string_lossy(), "filePath": later.to_string_lossy(),
                     "trackNumber": 2, "discNumber": 1},
                    {"id": first.to_string_lossy(), "filePath": first.to_string_lossy(),
                     "trackNumber": 1, "discNumber": 1},
                    {"id": disc_two.to_string_lossy(), "filePath": disc_two.to_string_lossy(),
                     "trackNumber": 1, "discNumber": 2}
                ]
            }
        });
        std::fs::write(
            app.join("library.json"),
            serde_json::to_vec(&library).expect("library json"),
        )
        .expect("write library");
        CoverPaths::set_app_dir(app.clone());

        let tracks = load_tracks(std::slice::from_ref(&music)).expect("load tracks");
        let ids: Vec<_> = tracks
            .iter()
            .map(|track| track.local_id().unwrap())
            .collect();
        assert_eq!(
            ids,
            vec![
                first.to_string_lossy(),
                later.to_string_lossy(),
                disc_two.to_string_lossy()
            ],
            "path order (a, m, z) must not win over disc/track order"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
