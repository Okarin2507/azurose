/// The Compact/Medium full player (WP5.3, WP6.5, UX_SPEC §4.7 S11, UX-D21).
///
/// One `TabBarView` of four tabs — Playing (the cover page), Up next,
/// Lyrics and Audio — over the shared WP5.4 tab bodies, with the
/// now-playing strip pinned under the last three so transport is always
/// one tap away. The selected tab is the controller's last tab (default
/// Playing); the Playing tab's output chip opens the O4 audio sheet directly
/// (three steps from the mini player, UX_SPEC §5.1 T5). Compact tones come
/// from `CompactPlayerSurface`; this file owns only the tabs and content.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_audio_section.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/music_video_surface.dart';
import 'package:azurose/features/player/presentation/widgets/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/now_playing_strip.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/stream_spec_chip.dart';
import 'package:azurose/features/player/presentation/widgets/up_next_tab.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The compact route body: four tabs over the shared bodies, strip below.
class FullPlayerCompactLayout extends ConsumerStatefulWidget {
  const FullPlayerCompactLayout({
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.onClose,
    required this.onAudioPressed,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;

  /// Swipe down on the cover (§4.7): close the route.
  final VoidCallback onClose;

  /// The Playing output chip and Audio tab: open the O4 audio sheet.
  final VoidCallback onAudioPressed;

  @override
  ConsumerState<FullPlayerCompactLayout> createState() =>
      _FullPlayerCompactLayoutState();
}

class _FullPlayerCompactLayoutState
    extends ConsumerState<FullPlayerCompactLayout>
    with SingleTickerProviderStateMixin {
  late final TabController _tabs;

  @override
  void initState() {
    super.initState();
    _tabs = TabController(
      length: 4,
      vsync: this,
      initialIndex: fullPlayerCompactIndex(ref.read(fullPlayerProvider).tab),
    );
    _tabs.addListener(_onTabChanged);
  }

  @override
  void dispose() {
    _tabs.removeListener(_onTabChanged);
    _tabs.dispose();
    super.dispose();
  }

  void _onTabChanged() {
    if (_tabs.indexIsChanging) {
      return;
    }
    final FullPlayerTab tab = fullPlayerTabFromCompactIndex(_tabs.index);
    if (tab != ref.read(fullPlayerProvider).tab) {
      ref.read(fullPlayerProvider.notifier).selectTab(tab);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final FullPlayerState state = ref.watch(fullPlayerProvider);
    // Q/L and the bar buttons select the tab under us (§9.2).
    ref.listen<FullPlayerState>(fullPlayerProvider, (
      FullPlayerState? previous,
      FullPlayerState next,
    ) {
      if (_tabs.index != fullPlayerCompactIndex(next.tab)) {
        _tabs.animateTo(fullPlayerCompactIndex(next.tab));
      }
    });
    final Track? track = widget.playback.current;
    final bool showVideoSurface = ref.watch(ytmVideoSurfaceVisibleProvider);
    // WP9.7: protect the medium route's transport/strip from the Home
    // Indicator (and landscape side insets) on iPad. Compact wraps the whole
    // surface in its own SafeArea, which removes the padding for this child,
    // so there is no double padding; desktop insets are zero.
    return SafeArea(
      top: false,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          TabBar(
            controller: _tabs,
            isScrollable: true,
            tabAlignment: TabAlignment.start,
            dividerColor: Theme.of(context).colorScheme.outlineVariant,
            tabs: <Widget>[
              Tab(text: l10n.playerTabPlaying),
              Tab(text: l10n.paneUpNext),
              Tab(text: l10n.paneLyrics),
              Tab(text: l10n.playerAudio),
            ],
          ),
          Expanded(
            child: TabBarView(
              controller: _tabs,
              children: <Widget>[
                _PlayingTab(
                  onSwipePrevious: () =>
                      ref.read(playerControllerProvider).previous().ignore(),
                  onSwipeNext: () =>
                      ref.read(playerControllerProvider).next().ignore(),
                  playback: widget.playback,
                  queue: widget.queue,
                  audio: widget.audio,
                  platform: widget.platform,
                  coverPath: widget.coverPath,
                  showVideoSurface: showVideoSurface,
                  onClose: widget.onClose,
                  onAudioPressed: widget.onAudioPressed,
                ),
                const UpNextTab(swipeToDismiss: true),
                const LyricsTab(),
                FullPlayerAudioSection(
                  audio: widget.audio,
                  platform: widget.platform,
                  track: track,
                  onOutputPressed: widget.onAudioPressed,
                ),
              ],
            ),
          ),
          if (state.tab != FullPlayerTab.playing)
            NowPlayingStrip(playback: widget.playback, queue: widget.queue),
        ],
      ),
    );
  }
}

/// The Playing tab: large cover, title/artist, chips, transport (§4.7).
class _PlayingTab extends StatelessWidget {
  const _PlayingTab({
    required this.onSwipePrevious,
    required this.onSwipeNext,
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.showVideoSurface,
    required this.onClose,
    required this.onAudioPressed,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;
  final bool showVideoSurface;
  final VoidCallback onClose;
  final VoidCallback onSwipePrevious;
  final VoidCallback onSwipeNext;
  final VoidCallback onAudioPressed;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Track? track = playback.current;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    if (track == null) {
      return StateMessage(
        icon: AzuroseIcons.musicNote,
        title: l10n.playerNothingPlaying,
        body: l10n.playerNothingPlayingBody,
      );
    }
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Expanded(
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final double extent = (constraints.maxWidth - 48).clamp(
                160.0,
                320.0,
              );
              return SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(24, 16, 24, 24),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Center(
                      child: showVideoSurface
                          ? MusicVideoSurface(
                              coverPath: coverPath,
                              coverLetter: track.album,
                              coverSemanticLabel: track.title,
                              extent: extent,
                              onSwipePrevious: onSwipePrevious,
                              onSwipeNext: onSwipeNext,
                              onSwipeDown: onClose,
                            )
                          : FullPlayerCover(
                              coverPath: coverPath,
                              coverLetter: track.album,
                              coverSemanticLabel: track.title,
                              extent: extent,
                              onSwipePrevious: onSwipePrevious,
                              onSwipeNext: onSwipeNext,
                              onSwipeDown: onClose,
                            ),
                    ),
                    const SizedBox(height: 20),
                    Text(
                      track.title,
                      textAlign: TextAlign.center,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: text.headlineSmall,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      track.album.isEmpty
                          ? track.artist
                          : l10n.playerArtistAlbum(track.artist, track.album),
                      textAlign: TextAlign.center,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.bodyLarge?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                    const SizedBox(height: 12),
                    Center(
                      child: Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        alignment: WrapAlignment.center,
                        children: <Widget>[
                          StreamSpecChip(label: spec),
                          OutputChip(
                            status: platform.directStatus,
                            audioKind: audio.bitPerfectKind,
                            streamInfo: platform.streamInfo,
                            onPressed: onAudioPressed,
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              );
            },
          ),
        ),
        FullPlayerTransportSection(
          playback: playback,
          queue: queue,
          audio: audio,
        ),
      ],
    );
  }
}
