use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use crate::models::{Album, Track};
use crate::paths::decode_file_uri;

use super::SAF_PREFIX;
use super::path_mapper::{
    TrackPathMapper, is_absolute_or_drive, is_http_url, resolve_relative_lexically,
};
use super::{MAX_M3U_BYTES, PlaylistIoError, write_file_direct_or_cleanup};

/// Appends `s` trimmed, with any interior CR/LF turned into spaces, so a field can never break the
/// line-based format (Android `push_clean`; desktop 1.0.0 deleted them instead).
fn push_clean(out: &mut String, s: &str) {
    for c in s.trim().chars() {
        out.push(if matches!(c, '\r' | '\n') { ' ' } else { c });
    }
}

fn clean_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    push_clean(&mut out, s);
    out
}

/// Whether `raw` is an opaque platform container ID rather than a filesystem path: an Android SAF
/// document ID (`/saf/...`, ADR 0002), a `content://` URI, or an iOS `root:<rootId>/<relPath>` ID.
/// Such entries are never resolved against the playlist directory and never probed on disk
/// (`TrackLocator` is the only component allowed to open them).
fn is_container_id(raw: &str) -> bool {
    raw.starts_with(SAF_PREFIX)
        || raw.eq_ignore_ascii_case("/saf")
        || strip_ascii_prefix_ci(raw, "content:").is_some()
        || strip_ascii_prefix_ci(raw, "root:").is_some()
}

/// Absolute for entry-resolution purposes: a real absolute path, a drive path, or an opaque
/// container ID (which must not be joined to the playlist directory).
fn is_absolute_or_container(raw: &str) -> bool {
    is_absolute_or_drive(raw) || is_container_id(raw)
}

/// Filesystem probing (`is_file` + `canonicalize`) is only for real absolute paths: HTTP URLs are
/// not files, and `/saf/`, `content:` and `root:` IDs are opaque (ADR 0002).
fn should_probe_entry(raw: &str) -> bool {
    !is_http_url(raw) && is_absolute_or_drive(raw) && !is_container_id(raw)
}

/// Formats a playlist as Extended M3U8 (UTF-8, LF) compatible with Android & standard players.
/// Interior CR/LF in every field becomes a space so a field can never break the line-based format.
pub fn format_m3u8(playlist_name: &str, tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    if !playlist_name.trim().is_empty() {
        out.push_str("#PLAYLIST:");
        push_clean(&mut out, playlist_name);
        out.push('\n');
    }
    for track in tracks {
        let path_src = if track.file_path.trim().is_empty() {
            &track.id
        } else {
            &track.file_path
        };
        let path_line = clean_field(path_src);
        if path_line.is_empty() {
            continue;
        }
        let secs = if track.duration.is_finite() && track.duration > 0.0 {
            track.duration.round() as i64
        } else {
            -1
        };
        let has_artist = !track.artist.trim().is_empty();
        let has_title = !track.title.trim().is_empty();

        out.push_str("#EXTINF:");
        out.push_str(&secs.to_string());
        out.push(',');
        if has_artist && has_title {
            push_clean(&mut out, &track.artist);
            out.push_str(" - ");
            push_clean(&mut out, &track.title);
        } else if has_title {
            push_clean(&mut out, &track.title);
        } else {
            push_clean(&mut out, &track.artist);
        }
        out.push('\n');

        if !track.album.trim().is_empty() {
            out.push_str("#EXTALB:");
            push_clean(&mut out, &track.album);
            out.push('\n');
        }
        out.push_str(&path_line);
        out.push('\n');
    }
    out
}

/// Writes an Extended M3U8 file directly to `dest` (portal SaveFile grants access only to `dest`).
pub fn export_m3u8_file(
    dest: &Path,
    playlist_name: &str,
    tracks: &[Track],
) -> Result<(), PlaylistIoError> {
    let text = format_m3u8(playlist_name, tracks);
    write_file_direct_or_cleanup(dest, |mut file| {
        file.write_all(text.as_bytes())?;
        file.flush()?;
        Ok(())
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct M3uEntry {
    pub raw_path: String,
    pub duration_secs: Option<f64>,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub album: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedM3u {
    pub playlist_name: Option<String>,
    pub entries: Vec<M3uEntry>,
}

pub fn parse_m3u(content: &str) -> ParsedM3u {
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut playlist_name: Option<String> = None;
    let mut entries = Vec::new();
    let mut pending_duration: Option<f64> = None;
    let mut pending_artist: Option<String> = None;
    let mut pending_title: Option<String> = None;
    let mut pending_album: Option<String> = None;

    for raw_line in content
        .split('\n')
        .flat_map(|s| s.strip_suffix('\r').unwrap_or(s).split('\r'))
    {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            if let Some(rest) = strip_ascii_prefix_ci(line, "#PLAYLIST:") {
                let name = rest.trim();
                if !name.is_empty() && playlist_name.is_none() {
                    playlist_name = Some(name.to_owned());
                }
            } else if let Some(rest) = strip_ascii_prefix_ci(line, "#EXTINF:") {
                pending_artist = None;
                pending_title = None;
                pending_album = None;

                let (dur_part, display_part) = rest.split_once(',').unwrap_or((rest, ""));
                pending_duration = dur_part
                    .split_whitespace()
                    .next()
                    .and_then(|tok| tok.parse::<f64>().ok())
                    .filter(|&d| d.is_finite() && d > 0.0);
                let display = display_part.trim();
                if !display.is_empty() {
                    if let Some((artist, title)) = display.split_once(" - ") {
                        let a = artist.trim();
                        let t = title.trim();
                        if !a.is_empty() && !t.is_empty() {
                            pending_artist = Some(a.to_owned());
                            pending_title = Some(t.to_owned());
                        } else if !t.is_empty() {
                            pending_title = Some(t.to_owned());
                        } else if !a.is_empty() {
                            pending_title = Some(a.to_owned());
                        }
                    } else {
                        pending_title = Some(display.to_owned());
                    }
                }
            } else if let Some(rest) = strip_ascii_prefix_ci(line, "#EXTALB:") {
                let alb = rest.trim();
                if !alb.is_empty() {
                    pending_album = Some(alb.to_owned());
                }
            }
            continue;
        }

        entries.push(M3uEntry {
            raw_path: line.to_owned(),
            duration_secs: pending_duration.take(),
            artist: pending_artist.take(),
            title: pending_title.take(),
            album: pending_album.take(),
        });
    }

    ParsedM3u {
        playlist_name,
        entries,
    }
}

fn strip_ascii_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct M3uImportResult {
    pub name: String,
    pub track_ids: Vec<String>,
    pub exact: usize,
    pub remapped: usize,
    pub metadata: usize,
    pub unmatched: usize,
    pub total_entries: usize,
}

struct MetaTrackInfo {
    id: String,
    duration: f64,
}

struct MetadataMatcher {
    tracks: Vec<MetaTrackInfo>,
    by_artist_title_album: HashMap<(String, String, String), Vec<usize>>,
    by_artist_title: HashMap<(String, String), Vec<usize>>,
}

impl MetadataMatcher {
    fn from_albums(albums: &[Album]) -> Self {
        let mut tracks = Vec::new();
        let mut by_artist_title_album: HashMap<(String, String, String), Vec<usize>> =
            HashMap::new();
        let mut by_artist_title: HashMap<(String, String), Vec<usize>> = HashMap::new();
        let mut seen_ids = HashSet::new();

        for album in albums {
            for track in &album.tracks {
                if !seen_ids.insert(track.id.clone()) {
                    continue;
                }
                let norm_title = norm_meta(&track.title);
                if norm_title.is_empty() {
                    continue;
                }
                let norm_artist = norm_meta(&track.artist);
                let norm_album = if track.album.trim().is_empty() {
                    norm_meta(&album.name)
                } else {
                    norm_meta(&track.album)
                };
                let idx = tracks.len();
                tracks.push(MetaTrackInfo {
                    id: track.id.clone(),
                    duration: track.duration,
                });
                if !norm_album.is_empty() {
                    by_artist_title_album
                        .entry((norm_artist.clone(), norm_title.clone(), norm_album))
                        .or_default()
                        .push(idx);
                }
                if !norm_artist.is_empty() {
                    by_artist_title
                        .entry((norm_artist, norm_title))
                        .or_default()
                        .push(idx);
                }
            }
        }

        Self {
            tracks,
            by_artist_title_album,
            by_artist_title,
        }
    }

    fn resolve(&self, entry: &M3uEntry) -> Option<String> {
        let norm_title = entry.title.as_deref().map(norm_meta).unwrap_or_default();
        if norm_title.is_empty() {
            return None;
        }
        let norm_artist = entry.artist.as_deref().map(norm_meta).unwrap_or_default();
        let norm_album = entry
            .album
            .as_deref()
            .map(norm_meta)
            .filter(|a| !a.is_empty());

        let cands = if let Some(alb) = norm_album {
            self.by_artist_title_album
                .get(&(norm_artist, norm_title, alb))?
        } else if !norm_artist.is_empty() {
            self.by_artist_title.get(&(norm_artist, norm_title))?
        } else {
            return None;
        };

        if cands.len() == 1 {
            return Some(self.tracks[cands[0]].id.clone());
        }
        if cands.len() > 1
            && let Some(dur) = entry.duration_secs
            && dur.is_finite()
            && dur > 0.0
        {
            let dur_matches: Vec<&MetaTrackInfo> = cands
                .iter()
                .map(|&i| &self.tracks[i])
                .filter(|t| {
                    t.duration.is_finite() && t.duration > 0.0 && (t.duration - dur).abs() <= 3.0
                })
                .collect();
            if dur_matches.len() == 1 {
                return Some(dur_matches[0].id.clone());
            }
        }
        None
    }
}

fn norm_meta(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Imports an `.m3u`/`.m3u8` text against the library.
///
/// Text containing a NUL byte is rejected as binary data (Android `readBoundedText`), reported as
/// [`PlaylistIoError::BinaryData`]. The playlist name is `#PLAYLIST:`, else the playlist file's
/// stem (`.m3u`/`.m3u8` removed by [`Path::file_stem`]), else `"Imported Playlist"` — the same
/// order as Android's `parse_m3u`. Relative entries are resolved against the playlist directory;
/// `/saf/`, `content:` and `root:` IDs never are and are never probed on disk (ADR 0002).
pub fn import_m3u_str(
    content: &str,
    playlist_path: Option<&Path>,
    albums: &[Album],
    source_roots: &[String],
) -> Result<M3uImportResult, PlaylistIoError> {
    if content.len() > MAX_M3U_BYTES {
        return Err(PlaylistIoError::TooLarge {
            what: "Playlist file",
            limit: "16 MiB".to_owned(),
        });
    }
    // Android rejects NUL bytes as binary data.
    if content.contains('\0') {
        return Err(PlaylistIoError::BinaryData);
    }

    let parsed = parse_m3u(content);
    if parsed.entries.is_empty() {
        return Err(PlaylistIoError::EmptyPlaylist);
    }

    let fallback_stem = playlist_path
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let name = parsed
        .playlist_name
        .or(fallback_stem)
        .unwrap_or_else(|| "Imported Playlist".to_owned());

    let mapper = TrackPathMapper::from_albums(albums, source_roots);
    let meta_matcher = MetadataMatcher::from_albums(albums);
    let parent_dir = playlist_path.and_then(Path::parent);

    let mut exact = 0usize;
    let mut remapped = 0usize;
    let mut metadata = 0usize;
    let mut unmatched = 0usize;
    let mut track_ids = Vec::new();
    let mut seen_track_ids = HashSet::new();

    for entry in &parsed.entries {
        let decoded_uri = decode_file_uri(&entry.raw_path);
        let resolved_rel = if decoded_uri.is_none()
            && !is_http_url(&entry.raw_path)
            && !is_absolute_or_container(&entry.raw_path)
        {
            parent_dir.map(|dir| resolve_relative_lexically(dir, &entry.raw_path))
        } else {
            None
        };

        let mut exact_candidates: Vec<(String, bool)> = Vec::with_capacity(3);
        if let Some(rel) = &resolved_rel {
            exact_candidates.push((rel.to_string_lossy().into_owned(), true));
            exact_candidates.push((entry.raw_path.clone(), false));
        } else if let Some(u) = &decoded_uri {
            exact_candidates.push((u.clone(), !is_container_id(u)));
            exact_candidates.push((entry.raw_path.clone(), false));
        } else {
            exact_candidates.push((entry.raw_path.clone(), should_probe_entry(&entry.raw_path)));
        }
        let mut tier1_match: Option<String> = None;
        for (cand, allow_probe) in &exact_candidates {
            if let Some(id) = mapper.map_exact(cand) {
                tier1_match = Some(id);
                break;
            }
            if *allow_probe {
                let p = Path::new(cand);
                if p.is_file()
                    && let Ok(canon) = fs::canonicalize(p)
                    && let Some(id) = mapper.map_exact(&canon.to_string_lossy())
                {
                    tier1_match = Some(id);
                    break;
                }
            }
        }
        if let Some(id) = tier1_match {
            if seen_track_ids.insert(id.clone()) {
                exact += 1;
                track_ids.push(id);
            }
            continue;
        }

        if !is_http_url(&entry.raw_path) {
            let suffix_source = decoded_uri
                .as_deref()
                .or_else(|| resolved_rel.as_ref().and_then(|p| p.to_str()))
                .unwrap_or(&entry.raw_path);
            if let Some(id) = mapper.map_suffix(suffix_source) {
                if seen_track_ids.insert(id.clone()) {
                    remapped += 1;
                    track_ids.push(id);
                }
                continue;
            }
        }

        if let Some(id) = meta_matcher.resolve(entry) {
            if seen_track_ids.insert(id.clone()) {
                metadata += 1;
                track_ids.push(id);
            }
            continue;
        }

        unmatched += 1;
    }

    if track_ids.is_empty() {
        return Err(PlaylistIoError::NoMatchingTracks {
            total: parsed.entries.len(),
        });
    }

    Ok(M3uImportResult {
        name,
        track_ids,
        exact,
        remapped,
        metadata,
        unmatched,
        total_entries: parsed.entries.len(),
    })
}

const CP1252_80_9F: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

fn decode_cp1252_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if (0x80..=0x9F).contains(&b) {
            out.push(CP1252_80_9F[(b - 0x80) as usize]);
        } else {
            out.push(b as char);
        }
    }
    out
}

/// Reads and imports an `.m3u`/`.m3u8` file: 16 MiB cap, optional UTF-8 BOM, a legacy `.m3u`
/// Windows-1252 fallback, strict UTF-8 for `.m3u8`, and NUL bytes rejected as binary data.
pub fn import_m3u_file(
    path: &Path,
    albums: &[Album],
    source_roots: &[String],
) -> Result<M3uImportResult, PlaylistIoError> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_M3U_BYTES as u64 {
        return Err(PlaylistIoError::TooLarge {
            what: "Playlist file",
            limit: "16 MiB".to_owned(),
        });
    }
    let file = File::open(path)?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(MAX_M3U_BYTES));
    file.take(MAX_M3U_BYTES as u64 + 1).read_to_end(&mut buf)?;
    if buf.len() > MAX_M3U_BYTES {
        return Err(PlaylistIoError::TooLarge {
            what: "Playlist file",
            limit: "16 MiB".to_owned(),
        });
    }
    // Reject NUL before decoding: a NUL is valid in both UTF-8 and Windows-1252, so it would
    // otherwise survive the fallback path (Android `readBoundedText`).
    if buf.contains(&0) {
        return Err(PlaylistIoError::BinaryData);
    }
    let is_legacy_m3u = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("m3u"));
    let text = match String::from_utf8(buf) {
        Ok(utf8) => utf8,
        Err(err) if is_legacy_m3u => decode_cp1252_bytes(&err.into_bytes()),
        Err(_) => return Err(PlaylistIoError::InvalidUtf8),
    };
    import_m3u_str(&text, Some(path), albums, source_roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(
        id: &str,
        file_path: &str,
        title: &str,
        artist: &str,
        album: &str,
        duration: f64,
    ) -> Track {
        Track {
            id: id.to_owned(),
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.to_owned(),
            duration,
            file_path: file_path.to_owned(),
            track_number: 1,
            disc_number: 1,
            codec: "FLAC".to_owned(),
            sample_rate: 44_100,
            bits_per_sample: 16,
            channels: 2,
            bitrate_kbps: 0,
            src: None,
            replay_gain: Default::default(),
            cover_thumb_path: None,
            cover_full_path: None,
        }
    }

    fn mk_album(name: &str, tracks: Vec<Track>) -> Album {
        Album {
            name: name.to_owned(),
            artist: "Artist".to_owned(),
            cover_thumb_path: None,
            cover_full_path: None,
            year: 2024,
            added_at: 1,
            tracks,
        }
    }

    fn temp_playlist(tag: &str, ext: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "azurose-m3u-{tag}-{}-{:?}.{}",
            std::process::id(),
            std::thread::current().id(),
            ext
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "azurose-m3u-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn utf8_m3u8_entries_decode() {
        let parsed = parse_m3u(
            "#EXTM3U\n#EXTINF:123,Beyonc\u{00E9} - D\u{00E9}j\u{00E0} Vu\n/music/Beyonc\u{00E9}.flac\n",
        );
        assert_eq!(parsed.entries.len(), 1);
        let entry = &parsed.entries[0];
        assert_eq!(entry.artist.as_deref(), Some("Beyonc\u{00E9}"));
        assert_eq!(entry.title.as_deref(), Some("D\u{00E9}j\u{00E0} Vu"));
        assert_eq!(entry.raw_path, "/music/Beyonc\u{00E9}.flac");
    }

    #[test]
    fn export_m3u8_formats_headers_extinf_extalb_and_fallbacks() {
        let t1 = mk_track(
            "/saf/primary:Music/Ado/Zanmu/01.flac",
            "",
            "Show\nLive",
            "Ado\r\n",
            "Zanmu\r",
            213.6,
        );
        let t2 = mk_track(
            "id2",
            "/storage/0/Music/Solo.mp3",
            "Instrumental",
            "",
            "",
            0.0,
        );
        let t3 = mk_track("id3", "C:\\Music\\line\nbreak.flac", "", "", "", 10.0);
        let text = format_m3u8("Road\nTrip\r", &[t1, t2, t3]);
        assert!(!text.contains('\r'));
        let expected = "\
#EXTM3U
#PLAYLIST:Road Trip
#EXTINF:214,Ado - Show Live
#EXTALB:Zanmu
/saf/primary:Music/Ado/Zanmu/01.flac
#EXTINF:-1,Instrumental
/storage/0/Music/Solo.mp3
#EXTINF:10,
C:\\Music\\line break.flac
";
        assert_eq!(text, expected);
    }

    #[test]
    fn suggest_export_filename_strips_unsafe_chars_and_falls_back() {
        // Android `sanitize_export_filename`, merged into `playlist_io::suggest_export_filename`
        // (80 code points, owner decision for 2.0; the function itself lives in `mod.rs`).
        use crate::playlist_io::suggest_export_filename;

        assert_eq!(
            suggest_export_filename("  My / Best: Mix? *2025*  ", "m3u8"),
            "My _ Best_ Mix_ _2025.m3u8"
        );
        assert_eq!(suggest_export_filename("...___...", "zip"), "playlist.zip");
        assert_eq!(
            suggest_export_filename(&"\u{97F3}".repeat(100), "m3u8")
                .chars()
                .count(),
            80 + 5
        );
    }

    #[test]
    fn parse_m3u_handles_bom_crlf_comments_non_ascii_and_name_fallbacks() {
        let raw = "\u{FEFF}#EXTM3U\r\n# 音楽コメント\r\n\r\n#EXTINF:180.4,Artist - Title\r\n#EXTALB:Album\r\n/music/01.flac\r\n#EXTINF:-1,Solo\r\n/music/02.flac\r\n";
        let parsed = parse_m3u(raw);
        // Desktop `parse_m3u` leaves the name to the caller; `import_m3u_str` applies the same
        // fallback order as Android (`#PLAYLIST:`, then hint stem, then "Imported Playlist").
        assert_eq!(parsed.playlist_name, None);
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(
            parsed.entries[0],
            M3uEntry {
                raw_path: "/music/01.flac".to_owned(),
                // Desktop keeps the fractional duration; only finite `> 0` values survive.
                duration_secs: Some(180.4),
                artist: Some("Artist".to_owned()),
                title: Some("Title".to_owned()),
                album: Some("Album".to_owned()),
            }
        );
        assert_eq!(
            parsed.entries[1],
            M3uEntry {
                raw_path: "/music/02.flac".to_owned(),
                duration_secs: None,
                artist: None,
                title: Some("Solo".to_owned()),
                album: None,
            }
        );

        let albums = vec![mk_album(
            "A",
            vec![mk_track(
                "/music/01.flac",
                "/music/01.flac",
                "Title",
                "Artist",
                "Album",
                180.0,
            )],
        )];
        // `.M3U8` is stripped case-insensitively by `Path::file_stem`.
        let hinted = import_m3u_str(
            "/music/01.flac\n",
            Some(Path::new("/tmp/Road Trip.M3U8")),
            &albums,
            &[],
        )
        .unwrap();
        assert_eq!(hinted.name, "Road Trip");

        let fallback = import_m3u_str("/music/01.flac\n", None, &albums, &[]).unwrap();
        assert_eq!(fallback.name, "Imported Playlist");

        // Desktop enforces the 16 MiB cap in `import_m3u_str`, not in the infallible `parse_m3u`.
        let oversized = "a".repeat(MAX_M3U_BYTES + 1);
        assert!(matches!(
            import_m3u_str(&oversized, None, &albums, &[]),
            Err(PlaylistIoError::TooLarge { .. })
        ));
    }

    #[test]
    fn nul_byte_in_imported_text_is_rejected() {
        // Android `readBoundedText` rejects NUL as binary data; the merged error enum has no
        // dedicated variant, so it reuses the invalid-text error (owner decision).
        let albums = vec![mk_album(
            "A",
            vec![mk_track(
                "/music/01.flac",
                "/music/01.flac",
                "One",
                "Art",
                "A",
                100.0,
            )],
        )];
        let result = import_m3u_str("#EXTM3U\n/music/01.flac\0\n", None, &albums, &[]);
        assert!(
            matches!(result, Err(PlaylistIoError::BinaryData)),
            "NUL bytes must be rejected, got {result:?}"
        );
    }

    #[test]
    fn nul_byte_in_legacy_m3u_file_is_rejected_before_cp1252_fallback() {
        // NUL is valid Windows-1252, so the check must run before the legacy fallback decode.
        let bytes: &[u8] = b"#EXTM3U\n/music/01.flac\0\n";
        let path = temp_playlist("nul-m3u", "m3u", bytes);
        let result = import_m3u_file(&path, &[], &[]);
        let _ = std::fs::remove_file(&path);
        assert!(
            matches!(result, Err(PlaylistIoError::BinaryData)),
            "NUL bytes in a .m3u file must be rejected, got {result:?}"
        );
    }

    #[test]
    fn cp1252_m3u_file_decodes_legacy_bytes() {
        // 0xE9 is "e-acute" and 0x93/0x94 are curly quotes in CP1252; neither is valid UTF-8 here.
        let bytes: &[u8] = b"#EXTM3U\n#EXTINF:10,Caf\xE9 \x93Live\x94\n/music/caf\xE9.flac\n";
        let path = temp_playlist("cp1252", "m3u", bytes);
        let album = mk_album(
            "Live",
            vec![mk_track(
                "/music/caf\u{00E9}.flac",
                "/music/caf\u{00E9}.flac",
                "Caf\u{00E9} \u{201C}Live\u{201D}",
                "",
                "Live",
                10.0,
            )],
        );
        let result = import_m3u_file(&path, &[album], &[]);
        let _ = std::fs::remove_file(&path);
        let result = result.expect("legacy .m3u CP1252 bytes must decode");
        assert_eq!(result.total_entries, 1);
        assert_eq!(result.exact, 1);
        assert_eq!(result.track_ids, vec!["/music/caf\u{00E9}.flac"]);
        assert_eq!(
            decode_cp1252_bytes(&[0x43, 0x61, 0x66, 0xE9, 0x20, 0x93, 0x94]),
            "Caf\u{00E9} \u{201C}\u{201D}"
        );
    }

    #[test]
    fn cp1252_bytes_in_m3u8_are_rejected() {
        let bytes: &[u8] = b"#EXTM3U\n#EXTINF:10,Caf\xE9\n/music/caf\xE9.flac\n";
        let path = temp_playlist("cp1252-8", "m3u8", bytes);
        let result = import_m3u_file(&path, &[], &[]);
        let _ = std::fs::remove_file(&path);
        assert!(
            matches!(result, Err(PlaylistIoError::InvalidUtf8)),
            "invalid UTF-8 in .m3u8 must be rejected, got {result:?}"
        );
    }

    #[test]
    fn match_m3u_resolves_exact_file_url_remapped_disc_and_metadata() {
        let albums = vec![mk_album(
            "Alpha",
            vec![
                mk_track(
                    "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
                    "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
                    "Opening",
                    "Band",
                    "Alpha",
                    200.0,
                ),
                mk_track(
                    "/saf/primary:Music/Box/CD1/02.flac",
                    "/saf/primary:Music/Box/CD1/02.flac",
                    "Encore",
                    "Band",
                    "Box",
                    150.0,
                ),
                mk_track(
                    "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
                    "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
                    "Hidden Gem",
                    "Indie Artist",
                    "Debut",
                    242.0,
                ),
                // Two tracks with the same artist + title in different albums / durations.
                mk_track(
                    "/storage/emulated/0/Music/V1/dup.flac",
                    "/storage/emulated/0/Music/V1/dup.flac",
                    "Echo",
                    "Synth",
                    "Single",
                    120.0,
                ),
                mk_track(
                    "/storage/emulated/0/Music/V2/dup.flac",
                    "/storage/emulated/0/Music/V2/dup.flac",
                    "Echo",
                    "Synth",
                    "Live",
                    310.0,
                ),
            ],
        )];

        let m3u = "\
#EXTM3U
#PLAYLIST:Cross Platform Mix
#EXTINF:200,Band - Opening
file://localhost/storage/emulated/0/music/rock/alpha/01%20Track.flac
#EXTINF:150,Band - Encore
D:\\DesktopMusic\\Box\\CD1\\02.flac
#EXTINF:241,  indie   artist  -  hidden gem
#EXTALB:Debut
/completely/different/path/unknown.mp3
#EXTINF:311,Synth - Echo
/missing/echo_live.flac
#EXTINF:200,Band - Opening
/storage/emulated/0/Music/Rock/Alpha/01 Track.flac
#EXTINF:150,Other Band - Encore
/other/WrongAlbum/CD1/02.flac
#EXTINF:200,Synth - Echo
/missing/ambiguous_no_match.flac
#EXTINF:241,Indie Artist - Hidden Gem
#EXTALB:Wrong Album
/missing/wrong_album.flac
";

        let res = import_m3u_str(m3u, Some(Path::new("fallback.m3u8")), &albums, &[]).unwrap();
        assert_eq!(res.name, "Cross Platform Mix");
        assert_eq!(
            res.track_ids,
            vec![
                "/storage/emulated/0/Music/Rock/Alpha/01 Track.flac",
                "/saf/primary:Music/Box/CD1/02.flac",
                "/storage/emulated/0/Music/Elsewhere/Renamed.flac",
                "/storage/emulated/0/Music/V2/dup.flac",
            ]
        );
        assert_eq!(res.exact, 1);
        assert_eq!(res.remapped, 1);
        assert_eq!(res.metadata, 2);
        // Duplicate exact entry deduplicated without counting as unmatched; 3 genuinely unmatched:
        // WrongAlbum/CD1/02.flac, Echo @ 200s (ambiguous), and Hidden Gem with Wrong Album.
        assert_eq!(res.unmatched, 3);
        assert_eq!(res.total_entries, 8);
    }

    #[test]
    fn match_m3u_rejects_empty_and_zero_matches() {
        let albums = vec![mk_album(
            "A",
            vec![mk_track(
                "/m/01.flac",
                "/m/01.flac",
                "One",
                "Art",
                "A",
                100.0,
            )],
        )];

        assert!(matches!(
            import_m3u_str("#EXTM3U\n#PLAYLIST:Empty\n", None, &albums, &[]),
            Err(PlaylistIoError::EmptyPlaylist)
        ));

        assert!(matches!(
            import_m3u_str(
                "#EXTM3U\n#EXTINF:90,Unknown - Nope\n/nope/missing.flac\n",
                None,
                &albums,
                &[]
            ),
            Err(PlaylistIoError::NoMatchingTracks { total: 1 })
        ));
    }

    #[test]
    fn match_m3u_handles_artistless_tracks_album_fallback_http_urls_and_file_fragments() {
        let albums = vec![mk_album(
            "Fallback Album",
            vec![
                mk_track(
                    "/storage/0/Music/Solo.flac",
                    "/storage/0/Music/Solo.flac",
                    "Solo Instrumental",
                    "",
                    "",
                    180.0,
                ),
                mk_track(
                    "/storage/0/Music/Artist/Song #1.flac",
                    "/storage/0/Music/Artist/Song #1.flac",
                    "Song #1",
                    "Some Band",
                    "",
                    205.0,
                ),
            ],
        )];

        // Title-only entry without `#EXTALB` must NOT match even an artist-less track,
        // while adding `#EXTALB:<album>` disambiguates and matches the artist-less track.
        // A track with empty `track.album` matches `#EXTALB:<album.name>`.
        // An HTTP(S) URL does not get remapped via trailing segments (`Artist/Song #1.flac`).
        // A `file://` URL strips `#fragment` while decoding `%23`.
        let m3u = "\
#EXTM3U
#EXTINF:180,Solo Instrumental
/other/path/solo_no_album.mp3
#EXTINF:180,Solo Instrumental
#EXTALB:Fallback Album
/other/path/solo_with_album.mp3
#EXTINF:180,Song #1
/other/path/no_artist_for_band_track.mp3
#EXTINF:205,Some Band - Song #1
#EXTALB:Fallback Album
/other/path/by_album_fallback.mp3
https://stream.example.com/Artist/Song%20%231.flac
file:///storage/0/Music/Artist/Song%20%231.flac#t=10
";
        let res = import_m3u_str(m3u, None, &albums, &[]).unwrap();
        assert_eq!(
            res.track_ids,
            vec![
                "/storage/0/Music/Solo.flac",
                "/storage/0/Music/Artist/Song #1.flac",
            ]
        );
        assert_eq!(res.metadata, 2);
        // `file://...Song%20%231.flac#t=10` resolves Exact (deduped into track_ids), while
        // `Solo Instrumental` without album/artist, `Song #1` without artist, and the `https://`
        // URL stay unmatched.
        assert_eq!(res.exact, 0);
        assert_eq!(res.unmatched, 3);
    }

    #[test]
    fn parse_and_match_m3u_handles_lone_cr_line_endings_and_empty_artist() {
        let content = concat!(
            "#EXTM3U\r",
            "#PLAYLIST:CR Mix\r",
            "#EXTINF:180,Intro\r",
            "/missing/intro.flac\r",
            "#EXTINF:205,Some Band - Song #1\r",
            "/missing/song1.flac\r",
        );
        let parsed = parse_m3u(content);
        assert_eq!(parsed.playlist_name.as_deref(), Some("CR Mix"));
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].title.as_deref(), Some("Intro"));
        assert_eq!(parsed.entries[0].artist, None);
        assert_eq!(parsed.entries[1].artist.as_deref(), Some("Some Band"));
        assert_eq!(parsed.entries[1].title.as_deref(), Some("Song #1"));

        let albums = vec![mk_album(
            "Album",
            vec![
                mk_track("/m/intro.flac", "/m/intro.flac", "Intro", "", "Other", 180.0),
                mk_track(
                    "/m/song1.flac",
                    "/m/song1.flac",
                    "Song #1",
                    "Some Band",
                    "Album",
                    205.0,
                ),
            ],
        )];
        let res = import_m3u_str(content, None, &albums, &[]).unwrap();
        assert_eq!(res.track_ids, vec!["/m/song1.flac"]);
        assert_eq!(res.metadata, 1);
        assert_eq!(res.unmatched, 1);
    }

    #[test]
    fn container_ids_are_not_resolved_or_probed_against_the_playlist_dir() {
        // Decoy track IDs equal the exact paths a buggy relative resolution would produce. They
        // need no file on disk: `map_exact` runs before any probe, so matching a decoy means the
        // playlist directory won. Probing itself is covered by `container_ids_are_absolute_and_never_probed`.
        let dir = temp_dir("container-ids");
        let root_decoy_id = dir.join("root:r1/A/01.flac").to_string_lossy().into_owned();
        let content_decoy_id = dir
            .join("content:/media/external/audio/media/7")
            .to_string_lossy()
            .into_owned();

        let albums = vec![mk_album(
            "Mix",
            vec![
                mk_track(
                    "root:r1/A/01.flac",
                    "root:r1/A/01.flac",
                    "Root Song",
                    "R",
                    "Mix",
                    10.0,
                ),
                mk_track(
                    "/saf/primary:Music/x.flac",
                    "/saf/primary:Music/x.flac",
                    "Saf Song",
                    "S",
                    "Mix",
                    20.0,
                ),
                mk_track(
                    "content://media/external/audio/media/7",
                    "content://media/external/audio/media/7",
                    "Content Song",
                    "C",
                    "Mix",
                    30.0,
                ),
                mk_track(&root_decoy_id, &root_decoy_id, "Decoy Root", "D", "Mix", 40.0),
                mk_track(
                    &content_decoy_id,
                    &content_decoy_id,
                    "Decoy Content",
                    "D",
                    "Mix",
                    50.0,
                ),
            ],
        )];

        let playlist = dir.join("list.m3u8");
        let content = "\
root:r1/A/01.flac
/saf/primary:Music/x.flac
content://media/external/audio/media/7
";
        let res = import_m3u_str(content, Some(&playlist), &albums, &[]).expect("container ids map");
        assert_eq!(
            res.track_ids,
            vec![
                "root:r1/A/01.flac".to_owned(),
                "/saf/primary:Music/x.flac".to_owned(),
                "content://media/external/audio/media/7".to_owned(),
            ]
        );
        assert_eq!(res.exact, 3);
        assert_eq!(res.remapped, 0);
        assert_eq!(res.metadata, 0);
        assert_eq!(res.unmatched, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn container_ids_are_absolute_and_never_probed() {
        for raw in [
            "/saf/primary:Music/x.flac",
            "/saf",
            "content://media/external/audio/media/7",
            "content:media/1",
            "root:r1/A/01.flac",
            "ROOT:r1/A/01.flac",
        ] {
            assert!(is_container_id(raw), "{raw} is a container id");
            assert!(is_absolute_or_container(raw), "{raw} must not resolve relatively");
            assert!(!should_probe_entry(raw), "{raw} must never be probed");
        }
        assert!(should_probe_entry("/music/a.flac"));
        assert!(should_probe_entry("C:\\Music\\a.flac"));
        assert!(!should_probe_entry("relative/a.flac"));
        assert!(!should_probe_entry("https://example.com/a.flac"));
        assert!(!is_absolute_or_container("relative/a.flac"));
    }

    #[test]
    fn relative_entries_still_resolve_against_the_playlist_dir() {
        // Desktop behaviour kept (owner decision 2): a relative entry resolves against the
        // playlist's directory before any suffix or metadata matching.
        let dir = temp_dir("relative");
        std::fs::create_dir_all(dir.join("Album")).unwrap();
        let real = dir.join("Album/01.flac");
        std::fs::write(&real, b"real").unwrap();
        let real_id = real.to_string_lossy().into_owned();

        let albums = vec![mk_album(
            "Mix",
            vec![
                mk_track(&real_id, &real_id, "Local File", "L", "Mix", 60.0),
                mk_track(
                    "/library/Album/01.flac",
                    "/library/Album/01.flac",
                    "Library File",
                    "L",
                    "Mix",
                    61.0,
                ),
            ],
        )];
        let playlist = dir.join("list.m3u8");
        let res = import_m3u_str("Album/01.flac\n", Some(&playlist), &albums, &[]).unwrap();
        assert_eq!(res.track_ids, vec![real_id]);
        assert_eq!(res.exact, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
