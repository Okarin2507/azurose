use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::features::library::DetailCtx;

use azurose_core::{
    Album, DirectVolumeBridge, DisplayBackend, ExtraMap, GpuPreference, PeqBand, PeqProfile,
    SmartRule,
};

#[derive(Debug, Clone)]
pub struct RemoteImportModal {
    pub seq: u64,
    pub url: String,
    pub name: String,
    pub auto_name: bool,
    pub fetching: bool,
    pub error: Option<String>,
    pub source: Option<azurose_linux::RemotePlaylistSource>,
    pub matched: Vec<azurose_linux::MatchedRemoteTrack>,
    pub unmatched: Vec<azurose_linux::RemoteTrack>,
    pub input_id: iced::widget::Id,
}

impl RemoteImportModal {
    pub fn new(seq: u64) -> Self {
        Self {
            seq,
            url: String::new(),
            name: String::new(),
            auto_name: true,
            fetching: false,
            error: None,
            source: None,
            matched: Vec::new(),
            unmatched: Vec::new(),
            input_id: iced::widget::Id::unique(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuOption(pub GpuPreference);

impl fmt::Display for GpuOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            GpuPreference::Igpu => f.write_str("iGPU"),
            GpuPreference::Dgpu => f.write_str("dGPU"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOption(pub DisplayBackend);

impl fmt::Display for DisplayOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            DisplayBackend::Auto => f.write_str("Auto (Wayland / X11)"),
            DisplayBackend::Wayland => f.write_str("Wayland"),
            DisplayBackend::X11 => f.write_str("X11 / XWayland"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeOption(pub DirectVolumeBridge);

impl fmt::Display for BridgeOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            DirectVolumeBridge::VirtualSink => f.write_str("PipeWire Virtual Bridge"),
            DirectVolumeBridge::HardwareOnly => f.write_str("ALSA Hardware Mixer Only"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayGainChoice {
    Off,
    Track,
    Album,
}

impl ReplayGainChoice {
    pub const ALL: [Self; 3] = [Self::Off, Self::Track, Self::Album];

    pub fn parse(s: &str) -> Self {
        match s {
            "track" => Self::Track,
            "album" => Self::Album,
            _ => Self::Off,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Track => "track",
            Self::Album => "album",
        }
    }
}

impl fmt::Display for ReplayGainChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Track => f.write_str("Track Gain"),
            Self::Album => f.write_str("Album Gain"),
            Self::Off => f.write_str("Off"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartFieldOption {
    pub key: &'static str,
    pub label: &'static str,
}

impl fmt::Display for SmartFieldOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartOpOption {
    pub op: &'static str,
    pub label: &'static str,
}

impl fmt::Display for SmartOpOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartSortOption {
    pub key: &'static str,
    pub label: &'static str,
}

impl fmt::Display for SmartSortOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label)
    }
}

/// Modular pages of Settings: general preferences, library/stats, online services, 32-band EQ,
/// and the grouped keyboard shortcuts reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    General,
    Library,
    Online,
    Equalizer,
    Shortcuts,
}

impl SettingsSection {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::Library,
        Self::Online,
        Self::Equalizer,
        Self::Shortcuts,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Library => "Library",
            Self::Online => "Online",
            Self::Equalizer => "Equalizer",
            Self::Shortcuts => "Shortcuts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Library,
    NowPlaying,
    Playlists,
    Stats,
    YouTubeMusic,
    Search,
    Settings,
}

/// Stats tab sections (stats.fm-like).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatsSection {
    #[default]
    Overview,
    Tracks,
    Artists,
    Albums,
    History,
}

/// Stats tab: the open month or year picker (the calendar under the month / year chip).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsPicker {
    /// Twelve months of `year`.
    Month { year: i32 },
    /// Twelve years ending with `last`.
    Year { last: i32 },
}

/// Now, in ms since the Unix epoch.
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The current local year: the upper bound of the Stats pickers and steppers.
pub(crate) fn current_year() -> i32 {
    azurose_core::listens::time::to_local(now_ms()).year
}

/// Which Stats picker a chip opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsPickerKind {
    Month,
    Year,
}

impl StatsPicker {
    /// The earliest year the pickers offer (the floor of the Lifetime period).
    pub const FIRST_YEAR: i32 = 2000;
    /// Years per page of the year picker.
    pub const YEARS_PER_PAGE: i32 = 12;

    /// The picker `kind` opened on the year its chip shows: the selected month's (month picker)
    /// or the selected year (year picker), else the current year.
    pub fn open(
        kind: StatsPickerKind,
        period: azurose_core::listens::RecapPeriod,
        current_year: i32,
    ) -> Self {
        use azurose_core::listens::RecapPeriod;
        let year = match (kind, period) {
            (StatsPickerKind::Month, RecapPeriod::Month { year, .. })
            | (StatsPickerKind::Year, RecapPeriod::Year(year)) => year,
            _ => current_year,
        }
        .clamp(Self::FIRST_YEAR, current_year);
        match kind {
            StatsPickerKind::Month => Self::Month { year },
            // Pages end at the current year, so the newest page is always full.
            StatsPickerKind::Year => Self::Year {
                last: current_year
                    - (current_year - year) / Self::YEARS_PER_PAGE * Self::YEARS_PER_PAGE,
            },
        }
    }

    /// One page back (`delta < 0`) or forward; unchanged past the first year or the current one.
    pub fn shifted(self, delta: i32, current_year: i32) -> Self {
        let ok = |y: i32| (Self::FIRST_YEAR..=current_year).contains(&y);
        match self {
            Self::Month { year } if ok(year + delta) => Self::Month { year: year + delta },
            Self::Year { last } if ok(last + delta * Self::YEARS_PER_PAGE) => Self::Year {
                last: last + delta * Self::YEARS_PER_PAGE,
            },
            other => other,
        }
    }

    pub fn can_shift(self, delta: i32, current_year: i32) -> bool {
        self.shifted(delta, current_year) != self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchTab {
    All,
    Tracks,
    Albums,
    Artists,
    Playlists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryMode {
    Albums,
    Tracks,
    Artists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistView {
    Liked,
    Custom(i64),
    Smart(i64),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AlbumKey {
    pub name: String,
    pub artist: String,
}

impl AlbumKey {
    pub fn from_album(album: &Album) -> Self {
        Self {
            name: album.name.clone(),
            artist: album.artist.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PeqBandInput {
    pub freq: String,
    pub gain: String,
    pub q: String,
}

impl PeqBandInput {
    pub fn from_band(b: &PeqBand) -> Self {
        let freq = if (b.freq - b.freq.round()).abs() < 0.05 {
            format!("{}", b.freq.round() as i64)
        } else {
            format!("{:.1}", b.freq)
        };
        let gain = if b.gain.abs() < 0.05 {
            "0.0".to_owned()
        } else {
            format!("{:.1}", b.gain)
        };
        let q = format!("{:.2}", b.q);
        Self { freq, gain, q }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PeqUiState {
    pub selected_band: Option<usize>,
    pub saving_profile: bool,
    pub profile_name_buf: String,
    pub preamp_buf: String,
    pub band_inputs: Vec<PeqBandInput>,
}

impl PeqUiState {
    pub fn sync_from_profile(&mut self, profile: &PeqProfile) {
        let preamp = profile.effective_preamp_db();
        self.preamp_buf = if preamp.abs() < 0.05 {
            "0.0".to_owned()
        } else {
            format!("{preamp:.1}")
        };
        self.band_inputs = profile.bands.iter().map(PeqBandInput::from_band).collect();
        if let Some(sel) = self.selected_band
            && sel >= profile.bands.len()
        {
            self.selected_band = None;
        }
    }

    pub fn sync_band(&mut self, idx: usize, band: &PeqBand) {
        if let Some(slot) = self.band_inputs.get_mut(idx) {
            *slot = PeqBandInput::from_band(band);
        }
    }

    pub fn sync_preamp(&mut self, profile: &PeqProfile) {
        let preamp = profile.effective_preamp_db();
        self.preamp_buf = if preamp.abs() < 0.05 {
            "0.0".to_owned()
        } else {
            format!("{preamp:.1}")
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagField {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Year,
    Track,
    Disc,
}

#[derive(Debug, Clone)]
pub struct TagDraft {
    pub is_track: bool,
    pub paths: Vec<PathBuf>,
    pub album_key: Option<String>,
    pub target_label: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub year: String,
    pub track: String,
    pub disc: String,
    pub orig_title: String,
    pub orig_artist: String,
    pub orig_album: String,
    pub orig_album_artist: String,
    pub orig_year: String,
    pub orig_track: String,
    pub orig_disc: String,
    pub cover_preview: Option<PathBuf>,
    pub new_cover: Option<PathBuf>,
    pub remove_cover: bool,
    pub saving: bool,
    pub duration_s: Option<f64>,
    pub pending_lyrics: Option<String>,
    pub lyrics_status: Option<String>,
    /// The artist a cover lookup falls back to when the editor has no artist field filled in
    /// (an album edit with ALBUM ARTIST empty).
    pub query_artist: String,
    /// The lookup in flight, by request number (a late answer for another one is dropped).
    pub fetching: Option<u64>,
    /// Where the fetched cover came from (`ITUNES`, `COVER ART ARCHIVE`).
    pub cover_source: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct SmartDraft {
    pub id: i64,
    pub name: String,
    pub match_all: bool,
    pub rules: Vec<SmartRule>,
    pub sort: String,
    pub limit: String,
    pub extra: ExtraMap,
    pub match_count: usize,
}

/// Tracks whether the compositor is still delivering `RedrawRequested` frames to an unfocused
/// open main window. After two consecutive playback ticks (>= 500 ms apart) with no presented
/// frame, requests arming `WAKE_ON_PRESENT` and pausing periodic ticks until a frame presents.
#[derive(Debug, Default)]
pub(crate) struct PresentWatchdog {
    suspended: bool,
    unpresented_ticks: u8,
    last_present_seq: u64,
    last_check_at: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WatchdogAction {
    None,
    ArmAndSuspend { expected_seq: u64 },
}

impl PresentWatchdog {
    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    pub fn reset(&mut self) {
        self.suspended = false;
        self.unpresented_ticks = 0;
        self.last_check_at = None;
    }

    pub fn on_unfocus(&mut self, seq: u64, now: Instant) {
        self.suspended = false;
        self.unpresented_ticks = 0;
        self.last_present_seq = seq;
        self.last_check_at = Some(now);
    }

    pub fn on_tick(&mut self, seq: u64, now: Instant) -> WatchdogAction {
        if self.suspended {
            return WatchdogAction::None;
        }
        if seq != self.last_present_seq {
            self.last_present_seq = seq;
            self.unpresented_ticks = 0;
            self.last_check_at = Some(now);
            return WatchdogAction::None;
        }
        if self
            .last_check_at
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500))
        {
            self.last_check_at = Some(now);
            self.unpresented_ticks = self.unpresented_ticks.saturating_add(1);
            if self.unpresented_ticks >= 2 {
                return WatchdogAction::ArmAndSuspend { expected_seq: seq };
            }
        }
        WatchdogAction::None
    }

    pub fn confirm_suspend(&mut self, observed_after_arm: u64, expected_seq: u64) -> bool {
        if observed_after_arm != expected_seq {
            self.last_present_seq = observed_after_arm;
            self.unpresented_ticks = 0;
            self.suspended = false;
            false
        } else {
            self.suspended = true;
            true
        }
    }

    pub fn on_presented(&mut self, seq: u64, now: Instant) {
        self.suspended = false;
        self.unpresented_ticks = 0;
        self.last_present_seq = seq;
        self.last_check_at = Some(now);
    }
}

/// `(smart id, library, collections, stats, day)` a smart playlist's row cache was built for.
/// Lists whose rules and sort never read play stats key stats on `0`, so recording a play does
/// not invalidate them.
pub type SmartCacheKey = (i64, u64, u64, u64, i64);

/// The rows of a smart playlist and whether every one of them is liked, built in one background
/// pass so the UI does not hash 100k ids again.
pub type SmartRowsResult = (Arc<[(u32, u32)]>, bool);

/// One row of a detail page's track list: a disc separator, or an index into the page's cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailItem {
    Disc(i32),
    Track(usize),
}

/// The track list shown by the current detail page, stored as `(album_index, track_index)` into
/// `App::albums` instead of cloned `Track` values. Rebuilt only when a version below changes, so
/// `App::view` never sorts/evaluates/clones a whole playlist per frame.
#[derive(Debug, Clone)]
pub struct DetailCache {
    pub ctx: DetailCtx,
    pub indices: Arc<[(u32, u32)]>,
    /// The artist page's five most played tracks, as album/track indices.
    pub popular: Arc<[(u32, u32)]>,
    /// The artist page's albums in `ArtistSummary::album_indices` order (card order).
    pub artist_albums: Arc<[u32]>,
    /// Rows the page reports (the artist page keeps all tracks playable but only lists popular).
    pub track_count: usize,
    pub all_liked: bool,
    pub multi_disc: bool,
    pub items: Arc<[DetailItem]>,
    /// Album chip (`FLAC / 24BIT / 96KHZ`), worked out once per cache build.
    pub quality: Option<String>,
    pub library_version: u64,
    pub collections_version: u64,
    pub stats_version: u64,
    /// Time bucket for smart playlists with relative-time rules.
    pub day_key: i64,
}

impl DetailCache {
    /// Whether a cached page can still be drawn. Album/Liked/Custom depend on the library and
    /// collections; `needs_stats` is set by the caller for Artist and for smart lists whose rules
    /// or sort read stats. Smart pages also expire per day (relative-time rules).
    pub fn is_valid(
        &self,
        ctx: &DetailCtx,
        library_version: u64,
        collections_version: u64,
        stats_version: u64,
        day_key: i64,
        needs_stats: bool,
    ) -> bool {
        if self.ctx != *ctx
            || self.library_version != library_version
            || self.collections_version != collections_version
        {
            return false;
        }
        if needs_stats && self.stats_version != stats_version {
            return false;
        }
        if matches!(ctx, DetailCtx::Playlist(PlaylistView::Smart(_))) && self.day_key != day_key {
            return false;
        }
        true
    }
}

/// Turns a page's disc numbers (in display order) into what `detail_page` draws. A disc header is
/// only inserted when the page has more than one disc.
pub fn build_detail_items(
    discs: impl IntoIterator<Item = i32>,
    multi_disc: bool,
) -> Vec<DetailItem> {
    let mut items = Vec::new();
    let mut last_disc = -1;
    for (i, disc) in discs.into_iter().enumerate() {
        if multi_disc && disc != last_disc {
            last_disc = disc;
            items.push(DetailItem::Disc(disc.max(1)));
        }
        items.push(DetailItem::Track(i));
    }
    items
}

#[cfg(test)]
mod detail_cache_tests {
    use super::*;

    fn ctx(kind: u8) -> DetailCtx {
        match kind {
            0 => DetailCtx::Album(AlbumKey {
                name: "A".to_owned(),
                artist: "B".to_owned(),
            }),
            1 => DetailCtx::Artist("b".to_owned()),
            2 => DetailCtx::Playlist(PlaylistView::Liked),
            3 => DetailCtx::Playlist(PlaylistView::Custom(7)),
            _ => DetailCtx::Playlist(PlaylistView::Smart(9)),
        }
    }

    fn cache(kind: u8) -> DetailCache {
        DetailCache {
            ctx: ctx(kind),
            indices: Arc::from(Vec::new()),
            popular: Arc::from(Vec::new()),
            artist_albums: Arc::from(Vec::new()),
            track_count: 0,
            all_liked: false,
            multi_disc: false,
            items: Arc::from(Vec::new()),
            quality: None,
            library_version: 1,
            collections_version: 2,
            stats_version: 3,
            day_key: 4,
        }
    }

    #[test]
    fn artist_needs_stats_but_not_day() {
        let c = cache(1);
        assert!(c.is_valid(&ctx(1), 1, 2, 3, 99, true));
        assert!(!c.is_valid(&ctx(1), 1, 2, 4, 4, true));
    }

    #[test]
    fn smart_without_stats_rules_stays_valid_when_stats_change() {
        let c = cache(4);
        assert!(c.is_valid(&ctx(4), 1, 2, 99, 4, false));
        assert!(!c.is_valid(&ctx(4), 1, 2, 3, 5, false));
    }

    #[test]
    fn items_insert_disc_headers_only_for_multi_disc() {
        assert_eq!(
            build_detail_items([1, 1, 2, 2], true),
            vec![
                DetailItem::Disc(1),
                DetailItem::Track(0),
                DetailItem::Track(1),
                DetailItem::Disc(2),
                DetailItem::Track(2),
                DetailItem::Track(3),
            ]
        );
        assert_eq!(
            build_detail_items([1, 1, 1], false),
            vec![
                DetailItem::Track(0),
                DetailItem::Track(1),
                DetailItem::Track(2)
            ]
        );
        assert_eq!(
            build_detail_items([0, 0], true),
            vec![
                DetailItem::Disc(1),
                DetailItem::Track(0),
                DetailItem::Track(1)
            ]
        );
    }
}

#[cfg(test)]
mod stats_picker_tests {
    use super::*;
    use azurose_core::listens::RecapPeriod;

    #[test]
    fn opens_on_the_shown_year() {
        let p = StatsPicker::open(
            StatsPickerKind::Month,
            RecapPeriod::Month {
                year: 2024,
                month: 3,
            },
            2026,
        );
        assert_eq!(p, StatsPicker::Month { year: 2024 });
        let p = StatsPicker::open(StatsPickerKind::Month, RecapPeriod::Lifetime, 2026);
        assert_eq!(p, StatsPicker::Month { year: 2026 });
        // With a whole year selected the month chip shows the current month, so the month
        // picker opens on the current year (and the year picker on the selected one).
        let p = StatsPicker::open(StatsPickerKind::Month, RecapPeriod::Year(2024), 2026);
        assert_eq!(p, StatsPicker::Month { year: 2026 });
        let month = RecapPeriod::Month {
            year: 2015,
            month: 6,
        };
        let p = StatsPicker::open(StatsPickerKind::Year, month, 2026);
        assert_eq!(p, StatsPicker::Year { last: 2026 });
    }

    #[test]
    fn year_pages_end_at_the_current_year() {
        let open = |y| StatsPicker::open(StatsPickerKind::Year, RecapPeriod::Year(y), 2026);
        assert_eq!(open(2026), StatsPicker::Year { last: 2026 });
        assert_eq!(open(2015), StatsPicker::Year { last: 2026 });
        assert_eq!(open(2014), StatsPicker::Year { last: 2014 });
    }
}
