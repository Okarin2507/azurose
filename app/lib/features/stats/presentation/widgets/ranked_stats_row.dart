/// Shared ranked stats row (WP5.7): rank, cover, title/optional subtitle, and plays/duration block.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// Display-only ranked row used by top albums and top artists.
class RankedStatsRow extends StatelessWidget {
  const RankedStatsRow({
    required this.rank,
    required this.title,
    required this.plays,
    required this.ms,
    this.subtitle,
    this.coverPath,
    super.key,
  });

  /// Zero-based rank in its list.
  final int rank;
  final String title;
  final String? subtitle;
  final int plays;
  final int ms;
  final String? coverPath;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final String? sub = subtitle;
    final Widget titleWidget = Text(
      title,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: text.bodyMedium?.copyWith(fontWeight: FontWeight.w600),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: 40,
            child: Text(
              '${rank + 1}'.padLeft(2, '0'),
              textAlign: TextAlign.center,
              style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
          SizedBox.square(
            dimension: 44,
            child: Card.filled(
              margin: EdgeInsets.zero,
              clipBehavior: Clip.antiAlias,
              child: CoverImage(
                path: coverPath,
                decodeExtent: 44,
                letter: title.isEmpty ? null : title[0].toUpperCase(),
              ),
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: sub == null
                ? titleWidget
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      titleWidget,
                      Text(
                        sub,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
          ),
          const SizedBox(width: 12),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 96, maxWidth: 144),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  statsThousands(plays, locale),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.bodyMedium,
                ),
                Text(
                  statsListeningDuration(ms, locale, l10n),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
