use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use regex::Regex;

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
        let meta = fs::metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > MAX_LRC_BYTES {
            return None;
        }
        let bytes = fs::read(&path).ok()?;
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
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        crate::json_store::write_atomic(&path, trimmed.as_bytes())?;
        Ok(Self::parse(trimmed, "CACHE"))
    }

    /// Removes any cached fetched lyrics for `track_id`.
    pub fn clear_cached(track_id: &str) {
        let path = Self::cache_path(track_id);
        if path.exists() {
            let _ = fs::remove_file(path);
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
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        if let Err(err) = crate::json_store::write_atomic(&dest, content.as_bytes()) {
            if fs::symlink_metadata(&dest).is_ok() {
                return Err(err);
            }
            fs::write(&dest, content.as_bytes())?;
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
        let Ok(probe) = Probe::open(audio_path) else {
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
        if fs::metadata(&lrc_path).is_ok_and(|m| m.is_file() && m.len() <= MAX_LRC_BYTES)
            && let Ok(bytes) = fs::read(&lrc_path)
            && let Some(doc) = Self::parse(&decode_text(&bytes), "LRC")
        {
            return Some(doc);
        }

        let file = fs::File::open(audio_path).ok()?;
        Self::load_embedded(std::io::BufReader::new(file), audio_path)
    }

    /// Raw text from sidecar `.lrc` or embedded tag (for the Tag Editor).
    pub fn load_raw(audio_path: &Path) -> Option<String> {
        let lrc_path = Self::lrc_path(audio_path);
        if fs::metadata(&lrc_path).is_ok_and(|m| m.is_file() && m.len() <= MAX_LRC_BYTES)
            && let Ok(bytes) = fs::read(&lrc_path)
        {
            let text = decode_text(&bytes);
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
        let file = fs::File::open(audio_path).ok()?;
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
mod tests {
    use super::*;

    #[test]
    fn parses_multi_stamp_offset_and_enhanced_lrc() {
        let lrc = "\
[ti:Test]
[offset:500]
[00:01.00][00:10.50]<00:01.10>Hello <00:01.50>world
[00:05.00]Second line
";
        let doc = LyricsLoader::parse(lrc, "LRC").unwrap();
        assert!(doc.is_synced);
        assert_eq!(doc.lines.len(), 3);
        assert!((doc.lines[0].time - 0.5).abs() < 1e-6);
        assert_eq!(doc.lines[0].text, "Hello world");
        assert!((doc.lines[1].time - 4.5).abs() < 1e-6);
        assert_eq!(doc.lines[1].text, "Second line");
        assert!((doc.lines[2].time - 10.0).abs() < 1e-6);
    }

    #[test]
    fn sidecar_wins_over_the_tag_and_a_reader_gets_the_tag() {
        use crate::test_util::{Fixture, TestEnv, set_lyrics, write_flac};
        let env = TestEnv::new("lyrics-load");
        let song = env.music.join("a.flac");
        write_flac(&song, &Fixture::new("A", "X", "Alb", 1));
        set_lyrics(&song, "[00:01.00]from the tag\n[00:02.00]second");

        let doc = LyricsLoader::load(&song).expect("tag lyrics");
        assert_eq!(
            (doc.source, doc.is_synced, doc.lines.len()),
            ("TAG", true, 2)
        );

        // A reader (what a SAF document gives us) reads the same embedded lyrics.
        let bytes = std::fs::read(&song).unwrap();
        let from_reader =
            LyricsLoader::load_embedded(std::io::Cursor::new(bytes), Path::new("x.flac")).unwrap();
        assert_eq!(from_reader.lines, doc.lines);

        std::fs::write(song.with_extension("lrc"), "[00:05.00]from the sidecar").unwrap();
        let doc = LyricsLoader::load(&song).unwrap();
        assert_eq!(
            (doc.source, doc.lines[0].text.as_str()),
            ("LRC", "from the sidecar")
        );
    }

    #[test]
    fn non_finite_and_huge_offsets_are_ignored_or_clamped() {
        for bad in ["NaN", "inf", "-inf", "Infinity"] {
            let doc =
                LyricsLoader::parse(&format!("[offset:{bad}]\n[00:10.00]line"), "LRC").unwrap();
            assert!(
                (doc.lines[0].time - 10.0).abs() < 1e-9,
                "{bad}: {}",
                doc.lines[0].time
            );
        }
        let doc = LyricsLoader::parse("[offset:99999999]\n[05:00.00]line", "LRC").unwrap();
        assert_eq!(
            doc.lines[0].time, 0.0,
            "clamped to 10 minutes, then floored at 0"
        );
        let doc = LyricsLoader::parse("[offset:-99999999]\n[00:10.00]line", "LRC").unwrap();
        assert!(
            (doc.lines[0].time - 610.0).abs() < 1e-9,
            "{}",
            doc.lines[0].time
        );
        assert!(doc.lines[0].time.is_finite());
    }

    #[test]
    fn only_leading_timestamps_stamp_a_line() {
        let doc = LyricsLoader::parse(
            "[00:01.00]\n[00:02.00] [00:03.00]sung twice\n[00:04.00]before [00:05.00] after",
            "LRC",
        )
        .unwrap();
        let got: Vec<(i64, &str)> = doc
            .lines
            .iter()
            .map(|l| (l.time as i64, l.text.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, ""),
                (2, "sung twice"),
                (3, "sung twice"),
                (4, "before [00:05.00] after")
            ]
        );
        // Text before a mid-line stamp is never dropped: without leading stamps the line is plain.
        let plain = LyricsLoader::parse("Hello [00:05.00] world", "TAG").unwrap();
        assert!(!plain.is_synced);
        assert_eq!(plain.lines[0].text, "Hello [00:05.00] world");
    }

    #[test]
    fn byte_order_marks_are_stripped_in_files_and_tags() {
        let lrc = "[00:01.00]hello\n[00:02.00]wörld";
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(lrc.as_bytes());
        let mut le = vec![0xFF, 0xFE];
        le.extend(lrc.encode_utf16().flat_map(u16::to_le_bytes));
        let mut be = vec![0xFE, 0xFF];
        be.extend(lrc.encode_utf16().flat_map(u16::to_be_bytes));
        for bytes in [&utf8, &le, &be] {
            let doc = LyricsLoader::parse(&decode_text(bytes), "LRC").unwrap();
            assert_eq!(doc.lines.len(), 2);
            assert_eq!(doc.lines[1].text, "wörld");
        }
        // A BOM that survived into tag text must not hide the first timestamp.
        let doc = LyricsLoader::parse("\u{feff}[00:01.00]first", "TAG").unwrap();
        assert!(doc.is_synced);
        // An odd trailing byte in UTF-16 is dropped, not a panic.
        let mut odd = vec![0xFF, 0xFE];
        odd.extend("[00:01.00]x".encode_utf16().flat_map(u16::to_le_bytes));
        odd.push(0x41);
        assert!(LyricsLoader::parse(&decode_text(&odd), "LRC").is_some());
    }

    #[test]
    fn an_oversized_sidecar_is_ignored() {
        use crate::test_util::{Fixture, TestEnv, write_flac};
        let env = TestEnv::new("lyrics-big-lrc");
        let song = env.music.join("a.flac");
        write_flac(&song, &Fixture::new("A", "X", "Alb", 1));
        let mut big = String::from("[00:01.00]line\n");
        big.push_str(&"x".repeat(MAX_LRC_BYTES as usize));
        std::fs::write(song.with_extension("lrc"), big).unwrap();
        assert!(
            LyricsLoader::load(&song).is_none(),
            "neither a sidecar nor a tag: no lyrics"
        );
    }

    #[test]
    fn garbage_audio_reads_as_no_lyrics() {
        assert!(
            LyricsLoader::load_embedded(std::io::Cursor::new(vec![0u8; 64]), Path::new("x.flac"))
                .is_none()
        );
        assert!(
            LyricsLoader::load_embedded(
                std::io::Cursor::new(b"fLaC\xff\xff\xff".to_vec()),
                Path::new("x.flac")
            )
            .is_none()
        );
        assert!(
            LyricsLoader::load_embedded(std::io::Cursor::new(Vec::new()), Path::new("noext"))
                .is_none()
        );
    }

    #[cfg(feature = "dsd")]
    #[test]
    fn dsd_embedded_lyrics_are_read_from_the_id3_tag() {
        use lofty::config::WriteOptions;
        use lofty::tag::{Tag, TagExt, TagType};

        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::UnsyncLyrics, "[00:01.00]from the dsd tag".to_owned());
        let mut blob = Vec::new();
        tag.dump_to(&mut blob, WriteOptions::default()).expect("dump id3");
        let bytes = crate::dsd_file::fixtures::dsf(2_822_400, 2, 4096 * 8, 4096, 1, Some(&blob));

        let text = LyricsLoader::load_raw_embedded(
            std::io::Cursor::new(bytes),
            Path::new("x.dsf"),
        );
        assert_eq!(text.as_deref(), Some("[00:01.00]from the dsd tag"));

        let doc = LyricsLoader::load_embedded(
            std::io::Cursor::new(crate::dsd_file::fixtures::dsf(
                2_822_400,
                2,
                4096 * 8,
                4096,
                1,
                Some(&blob),
            )),
            Path::new("x.dff"),
        )
        .expect("parsed lyrics");
        assert!(doc.is_synced && doc.source == "TAG");
    }

    #[test]
    fn write_lrc_roundtrips_and_probes_track_metadata() {
        let dir = crate::test_util::TempDir::new("lyrics-write");
        let audio = dir.join("song-name.flac");
        fs::write(&audio, crate::test_util::minimal_flac_bytes()).unwrap();
        assert!(!LyricsLoader::has_lyrics(&audio));

        let lrc_dest = LyricsLoader::write_lrc(&audio, "[00:02.50]Line one\n").unwrap();
        assert_eq!(lrc_dest, LyricsLoader::lrc_path(&audio));
        assert!(LyricsLoader::has_lyrics(&audio));
        let loaded = LyricsLoader::load(&audio).unwrap();
        assert!(loaded.is_synced);
        assert_eq!(loaded.source, "LRC");
        assert_eq!(loaded.lines[0].text, "Line one");

        let (title, artist, album, _dur) = LyricsLoader::probe_track_metadata(&audio);
        assert_eq!(title, "song-name");
        assert!(artist.is_empty());
        assert!(album.is_empty());
    }

    #[test]
    fn index_at_reports_the_line_being_sung() {
        let doc =
            LyricsLoader::parse("[00:01.00]a\n[00:05.00]b\n[00:09.00]c", "LRC").unwrap();
        assert!(doc.is_synced);
        assert_eq!(doc.index_at(0.5), None, "before the first line");
        assert_eq!(doc.index_at(1.0), Some(0), "exactly on the first stamp");
        assert_eq!(doc.index_at(3.0), Some(0), "between the first two lines");
        assert_eq!(doc.index_at(5.0), Some(1), "exactly on the second stamp");
        assert_eq!(doc.index_at(100.0), Some(2), "past the last line");

        let plain = LyricsLoader::parse("just words\nmore words", "TAG").unwrap();
        assert!(!plain.is_synced);
        assert_eq!(plain.index_at(3.0), None, "unsynced lyrics have no index");

        let empty = LyricsDoc {
            lines: Vec::new(),
            is_synced: true,
            source: "LRC",
        };
        assert_eq!(empty.index_at(1.0), None, "an empty synced doc has no index");
    }

    #[test]
    fn cached_lyrics_roundtrip_under_the_app_dir() {
        let env = crate::test_util::TestEnv::new("lyrics-cache-roundtrip");
        let id = "track-roundtrip";
        let text = "[00:01.00]a\n[00:05.00]b\n";

        let saved = LyricsLoader::save_cached(id, text).unwrap().expect("synced");
        assert_eq!(saved.source, "CACHE");
        assert!(saved.is_synced);

        let path = LyricsLoader::cache_path(id);
        assert!(
            path.starts_with(&env.app_dir),
            "{} not under {}",
            path.display(),
            env.app_dir.display()
        );
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("lrc"));

        assert_eq!(LyricsLoader::load_raw_cached(id).unwrap(), text.trim());

        let loaded = LyricsLoader::load_cached(id).unwrap();
        assert_eq!(loaded.source, "CACHE");
        assert_eq!(loaded.lines, saved.lines);
    }

    #[test]
    fn saving_blank_text_clears_an_existing_cache_entry() {
        let _env = crate::test_util::TestEnv::new("lyrics-cache-blank");
        let id = "track-blank";
        LyricsLoader::save_cached(id, "[00:01.00]a").unwrap();
        assert!(LyricsLoader::load_raw_cached(id).is_some());

        let saved = LyricsLoader::save_cached(id, "  \n\t \r\n ").unwrap();
        assert!(saved.is_none());
        assert!(!LyricsLoader::cache_path(id).exists());
        assert!(LyricsLoader::load_raw_cached(id).is_none());
    }

    #[test]
    fn clear_cached_removes_the_entry_and_is_a_noop_when_absent() {
        let _env = crate::test_util::TestEnv::new("lyrics-cache-clear");
        let id = "track-clear";
        LyricsLoader::clear_cached(id); // absent: must not panic

        LyricsLoader::save_cached(id, "[00:01.00]a").unwrap();
        let path = LyricsLoader::cache_path(id);
        assert!(path.exists());
        LyricsLoader::clear_cached(id);
        assert!(!path.exists());
        assert!(LyricsLoader::load_raw_cached(id).is_none());

        LyricsLoader::clear_cached(id); // already gone: still a no-op
    }

    #[test]
    fn an_oversized_cache_file_is_ignored() {
        let _env = crate::test_util::TestEnv::new("lyrics-cache-big");
        let id = "track-huge";
        let path = LyricsLoader::cache_path(id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b'x'; MAX_LRC_BYTES as usize + 1]).unwrap();

        assert!(LyricsLoader::load_raw_cached(id).is_none());
        assert!(LyricsLoader::load_cached(id).is_none());

        // Exactly at the limit still loads.
        fs::write(&path, vec![b'x'; MAX_LRC_BYTES as usize]).unwrap();
        assert!(LyricsLoader::load_raw_cached(id).is_some());
    }

    #[test]
    fn write_lrc_twice_overwrites_and_leaves_no_temp_files() {
        let dir = crate::test_util::TempDir::new("lyrics-write-twice");
        let audio = dir.join("track.flac");
        let dest = LyricsLoader::write_lrc(&audio, "[00:01.00]first\n").unwrap();
        assert_eq!(dest, audio.with_extension("lrc"));
        assert_eq!(fs::read_to_string(&dest).unwrap(), "[00:01.00]first\n");

        let dest = LyricsLoader::write_lrc(&audio, "[00:02.00]second\n").unwrap();
        assert_eq!(fs::read_to_string(&dest).unwrap(), "[00:02.00]second\n");

        let leftovers: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
    }
}
