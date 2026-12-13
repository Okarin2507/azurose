/// Album detail's header (UX_SPEC §4.3 S3): cover, title, artist link and
/// meta line, quality chip, and the Play / Shuffle / menu actions.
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
    this.menu,
    super.key,
  });

  final String? coverPath;
  final String title;

  /// The album artist (a link when [onArtistTap] is set).
  final String artist;

  /// " · 2024 · 12 tracks · 48 min" remainder, already composed, or empty.
  final String metaSuffix;
  final String? quality;
  final VoidCallback? onArtistTap;
  final VoidCallback onPlay;
  final VoidCallback onShuffle;
  final bool playEnabled;

  /// The Album catalogue overflow button, built by the page.
  final Widget? menu;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final Widget cover = CoverImage(
      path: coverPath,
      letter: title,
      semanticLabel: title,
    );
    final Widget artistLine = Wrap(
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 4,
      children: <Widget>[
        if (onArtistTap != null)
          TextButton(onPressed: onArtistTap, child: Text(artist))
        else
          Text(artist),
        if (metaSuffix.isNotEmpty) Text(metaSuffix),
        if (quality != null && quality!.isNotEmpty) Chip(label: Text(quality!)),
      ],
    );
    final Widget actions = Wrap(
      spacing: 8,
      runSpacing: 8,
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
        ?menu,
      ],
    );
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth < 600) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: <Widget>[
              SizedBox(width: 160, height: 160, child: cover),
              const SizedBox(height: 12),
              Text(
                title,
                style: text.headlineSmall,
                textAlign: TextAlign.center,
              ),
              artistLine,
              const SizedBox(height: 8),
              actions,
            ],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            SizedBox(width: 200, height: 200, child: cover),
            const SizedBox(width: 24),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(title, style: text.headlineSmall),
                  artistLine,
                  const SizedBox(height: 12),
                  actions,
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}
