# Player

**Purpose.** The now-playing layer (UX_SPEC §2.4): the persistent player bar / compact mini player, the output chip, and the full player route. Both surfaces hide when nothing is loaded (§4.1). Queue/lyrics bodies are WP5.4's (the shell's supporting pane already hosts their tabs).

**Routes.** `/player` (compact full player). The bar itself is hosted by the shell on every destination, not a route.

**Commands sent.** `togglePlayPause`, `next`, `previous`, `toggleShuffle`, `cycleRepeat`, `toggleMute`, `seek(seconds)`, `setVolume`, one `setTickMode` per lifecycle change (`app/lifecycle.dart`), and the queue catalogue's `removeFromQueue`, `moveInQueue`, `clearQueue(Upcoming)`, `undo(token)`. The full player reads the catalogue for its current-track actions; it does not build a menu itself.

**Events read.** `Transport::PlaybackState`, `::CurrentChanged`, `::Position` (into the position `ValueNotifier`, never a provider rebuild), `::BufferingChanged`, `::QueueChanged`, `::AccentPaletteChanged` (into the snapshot's platform accent); `Audio::Volume`, `::DirectStatus`, `::DevicesUpdated`, `::StreamInfoUpdated`; `Engine::UndoAvailable`/`UndoExpired` maintain `undoAvailableProvider`.

**Selectors.** `projectionProvider.select((s) => s.snapshot?.playback)` (plus `audio`/`platform` for chip and volume), `playbackPositionProvider`, `currentCoverProvider` (bridge cover lookup by track key, cached per key, cleared on a library generation change), `playerControllerProvider` (commands).

**Structure.** `application/player_controller.dart` and `application/current_cover_controller.dart` are the only bridge callers; `presentation/widgets/player_bar.dart` is the bar (the §4.1 collapse rules, D-25 max-width inner row) and the mini player, on the shared `NowPlayingSurface` (`azurose_ui`); `seek_bar.dart` its seek slider; `output_chip.dart` the output/bit-perfect chip; `player_overflow_menu.dart` the bar's overflow; `presentation/pages/full_player_page.dart` the compact route.

**P5 TODO.** Like/add-to-playlist (WP5.4; no favourites bridge call yet), the audio panel behind the chip (WP5.4), full-player content and the wide content-area layer (WP5.3), play-button buffering, mini-player window (WP5.8).
