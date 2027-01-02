/// A YouTube Music track row: artwork, title, artist · album, duration, a tap
/// that plays from this row, and the official overflow menu with the strict
/// YTM-only actions (no local library mutations, D-30).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:material_ui/material_ui.dart';

/// One track inside a YTM shelf, library or detail list.
class YtmTrackRow extends StatefulWidget {
  const YtmTrackRow({
    required this.track,
    required this.onPlay,
    required this.onPlayNext,
    required this.onAddToQueue,
    required this.onStartRadio,
    required this.onOpenInBrowser,
    this.signedIn = false,
    this.isLiked = false,
    this.onToggleLike,
    this.isPlaying = false,
    super.key,
  });

  final YtmTrack track;
  final VoidCallback onPlay;
  final VoidCallback onPlayNext;
  final VoidCallback onAddToQueue;
  final VoidCallback onStartRadio;
  final VoidCallback onOpenInBrowser;
  final bool signedIn;
  final bool isLiked;
  final VoidCallback? onToggleLike;
  final bool isPlaying;

  @override
  State<YtmTrackRow> createState() => _YtmTrackRowState();
}

class _YtmTrackRowState extends State<YtmTrackRow> {
  final ActionMenuController _menu = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final YtmTrack track = widget.track;
    final String subtitle = track.album.trim().isEmpty
        ? track.artist
        : l10n.ytmTrackSubtitle(track.artist, track.album);
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onSecondaryTapDown: (TapDownDetails details) =>
          _menu.open(position: details.globalPosition),
      child: ListTile(
        selected: widget.isPlaying,
        onTap: widget.onPlay,
        onLongPress: _menu.open,
        leading: YtmArtwork(
          url: track.artworkUrl,
          size: 40,
          semanticLabel: track.title,
        ),
        title: Text(
          track.title,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: widget.isPlaying
              ? text.bodyLarge?.copyWith(color: scheme.primary)
              : null,
        ),
        subtitle: subtitle.trim().isEmpty
            ? null
            : Text(subtitle, maxLines: 1, overflow: TextOverflow.ellipsis),
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            if (track.durationS > 0)
              Text(
                formatDuration(track.durationS),
                style: text.labelMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ActionMenuButton(
              controller: _menu,
              tooltip: l10n.actionMoreOptions,
              sectionsBuilder: () => <UiMenuSection>[
                UiMenuSection(
                  actions: <UiMenuAction>[
                    UiMenuAction(
                      label: l10n.actionPlayNext,
                      icon: AzuroseIcons.skipNext,
                      onSelected: widget.onPlayNext,
                    ),
                    UiMenuAction(
                      label: l10n.actionAddToQueue,
                      icon: AzuroseIcons.queueMusic,
                      onSelected: widget.onAddToQueue,
                    ),
                    UiMenuAction(
                      label: l10n.ytmStartRadio,
                      icon: AzuroseIcons.musicNote2,
                      onSelected: widget.onStartRadio,
                    ),
                  ],
                ),
                if (widget.signedIn && widget.onToggleLike != null)
                  UiMenuSection(
                    actions: <UiMenuAction>[
                      UiMenuAction(
                        label: widget.isLiked ? l10n.ytmUnlike : l10n.ytmLike,
                        icon: AzuroseIcons.favorite,
                        onSelected: widget.onToggleLike!,
                      ),
                    ],
                  ),
                UiMenuSection(
                  actions: <UiMenuAction>[
                    UiMenuAction(
                      label: l10n.ytmOpenInYoutubeMusic,
                      icon: AzuroseIcons.openInFull,
                      onSelected: widget.onOpenInBrowser,
                    ),
                  ],
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
