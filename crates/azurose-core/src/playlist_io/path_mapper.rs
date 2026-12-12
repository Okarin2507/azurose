use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::models::Album;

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
                    let low = key.to_lowercase();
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
        if let Some(Some(local)) = self.ci_exact.get(&raw_id.to_lowercase()) {
            return Some(local.clone());
        }
        None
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
    let replaced = raw.trim().replace('\\', "/");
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
mod tests {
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
}
