# Player

**Purpose.** The now-playing layer (UX_SPEC §2.4): the persistent player bar / compact mini player, the output chip, the full player route, and the supporting pane's "Up next | Lyrics" bodies (WP5.4, §4.6 — two-section queue O-15, drag reorder, multi-select remove, Undo, save-as-playlist, synced lyrics). The shell hosts the pane; the full player (WP5.3) reuses these bodies.

**Routes.** `/player` (compact full player). The bar and pane are hosted by the shell on every destination, not routes.

**Commands sent.** Transport (`togglePlayPause`, `next`, `previous`, `toggleShuffle`, `cycleRepeat`, `toggleMute`, `seek`, `setVolume`, `setTickMode`); queue via `core/actions` (`jumpToQueue`, `moveInQueue`, `removeFromQueue`, `clearQueue`, `undo`; Play next/Add to queue via `TrackActions`); queries `queuePage` (paged, both sections; the save read pages in full), `createPlaylistWithTracks` (save queue as playlist, current first, played excluded), `reloadLyrics`, `searchOnlineLyrics` + `applyLyrics` (best hit, sidecar).

**Events read.** `Transport::PlaybackState`, `::CurrentChanged`, `::Position` (into the position `ValueNotifier`, never a provider rebuild — the lyrics view and the now-playing elapsed label listen locally), `::BufferingChanged`, `::QueueChanged` (revision reloads the pane; source summary, cursor, upcoming-source start and current ref ride along), `::AccentPaletteChanged`; `Lyrics::Updated` (folded by the projection store, cleared on track change); `Audio::Volume`, `::DirectStatus`, `::DevicesUpdated`, `::StreamInfoUpdated`; `Engine::UndoAvailable`/`UndoExpired` maintain `undoAvailableProvider`.

**Selectors.** `projectionProvider.select` slices for playback/queue/current-track/lyrics, `snapshotProvider`, `playbackPositionProvider`, `lyricsProvider`, `queuePaneProvider` (paged upcoming rows per section), `currentCoverProvider`, `playerControllerProvider`, `lyricsControllerProvider`.

**Structure.** `application/` holds `player_controller.dart`, `current_cover_controller.dart`, `queue_controller.dart` (paging, visible-window starts, save read) and `lyrics_controller.dart` (reload-on-attach, Search online); the bar/mini player, `up_next_tab.dart` (selection, gestures), `queue_entry_tile.dart` (flat entries + drop resolution), `queue_row_tile.dart`, `queue_now_playing_row.dart`, `save_queue_dialog.dart` and `lyrics_tab.dart` + `synced_lyrics_view.dart` (highlight follows the position notifier, tap seeks) are dumb `presentation/widgets/`; pane chrome lives in `presentation/sections/`.

**P5 TODO.** Like/add-to-playlist bridge wiring (WP5.6), the audio panel behind the chip, the wide full-player layer (WP5.3 — reuses these tab bodies), the lyric picker dialog (WP5.6), play-button buffering, mini-player window (WP5.8).
