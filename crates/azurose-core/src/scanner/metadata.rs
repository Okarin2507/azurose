use std::io::BufReader;
#[cfg(feature = "dsd")]
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::probe::Probe;
#[cfg(feature = "dsd")]
use lofty::properties::FileProperties;
use lofty::tag::{Accessor, ItemKey};
#[cfg(feature = "dsd")]
use lofty::tag::{Tag, TagType};

use super::source::TrackSource;
#[cfg(feature = "dsd")]
use crate::dsd_file::{self, DsdFileInfo};
use crate::error_log;
use crate::library::{
    REPLAY_GAIN_WRITE_FAILED_KEY, SCAN_SCHEMA, SCAN_SCHEMA_KEY, write_replay_gain_extra,
};
use crate::models::{ReplayGain, UNKNOWN_ALBUM, UNKNOWN_ARTIST};
use crate::replaygain::read_replaygain_from_tagged;

#[derive(Debug, Clone, Default)]
pub(super) struct Parsed {
    /// The ID stored in the library (a real path, a `/saf/` logical ID or a `root:` ID).
    pub id: String,
    /// The source identity key of `id` (`TrackSource::key`), computed once by the scan.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album_artist: Option<String>,
    pub album: String,
    pub duration: f64,
    pub track_number: i32,
    pub disc_number: i32,
    pub year: i32,
    pub codec: String,
    pub sample_rate: i32,
    pub bits_per_sample: i32,
    pub channels: i32,
    /// A cover is known to be embedded (a hint for the cover stage; `read_cover_art(false)` may
    /// leave `pictures()` empty on some formats, so this is best-effort).
    pub has_picture: bool,
    pub replay_gain: ReplayGain,
}

/// Why a file produced no track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ParseFailure {
    /// It could not be opened: possibly temporary, so it is retried on the next scan.
    Unavailable,
    /// It opened but is not readable audio (corrupt, wrong format, or the parser panicked).
    Unparseable,
}

/// `parse_file` that survives a panic in the tag parser: the file is skipped and logged.
pub(super) fn parse_guarded(
    source: &dyn TrackSource,
    disk_id: &str,
    stored_id: &str,
    key: &str,
) -> Result<Parsed, ParseFailure> {
    match catch_unwind(AssertUnwindSafe(|| {
        parse_file(source, disk_id, stored_id, key)
    })) {
        Ok(parsed) => parsed,
        Err(_) => {
            error_log::write("scanner", &format!("panic while parsing {stored_id}"));
            Err(ParseFailure::Unparseable)
        }
    }
}

/// Opens `id` through its source and reads its tags. The file type is taken from the extension
/// when known, otherwise guessed from the content, mirroring `Probe::open`.
pub(super) fn read_tagged(
    source: &dyn TrackSource,
    id: &str,
    read_cover: bool,
) -> Result<TaggedFile, ParseFailure> {
    #[cfg(feature = "dsd")]
    if is_dsd_path(Path::new(id)) {
        return read_dsd(source, id, read_cover).map(|(tagged, _)| tagged);
    }
    let file = source.open(id).ok_or(ParseFailure::Unavailable)?;
    let mut probe = Probe::new(BufReader::new(file))
        .options(ParseOptions::new().read_cover_art(read_cover));
    probe = match FileType::from_path(Path::new(id)) {
        Some(ft) => probe.set_file_type(ft),
        None => probe
            .guess_file_type()
            .map_err(|_| ParseFailure::Unparseable)?,
    };
    probe.read().map_err(|_| ParseFailure::Unparseable)
}

#[cfg(feature = "dsd")]
fn is_dsd_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(dsd_file::is_dsd_extension)
}

/// A DSF / DFF file: lofty does not know these containers, so the layout comes from
/// [`dsd_file::probe`] and the tags from the embedded ID3v2 tag, parsed on its own as an
/// ID3v2-only "MPEG" buffer (properties off, so no audio frame is required). Without one, a DFF's
/// `DIIN` title / artist fill an otherwise empty tag. The returned `TaggedFile` carries no
/// properties: they are in the `DsdFileInfo`.
#[cfg(feature = "dsd")]
fn read_dsd(
    source: &dyn TrackSource,
    id: &str,
    read_cover: bool,
) -> Result<(TaggedFile, DsdFileInfo), ParseFailure> {
    let file = source.open(id).ok_or(ParseFailure::Unavailable)?;
    let mut file = BufReader::new(file);
    let info = dsd_file::probe(&mut file).map_err(|e| match e {
        dsd_file::DsdFileError::Io(_) => ParseFailure::Unavailable,
        _ => ParseFailure::Unparseable,
    })?;
    let mut tagged = dsd_file::read_id3_blob(&mut file, &info)
        .and_then(|blob| parse_id3_blob(blob, read_cover))
        .unwrap_or_else(|| TaggedFile::new(FileType::Mpeg, FileProperties::default(), Vec::new()));
    if info.dff_title.is_some() || info.dff_artist.is_some() {
        if tagged.primary_tag().is_none() {
            tagged.insert_tag(Tag::new(TagType::Id3v2));
        }
        if let Some(tag) = tagged.primary_tag_mut() {
            if let Some(title) = &info.dff_title
                && tag.title().is_none()
            {
                tag.set_title(title.clone());
            }
            if let Some(artist) = &info.dff_artist
                && tag.artist().is_none()
            {
                tag.set_artist(artist.clone());
            }
        }
    }
    Ok((tagged, info))
}

/// The ID3v2 tag of a DSD file, or `None` if lofty rejects it (the audio is still usable).
#[cfg(feature = "dsd")]
fn parse_id3_blob(mut blob: Vec<u8>, read_cover: bool) -> Option<TaggedFile> {
    // lofty's MPEG reader looks for trailing ID3v1 / Lyrics3 / APE tags by seeking back from the
    // end, which fails on a buffer shorter than 128 bytes. Zeros are ID3v2 padding: harmless.
    blob.resize(blob.len() + 128, 0);
    Probe::new(Cursor::new(blob))
        .set_file_type(FileType::Mpeg)
        .options(
            ParseOptions::new()
                .read_properties(false)
                .read_cover_art(read_cover),
        )
        .read()
        .ok()
}

fn parse_file(
    source: &dyn TrackSource,
    disk_id: &str,
    stored_id: &str,
    key: &str,
) -> Result<Parsed, ParseFailure> {
    #[cfg(feature = "dsd")]
    let (tagged, dsd) = if is_dsd_path(Path::new(stored_id)) {
        let (tagged, info) = read_dsd(source, disk_id, false)?;
        (tagged, Some(info))
    } else {
        (read_tagged(source, disk_id, false)?, None)
    };
    #[cfg(not(feature = "dsd"))]
    let tagged = read_tagged(source, disk_id, false)?;
    let props = tagged.properties();
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    let album_artist = tag
        .and_then(|t| t.get_string(ItemKey::AlbumArtist))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| album_artist.clone())
        .unwrap_or_else(|| UNKNOWN_ARTIST.to_owned());
    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            Path::new(stored_id)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Unknown")
                .to_owned()
        });
    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| UNKNOWN_ALBUM.to_owned());

    let track_number = tag.and_then(|t| t.track()).unwrap_or(0) as i32;
    let disc_number = tag.and_then(|t| t.disk()).filter(|&d| d > 0).unwrap_or(1) as i32;
    let year = tag
        .and_then(|t| t.date().map(|ts| ts.year as i32))
        .unwrap_or(0);

    // A cheap hint for the cover stage: with `read_cover_art(false)` `pictures()` may be empty, so
    // the cover lookup still inspects the album's first tracks.
    let has_picture = tag.is_some_and(|t| !t.pictures().is_empty());
    let replay_gain = replay_gain(&tagged);

    #[cfg(feature = "dsd")]
    let (duration, codec, sample_rate, bits_per_sample, channels) = match &dsd {
        Some(info) => (
            info.duration_secs(),
            dsd_file::codec_label(info.dsd_rate),
            i32::try_from(info.dsd_rate).unwrap_or(i32::MAX),
            1,
            i32::from(info.channels),
        ),
        None => (
            props.duration().as_secs_f64(),
            codec_name(tagged.file_type(), Path::new(stored_id), props.bit_depth()),
            props.sample_rate().unwrap_or(0) as i32,
            props.bit_depth().unwrap_or(0) as i32,
            props.channels().unwrap_or(0) as i32,
        ),
    };
    #[cfg(not(feature = "dsd"))]
    let (duration, codec, sample_rate, bits_per_sample, channels) = (
        props.duration().as_secs_f64(),
        codec_name(tagged.file_type(), Path::new(stored_id), props.bit_depth()),
        props.sample_rate().unwrap_or(0) as i32,
        props.bit_depth().unwrap_or(0) as i32,
        props.channels().unwrap_or(0) as i32,
    );

    Ok(Parsed {
        id: stored_id.to_owned(),
        key: key.to_owned(),
        title,
        artist,
        album_artist,
        album,
        duration,
        track_number,
        disc_number,
        year,
        codec,
        sample_rate,
        bits_per_sample,
        channels,
        has_picture,
        replay_gain,
    })
}

fn replay_gain(tagged: &TaggedFile) -> ReplayGain {
    let rg = read_replaygain_from_tagged(tagged);
    ReplayGain {
        track_gain_db: rg.track_gain_db.map(|v| v as f32),
        track_peak: rg.track_peak.map(|v| v as f32),
        album_gain_db: rg.album_gain_db.map(|v| v as f32),
        album_peak: rg.album_peak.map(|v| v as f32),
    }
}

/// The `extra` of a freshly scanned or re-parsed track: the schema marker and the ReplayGain tags.
/// Keys the scanner does not own are kept from `base` (the previous DTO on a re-parse).
///
/// A file with no ReplayGain/R128 tag at all keeps the cached `extra.replayGain`: Android 1.0.1
/// stored computed gains only in `library.json`, and a re-parse must not drop them. A tag that is
/// present always wins, and a fresh track starts without one — **except** while
/// [`REPLAY_GAIN_WRITE_FAILED_KEY`] is set (ADR 0003 R4): the last write to the file failed, so the
/// cache is newer than the stale tag in the file; both the gain and the marker stay until a write
/// succeeds.
pub(super) fn track_extra(
    base: Option<serde_json::Map<String, serde_json::Value>>,
    rg: &ReplayGain,
) -> serde_json::Map<String, serde_json::Value> {
    use serde_json::Value;
    let mut extra = base.unwrap_or_default();
    extra.insert(SCAN_SCHEMA_KEY.to_owned(), Value::from(SCAN_SCHEMA));
    let write_failed = extra
        .get(REPLAY_GAIN_WRITE_FAILED_KEY)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !write_failed && !rg.is_empty() {
        write_replay_gain_extra(&mut extra, rg);
    }
    extra
}

/// `bit_depth` is what lofty reports for the stream: in an MP4 container only the lossless codecs
/// (ALAC, FLAC) have one, so `bit_depth > 0` tells an ALAC `.m4a` from an AAC one.
pub(super) fn codec_name(ft: FileType, path: &Path, bit_depth: Option<u8>) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ft {
        FileType::Flac => "FLAC".to_owned(),
        FileType::Mpeg => "MPEG 1 Layer 3".to_owned(),
        FileType::Opus => "Opus".to_owned(),
        FileType::Vorbis => "Vorbis I".to_owned(),
        FileType::Wav => "PCM".to_owned(),
        FileType::Aiff => "AIFF".to_owned(),
        FileType::Aac => "AAC".to_owned(),
        FileType::Mp4 => {
            if ext == "alac" || bit_depth.is_some_and(|b| b > 0) {
                "ALAC".to_owned()
            } else {
                "AAC".to_owned()
            }
        }
        _ => match ext.as_str() {
            "wma" => "Windows Media Audio".to_owned(),
            "" => "AUDIO".to_owned(),
            other => other.to_ascii_uppercase(),
        },
    }
}
