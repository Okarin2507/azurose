# Player

**Purpose.** The now-playing layer (UX_SPEC §2.4): the persistent player bar / compact mini
player, and the full player route. Both player surfaces hide when nothing is loaded (§4.1). Queue
and lyrics are P5.

**Routes.** `/player` (compact full player). The bar itself is hosted by the shell on every
destination, not a route.

**Commands sent.** `togglePlayPause`, `next`, `previous`, `seek(seconds)`, `setVolume`, one
`setTickMode` per lifecycle change (`app/lifecycle.dart`), and the queue catalogue's
`removeFromQueue`, `moveInQueue`, `clearQueue(Upcoming)` and `undo(token)`. The full player reads
the catalogue for its current-track actions; it does not build a menu itself.

**Events read.** `Transport::PlaybackState`, `::CurrentChanged`, `::Position` (into the position
`ValueNotifier`, never a provider rebuild), `::BufferingChanged`, `::QueueChanged`; `Audio::Volume`
and `::DirectStatus` update the snapshot's audio state; `Engine::UndoAvailable` / `UndoExpired`
maintain `undoAvailableProvider`.

**Selectors.** `projectionProvider.select((s) => s.snapshot?.playback)`,
`playbackPositionProvider` (a `ValueNotifier<double>`), `playerControllerProvider` (commands).

**Structure.** `application/player_controller.dart` is the only bridge caller; `presentation/
widgets/player_bar.dart` is the bar and the mini player and uses the shared `NowPlayingSurface`
(`azurose_ui`) for the cover/title/artist block, `presentation/widgets/seek_bar.dart` its seek
slider; `presentation/pages/full_player_page.dart` the compact route (also the shared surface).

**P5 TODO.** Cover art on the bar (the playback `Track` has no cover path yet), output chip (UX-D6),
volume, shuffle/repeat, queue and lyrics pane, full player content, buffering indicator on the play
button.
