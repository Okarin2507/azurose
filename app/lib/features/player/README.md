# Player

**Purpose.** The now-playing layer (UX_SPEC §2.4): the persistent player bar / compact mini
player, and the full player route. Both player surfaces hide when nothing is loaded (§4.1). Queue
and lyrics are P5.

**Routes.** `/player` (compact full player). The bar itself is hosted by the shell on every
destination, not a route.

**Commands sent.** `togglePlayPause`, `next`, `previous`, `seek(seconds)`, `setVolume`, one
`setTickMode` per lifecycle change (`app/lifecycle.dart`).

**Events read.** `Transport::PlaybackState`, `::CurrentChanged`, `::Position` (into the position
`ValueNotifier`, never a provider rebuild), `::BufferingChanged`, `::QueueChanged`; `Audio::Volume`
and `::DirectStatus` update the snapshot's audio state.

**Selectors.** `projectionProvider.select((s) => s.snapshot?.playback)`,
`playbackPositionProvider` (a `ValueNotifier<double>`), `playerControllerProvider` (commands).

**Structure.** `application/player_controller.dart` is the only bridge caller; `presentation/
widgets/player_bar.dart` is the bar and the mini player, `presentation/widgets/seek_bar.dart` its
seek slider; `presentation/pages/full_player_page.dart` the compact route.

**P5 TODO.** Cover art on the bar, output chip (UX-D6), volume, shuffle/repeat, queue and lyrics
pane, full player content, buffering indicator on the play button.
