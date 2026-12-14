/// The wide full player (WP5.3, UX_SPEC §4.7 S11): a content-area layer.
///
/// The rail and title bar stay (UX-D7); the shell hides the player bar
/// while this shows. Large cover on the left, the shared "Up next |
/// Lyrics" tabs on the right, seek and transport along the bottom, all on
/// tonal surfaces from the cover-seeded scheme with no blur (§3.6, §7.3).
/// Below 1000 dp of window width the cover shrinks and the tabs move
/// under it (§4.7). The ⋮ menu of the frame (Go to album/artist, Edit
/// tags) needs data the playback snapshot does not carry and the WP5.6
/// tag editor; it arrives with those (see the feature README).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/stream_spec_chip.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The wide layer body: header, cover/tabs, transport.
class FullPlayerWideLayout extends StatelessWidget {
  const FullPlayerWideLayout({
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
  final VoidCallback onClose;
  final VoidCallback onAudioPressed;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Track? track = playback.current;
    final bool stacked = MediaQuery.sizeOf(context).width < 1000;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.fromLTRB(8, 8, 24, 0),
          child: Row(
            children: <Widget>[
              IconButton(
                icon: const Icon(AzuroseIcons.close),
                tooltip: l10n.playerCloseFull,
                onPressed: onClose,
              ),
              Expanded(
                child: Text(
                  track == null || track.album.isEmpty
                      ? l10n.queueNowPlaying
                      : l10n.fullPlayerTitle(track.album),
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              if (track == null)
                const SizedBox(width: 48)
              else
                FullPlayerActions(track: track),
            ],
          ),
        ),
        Expanded(
          child: track == null
              ? StateMessage(
                  icon: AzuroseIcons.musicNote,
                  title: l10n.playerNothingPlaying,
                  body: l10n.playerNothingPlayingBody,
                )
              : stacked
              ? _stacked(context, l10n, track)
              : _sideBySide(context, l10n, track),
        ),
        FullPlayerTransportSection(
          playback: playback,
          queue: queue,
          audio: audio,
          showAudioButton: true,
          onAudioPressed: onAudioPressed,
        ),
      ],
    );
  }

  Widget _sideBySide(BuildContext context, AppLocalizations l10n, Track track) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        SizedBox(
          width: 340,
          // Height-aware cover + scroll (review round 1, fix 8): at
          // short window heights the fixed 292 dp cover plus title block
          // overflowed the column (1100×650, 1280×720 with the failure
          // banner). The cover shrinks with the available height and the
          // column scrolls rather than overflowing.
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final double extent = (constraints.maxWidth - 48).clamp(
                120.0,
                constraints.hasBoundedHeight
                    ? (constraints.maxHeight - 190).clamp(120.0, 292.0)
                    : 292.0,
              );
              return SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(24, 16, 24, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    FullPlayerCover(
                      coverPath: coverPath,
                      coverLetter: track.album,
                      coverSemanticLabel: track.title,
                      extent: extent,
                    ),
                    const SizedBox(height: 16),
                    _titleBlock(context, l10n, track),
                  ],
                ),
              );
            },
          ),
        ),
        const VerticalDivider(width: 1),
        const Expanded(child: FullPlayerTabs()),
      ],
    );
  }

  Widget _stacked(BuildContext context, AppLocalizations l10n, Track track) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        // Short windows (900×500, fix 8): shrink the cover with the
        // height so the tabs keep a usable height instead of the column
        // overflowing.
        final double extent = constraints.hasBoundedHeight
            ? (constraints.maxHeight * 0.3).clamp(88.0, 160.0)
            : 160.0;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 16, 24, 8),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  FullPlayerCover(
                    coverPath: coverPath,
                    coverLetter: track.album,
                    coverSemanticLabel: track.title,
                    extent: extent,
                  ),
                  const SizedBox(width: 16),
                  Expanded(child: _titleBlock(context, l10n, track)),
                ],
              ),
            ),
            const Expanded(child: FullPlayerTabs()),
          ],
        );
      },
    );
  }

  Widget _titleBlock(BuildContext context, AppLocalizations l10n, Track track) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          track.title,
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
          style: text.headlineSmall,
        ),
        const SizedBox(height: 4),
        Text(
          track.album.isEmpty
              ? track.artist
              : l10n.playerArtistAlbum(track.artist, track.album),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: text.bodyLarge?.copyWith(color: scheme.onSurfaceVariant),
        ),
        const SizedBox(height: 12),
        Wrap(
          spacing: 8,
          runSpacing: 8,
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
      ],
    );
  }
}
