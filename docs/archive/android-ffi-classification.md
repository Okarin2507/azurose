# Android FFI classification (WP6.1)

Status: written for WP6.1 (move Android Rust) on the P6 branch. It classifies the frozen Android
`azurose-ffi` surface against the target frb + uniffi split in `docs/FLUTTER_MIGRATION_PLAN.md` §3.1/§8.
The source is `legacy/android/rust/azurose-ffi` in the frozen Compose 1.0.1 subtree; Kotlin callers are
searched in `legacy/android/android/app/src/main/kotlin` only (the generated `uniffi/azurose_ffi` binding is not a caller).

## Counts

There are **83 `#[uniffi::export]` declarations**. An exported `impl` expands to every `pub fn` in that block,
so the generated Kotlin surface is **217 callables** (functions, constructors and methods). Classifying only the
83 declarations would hide mixed blocks (for example one exported `AzuroseEngine` impl contains both a Flutter
settings setter and the parked YTM setter), so the rows below classify callables.

| Target | Callables | Share |
|---|---:|---:|
| frb (`azurose-bridge` Dart API) | 94 | 43% |
| uniffi (`azurose-bridge` Kotlin/Swift API) | 37 | 17% |
| delete (superseded) | 86 | 40% |
| **Total** | **217** | **100%** |

Three of the frb rows also need a uniffi twin for the Media3 service (browse tree and settings read); the
two foreign trait declarations are listed separately below. Neither changes the 217 callable total.

| Module | Export declarations | Callables | frb | uniffi | delete |
|---|---:|---:|---:|---:|---:|
| `appearance_api.rs` | 14 | 15 | 10 | 0 | 5 |
| `artist_api.rs` | 2 | 3 | 3 | 0 | 0 |
| `artwork_api.rs` | 2 | 3 | 3 | 0 | 0 |
| `audio_fx.rs` | 7 | 7 | 4 | 0 | 3 |
| `backup_api.rs` | 1 | 8 | 8 | 0 | 0 |
| `collections_api.rs` | 5 | 24 | 24 | 0 | 0 |
| `dsd_api.rs` | 2 | 5 | 0 | 5 | 0 |
| `lib.rs` | 1 | 1 | 0 | 0 | 1 |
| `listens_api.rs` | 1 | 12 | 10 | 0 | 2 |
| `lyrics_api.rs` | 2 | 6 | 6 | 0 | 0 |
| `player.rs` | 1 | 30 | 0 | 0 | 30 |
| `playlist_import_api.rs` | 5 | 5 | 0 | 0 | 5 |
| `replay_gain_api.rs` | 2 | 9 | 0 | 8 | 1 |
| `tags_api.rs` | 1 | 1 | 1 | 0 | 0 |
| `usb_audio.rs` | 2 | 24 | 0 | 24 | 0 |
| `ytm_api.rs` | 32 | 36 | 0 | 0 | 36 |
| `mod.rs` | 3 | 28 | 25 | 0 | 3 |

### Foreign traits (declarations, not callables)

The 83 declarations include two `#[uniffi::export(with_foreign)]` traits. Their methods are implemented by
Kotlin, so they are not counted in the 217 exported callables above.

| Declaration | Signature | Kotlin implementer | Target | Reason |
|---|---|---|---|---|
| `ScanProgressListener` | `fn on_progress(&self, event: ScanProgressEvent)` | data/library/LibraryScanner.kt | delete: engine `Library::ScanProgress` events replace it | Progress is an engine event to Dart, not a Rust→Kotlin callback. |
| `UriOpener` | `fn open_fd(&self, uri: String) -> Option<i32>` | data/library/SafSource.kt | uniffi: foreign trait (WP6.4) | Plan §8 names `UriOpener`; the Rust scanner opens SAF descriptors through Kotlin. |

## How to read the target column

- **frb** — Dart-facing (`app/lib`). "existing" names a function that already exists in `crates/azurose-bridge/src/api/`;
  "new" means the function still has to be added by the owning P5/P6 feature WP. The destination file follows the
  §3.8 vertical slice map.
- **uniffi** — Kotlin/Swift-facing service and backend code. It is exported from the same `libazurose` in WP6.2;
  nothing service-facing goes through Dart (§3.1).
- **delete** — the export disappears. Its behaviour either moves into `azurose-core`/`azurose-engine` or is
  replaced by a command/event, so no FFI wrapper is needed.
- Kotlin caller paths are relative to `legacy/android/android/app/src/main/kotlin/dev/okarin/azurose/`. `—` means
  no caller was found by name (a name search cannot see reflection; none is used here). Generic names such as
  `new`, `state` and `parse` were checked by hand so the row lists the real construction/call sites.

## Callables by module

### Appearance and artist pictures (`appearance_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `material_scheme_of` | `fn material_scheme_of(accent: u32, vivid: bool, dark: bool) -> MaterialSchemeInfo` | ui/theme/ThemeResolver.kt | frb: existing `api::theme::material_scheme_roles` | Theme roles already cross as a map; reuse the theme DTO. |
| `artist_picture_state` | `fn artist_picture_state(key: String) -> ArtistPictureState` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | Artist pictures live in core `artist_images`; the Flutter library feature reads them. |
| `artist_picture_states` | `fn artist_picture_states(keys: Vec<String>) -> Vec<ArtistPictureState>` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | Artist pictures live in core `artist_images`; the Flutter library feature reads them. |
| `artist_picture_path` | `fn artist_picture_path(key: String) -> Option<String>` | — | frb: new `api/library.rs` | Artist pictures live in core `artist_images`; the Flutter library feature reads them. |
| `save_artist_picture` | `fn save_artist_picture(key: String, bytes: Vec<u8>) -> Result<String, EngineError>` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | UI-driven artist-art edits go through core `artist_images` (library feature). |
| `save_custom_artist_picture` | `fn save_custom_artist_picture( key: String, bytes: Vec<u8>, ) -> Result<SavedCustomArtistPicture, EngineError>` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | UI-driven artist-art edits go through core `artist_images` (library feature). |
| `remove_custom_artist_picture` | `fn remove_custom_artist_picture(key: String) -> Result<bool, EngineError>` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | UI-driven artist-art edits go through core `artist_images` (library feature). |
| `clear_artist_pictures` | `fn clear_artist_pictures() -> Result<u32, EngineError>` | online/artwork/ArtistPictureManager.kt | frb: new `api/library.rs` | UI-driven artist-art edits go through core `artist_images` (library feature). |
| `artist_picture_recent_misses` | `fn artist_picture_recent_misses(keys: Vec<String>) -> Vec<String>` | online/artwork/ArtistPictureManager.kt | delete: superseded by `azurose-online` (WP6.6) | Lookup/miss bookkeeping moves into Rust; the UI no longer records misses or owns the key. |
| `record_artist_picture_miss` | `fn record_artist_picture_miss(key: String)` | — | delete: superseded by `azurose-online` (WP6.6) | Lookup/miss bookkeeping moves into Rust; the UI no longer records misses or owns the key. |
| `record_artist_picture_misses` | `fn record_artist_picture_misses(keys: Vec<String>)` | online/artwork/ArtistPictureManager.kt | delete: superseded by `azurose-online` (WP6.6) | Lookup/miss bookkeeping moves into Rust; the UI no longer records misses or owns the key. |
| `clear_artist_picture_misses` | `fn clear_artist_picture_misses()` | online/artwork/ArtistPictureManager.kt | delete: superseded by `azurose-online` (WP6.6) | Lookup/miss bookkeeping moves into Rust; the UI no longer records misses or owns the key. |
| `fanart_project_key` | `fn fanart_project_key() -> String` | feature/library/LibraryViewModel.kt | delete: superseded by `azurose-online` (WP6.6) | Lookup/miss bookkeeping moves into Rust; the UI no longer records misses or owns the key. |
| `AzuroseEngine::set_color_scheme` | `fn set_color_scheme(&self, scheme: String)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The value is a `SettingsDto` field, so the typed settings save covers it. |
| `AzuroseEngine::set_artist_picture_settings` | `fn set_artist_picture_settings(&self, input: ArtistPictureSettingsInput)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The value is a `SettingsDto` field, so the typed settings save covers it. |

### Artists (`artist_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `split_artists` | `fn split_artists(raw: String) -> Vec<String>` | online/LookupNormalize.kt<br>online/artwork/ArtistPictureLookup.kt | frb: new `api/library.rs` | Small artist-detail helper the Flutter library feature needs. |
| `AzuroseEngine::get_artist_track_ids` | `fn get_artist_track_ids(&self, name: String) -> Result<Vec<String>, EngineError>` | feature/library/ArtistDetailScreen.kt<br>feature/library/LibraryViewModel.kt | frb: existing `api::library::tracks_page` (Artist scope) | The artist page reads the same paged track list; no uniffi object needed. |
| `AzuroseEngine::resolve_artist_for_track` | `fn resolve_artist_for_track(&self, track_id: String) -> Option<ArtistLinkInfo>` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/NowPlayingScreen.kt<br>feature/stats/StatsScreen.kt<br>ui/components/TrackActionSheet.kt | frb: new `api/library.rs` | Small artist-detail helper the Flutter library feature needs. |

### Artwork (`artwork_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `blurred_cover` | `fn blurred_cover(path: String) -> Option<String>` | feature/nowplaying/PlayerBackdrop.kt | frb: new `api/library.rs` | Cover/backdrop work the Flutter UI triggers; Rust already owns the image path. |
| `AzuroseEngine::apply_album_cover` | `fn apply_album_cover( &self, album_key: String, image_path: String, ) -> Result<Option<String>, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/library/LibraryViewModel.kt | frb: new `api/library.rs` | Cover/backdrop work the Flutter UI triggers; Rust already owns the image path. |
| `AzuroseEngine::clear_album_covers` | `fn clear_album_covers(&self, keys: Vec<String>) -> Result<(), EngineError>` | data/library/TagFileWriter.kt | frb: new `api/library.rs` | Cover/backdrop work the Flutter UI triggers; Rust already owns the image path. |

### Audio effects (PEQ, crossfade, ReplayGain) (`audio_fx.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `peq_parse_apo` | `fn peq_parse_apo(text: String) -> Result<PeqApoImportDto, EngineError>` | feature/settings/EqualizerPanel.kt | frb: new `api/peq.rs` | PEQ parse/format/preamp helpers used by the equalizer editor. |
| `peq_format_apo` | `fn peq_format_apo(preamp_db: f64, bands: Vec<PeqBandDto>) -> String` | — | frb: new `api/peq.rs` | PEQ parse/format/preamp helpers used by the equalizer editor. |
| `peq_effective_preamp_db` | `fn peq_effective_preamp_db(preamp_db: f64, auto_preamp: bool, bands: Vec<PeqBandDto>) -> f64` | feature/settings/EqualizerPanel.kt<br>playback/PlaybackCoordinator.kt | frb: new `api/peq.rs` | PEQ parse/format/preamp helpers used by the equalizer editor. |
| `peq_response_curve` | `fn peq_response_curve( preamp_db: f64, auto_preamp: bool, bands: Vec<PeqBandDto>, points: u32, ) -> Vec<f64>` | feature/settings/EqualizerPanel.kt | frb: existing `api::peq::response_curve` | The equalizer screen already draws precomputed points from this function. |
| `crossfade_gains` | `fn crossfade_gains(t: f64) -> CrossfadeGains` | playback/PlaybackCoordinator.kt | delete: superseded by the engine (WP6.3) | Crossfade gains and ReplayGain are applied by the engine/backend, not Kotlin. |
| `replay_gain_factor` | `fn replay_gain_factor(mode: String, track: TrackInfo) -> f32` | playback/PlaybackCoordinator.kt | delete: superseded by the engine (WP6.3) | Crossfade gains and ReplayGain are applied by the engine/backend, not Kotlin. |
| `replay_gain_db` | `fn replay_gain_db(mode: String, track: TrackInfo) -> f32` | playback/PlaybackCoordinator.kt | delete: superseded by the engine (WP6.3) | Crossfade gains and ReplayGain are applied by the engine/backend, not Kotlin. |

### Backup (`backup_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `AzuroseEngine::export_backup` | `fn export_backup(&self) -> Result<BackupBundleDto, EngineError>` | feature/library/LibraryViewModel.kt<br>feature/playlists/BackupSheet.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::export_playlist_backup` | `fn export_playlist_backup(&self, playlist_id: i64) -> Result<BackupBundleDto, EngineError>` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::export_favorites_m3u8` | `fn export_favorites_m3u8(&self) -> Result<ExportedM3uDto, EngineError>` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::export_playlist_m3u8` | `fn export_playlist_m3u8(&self, playlist_id: i64) -> Result<ExportedM3uDto, EngineError>` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::export_smart_playlist_m3u8` | `fn export_smart_playlist_m3u8(&self, smart_id: i64) -> Result<ExportedM3uDto, EngineError>` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::import_m3u_playlist` | `fn import_m3u_playlist( &self, content: String, filename_hint: Option<String>, source_root: Option<String>, ) -> Result<M3uImportReportDto, EngineError>` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::inspect_backup_bundle` | `fn inspect_backup_bundle( &self, bundle: BackupBundleDto, ) -> Result<BackupPreviewDto, EngineError>` | feature/library/LibraryViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |
| `AzuroseEngine::import_backup` | `fn import_backup( &self, bundle: BackupBundleDto, replace: bool, source_root: Option<String>, ) -> Result<BackupImportReportDto, EngineError>` | feature/library/LibraryViewModel.kt<br>feature/playlists/BackupSheet.kt<br>feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Backup and M3U/ZIP transfer belong to the playlists slice; the engine already exposes `Export/ImportPlaylistM3u8` and `Export/ImportCollectionsZip` commands (`protocol/command/playlists.rs`). |

### Collections and playlists (`collections_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `cover_palette` | `fn cover_palette(path: String) -> PaletteInfo` | feature/library/LibraryViewModel.kt | frb: new `api/theme.rs` | Accent plus glow pair; `theme.rs` already exposes the cover seed. |
| `smart_fields` | `fn smart_fields() -> Vec<SmartFieldInfo>` | feature/playlists/SmartPlaylistEditorScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `library_sorts` | `fn library_sorts() -> Vec<SortOption>` | feature/library/LibraryScreen.kt | frb: new `api/library.rs` | Static sort-picker metadata; no engine round trip. |
| `smart_sorts` | `fn smart_sorts() -> Vec<SortOption>` | feature/playlists/SmartPlaylistEditorScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::set_liked` | `fn set_liked(&self, track_id: String, liked: bool)` | feature/nowplaying/MiniBar.kt<br>feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::set_tracks_liked` | `fn set_tracks_liked( &self, track_ids: Vec<String>, liked: bool, ) -> Result<Vec<String>, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::reorder_liked_track` | `fn reorder_liked_track(&self, from_index: u32, to_index: u32)` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::create_playlist` | `fn create_playlist(&self, name: String) -> PlaylistInfo` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistsScreen.kt<br>ui/components/TrackActionSheet.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::create_playlist_with_tracks` | `fn create_playlist_with_tracks( &self, name: String, track_ids: Vec<String>, ) -> Result<PlaylistInfo, EngineError>` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::rename_playlist` | `fn rename_playlist(&self, id: i64, name: String) -> Result<(), EngineError>` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::delete_playlist` | `fn delete_playlist(&self, id: i64)` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::add_to_playlist` | `fn add_to_playlist(&self, id: i64, track_ids: Vec<String>) -> u32` | feature/playlists/CollectionsViewModel.kt<br>ui/components/TrackActionSheet.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::remove_from_playlist` | `fn remove_from_playlist(&self, id: i64, track_id: String)` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::reorder_playlist_track` | `fn reorder_playlist_track(&self, id: i64, from_index: u32, to_index: u32)` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::set_playlist_cover` | `fn set_playlist_cover( &self, id: i64, image_path: Option<String>, ) -> Result<Option<String>, EngineError>` | feature/playlists/CollectionsViewModel.kt<br>feature/playlists/PlaylistDetailScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::save_smart_playlist` | `fn save_smart_playlist(&self, playlist: SmartPlaylistInfo) -> i64` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::delete_smart_playlist` | `fn delete_smart_playlist(&self, id: i64)` | feature/playlists/CollectionsViewModel.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::smart_preview` | `fn smart_preview(&self, playlist: SmartPlaylistInfo) -> Result<SmartPreview, EngineError>` | feature/playlists/SmartPlaylistEditorScreen.kt | frb: new `api/playlists.rs` | Playlist/liked/smart edit the Flutter playlists feature performs through engine commands. |
| `AzuroseEngine::smart_playlist_tracks` | `fn smart_playlist_tracks(&self, id: i64) -> Result<Vec<TrackInfo>, EngineError>` | feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt | frb: existing `api::library::tracks_page` (SmartPlaylist scope) | The smart-playlist page uses the same paged track query. |
| `AzuroseEngine::set_library_sort` | `fn set_library_sort(&self, sort: String)` | feature/library/LibraryViewModel.kt | frb: existing `api::settings::save_settings` | The value is a `SettingsDto` field. |
| `AzuroseEngine::set_library_view` | `fn set_library_view(&self, view: String)` | feature/library/LibraryViewModel.kt | frb: existing `api::settings::save_settings` | The value is a `SettingsDto` field. |
| `AzuroseEngine::set_accent_from_cover` | `fn set_accent_from_cover(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The value is a `SettingsDto` field. |
| `AzuroseEngine::set_use_media_store` | `fn set_use_media_store(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: new `api/settings.rs` | Android-only `extra` key (`AndroidUseMediaStore`), absent from the desktop DTO. |
| `AzuroseEngine::set_crossfade_seconds` | `fn set_crossfade_seconds(&self, seconds: i32)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Engine-owned field; needs `Audio::SetCrossfadeSeconds`, not a full settings save. |

### DSD decoding (`dsd_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `DsdPcmDecoder::new` | `fn new( dsd_rate: u32, channels: u16, out_rate: u32, gain_db: f32, ) -> Result<Self, DsdDecodeError>` | playback/dsd/DsdPcmDecoder.kt (as RustDsdPcmDecoder) | uniffi: new `api/dsd.rs` (WP6.2) | The Media3 renderer needs the DSD→PCM decoder on the service side. |
| `DsdPcmDecoder::process` | `fn process(&self, input: Vec<u8>) -> Vec<u8>` | playback/dsd/DsdPcmDecoder.kt | uniffi: new `api/dsd.rs` (WP6.2) | The Media3 renderer needs the DSD→PCM decoder on the service side. |
| `DsdPcmDecoder::reset` | `fn reset(&self)` | playback/dsd/DsdPcmDecoder.kt | uniffi: new `api/dsd.rs` (WP6.2) | The Media3 renderer needs the DSD→PCM decoder on the service side. |
| `DsdPcmDecoder::latency_us` | `fn latency_us(&self) -> u64` | playback/dsd/DsdPcmDecoder.kt | uniffi: new `api/dsd.rs` (WP6.2) | The Media3 renderer needs the DSD→PCM decoder on the service side. |
| `dsd_pcm_rate` | `fn dsd_pcm_rate(dsd_rate: u32, max_rate: u32, accepted_rates: Vec<u32>) -> u32` | playback/usb/UsbDsdRouting.kt | uniffi: new `api/dsd.rs` (WP6.2) | The Media3 renderer needs the DSD→PCM decoder on the service side. |

### Crate root (`lib.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `core_version` | `fn core_version() -> String` | — | delete: no Rust version surface | The app version comes from `pubspec.yaml`/package_info; no caller exists. |

### Listening history and stats (`listens_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `AzuroseEngine::listens_info` | `fn listens_info(&self) -> ListensInfoDto` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::listens_recap` | `fn listens_recap(&self, period: RecapPeriodDto) -> Result<RecapSummaryDto, EngineError>` | feature/stats/StatsViewModel.kt | frb: existing `api::stats::recap` | The recap read already exists and is capped. |
| `AzuroseEngine::listens_import` | `fn listens_import( &self, files: Vec<ListenImportFile>, ) -> Result<ListenImportReportDto, EngineError>` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::listens_export` | `fn listens_export(&self, path: String, csv: bool) -> Result<u32, EngineError>` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::listens_clear` | `fn listens_clear(&self, source: Option<ListenSourceDto>) -> Result<(), EngineError>` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::listens_recap_due` | `fn listens_recap_due(&self) -> Option<RecapPeriodDto>` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::listens_mark_recap_seen` | `fn listens_mark_recap_seen(&self, period: RecapPeriodDto) -> bool` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |
| `AzuroseEngine::set_listening_stats` | `fn set_listening_stats(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | Both are `SettingsDto` fields. |
| `AzuroseEngine::set_recap_popups` | `fn set_recap_popups(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | Both are `SettingsDto` fields. |
| `AzuroseEngine::listens_flush` | `fn listens_flush(&self, timeout_ms: u32) -> bool` | playback/PlaybackCoordinator.kt | delete: engine listen writer owns it | The engine flushes listens on shutdown; no host-side flush call. |
| `AzuroseEngine::recap_period_label` | `fn recap_period_label(&self, period: RecapPeriodDto) -> String` | — | delete: Dart ARB labels | UI labels live in ARB strings; no Rust string surface is needed. |
| `AzuroseEngine::listens_today` | `fn listens_today(&self) -> Vec<i32>` | feature/stats/StatsViewModel.kt | frb: new `api/stats.rs` | Stats/recap import, export, clear and calendar reads for the Flutter stats feature. |

### Lyrics (`lyrics_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `parse_lyrics_text` | `fn parse_lyrics_text(text: String, source: String) -> Option<LyricsInfo>` | feature/nowplaying/LyricsPanel.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |
| `AzuroseEngine::cached_lyrics` | `fn cached_lyrics(&self, track_id: String) -> Option<LyricsInfo>` | feature/nowplaying/LyricsPanel.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |
| `AzuroseEngine::lyrics` | `fn lyrics( &self, track_id: String, opener: Option<Arc<dyn UriOpener>>, ) -> Result<Option<LyricsInfo>, EngineError>` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/LyricsPanel.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |
| `AzuroseEngine::save_track_lyrics` | `fn save_track_lyrics( &self, track_id: String, text: String, ) -> Result<Option<LyricsInfo>, EngineError>` | feature/library/LibraryViewModel.kt<br>ui/components/OnlinePickers.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |
| `AzuroseEngine::clear_cached_lyrics` | `fn clear_cached_lyrics(&self, track_id: String)` | feature/nowplaying/LyricsPanel.kt<br>feature/tageditor/TagEditorViewModel.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |
| `AzuroseEngine::raw_lyrics` | `fn raw_lyrics( &self, track_id: String, opener: Option<Arc<dyn UriOpener>>, ) -> Result<Option<String>, EngineError>` | feature/tageditor/TagEditorViewModel.kt | frb: new `api/player.rs` | The player feature renders/edits lyrics; paths and text are bounded. |

### Player queue and tracking (`player.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `PlayerEngine::new` | `fn new(library: Arc<AzuroseEngine>) -> Arc<Self>` | app/AzuroseApp.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::state` | `fn state(&self) -> Result<PlayerState, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_album` | `fn play_album( &self, key: String, start_index: Option<u32>, ) -> Result<PlayerState, EngineError>` | feature/library/AlbumDetailScreen.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_album_shuffled` | `fn play_album_shuffled(&self, key: String) -> Result<PlayerState, EngineError>` | feature/library/AlbumDetailScreen.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_tracks` | `fn play_tracks( &self, ids: Vec<String>, start_index: Option<u32>, ) -> Result<PlayerState, EngineError>` | feature/library/ArtistDetailScreen.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt<br>feature/search/SearchScreen.kt<br>+3 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_tracks_shuffled` | `fn play_tracks_shuffled(&self, ids: Vec<String>) -> Result<PlayerState, EngineError>` | feature/library/ArtistDetailScreen.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt<br>playback/AzuroseMediaService.kt<br>+1 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_next` | `fn play_next(&self, ids: Vec<String>) -> Result<QueueEditResult, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt<br>playback/AzuroseMediaService.kt<br>+2 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::enqueue` | `fn enqueue(&self, ids: Vec<String>) -> Result<QueueEditResult, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>feature/playlists/PlaylistsScreen.kt<br>playback/AzuroseMediaService.kt<br>+2 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::remove_at` | `fn remove_at(&self, index: u32) -> Result<PlayerState, EngineError>` | app/Navigation.kt<br>feature/nowplaying/QueuePanel.kt<br>feature/playlists/PlaylistDetailScreen.kt<br>playback/AzuroseMediaService.kt<br>+1 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::clear_queue` | `fn clear_queue(&self) -> Result<PlayerState, EngineError>` | feature/nowplaying/QueuePanel.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::queue_page` | `fn queue_page(&self, offset: u32, limit: u32) -> Result<Vec<TrackInfo>, EngineError>` | feature/nowplaying/QueuePanel.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::step_next` | `fn step_next(&self, from_eof: bool) -> Result<PlayerState, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::step_prev` | `fn step_prev(&self) -> Result<PlayerState, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::jump_to` | `fn jump_to(&self, index: u32) -> Result<PlayerState, EngineError>` | feature/nowplaying/QueuePanel.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::on_player_advanced` | `fn on_player_advanced(&self, file_path: String) -> Result<AdvanceResult, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::move_item` | `fn move_item(&self, from: u32, to: u32) -> Result<PlayerState, EngineError>` | feature/nowplaying/QueuePanel.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::set_crossfade` | `fn set_crossfade( &self, seconds: i32, direct_output: bool, ) -> Result<PlayerState, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::toggle_shuffle` | `fn toggle_shuffle(&self) -> Result<PlayerState, EngineError>` | feature/nowplaying/NowPlayingScreen.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::set_shuffle` | `fn set_shuffle(&self, enabled: bool) -> Result<PlayerState, EngineError>` | playback/AzurosePlayer.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::set_repeat` | `fn set_repeat(&self, repeat: i32) -> Result<PlayerState, EngineError>` | playback/AzurosePlayer.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::cycle_repeat` | `fn cycle_repeat(&self) -> Result<PlayerState, EngineError>` | feature/nowplaying/NowPlayingScreen.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::play_ytm` | `fn play_ytm( &self, tracks: Vec<YtmTrackInfo>, start_index: Option<u32>, ) -> Result<PlayerState, EngineError>` | feature/ytm/YtmComponents.kt<br>feature/ytm/YtmDetailScreens.kt<br>feature/ytm/YtmScreen.kt<br>playback/AzuroseMediaService.kt<br>+1 more | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::enqueue_ytm` | `fn enqueue_ytm( &self, tracks: Vec<YtmTrackInfo>, at_front: bool, ) -> Result<QueueEditResult, EngineError>` | feature/ytm/YtmComponents.kt<br>feature/ytm/YtmDetailScreens.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::append_ytm_radio` | `fn append_ytm_radio( &self, tracks: Vec<YtmTrackInfo>, ) -> Result<QueueEditResult, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::remove_ytm_tracks` | `fn remove_ytm_tracks(&self) -> Result<PlayerState, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::note_track_started` | `fn note_track_started(&self) -> Result<(), EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::finish_listen` | `fn finish_listen(&self) -> Result<(), EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::on_position` | `fn on_position( &self, position_s: f64, duration_s: f64, is_playing: bool, ) -> Result<bool, EngineError>` | playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::save_session` | `fn save_session(&self, position_s: f64) -> Result<(), EngineError>` | playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |
| `PlayerEngine::restore_session` | `fn restore_session(&self) -> Result<Option<RestoredSession>, EngineError>` | playback/AzuroseMediaService.kt | delete: superseded by engine `Command`/`Event` (WP6.2/WP6.3) | The queue, tracking and session move into the engine; MediaSession calls the engine directly. |

### Remote playlist import (`playlist_import_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `parse_remote_playlist_url` | `fn parse_remote_playlist_url(url: String) -> Result<RemotePlaylistRefDto, EngineError>` | online/playlist/RemotePlaylistImport.kt | delete: superseded by `azurose-online` (WP6.6) | Superseded by `azurose-online`; the shared import command from WP5.16c GAP-B4 is what Android reuses. |
| `parse_spotify_embed_html` | `fn parse_spotify_embed_html(html: String) -> Result<RemotePlaylistDto, EngineError>` | online/playlist/RemotePlaylistImport.kt | delete: superseded by `azurose-online` (WP6.6) | Superseded by `azurose-online`; the shared import command from WP5.16c GAP-B4 is what Android reuses. |
| `parse_ytm_browse_json` | `fn parse_ytm_browse_json(body: String) -> Result<RemotePlaylistPageDto, EngineError>` | online/playlist/RemotePlaylistImport.kt | delete: superseded by `azurose-online` (WP6.6) | Superseded by `azurose-online`; the shared import command from WP5.16c GAP-B4 is what Android reuses. |
| `parse_yt_web_browse_json` | `fn parse_yt_web_browse_json(body: String) -> Result<RemotePlaylistPageDto, EngineError>` | online/playlist/RemotePlaylistImport.kt | delete: superseded by `azurose-online` (WP6.6) | Superseded by `azurose-online`; the shared import command from WP5.16c GAP-B4 is what Android reuses. |
| `AzuroseEngine::match_remote_tracks` | `fn match_remote_tracks( &self, remote: Vec<RemoteTrackDto>, ) -> Result<RemoteMatchReportDto, EngineError>` | online/playlist/RemotePlaylistImport.kt | delete: superseded by `azurose-online` (WP6.6) | Superseded by `azurose-online`; the shared import command from WP5.16c GAP-B4 is what Android reuses. |

### ReplayGain scanning (`replay_gain_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `R128BatchScanner::new` | `fn new() -> Self` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::begin_track` | `fn begin_track(&self, track_id: String, sample_rate: u32, channels: u8)` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::feed_s16le` | `fn feed_s16le(&self, pcm: Vec<u8>)` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::feed_s24le` | `fn feed_s24le(&self, pcm: Vec<u8>)` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::feed_s32le` | `fn feed_s32le(&self, pcm: Vec<u8>)` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::feed_f32le` | `fn feed_f32le(&self, pcm: Vec<u8>)` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::finish_track` | `fn finish_track(&self) -> Option<R128TrackSummaryDto>` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `R128BatchScanner::finish_album` | `fn finish_album(&self) -> R128AlbumSummaryDto` | data/library/ReplayGainScanner.kt | uniffi: new `api/replaygain.rs` (WP6.2) | ADR 0003 R1: Symphonia has no Opus decoder, so Android keeps its MediaCodec PCM path and feeds the Rust R128 analyzer from the service; this is not a delete. |
| `AzuroseEngine::apply_replay_gain_results` | `fn apply_replay_gain_results( &self, entries: Vec<ReplayGainUpdateDto>, ) -> Result<u32, EngineError>` | data/library/ReplayGainScanner.kt | delete: engine applies the results (WP6.4) | The engine writes the R128 results into its own scan; no separate Kotlin apply call remains. |

### Tag editor (`tags_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `edit_tags_in_file` | `fn edit_tags_in_file(path: String, edit: TagEditInfo) -> Result<(), EngineError>` | data/library/TagFileWriter.kt | frb: new `api/tags.rs` | The tag editor is a Flutter screen; the engine owns the write. |

### USB audio driver (`usb_audio.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `usb_inspect_interfaces` | `fn usb_inspect_interfaces( raw_descriptors: Vec<u8>, preferred_config: Option<u8>, ) -> Result<Vec<u8>, UsbDriverError>` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::open` | `fn open( fd: i32, raw_descriptors: Vec<u8>, preferred_config: Option<u8>, ) -> Result<Self, UsbDriverError>` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::capabilities` | `fn capabilities(&self) -> UsbCapabilitiesDto` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::supports_sample_rate` | `fn supports_sample_rate(&self, sample_rate: u32) -> bool` | playback/usb/UsbDacController.kt<br>playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::supports_dsd` | `fn supports_dsd(&self, dsd_rate: u32, channels: u8, transport: UsbDsdTransport) -> bool` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::set_warmup_ms` | `fn set_warmup_ms(&self, pcm_ms: u32)` | playback/PlaybackCoordinator.kt<br>playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::configure` | `fn configure( &self, sample_rate: u32, channels: u8, pcm_encoding: UsbPcmEncoding, source_bits: u8, ) -> Result<UsbStreamSpecDto, UsbDriverError>` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::configure_dsd` | `fn configure_dsd( &self, dsd_rate: u32, channels: u8, transport: UsbDsdTransport, ) -> Result<UsbStreamSpecDto, UsbDriverError>` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::start` | `fn start(&self) -> Result<(), UsbDriverError>` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::pause` | `fn pause(&self)` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::flush` | `fn flush(&self)` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::write_pcm` | `fn write_pcm(&self, pcm: Vec<u8>) -> Result<u32, UsbDriverError>` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::mark_end_of_stream` | `fn mark_end_of_stream(&self)` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::is_drained` | `fn is_drained(&self) -> bool` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::has_pending_data` | `fn has_pending_data(&self) -> bool` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::played_position_us` | `fn played_position_us(&self) -> u64` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::buffer_duration_us` | `fn buffer_duration_us(&self) -> u64` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::is_disconnected` | `fn is_disconnected(&self) -> bool` | playback/usb/UsbDacController.kt<br>playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::stream_health` | `fn stream_health(&self) -> Option<UsbStreamHealthDto>` | playback/usb/UsbDirectAudioSink.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::hardware_volume` | `fn hardware_volume(&self) -> Option<UsbHardwareVolumeDto>` | — | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::set_hardware_volume` | `fn set_hardware_volume( &self, normalized: f32, ) -> Result<Option<UsbHardwareVolumeDto>, UsbDriverError>` | playback/PlaybackCoordinator.kt<br>playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::set_replay_gain_db` | `fn set_replay_gain_db( &self, gain_db: f32, ) -> Result<Option<UsbHardwareVolumeDto>, UsbDriverError>` | playback/PlaybackCoordinator.kt<br>playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::shutdown` | `fn shutdown(&self)` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |
| `UsbAudioDriver::reconnect_kernel_drivers` | `fn reconnect_kernel_drivers(&self)` | playback/usb/UsbDacController.kt | uniffi: new `api/usb.rs` (WP6.2) | Kotlin MediaService/UsbDacController and the USB backend call the Rust driver directly, never through Dart. |

### YouTube Music (parked) (`ytm_api.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `ytm_parse_feed` | `fn ytm_parse_feed(json_text: String) -> Result<YtmFeedInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_search` | `fn ytm_parse_search( json_text: String, filter: YtmSearchFilterInfo, ) -> Result<YtmSearchResultsInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_search_params` | `fn ytm_search_params(filter: YtmSearchFilterInfo) -> String` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_collection` | `fn ytm_parse_collection( browse_id: String, json_text: String, ) -> Result<YtmCollectionInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_collection_browse_id` | `fn ytm_collection_browse_id(raw: String) -> String` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_artist` | `fn ytm_parse_artist( browse_id: String, json_text: String, ) -> Result<YtmArtistInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_next` | `fn ytm_parse_next(json_text: String) -> Result<YtmRadioInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_library_playlists` | `fn ytm_parse_library_playlists( json_text: String, ) -> Result<Vec<YtmPlaylistCardInfo>, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_liked_songs` | `fn ytm_parse_liked_songs(json_text: String) -> Result<YtmTrackPageInfo, YtmFfiError>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_timed_lyrics_doc` | `fn ytm_timed_lyrics_doc(json_text: String) -> Option<LyricsInfo>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_plain_lyrics_doc` | `fn ytm_plain_lyrics_doc(json_text: String) -> Option<LyricsInfo>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_visitor_id` | `fn ytm_visitor_id(json_text: String, header_visitor: Option<String>) -> Option<String>` | online/ytm/InnertubeClient.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_is_auth_expired` | `fn ytm_is_auth_expired(body: String) -> bool` | online/ytm/InnertubeClient.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_is_valid_video_id` | `fn ytm_is_valid_video_id(video_id: String) -> bool` | — | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_parse_url` | `fn ytm_parse_url(raw: String) -> Option<YtmUrlInfo>` | — | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `YtmCookiesInfo::parse` | `fn parse(raw: String) -> Result<Self, YtmFfiError>` | online/ytm/YtmAuthStore.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `YtmCookiesInfo::cookie_header` | `fn cookie_header(&self) -> String` | online/ytm/YtmAuthStore.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `YtmCookiesInfo::sapisid` | `fn sapisid(&self) -> String` | online/ytm/YtmAuthStore.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `YtmCookiesInfo::cookie_count` | `fn cookie_count(&self) -> u32` | online/ytm/YtmAuthStore.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `YtmCookiesInfo::expires_at` | `fn expires_at(&self) -> Option<u64>` | online/ytm/YtmAuthStore.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_authorization` | `fn ytm_authorization(sapisid: String, unix_secs: u64) -> String` | online/ytm/InnertubeClient.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_analyze_player` | `fn ytm_analyze_player( json_text: String, video_id: String, quality: String, allow_cipher: bool, ) -> YtmPlayerInfo` | online/ytm/YtmStreamResolver.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_pick_video` | `fn ytm_pick_video( json_text: String, max_height: u32, allow_cipher: bool, ) -> Option<YtmVideoChoiceInfo>` | online/ytm/YtmStreamResolver.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_stream_cache_until` | `fn ytm_stream_cache_until(url: String, now_unix: u64) -> u64` | online/ytm/YtmStreamResolver.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_bootstrap` | `fn ytm_solver_bootstrap() -> String` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_player_id` | `fn ytm_solver_player_id(base_js: String) -> String` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_install_program` | `fn ytm_solver_install_program( base_js: String, player_id: String, ) -> Result<String, YtmFfiError>` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_program` | `fn ytm_solver_program(player_id: String, cipher: YtmCipherInfo) -> Result<String, YtmFfiError>` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_cache_miss` | `fn ytm_solver_cache_miss() -> String` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_cipher_needs_solving` | `fn ytm_cipher_needs_solving(cipher: YtmCipherInfo) -> bool` | — | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_solver_apply` | `fn ytm_solver_apply(cipher: YtmCipherInfo, output: String) -> Result<String, YtmFfiError>` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_player_js_url` | `fn ytm_player_js_url(watch_html: String) -> Option<String>` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_signature_timestamp` | `fn ytm_signature_timestamp(base_js: String) -> Option<u64>` | online/ytm/YtmDecipher.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_video_search_params` | `fn ytm_video_search_params() -> String` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_video_counterpart` | `fn ytm_video_counterpart(next_json: String, video_id: String) -> Option<String>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |
| `ytm_pick_music_video` | `fn ytm_pick_music_video(search_json: String, track: YtmTrackInfo) -> Option<String>` | online/ytm/YtmRepository.kt | delete: YTM parked for P10 | P10 base is `legacy/android/rust/azurose-core/src/ytm`, read from tag `legacy-android-1.0.1` (O-10/D-24); no P6 FFI surface. |

### AzuroseEngine object (library, scan, settings) (`mod.rs`)

| Export | Signature | Kotlin caller(s) | Target | Reason |
|---|---|---|---|---|
| `AzuroseEngine::new` | `fn new(app_dir: String) -> Arc<Self>` | app/AzuroseApp.kt | frb: existing `api::engine::init` | Process-wide idempotent init replaces per-object construction; the service uses the uniffi twin in WP6.2. |
| `AzuroseEngine::load_library_snapshot` | `fn load_library_snapshot(&self, sort: String) -> Result<LibrarySnapshot, EngineError>` | feature/library/LibraryViewModel.kt<br>playback/AzuroseMediaService.kt | frb + uniffi twin (WP6.2): existing `api::library::{albums_page,artists_page}` + `api::engine::snapshot` | Whole-library payloads are replaced by paged queries plus the sequenced snapshot; the MediaLibraryService browse tree calls it with no UI, so WP6.2 also needs a service-side paged query. |
| `AzuroseEngine::get_album_detail` | `fn get_album_detail(&self, key: String) -> Result<Option<AlbumDetail>, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/library/LibraryViewModel.kt<br>feature/tageditor/TagEditorViewModel.kt<br>playback/AzuroseMediaService.kt | frb + uniffi twin (WP6.2): existing `api::library::tracks_page` | The summary row plus a paged track list replaces the detail object; the MediaLibraryService browse tree calls it with no UI, so WP6.2 also needs the service-side page. |
| `AzuroseEngine::get_artist_detail` | `fn get_artist_detail(&self, name: String) -> Result<Option<ArtistDetail>, EngineError>` | feature/library/ArtistDetailScreen.kt | frb: existing `api::library::tracks_page` | The summary row plus a paged track list replaces the detail object. |
| `AzuroseEngine::all_tracks` | `fn all_tracks(&self) -> Result<Vec<TrackInfo>, EngineError>` | feature/library/LibraryViewModel.kt | delete: paged queries replace it | A whole-library track list violates §8; `tracks_page` covers each screen. |
| `AzuroseEngine::get_tracks` | `fn get_tracks(&self, ids: Vec<String>) -> Result<Vec<TrackInfo>, EngineError>` | feature/playlists/PlaylistDetailScreen.kt<br>feature/tageditor/TagEditorViewModel.kt | frb: existing `tracks_page` + new track-by-id query in `api/library.rs` | The tag editor reads one track by id; `tracks_page` has no id scope, so a small `track_by_id` query is needed alongside the scoped pages. |
| `AzuroseEngine::search_library` | `fn search_library(&self, query: String) -> Result<SearchResults, EngineError>` | feature/search/SearchScreen.kt | frb: existing `api::library::search` | Same folded query, paged and capped. |
| `AzuroseEngine::delete_albums` | `fn delete_albums(&self, keys: Vec<String>) -> Result<u32, EngineError>` | feature/library/AlbumDetailScreen.kt<br>feature/library/LibraryScreen.kt<br>feature/library/LibraryViewModel.kt | frb: new `api/library.rs` | UI-triggered `Library::DeleteAlbums` command. |
| `AzuroseEngine::deduplicate_and_sweep_covers` | `fn deduplicate_and_sweep_covers(&self) -> Result<CoverDedupSummary, EngineError>` | feature/library/LibraryViewModel.kt | delete: startup maintenance | Cover migration/sweep moves into core startup; it is not a user action. |
| `AzuroseEngine::scan_sources` | `fn scan_sources( &self, request: ScanRequest, listener: Option<Arc<dyn ScanProgressListener>>, opener: Option<Arc<dyn UriOpener>>, ) -> Result<ScanSummary, EngineError>` | data/library/LibraryScanner.kt<br>data/library/TagFileWriter.kt | frb: new `api/library.rs` | The UI starts/cancels scans; the MediaStore/SAF side is the uniffi `LibraryFeed`/`UriOpener` (WP6.4). |
| `AzuroseEngine::cancel_scan` | `fn cancel_scan(&self)` | feature/library/LibraryScreen.kt<br>feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::player::send(EngineCommand::CancelScan)` | The engine already exposes the cancel command. |
| `AzuroseEngine::load_collections` | `fn load_collections(&self) -> CollectionsSnapshot` | feature/playlists/CollectionsViewModel.kt | frb: existing `api::playlists::collections` | The bounded collections payload already crosses in one query. |
| `AzuroseEngine::load_settings` | `fn load_settings(&self) -> SettingsSnapshot` | data/library/LibraryScanner.kt<br>feature/library/LibraryViewModel.kt<br>playback/AzuroseMediaService.kt<br>playback/PlaybackCoordinator.kt | frb + uniffi twin (WP6.2): existing `api::settings::settings` | The typed settings read already exists; the MediaLibraryService also reads settings without the UI, so WP6.2 needs the service-side read. |
| `AzuroseEngine::set_ytm_settings` | `fn set_ytm_settings( &self, enabled: bool, quality: String, autoplay_radio: bool, video_max_height: u32, )` | feature/library/LibraryViewModel.kt<br>feature/ytm/YtmSettingsPanel.kt | delete: YTM parked for P10 | No mobile YTM surface until P10; the settings save will carry the fields then. |
| `AzuroseEngine::set_lyrics_providers` | `fn set_lyrics_providers(&self, lrclib: bool, netease: bool, kugou: bool, ovh: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The four provider toggles are `SettingsDto` fields. |
| `AzuroseEngine::add_saf_tree` | `fn add_saf_tree(&self, uri: String)` | feature/library/LibraryViewModel.kt | frb: new `api/settings.rs` | Android-only `extra` keys (`AndroidSafTrees`) set by the Flutter tree picker (WP6.4). |
| `AzuroseEngine::remove_saf_tree` | `fn remove_saf_tree(&self, uri: String)` | feature/library/LibraryViewModel.kt | frb: new `api/settings.rs` | Android-only `extra` keys (`AndroidSafTrees`) set by the Flutter tree picker (WP6.4). |
| `AzuroseEngine::set_peq` | `fn set_peq( &self, enabled: bool, preamp_db: f64, auto_preamp: bool, active_profile: String, bands: Vec<PeqBandDto>, )` | feature/library/LibraryViewModel.kt<br>feature/settings/EqualizerPanel.kt | frb: new `api/peq.rs` | Equalizer editing runs in the Flutter UI through engine PEQ commands. |
| `AzuroseEngine::save_peq_profile` | `fn save_peq_profile( &self, name: String, preamp_db: f64, bands: Vec<PeqBandDto>, ) -> Result<(), EngineError>` | feature/library/LibraryViewModel.kt | frb: new `api/peq.rs` | Equalizer editing runs in the Flutter UI through engine PEQ commands. |
| `AzuroseEngine::delete_peq_profile` | `fn delete_peq_profile(&self, name: String)` | feature/library/LibraryViewModel.kt<br>feature/settings/EqualizerPanel.kt | frb: new `api/peq.rs` | Equalizer editing runs in the Flutter UI through engine PEQ commands. |
| `AzuroseEngine::set_replay_gain` | `fn set_replay_gain(&self, mode: String)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Engine-owned ReplayGain mode; needs its audio command. |
| `AzuroseEngine::set_usb_bit_perfect` | `fn set_usb_bit_perfect(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Mobile output settings the service reads and the Flutter audio screen writes. |
| `AzuroseEngine::set_usb_dsd_mode` | `fn set_usb_dsd_mode(&self, mode: String)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Mobile output settings the service reads and the Flutter audio screen writes. |
| `AzuroseEngine::set_usb_warmup_ms` | `fn set_usb_warmup_ms(&self, ms: i32)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Mobile output settings the service reads and the Flutter audio screen writes. |
| `AzuroseEngine::set_usb_keep_alive` | `fn set_usb_keep_alive(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/nowplaying/AudioPanel.kt | frb: new `api/audio.rs` | Mobile output settings the service reads and the Flutter audio screen writes. |
| `AzuroseEngine::set_scan_on_startup` | `fn set_scan_on_startup(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The toggle is a `SettingsDto` field. |
| `AzuroseEngine::set_auto_replay_gain` | `fn set_auto_replay_gain(&self, enabled: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The toggle is a `SettingsDto` field. |
| `AzuroseEngine::set_artwork_sources` | `fn set_artwork_sources(&self, itunes: bool, deezer: bool, musicbrainz: bool)` | feature/library/LibraryViewModel.kt<br>feature/settings/SettingsScreen.kt | frb: existing `api::settings::save_settings` | The toggle is a `SettingsDto` field. |

## uniffi backlog for WP6.2

WP6.1 stops at this classification; no uniffi scaffolding was added to `azurose-bridge`. WP6.2 needs:
- the two imports above (24 USB callables + 5 DSD callables) behind a small `api/usb.rs` / `api/dsd.rs`;
- the R128 analyzer and the Android `MediaCodec` PCM path for Opus (ADR 0003 R1) behind `api/replaygain.rs`;
  the service feeds decoded PCM and the engine applies the results;
- paged album/track queries and a settings read twin for the `MediaLibraryService` browse tree
  (`load_library_snapshot`, `get_album_detail`, `load_settings`), so it works without the Flutter UI;
- a `track_by_id` query for the tag editor, alongside the scoped pages;
- a service-side engine handle (`engine_init`, `send`, `snapshot`, `events`/callback) so the Media3 service
  starts the engine itself when the UI is absent (plan §3.2, §8);
- the `MobilePlaybackBackend` foreign trait plus `engine_backend_event` (plan §3.3, §8), implemented by
  `packages/azurose_platform/android`;
- `LibraryFeed` and `UriOpener` foreign traits for the MediaStore/SAF side (WP6.4), and `MediaSessionSink`.
  `ScanProgressListener` is not needed: scan progress travels as engine events.
The engine side of those traits is WP6.3; WP6.2 only defines/uses the bridge surface.

## Notes and open questions

1. **Count wording.** Use **"83 export declarations (217 callables)"**: 83 matches the annotations precisely;
   the 217 callables are what Kotlin can actually call.
2. **YTM.** 36 callables are parked with the rest of YTM for P10. They are listed as delete because the P6
   surface must not expose them; P10 reads the code from `legacy/android/rust/azurose-core/src/ytm` at tag `legacy-android-1.0.1` (O-10/D-24).
3. **USB/DSD placement.** Both implementations stay in `crates/azurose-usb` and `crates/azurose-core`; the
   uniffi wrappers are what move to `azurose-bridge` in WP6.2. When `azurose-bridge` depends on `azurose-usb`,
   gate that dependency to `cfg(target_os = "android")`; this document does not move them now.
4. **Mobile-only settings.** `AndroidUseMediaStore`, `AndroidSafTrees`, `AndroidUsbBitPerfect`,
   `AndroidUsbDsdMode`, `AndroidUsbWarmupMs` and `AndroidUsbKeepAlive` are `AppSettings::extra` keys today; the
   DTO needs explicit fields (or a mobile settings section) before the Flutter settings screen can round-trip them.
5. **Android host build.** `azurose-bridge` still targets the silent backend on Android until WP6.2 supplies the
   foreign backend; the classification does not change that wiring.
