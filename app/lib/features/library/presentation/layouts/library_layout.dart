/// The Library destination's frame: its title, the in-page Albums / Artists / Tracks tabs
/// (UX_SPEC §2.1, §4.2) and the tab bodies.
///
/// P4 fills the Albums tab; Artists and Tracks keep the shared placeholder until P5.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose/features/library/presentation/sections/album_grid_section.dart';
import 'package:material_ui/material_ui.dart';

/// Library's header, tab bar and tab views.
class LibraryLayout extends StatelessWidget {
  const LibraryLayout({super.key});

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return DefaultTabController(
      length: 3,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
            child: Text(
              l10n.navLibrary,
              style: Theme.of(context).textTheme.headlineSmall,
            ),
          ),
          TabBar(
            // UX_SPEC §4.2 draws the three in-page tabs left-aligned, not stretched across a
            // 1920 px window. Scrollable + start keeps their natural width at every size class.
            isScrollable: true,
            tabAlignment: TabAlignment.start,
            tabs: <Widget>[
              Tab(text: l10n.libraryAlbumsTab),
              Tab(text: l10n.libraryArtistsTab),
              Tab(text: l10n.libraryTracksTab),
            ],
          ),
          const Expanded(
            child: TabBarView(
              children: <Widget>[
                AlbumGridSection(),
                PlaceholderBody(),
                PlaceholderBody(),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
