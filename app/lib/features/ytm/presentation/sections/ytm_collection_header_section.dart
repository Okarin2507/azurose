/// The YouTube Music album / playlist hero header: cover, title, kind/metadata,
/// artist link, description and the Play / Shuffle / Start radio actions.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Hero block of an album or playlist detail page.
class YtmCollectionHeaderSection extends StatelessWidget {
  const YtmCollectionHeaderSection({
    required this.title,
    required this.subtitle,
    required this.description,
    required this.trackCount,
    required this.year,
    required this.artworkUrl,
    required this.onPlay,
    required this.onShuffle,
    required this.onStartRadio,
    this.onArtistTap,
    super.key,
  });

  final String title;
  final String subtitle;
  final String description;
  final int trackCount;
  final String? year;
  final String? artworkUrl;
  final VoidCallback? onPlay;
  final VoidCallback? onShuffle;
  final VoidCallback? onStartRadio;
  final VoidCallback? onArtistTap;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final double coverSize = compact ? 160 : 210;
    final Widget cover = Card.filled(
      margin: EdgeInsets.zero,
      clipBehavior: Clip.antiAlias,
      child: YtmArtwork(
        url: artworkUrl,
        size: coverSize,
        semanticLabel: title,
        placeholderIcon: AzuroseIcons.album,
      ),
    );
    final String meta = <String>[
      if (year != null && year!.isNotEmpty) year!,
      l10n.albumTrackCount(trackCount),
    ].join(' · ');
    final Widget info = Column(
      crossAxisAlignment: compact
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          title,
          textAlign: compact ? TextAlign.center : TextAlign.start,
          style: (compact ? text.headlineSmall : text.headlineMedium)?.copyWith(
            fontWeight: FontWeight.w700,
          ),
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
        ),
        if (subtitle.trim().isNotEmpty) ...<Widget>[
          const SizedBox(height: 4),
          if (onArtistTap != null)
            TextButton(
              onPressed: onArtistTap,
              child: Text(
                subtitle,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                textAlign: TextAlign.center,
              ),
            )
          else
            Text(
              subtitle,
              textAlign: compact ? TextAlign.center : TextAlign.start,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: text.titleSmall?.copyWith(color: scheme.onSurfaceVariant),
            ),
        ],
        const SizedBox(height: 4),
        Text(
          meta,
          textAlign: compact ? TextAlign.center : TextAlign.start,
          style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
        ),
        if (description.trim().isNotEmpty) ...<Widget>[
          const SizedBox(height: 8),
          Text(
            description,
            textAlign: compact ? TextAlign.center : TextAlign.start,
            maxLines: 4,
            overflow: TextOverflow.ellipsis,
            style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
        const SizedBox(height: 14),
        if (compact)
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Row(
                children: <Widget>[
                  Expanded(
                    child: FilledButton.icon(
                      onPressed: onPlay,
                      icon: const Icon(AzuroseIcons.playArrow),
                      label: Text(
                        l10n.playerPlay,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: FilledButton.tonalIcon(
                      onPressed: onShuffle,
                      icon: const Icon(AzuroseIcons.shuffle),
                      label: Text(
                        l10n.playerShuffle,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                ],
              ),
              if (onStartRadio != null) ...<Widget>[
                const SizedBox(height: 8),
                OutlinedButton.icon(
                  onPressed: onStartRadio,
                  icon: const Icon(AzuroseIcons.musicNote2),
                  label: Text(l10n.ytmStartRadio),
                ),
              ],
            ],
          )
        else
          Wrap(
            alignment: WrapAlignment.start,
            spacing: 8,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              FilledButton.icon(
                onPressed: onPlay,
                icon: const Icon(AzuroseIcons.playArrow),
                label: Text(l10n.playerPlay),
              ),
              FilledButton.tonalIcon(
                onPressed: onShuffle,
                icon: const Icon(AzuroseIcons.shuffle),
                label: Text(l10n.playerShuffle),
              ),
              OutlinedButton.icon(
                onPressed: onStartRadio,
                icon: const Icon(AzuroseIcons.musicNote2),
                label: Text(l10n.ytmStartRadio),
              ),
            ],
          ),
      ],
    );
    return Card.filled(
      margin: EdgeInsets.zero,
      color: scheme.surfaceContainerLow,
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: EdgeInsets.all(compact ? 16 : 24),
        child: compact
            ? Column(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: <Widget>[cover, const SizedBox(height: 16), info],
              )
            : Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  cover,
                  const SizedBox(width: 24),
                  Expanded(child: info),
                ],
              ),
      ),
    );
  }
}
