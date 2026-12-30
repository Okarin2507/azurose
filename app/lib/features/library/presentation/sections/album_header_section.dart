/// Album detail's hero header (UX_SPEC §4.3 S3, iced 1.0 detail proportions):
/// prominent square cover on the left, title, clickable artist link, meta
/// line, quality chip, and the Play / Shuffle / Queue / Edit / overflow action
/// bar.
///
/// Dumb: every label and callback arrives from the page, and the overflow
/// [menu] is the caller's Album catalogue button. The cover decodes through
/// `CoverImage` at its laid-out size (`cacheWidth` by device pixel ratio).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// The album header block of S3.
class AlbumHeaderSection extends StatelessWidget {
  const AlbumHeaderSection({
    required this.coverPath,
    required this.title,
    required this.artist,
    required this.metaSuffix,
    required this.onPlay,
    required this.onShuffle,
    this.quality,
    this.onArtistTap,
    this.playEnabled = false,
    this.onQueue,
    this.onEditTags,
    this.menu,
    super.key,
  });

  final String? coverPath;
  final String title;

  /// The album artist (a link when [onArtistTap] is set).
  final String artist;

  /// "2024 · 12 tracks · 48 min" remainder, already composed, or empty.
  final String metaSuffix;
  final String? quality;
  final VoidCallback? onArtistTap;
  final VoidCallback onPlay;
  final VoidCallback onShuffle;
  final bool playEnabled;

  /// Adds the whole album to the queue.
  final VoidCallback? onQueue;

  /// Opens the tag editor for the album.
  final VoidCallback? onEditTags;

  /// The Album catalogue overflow button, built by the page.
  final Widget? menu;

  @override
  Widget build(BuildContext context) {
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String meta = metaSuffix.trim().replaceFirst(RegExp(r'^·\s*'), '');
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool compact = constraints.maxWidth < 600;
        final double coverSize = compact ? 160 : 220;
        final Widget cover = SizedBox.square(
          dimension: coverSize,
          child: Card.filled(
            margin: EdgeInsets.zero,
            clipBehavior: Clip.antiAlias,
            child: CoverImage(
              path: coverPath,
              letter: title,
              semanticLabel: title,
              decodeExtent: coverSize,
            ),
          ),
        );
        final TargetPlatform platform = theme.platform;
        final bool isDesktopPlatform =
            platform == TargetPlatform.linux ||
            platform == TargetPlatform.macOS ||
            platform == TargetPlatform.windows;
        final Widget artistLine = onArtistTap != null
            ? Align(
                alignment: Alignment.centerLeft,
                child: TextButton(
                  onPressed: onArtistTap,
                  style: isDesktopPlatform
                      ? TextButton.styleFrom(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 4,
                            vertical: 2,
                          ),
                          minimumSize: Size.zero,
                          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                          visualDensity: VisualDensity.compact,
                        )
                      : null,
                  child: Text(
                    artist,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.titleMedium?.copyWith(color: scheme.primary),
                  ),
                ),
              )
            : Text(
                artist,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: text.titleMedium,
              );
        final Widget metaLine = Wrap(
          alignment: WrapAlignment.start,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 10,
          runSpacing: 6,
          children: <Widget>[
            if (meta.isNotEmpty)
              Text(
                meta,
                style: text.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            if (quality != null && quality!.isNotEmpty)
              Chip(
                label: Text(quality!),
                visualDensity: VisualDensity.compact,
                backgroundColor: scheme.secondaryContainer,
                labelStyle: text.labelMedium?.copyWith(
                  color: scheme.onSecondaryContainer,
                ),
                side: BorderSide.none,
              ),
          ],
        );
        final Widget actions = Wrap(
          alignment: WrapAlignment.start,
          spacing: 10,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            FilledButton.icon(
              onPressed: playEnabled ? onPlay : null,
              icon: const Icon(AzuroseIcons.playArrow),
              label: Text(l10n.playerPlay),
            ),
            FilledButton.tonalIcon(
              onPressed: playEnabled ? onShuffle : null,
              icon: const Icon(AzuroseIcons.shuffle),
              label: Text(l10n.playerShuffle),
            ),
            if (!compact && onQueue != null)
              IconButton.filledTonal(
                tooltip: l10n.actionAddToQueue,
                icon: const Icon(AzuroseIcons.queueMusic),
                onPressed: playEnabled ? onQueue : null,
              ),
            if (!compact && onEditTags != null)
              IconButton(
                tooltip: l10n.actionEditAlbumTags,
                icon: const Icon(AzuroseIcons.tune),
                onPressed: onEditTags,
              ),
            ?menu,
          ],
        );
        if (compact) {
          return DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: <Color>[
                  scheme.primaryContainer.withValues(alpha: 0.38),
                  scheme.surface,
                ],
              ),
            ),
            child: Stack(
              children: <Widget>[
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 16, 16, 16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: <Widget>[
                      SizedBox.square(
                        dimension: 196,
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(16),
                          child: CoverImage(
                            path: coverPath,
                            letter: title,
                            semanticLabel: title,
                            decodeExtent: 196,
                          ),
                        ),
                      ),
                      const SizedBox(height: 16),
                      Text(
                        title,
                        style: text.headlineSmall?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                        textAlign: TextAlign.center,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                      const SizedBox(height: 4),
                      if (onArtistTap != null)
                        TextButton(
                          onPressed: onArtistTap,
                          child: Text(
                            artist,
                            textAlign: TextAlign.center,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: text.titleMedium?.copyWith(
                              color: scheme.primary,
                            ),
                          ),
                        )
                      else
                        Text(
                          artist,
                          textAlign: TextAlign.center,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: text.titleMedium,
                        ),
                      if (meta.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 8),
                          child: Text(
                            meta,
                            textAlign: TextAlign.center,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: text.bodyMedium?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                        ),
                      if (quality != null && quality!.isNotEmpty) ...<Widget>[
                        const SizedBox(height: 8),
                        Chip(
                          label: Text(quality!),
                          visualDensity: VisualDensity.compact,
                          backgroundColor: scheme.secondaryContainer,
                          labelStyle: text.labelMedium?.copyWith(
                            color: scheme.onSecondaryContainer,
                          ),
                          side: BorderSide.none,
                        ),
                      ],
                      const SizedBox(height: 16),
                      Row(
                        children: <Widget>[
                          Expanded(
                            child: FilledButton.icon(
                              onPressed: playEnabled ? onPlay : null,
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
                              onPressed: playEnabled ? onShuffle : null,
                              icon: const Icon(AzuroseIcons.shuffle),
                              label: Text(
                                l10n.playerShuffle,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                          ),
                          if (onQueue != null) ...<Widget>[
                            const SizedBox(width: 8),
                            IconButton.filledTonal(
                              tooltip: l10n.actionAddToQueue,
                              icon: const Icon(AzuroseIcons.queueMusic),
                              onPressed: playEnabled ? onQueue : null,
                            ),
                          ],
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
          );
        }
        return Card.filled(
          margin: EdgeInsets.zero,
          color: scheme.surfaceContainerLow,
          clipBehavior: Clip.antiAlias,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.all(24),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    cover,
                    const SizedBox(width: 28),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: <Widget>[
                          Text(
                            title,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: text.headlineMedium?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          const SizedBox(height: 4),
                          artistLine,
                          const SizedBox(height: 8),
                          metaLine,
                          const SizedBox(height: 18),
                          actions,
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              Divider(height: 1, thickness: 1, color: scheme.outlineVariant),
            ],
          ),
        );
      },
    );
  }
}
