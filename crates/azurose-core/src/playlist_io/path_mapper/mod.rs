use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::models::Album;
use crate::scanner::TrackLocator;

use super::SAF_PREFIX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapOutcome {
    Exact(String),
    Remapped(String),
    Unmatched(String),
}

impl MapOutcome {
    pub fn target_id(&self) -> &str {
        match self {
            Self::Exact(s) | Self::Remapped(s) | Self::Unmatched(s) => s,
        }
    }
}

struct CandidateTrack {
    id: String,
    segs: Vec<String>,
}

/// Cross-OS track path mapper ported from the Android app (`azurose-android`, `rust/azurose-core/src/backup.rs`).
pub struct TrackPathMapper {
    exact: HashMap<String, String>,
    ci_exact: HashMap<String, Option<String>>,
    source_roots: Vec<Vec<String>>,
    all_tracks: Vec<CandidateTrack>,
    by_filename: HashMap<String, Vec<usize>>,
}

impl TrackPathMapper {
    pub fn from_albums(albums: &[Album], source_roots: &[String]) -> Self {
        let mut exact = HashMap::new();
        let mut ci_exact: HashMap<String, Option<String>> = HashMap::new();
        let mut all_tracks = Vec::new();
        let mut by_filename: HashMap<String, Vec<usize>> = HashMap::new();
        let mut seen_ids = HashSet::new();

        for album in albums {
            for track in &album.tracks {
                exact.insert(track.id.clone(), track.id.clone());
                if !track.file_path.is_empty() {
                    exact
                        .entry(track.file_path.clone())
                        .or_insert_with(|| track.id.clone());
                }
                for key in [&track.id, &track.file_path] {
                    if key.is_empty() {
                        continue;
                    }
                    let low = canonical_exact_key(key);
                    ci_exact
                        .entry(low)
                        .and_modify(|slot| {
                            if slot.as_deref() != Some(track.id.as_str()) {
                                *slot = None;
                            }
                        })
                        .or_insert_with(|| Some(track.id.clone()));
                }

                if seen_ids.insert(track.id.clone()) {
                    let seg_source = if !track.file_path.is_empty() {
                        &track.file_path
                    } else {
                        &track.id
                    };
                    let segs = normalize_path_segments(seg_source);
                    if let Some(filename) = segs.last().cloned() {
                        let idx = all_tracks.len();
                        all_tracks.push(CandidateTrack {
                            id: track.id.clone(),
                            segs,
                        });
                        by_filename.entry(filename).or_default().push(idx);
                    }
                }
            }
        }

        let mut norm_roots: Vec<Vec<String>> = source_roots
            .iter()
            .map(|r| normalize_path_segments(r))
            .filter(|s| !s.is_empty())
            .collect();
        norm_roots.sort_by_key(|r| std::cmp::Reverse(r.len()));
        let mut dedup_roots = Vec::with_capacity(norm_roots.len());
        let mut seen_roots = HashSet::new();
        for r in norm_roots {
            if seen_roots.insert(r.clone()) {
                dedup_roots.push(r);
            }
        }

        Self {
            exact,
            ci_exact,
            source_roots: dedup_roots,
            all_tracks,
            by_filename,
        }
    }

    /// True when `raw_id` already identifies a local track, exactly or with a case-only
    /// difference (ADR 0002: `path_mapper` is case-insensitive on every platform). Remap code
    /// uses this to skip IDs that need no rewrite.
    pub fn is_exact(&self, raw_id: &str) -> bool {
        self.map_exact(raw_id).is_some()
    }

    pub fn map_exact(&self, raw_id: &str) -> Option<String> {
        if let Some(local) = self.exact.get(raw_id) {
            return Some(local.clone());
        }
        if let Some(Some(local)) = self.ci_exact.get(&canonical_exact_key(raw_id)) {
            return Some(local.clone());
        }
        // An absolute path inside an open iOS root names the track the library knows by `root:` ID.
        self.exact.get(&TrackLocator::id_for(raw_id)?).cloned()
    }

    pub fn map_suffix(&self, raw_id: &str) -> Option<String> {
        let segs = normalize_path_segments(raw_id);
        let filename = segs.last()?;
        let candidates = self.by_filename.get(filename)?;

        for root in &self.source_roots {
            if segs.len() > root.len() && segs[..root.len()] == root[..] {
                let rel = &segs[root.len()..];
                let mut matched_id: Option<&str> = None;
                let mut ambiguous = false;
                for &idx in candidates {
                    let cand = &self.all_tracks[idx];
                    if cand.segs.ends_with(rel) {
                        match matched_id {
                            None => matched_id = Some(&cand.id),
                            Some(prev) if prev != cand.id => {
                                ambiguous = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                }
                if !ambiguous && let Some(id) = matched_id {
                    return Some(id.to_owned());
                }
            }
        }

        let min_required = if segs.len() >= 2 && is_generic_disc_folder(&segs[segs.len() - 2]) {
            3
        } else {
            2
        };

        let mut best_len = 0usize;
        let mut best_id: Option<&str> = None;
        let mut tied = false;

        for &idx in candidates {
            let cand = &self.all_tracks[idx];
            let common = common_trailing_segments(&segs, &cand.segs);
            if common > best_len {
                best_len = common;
                best_id = Some(&cand.id);
                tied = false;
            } else if common == best_len
                && common >= min_required
                && best_id != Some(cand.id.as_str())
            {
                tied = true;
            }
        }

        if best_len >= min_required && !tied {
            best_id.map(str::to_owned)
        } else {
            None
        }
    }

    pub fn map_id(&self, raw_id: &str) -> MapOutcome {
        if let Some(local) = self.map_exact(raw_id) {
            return MapOutcome::Exact(local);
        }
        if let Some(local) = self.map_suffix(raw_id) {
            return MapOutcome::Remapped(local);
        }
        MapOutcome::Unmatched(raw_id.to_owned())
    }
}

fn is_generic_disc_folder(seg: &str) -> bool {
    let rest = if let Some(r) = seg.strip_prefix("cd") {
        r
    } else if let Some(r) = seg.strip_prefix("disc") {
        r
    } else if let Some(r) = seg.strip_prefix("disk") {
        r
    } else {
        return false;
    };
    let rest = rest.strip_prefix([' ', '_', '-']).unwrap_or(rest);
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn common_trailing_segments(a: &[String], b: &[String]) -> usize {
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count()
}

/// Prefix of the iOS track-ID form (`root:<rootId>/<relPath>`), ADR 0002.
const ROOT_ID_PREFIX: &str = "root:";

/// Returns the `<rootId>/<relPath>` remainder when `raw` is a `root:` ID.
fn strip_root_id_prefix(raw: &str) -> Option<&str> {
    let (prefix, rest) = raw.split_at_checked(ROOT_ID_PREFIX.len())?;
    prefix.eq_ignore_ascii_case(ROOT_ID_PREFIX).then_some(rest)
}

/// Splits a `root:` ID into `[rootId, relPath…]`. The root id is retained as the first segment
/// and `..` never pops it: a root id is an opaque bookmark key, not a folder on disk.
fn normalize_root_segments(rest: &str) -> Vec<String> {
    let mut parts = rest.split('/');
    let root_id = match parts.next() {
        Some(part) if !part.is_empty() && part != "." && part != ".." => part.to_lowercase(),
        _ => return Vec::new(),
    };
    let mut segs = vec![root_id];
    for part in parts {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if segs.len() > 1 {
                segs.pop();
            }
            continue;
        }
        segs.push(part.to_lowercase());
    }
    segs
}

/// Normalizes a local, Windows, Linux, or Android SAF path into lowercase segments, and keeps a
/// `root:<rootId>` track ID as `[<rootId>, <relPath…>]` (ADR 0002) so a `root:<rootId>`
/// source-root hint prefix-matches it.
pub fn normalize_path_segments(raw: &str) -> Vec<String> {
    let stripped = crate::paths::strip_windows_verbatim_str(raw.trim());
    let replaced = stripped.replace('\\', "/");
    if replaced.is_empty() {
        return Vec::new();
    }

    // Recognize the `root:` marker before the generic colon rule so it is never stripped as a
    // volume or drive prefix.
    if let Some(rest) = strip_root_id_prefix(&replaced) {
        return normalize_root_segments(rest);
    }

    let (was_saf, body) = if let Some(rest) = replaced.strip_prefix(SAF_PREFIX) {
        (true, rest)
    } else if replaced == "/saf" {
        (true, "")
    } else {
        (false, replaced.as_str())
    };

    let mut segs: Vec<String> = Vec::new();
    for part in body.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if !segs.is_empty() {
                segs.pop();
            }
            continue;
        }
        segs.push(part.to_lowercase());
    }

    if let Some(first) = segs.first().cloned()
        && let Some(colon) = first.find(':')
    {
        // Only a SAF volume (`primary:Music`) or a single-letter drive (`C:`) is a prefix.
        // Other colons (`Re:Zero/01.flac`) are part of a folder name and stay in the segment.
        let is_drive = colon == 1 && first.as_bytes()[0].is_ascii_alphabetic();
        if was_saf || is_drive {
            let after = &first[colon + 1..];
            if after.is_empty() {
                segs.remove(0);
            } else {
                segs[0] = after.to_owned();
            }
        }
    }

    segs
}

pub(super) fn is_http_url(raw: &str) -> bool {
    raw.as_bytes()
        .get(..7)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"http://"))
        || raw
            .as_bytes()
            .get(..8)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"https://"))
}

pub(super) fn is_absolute_or_drive(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    raw.starts_with('/')
        || raw.starts_with('\\')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || raw
            .as_bytes()
            .get(..7)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"file://"))
}

/// Case-insensitive, separator-normalised key for exact path lookups across Windows (`\` vs `/`,
/// `\\?\` verbatim disk prefix) and POSIX paths.
fn canonical_exact_key(raw: &str) -> String {
    let stripped = crate::paths::strip_windows_verbatim_str(raw);
    stripped.replace('\\', "/").to_lowercase()
}

pub(super) fn resolve_relative_lexically(base_dir: &Path, rel: &str) -> PathBuf {
    let mut out = base_dir.to_path_buf();
    for seg in rel.replace('\\', "/").split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            out.pop();
        } else {
            out.push(seg);
        }
    }
    out
}


#[cfg(test)]
mod tests;
