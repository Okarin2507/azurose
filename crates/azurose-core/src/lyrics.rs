use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use regex_lite::Regex;

use crate::covers::sha256_hex_prefix;
use crate::paths::CoverPaths;

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    /// Time in seconds, or `-1.0` for plain/unsynced lines.
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct LyricsDoc {
    pub lines: Vec<LyricLine>,
    pub is_synced: bool,
    /// `"LRC"` (sidecar `.lrc`) or `"TAG"` (embedded tag).
    pub source: &'static str,
}

impl LyricsDoc {
    /// Index of the line being sung at `seconds`, or `None` before the first line.
    pub fn index_at(&self, seconds: f64) -> Option<usize> {
        if !self.is_synced || self.lines.is_empty() {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = self.lines.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.lines[mid].time <= seconds {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1)
    }
}

static STAMP_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[(\d{1,3}):(\d{1,2}(?:[.:]\d{1,3})?)\]").unwrap());
static META_RX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\[(ar|ti|al|au|by|re|ve|length|id|#|offset)\s*:([^\]]*)\]\s*$").unwrap()
});
static INLINE_WORD_RX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?>").unwrap());

/// A sidecar `.lrc` bigger than this is not lyrics (the biggest real ones are a few KiB).
const MAX_LRC_BYTES: u64 = 2 * 1024 * 1024;
/// `[offset:...]` beyond ten minutes is a typo; also keeps the shifted times sane.
const MAX_OFFSET_MS: f64 = 600_000.0;

pub struct LyricsLoader;

impl LyricsLoader {
    /// App-private cache path for online-fetched lyrics of `track_id`.
    pub fn cache_path(track_id: &str) -> PathBuf {
        let hash = sha256_hex_prefix(track_id.as_bytes());
        CoverPaths::app_dir()
            .join("lyrics_cache")
            .join(format!("{hash}.lrc"))
    }

    /// Loads previously fetched & cached lyrics for `track_id`, if present.
    pub fn load_cached(track_id: &str) -> Option<LyricsDoc> {
        let text = Self::load_raw_cached(track_id)?;
        Self::parse(&text, "CACHE")
    }

    /// Raw text from the app-private lyrics cache (preserves original LRC timestamps).
    pub fn load_raw_cached(track_id: &str) -> Option<String> {
        let path = Self::cache_path(track_id);
        let fs_path = crate::paths::os_fs_path(&path);
        let meta = fs::metadata(fs_path.as_ref()).ok()?;
        if !meta.is_file() || meta.len() > MAX_LRC_BYTES {
            return None;
        }
        let bytes = fs::read(fs_path.as_ref()).ok()?;
        let text = decode_text(&bytes);
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    }

    /// Saves fetched lyrics text into the app-private lyrics cache (atomic write).
    pub fn save_cached(track_id: &str, text: &str) -> std::io::Result<Option<LyricsDoc>> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            Self::clear_cached(track_id);
            return Ok(None);
        }
        let path = Self::cache_path(track_id);
        let fs_path = crate::paths::os_fs_path(&path);
        if let Some(parent) = fs_path.parent() {
            fs::create_dir_all(parent)?;
        }
        crate::json_store::write_atomic(&path, trimmed.as_bytes())?;
        Ok(Self::parse(trimmed, "CACHE"))
    }

    /// Removes any cached fetched lyrics for `track_id`.
    pub fn clear_cached(track_id: &str) {
        let path = Self::cache_path(track_id);
        let fs_path = crate::paths::os_fs_path(&path);
        if fs_path.exists() {
            let _ = fs::remove_file(fs_path.as_ref());
        }
    }

    pub fn lrc_path(audio_path: &Path) -> PathBuf {
        audio_path.with_extension("lrc")
    }

    pub fn has_lyrics(audio_path: &Path) -> bool {
        Self::load(audio_path).is_some()
    }

    /// Writes UTF-8 lyrics to `<audio_path>.lrc` using a sibling temp file + atomic rename.
    ///
    /// If the rename fails (a filesystem without rename-over), a plain write is tried only when no
    /// `.lrc` exists yet: an existing sidecar is never rewritten in place, so a failure cannot leave
    /// it truncated.
    pub fn write_lrc(audio_path: &Path, content: &str) -> std::io::Result<PathBuf> {
        let dest = Self::lrc_path(audio_path);
        let dest_fs = crate::paths::os_fs_path(&dest);
        if let Some(parent) = dest_fs.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        if let Err(err) = crate::json_store::write_atomic(dest_fs.as_ref(), content.as_bytes()) {
            if fs::symlink_metadata(dest_fs.as_ref()).is_ok() {
                return Err(err);
            }
            fs::write(dest_fs.as_ref(), content.as_bytes())?;
        }
        Ok(dest)
    }

    /// Reads `(title, artist, album, duration_s)` from an audio file on disk (used when batching
    /// files outside `library.json`), falling back to the filename stem for title.
    pub fn probe_track_metadata(audio_path: &Path) -> (String, String, String, Option<f64>) {
        let stem_fallback = || {
            audio_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        let Ok(probe) = Probe::open(crate::paths::os_fs_path(audio_path).as_ref()) else {
            return (stem_fallback(), String::new(), String::new(), None);
        };
        let Ok(tagged) = probe
            .options(ParseOptions::new().read_cover_art(false))
            .read()
        else {
            return (stem_fallback(), String::new(), String::new(), None);
        };
        let dur = tagged.properties().duration().as_secs_f64();
        let duration_s = (dur.is_finite() && dur > 0.0).then_some(dur);
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        let title = tag
            .and_then(|t| t.title())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(stem_fallback);
        let artist = tag
            .and_then(|t| t.artist())
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        let album = tag
            .and_then(|t| t.album())
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        (title, artist, album, duration_s)
    }

    pub fn load(audio_path: &Path) -> Option<LyricsDoc> {
        let lrc_path = Self::lrc_path(audio_path);
        let lrc_fs = crate::paths::os_fs_path(&lrc_path);
        if fs::metadata(lrc_fs.as_ref()).is_ok_and(|m| m.is_file() && m.len() <= MAX_LRC_BYTES)
            && let Ok(bytes) = fs::read(lrc_fs.as_ref())
            && let Some(doc) = Self::parse(&decode_text(&bytes), "LRC")
        {
            return Some(doc);
        }

        let file = fs::File::open(crate::paths::os_fs_path(audio_path).as_ref()).ok()?;
        Self::load_embedded(std::io::BufReader::new(file), audio_path)
    }

    /// Raw text from sidecar `.lrc` or embedded tag (for the Tag Editor).
    pub fn load_raw(audio_path: &Path) -> Option<String> {
        let lrc_path = Self::lrc_path(audio_path);
        let lrc_fs = crate::paths::os_fs_path(&lrc_path);
        if fs::metadata(lrc_fs.as_ref()).is_ok_and(|m| m.is_file() && m.len() <= MAX_LRC_BYTES)
            && let Ok(bytes) = fs::read(lrc_fs.as_ref())
        {
            let text = decode_text(&bytes);
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
        let file = fs::File::open(crate::paths::os_fs_path(audio_path).as_ref()).ok()?;
        Self::load_raw_embedded(std::io::BufReader::new(file), audio_path)
    }

    /// Lyrics from the ID3v2 tag a DSF / DFF file embeds (lofty cannot open DSD containers).
    #[cfg(feature = "dsd")]
    fn load_dsd_embedded<R: std::io::Read + std::io::Seek>(reader: &mut R) -> Option<String> {
        let info = crate::dsd_file::probe(reader).ok()?;
        let mut blob = crate::dsd_file::read_id3_blob(reader, &info)?;
        // lofty's MPEG reader seeks back from the end for trailing tags: give it room (ID3 padding).
        blob.extend_from_slice(&[0u8; 128]);
        let text = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let tagged = Probe::new(std::io::Cursor::new(blob))
                .set_file_type(lofty::file::FileType::Mpeg)
                .options(
                    ParseOptions::new()
                        .read_properties(false)
                        .read_cover_art(false),
                )
                .read()
                .ok()?;
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
            // ID3v2 stores lyrics in `USLT` (`UnsyncLyrics`); `Lyrics` covers the other formats.
            tag.get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
                .map(str::to_owned)
        }))
        .ok()??;
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    }

    /// Lyrics embedded in the tag of an audio file read from `reader` (`hint` gives the file name
    /// for format detection). DSD containers are read through the `dsd` feature.
    pub fn load_raw_embedded<R: std::io::Read + std::io::Seek>(
        #[cfg_attr(not(feature = "dsd"), allow(unused_mut))] mut reader: R,
        hint: &Path,
    ) -> Option<String> {
        #[cfg(feature = "dsd")]
        if hint
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(crate::dsd_file::is_dsd_extension)
        {
            return Self::load_dsd_embedded(&mut reader);
        }
        let text = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut probe = Probe::new(reader).options(
                ParseOptions::new()
                    .read_properties(false)
                    .read_cover_art(false),
            );
            probe = match lofty::file::FileType::from_path(hint) {
                Some(ft) => probe.set_file_type(ft),
                None => probe.guess_file_type().ok()?,
            };
            let tagged = probe.read().ok()?;
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
            tag.get_string(ItemKey::Lyrics).map(str::to_owned)
        }))
        .ok()??;
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    }

    /// Lyrics stored in the audio file's tag, read from any seekable source (a SAF document opened
    /// through a file descriptor). `hint` is the file name, used to pick the tag format.
    pub fn load_embedded<R: std::io::Read + std::io::Seek>(
        reader: R,
        hint: &Path,
    ) -> Option<LyricsDoc> {
        let text = Self::load_raw_embedded(reader, hint)?;
        Self::parse(&text, "TAG")
    }

    pub fn parse(text: &str, source: &'static str) -> Option<LyricsDoc> {
        let mut synced = Vec::new();
        let mut plain = Vec::new();
        let mut offset_secs = 0.0_f64;

        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        for raw in normalized.split('\n') {
            let line = raw.trim().trim_start_matches('\u{feff}').trim_start();
            if let Some(meta) = META_RX.captures(line) {
                if meta[1].eq_ignore_ascii_case("offset")
                    && let Ok(ms) = meta[2].trim().parse::<f64>()
                    && ms.is_finite()
                {
                    offset_secs = ms.clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS) / 1000.0;
                }
                continue;
            }

            // Only the run of timestamps at the very start of the line stamps it; one in the middle
            // of the text is part of the text.
            let mut times = Vec::new();
            let mut rest = line;
            while let Some(cap) = STAMP_RX.captures(rest) {
                let whole = cap.get(0).unwrap();
                if whole.start() != 0 {
                    break;
                }
                let sec_str = cap[2].replace(':', ".");
                if let (Ok(min), Ok(sec)) = (cap[1].parse::<i64>(), sec_str.parse::<f64>()) {
                    times.push((min as f64) * 60.0 + sec);
                }
                rest = rest[whole.end()..].trim_start();
            }
            if rest.len() == line.len() {
                plain.push(LyricLine {
                    time: -1.0,
                    text: line.to_owned(),
                });
                continue;
            }

            let body = INLINE_WORD_RX.replace_all(rest, "").trim().to_owned();
            for time in times {
                synced.push(LyricLine {
                    time,
                    text: body.clone(),
                });
            }
        }

        if !synced.is_empty() {
            for l in &mut synced {
                l.time = (l.time - offset_secs).max(0.0);
            }
            synced.sort_by(|a, b| a.time.total_cmp(&b.time));
            return Some(LyricsDoc {
                lines: synced,
                is_synced: true,
                source,
            });
        }

        // Drop leading blank lines in one O(n) drain, not one O(n) shift per line.
        let leading_blank = plain.iter().take_while(|l| l.text.is_empty()).count();
        plain.drain(..leading_blank);
        while plain.last().is_some_and(|l| l.text.is_empty()) {
            plain.pop();
        }
        if plain.is_empty() {
            None
        } else {
            Some(LyricsDoc {
                lines: plain,
                is_synced: false,
                source,
            })
        }
    }
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
#[path = "lyrics_tests.rs"]
mod tests;
