//! Input validation, library selection and source descriptors for `play`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use azurose_core::{LibraryStore, PlayableTrack, Scanner, Track};
use azurose_engine::protocol::types::{SourceDescriptor, SourceKind};

use crate::run::RunError;

pub(crate) fn validate_inputs(paths: &[PathBuf]) -> Result<(), RunError> {
    for path in paths {
        let metadata = std::fs::metadata(path)
            .map_err(|err| RunError::usage(format!("{}: {err}", path.display())))?;
        if metadata.is_file() && !Scanner::is_audio_file(path) {
            return Err(RunError::usage(format!(
                "{} is not a supported audio file",
                path.display()
            )));
        }
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(RunError::usage(format!(
                "{} is neither a file nor a folder",
                path.display()
            )));
        }
    }
    Ok(())
}

pub(crate) fn load_tracks(inputs: &[PathBuf]) -> Result<Vec<PlayableTrack>, RunError> {
    let inputs: Vec<(PathBuf, bool)> = inputs
        .iter()
        .map(|path| {
            let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            let is_dir = canonical.is_dir();
            (canonical, is_dir)
        })
        .collect();
    let albums = LibraryStore::load().map_err(|err| RunError::engine(format!("library: {err}")))?;
    let mut seen = HashSet::new();
    let mut tracks: Vec<Track> = Vec::new();
    for album in albums {
        for track in album.tracks {
            let path = Path::new(&track.file_path);
            let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let matches = inputs.iter().any(|(input, is_dir)| {
                if *is_dir {
                    canonical.starts_with(input)
                } else {
                    canonical == *input
                }
            });
            if matches && seen.insert(track.id.clone()) {
                tracks.push(track);
            }
        }
    }
    tracks.sort_by(|a, b| {
        let a_dir = parent_label(&a.file_path);
        let b_dir = parent_label(&b.file_path);
        a_dir
            .cmp(&b_dir)
            .then(a.disc_number.cmp(&b.disc_number))
            .then(a.track_number.cmp(&b.track_number))
            .then(a.file_path.cmp(&b.file_path))
            .then(a.title.cmp(&b.title))
    });
    Ok(tracks.into_iter().map(PlayableTrack::Local).collect())
}

fn parent_label(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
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
    use azurose_core::Track;

    fn track(album: &str) -> PlayableTrack {
        PlayableTrack::Local(Track {
            id: album.to_owned(),
            album: album.to_owned(),
            ..Track::default()
        })
    }

    #[test]
    fn common_album_needs_one_shared_name() {
        assert_eq!(
            common_album(&[track("A"), track("A")]),
            Some("A".to_owned())
        );
        assert_eq!(common_album(&[track("A"), track("B")]), None);
        assert_eq!(common_album(&[track("")]), None);
    }
}
