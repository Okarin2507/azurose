use std::collections::{HashMap, HashSet};

use crate::library::LibraryMap;

use super::source::{Gone, RootEvidence, RootStatus, TrackSource, Walk};

#[derive(Default)]
pub(super) struct MissingTracks {
    /// Root walked completely and the source confirms the track is gone: removable by `Safe`.
    pub safe: Vec<(String, String)>,
    /// Root absent or empty-suspect: only an explicit `ForceAll` removes it (owner decision 9).
    pub suspect: Vec<(String, String)>,
}

/// The deepest root of one source that contains `id`; on a tie the more conservative evidence wins.
fn deepest_root<'a>(
    source: &dyn TrackSource,
    roots: &'a [RootEvidence],
    id: &str,
) -> Option<&'a RootEvidence> {
    roots
        .iter()
        .filter(|evidence| source.is_under(id, &evidence.root))
        .max_by(|a, b| {
            source
                .key(&a.root)
                .len()
                .cmp(&source.key(&b.root).len())
                .then_with(|| a.status.severity().cmp(&b.status.severity()))
        })
}

/// Library tracks under the scanned roots whose files are gone, split into `safe` (root walked
/// completely and the source confirms the ID is gone) and `suspect` (root absent or empty-suspect).
/// Tracks under unreadable or partially walked roots are kept (ADR 0001 C2.4).
///
/// Sources are consulted in order: the first one with a root that contains the track decides.
pub(super) fn collect_missing(
    library: &LibraryMap,
    by_path: &HashMap<String, (String, usize)>,
    sources: &[&dyn TrackSource],
    walks: &[Walk],
    seen_keys: &HashSet<String>,
) -> MissingTracks {
    let mut out = MissingTracks::default();
    for (p_key, (album_key, idx)) in by_path {
        if seen_keys.contains(p_key) {
            continue;
        }
        let Some(id) = library
            .get(album_key)
            .and_then(|a| a.tracks.as_ref())
            .and_then(|tracks| tracks.get(*idx))
            .and_then(|track| track.file_path.as_deref())
        else {
            continue;
        };
        for (si, source) in sources.iter().enumerate() {
            let Some(evidence) = deepest_root(*source, &walks[si].roots, id) else {
                continue;
            };
            match evidence.status {
                RootStatus::Complete => {
                    if source.confirm_gone(id) == Gone::Gone {
                        out.safe.push((p_key.clone(), album_key.clone()));
                    }
                }
                RootStatus::Absent | RootStatus::EmptySuspect => {
                    out.suspect.push((p_key.clone(), album_key.clone()));
                }
                // Partial and unreadable roots never prune and are not suspect either.
                RootStatus::Partial | RootStatus::Unreadable => {}
            }
            break;
        }
    }
    out
}

/// Drops the given missing tracks from the library; returns how many were removed.
pub(super) fn prune_tracks(
    library: &mut LibraryMap,
    gone: &[(String, String)],
    touched: &mut HashSet<String>,
    key_of: &dyn Fn(&str) -> String,
) -> usize {
    let gone_paths: HashSet<&str> = gone.iter().map(|(p, _)| p.as_str()).collect();
    // Each affected album once: `gone` lists one entry per track, and the retain below walks the
    // whole album every time.
    let albums: HashSet<&str> = gone.iter().map(|(_, k)| k.as_str()).collect();
    let mut removed = 0usize;
    for album_key in albums {
        if let Some(album) = library.get_mut(album_key)
            && let Some(tracks) = &mut album.tracks
        {
            let before = tracks.len();
            tracks.retain(|t| {
                t.file_path
                    .as_deref()
                    .is_none_or(|fp| !gone_paths.contains(key_of(fp).as_str()))
            });
            removed += before - tracks.len();
            touched.insert(album_key.to_owned());
        }
    }
    removed
}
