/// One ranked artist row (WP5.7): rank, cover (the sample track's album cover), name and
/// plays. Display-only in WP5.7: the ranked artist carries no engine artist key to open
/// (see the WP5.7 handoff's open questions).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// A top-artist row.
class RankedArtistRow extends StatelessWidget {
  const RankedArtistRow({
    required this.rank,
    required this.artist,
    this.coverPath,
    super.key,
  });

  /// Zero-based rank in its list.
  final int rank;
  final RankedArtist artist;
  final String? coverPath;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: 32,
            child: Text(
              '${rank + 1}',
              style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
          SizedBox(
            width: 44,
            height: 44,
            child: CoverImage(
              path: coverPath,
              letter: artist.name.isEmpty ? null : artist.name[0].toUpperCase(),
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Text(
              artist.name,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
            ),
          ),
          const SizedBox(width: 12),
          Column(
            crossAxisAlignment: CrossAxisAlignment.end,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Text(
                statsThousands(artist.plays, locale),
                style: text.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
              ),
              Text(
                statsListeningDuration(artist.ms, locale, l10n),
                style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
