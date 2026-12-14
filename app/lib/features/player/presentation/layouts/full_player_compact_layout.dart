/// The Compact/Medium full player (WP5.3, UX_SPEC §4.7 S11, UX-D21).
///
/// One `TabBarView` of four tabs — Playing (the cover page), Up next,
/// Lyrics and Audio — over the shared WP5.4 tab bodies, with the
/// now-playing strip pinned under the last three so transport is always
/// one tap away. The selected tab is the controller's last tab (default
/// Playing); tapping the output chip on Playing jumps to Audio (§4.7).
/// The header's add-to-playlist button and overflow menu (Go to
/// album/artist, Edit tags) wait for the WP5.6 picker/editor and the
/// album/artist keys the playback snapshot does not carry (README).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';

import 'dart:async';

import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_audio_section.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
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

  /// The Audio tab's output chip: open the audio settings (O4 in WP5.6).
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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        TabBar(
          controller: _tabs,
          isScrollable: true,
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
                onClose: widget.onClose,
                onChipPressed: () => ref
                    .read(fullPlayerProvider.notifier)
                    .selectTab(FullPlayerTab.audio),
              ),
              const UpNextTab(swipeToDismiss: true),
              const LyricsTab(),
              FullPlayerAudioSection(
                audio: widget.audio,
                platform: widget.platform,
                trackKey: track?.key,
                onOutputPressed: widget.onAudioPressed,
              ),
            ],
          ),
        ),
        if (state.tab != FullPlayerTab.playing)
          NowPlayingStrip(playback: widget.playback, queue: widget.queue),
      ],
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
    required this.onClose,
    required this.onChipPressed,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;
  final VoidCallback onClose;
  final VoidCallback onSwipePrevious;
  final VoidCallback onSwipeNext;
  final VoidCallback onChipPressed;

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
    final String? spec = streamSpecLabel(l10n, platform.streamInfo, track.key);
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
                padding: const EdgeInsets.fromLTRB(24, 24, 24, 24),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Center(
                      child: FullPlayerCover(
                        coverPath: coverPath,
                        coverLetter: track.album,
                        coverSemanticLabel: track.title,
                        extent: extent,
                        onSwipePrevious: onSwipePrevious,
                        onSwipeNext: onSwipeNext,
                        onSwipeDown: onClose,
                      ),
                    ),
                    const SizedBox(height: 24),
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
                        children: <Widget>[
                          StreamSpecChip(label: spec),
                          OutputChip(
                            status: platform.directStatus,
                            audioKind: audio.bitPerfectKind,
                            streamInfo: platform.streamInfo,
                            onPressed: onChipPressed,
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
