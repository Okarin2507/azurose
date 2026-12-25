pub mod artist_images;
pub mod backend;
pub mod backup;
pub mod collections;
pub mod covers;
#[cfg(feature = "dsd")]
pub mod dsd_file;
#[cfg(feature = "dsd")]
pub mod dsd_pcm;
pub mod error_log;
pub(crate) mod json_store;
pub mod library;
pub mod library_view;
pub mod listen_art_cache;
pub mod listens;
pub mod lyrics;
pub mod models;
pub mod paths;
pub mod peq;
pub mod platform;
pub mod playable;
pub mod playlist_io;
pub mod r128;
pub mod replaygain;
pub mod scanner;
pub mod session;
pub mod settings;
pub mod smart;
pub mod stats;
pub mod tag_writer;
#[cfg(test)]
pub(crate) mod test_util;
pub mod ui_scheme;
#[cfg(feature = "fs-watch")]
pub mod watcher;
pub(crate) mod ytm_contract;
pub(crate) mod zip_archive;

pub use backup::{
    BackupBundle, BackupCoverFile, BackupError, BackupImportOptions, BackupImportReport,
    BackupListenFile, DEVICE_LOCAL_SETTINGS_KEYS, MAX_SAVED_SOURCE_ROOTS, PreparedImport,
    export_backup_bundle, export_backup_zip_file, export_playlist_backup_bundle,
    export_playlist_zip_file, gc_after_import, import_backup_bundle, listen_files_for_backup,
    parse_listen_files, prepare_backup_import, remap_stored_collections, remap_stored_listens,
    remap_stored_stats, saved_backup_source_roots,
};
pub use collections::{
    CollectionsData, CollectionsStore, ExtraMap, PlaylistData, SmartPlaylistData, SmartRule,
};
pub use covers::{
    CoverDedupResult, CoverPalette, ImageLimits, MIN_ACCENT_LUMINANCE, PlaylistCovers,
    PreparedCover, SavedCover, collect_playlist_cover_paths, deduplicate_and_sweep_covers,
    delete_unreferenced_covers, delete_unreferenced_covers_with_extra, extract_cover_palette,
    extract_cover_palette_from_rgb, prepare_cover_bytes,
    relative_luminance, save_cover_bytes, write_prepared_cover,
};
pub use library::{
    AlbumDto, LibraryStore, REPLAY_GAIN_KEY, REPLAY_GAIN_WRITE_FAILED_KEY, ReplayGainUpdate,
    ReplayGainUpdateKind, SCAN_SCHEMA, SCAN_SCHEMA_KEY, TrackDto, TrackIndex, TrackLookup,
    build_track_index, build_track_map, reorder_by_ids, with_album_track_order,
};
pub use lyrics::{LyricLine, LyricsDoc, LyricsLoader};
pub use models::{
    Album, ArtistSummary, ReplayGain, Track, UNKNOWN_ALBUM, UNKNOWN_ARTIST, VARIOUS_ARTISTS, normalize_codec,
    split_artists,
};
pub use paths::CoverPaths;
pub use peq::{
    BiquadCoeffs, PEQ_MAX_BANDS, PEQ_MAX_FREQ, PEQ_MAX_GAIN, PEQ_MAX_PREAMP, PEQ_MAX_Q, PEQ_MIN_FREQ,
    PEQ_MIN_GAIN, PEQ_MIN_PREAMP, PEQ_MIN_Q, PEQ_RESPONSE_SAMPLE_RATE, PeqBand, PeqFilterType,
    PEQ_MAX_PROFILES, PeqProfile, biquad_coeffs, biquad_mag_db, sanitize_peq_bands,
    sanitize_peq_preamp_db, sanitize_peq_profiles,
};
pub use playable::{PlayableTrack, YtmTrack};
pub use playlist_io::{
    M3uEntry, M3uImportResult, MapOutcome, ParsedM3u, PlaylistIoError, TrackPathMapper,
    ZipArchiveSummary, android_export_cover_name, claim_next_id, export_m3u8_file, format_m3u8,
    import_m3u_file, import_m3u_str, inspect_backup_zip, inspect_backup_zip_file,
    is_android_cover_filename, is_content_cover_filename, normalize_path_segments, parse_m3u,
    read_backup_zip, suggest_export_filename, write_backup_zip,
};
pub use replaygain::{
    RSGAIN_EXTENSIONS, RgAccess, RgAlbumJob, RgApplyReport, RgFileOutcome, RgOutcome,
    RgTrackMeasure, RgWriteAccess, ReplayGainBatch, ReplayGainPlan, ReplayGainTags,
    apply_replay_gain_results, has_replaygain_tags, is_rsgain_supported,
    plan_replaygain_batches, read_replaygain_tags,
};
#[cfg(feature = "rsgain")]
pub use replaygain::{
    ReplayGainError, ReplayGainOptions, ReplayGainProgress, ReplayGainResult,
    parse_rsgain_version, probe_rsgain, probe_rsgain_cmd, run_replaygain_scan,
};
pub use scanner::{
    DirectoryWalker, ExternalFeed, FeedRoot, Gone, KeyCase, PrunePolicy, ROOT_PREFIX, RootEvidence,
    RootStatus, RootWalker, SAF_PREFIX, SafFile, ScanOptions, ScanPhase, ScanProgress, ScanResult,
    Scanner, Sources, TrackLocator, TrackSource, UriOpener, Walk, WalkEntry, is_root_id, is_saf_path,
    known_volume_roots, remember_volume_roots, root_of, saf_logical_path,
};
pub use session::{SessionState, SessionStore};
pub use settings::{
    AppSettings, CROSSFADE_CHOICES, ColorSchemePref, DirectVolumeBridge, DisplayBackend,
    GpuPreference, LIBRARY_SORT_KEYS, canonical_library_sort,
};
pub use smart::{SmartField, SmartPlaylists};
pub use stats::{PlayStat, PlayStats};
pub use tag_writer::{MAX_TAG_COVER_BYTES, TagEdit, TagWriteError, TagWriter};
#[cfg(feature = "fd-io")]
pub use tag_writer::{RewriteTarget, sweep_scratch};
pub use ui_scheme::{MaterialScheme, material_scheme, scheme_seed};
#[cfg(feature = "fs-watch")]
pub use watcher::{FolderWatcher, nearest_watched_ancestor};
pub use ytm_contract::{
    BrowserDetection, BrowserInstall, YtmBrowser, YtmBrowserSource, YtmQuality, YtmVideoMaxHeight,
    is_valid_video_id,
};
pub use zip_archive::ZipError;

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
