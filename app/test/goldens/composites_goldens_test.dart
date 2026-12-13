/// Composite-widget goldens (WP5.0): the album card grid, the track rows in
/// their three states, the action menu on desktop and compact, and the snackbar
/// with Undo.
///
/// They use the shared golden harness (real fonts, fixed sizes, DPR 1) and the
/// app's light theme, so a layout change is an intentional golden update.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/bridge/bridge.dart' show AlbumSummary;
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/golden_harness.dart';

ThemeData _theme() =>
    buildTheme(seed: const Color(0xFF6750A4), brightness: Brightness.light);

Widget _app(Widget home) => MaterialApp(
  theme: _theme(),
  debugShowCheckedModeBanner: false,
  home: Scaffold(body: home),
);

List<UiMenuSection> _menuSections() => <UiMenuSection>[
  UiMenuSection(
    actions: <UiMenuAction>[
      UiMenuAction(
        label: 'Play',
        icon: AzuroseIcons.playArrow,
        onSelected: () {},
      ),
      UiMenuAction(
        label: 'Play next',
        icon: AzuroseIcons.skipNext,
        shortcut: 'Ctrl+Enter',
        onSelected: () {},
      ),
      UiMenuAction(
        label: 'Add to queue',
        icon: AzuroseIcons.queueMusic,
        shortcut: 'Shift+Enter',
        onSelected: () {},
      ),
    ],
  ),
  UiMenuSection(
    actions: <UiMenuAction>[
      UiMenuAction(
        label: 'Add to favorites',
        icon: AzuroseIcons.favorite,
        shortcut: 'Ctrl+L',
        enabled: false,
        onSelected: () {},
      ),
      UiMenuAction(
        label: 'Add to playlist…',
        icon: AzuroseIcons.playlistPlay,
        shortcut: 'Ctrl+P',
        onSelected: () {},
      ),
    ],
  ),
  UiMenuSection(
    danger: true,
    actions: <UiMenuAction>[
      UiMenuAction(
        label: 'Remove from library…',
        icon: AzuroseIcons.close,
        danger: true,
        onSelected: () {},
      ),
    ],
  ),
];

Widget _albumGrid({required int columns}) => GridView.builder(
  padding: const EdgeInsets.all(24),
  gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
    crossAxisCount: columns,
    mainAxisSpacing: 20,
    crossAxisSpacing: 20,
    childAspectRatio: 0.72,
  ),
  itemCount: goldenAlbums.length,
  itemBuilder: (BuildContext context, int index) {
    final AlbumSummary album = goldenAlbums[index];
    return AlbumCard(
      title: album.name,
      subtitle: '${album.artist} · ${album.year}',
      quality: album.quality,
      letter: album.name,
      playTooltip: 'Play',
      onOpen: () {},
      onPlay: () {},
    );
  },
);

Widget _trackList() => ListView(
  padding: const EdgeInsets.all(24),
  children: <Widget>[
    TrackRow(
      title: goldenTracks[0].title,
      subtitle: goldenTracks[0].artist,
      number: goldenTracks[0].trackNumber,
      durationLabel: '3:52',
      menu: ActionMenuButton(
        tooltip: 'More options',
        sections: _menuSections(),
      ),
    ),
    TrackRow(
      title: goldenTracks[1].title,
      subtitle: goldenTracks[1].artist,
      number: goldenTracks[1].trackNumber,
      durationLabel: '4:18',
      isPlaying: true,
      playingSemanticLabel: 'Playing',
      menu: ActionMenuButton(
        tooltip: 'More options',
        sections: _menuSections(),
      ),
    ),
    TrackRow(
      title: goldenTracks[2].title,
      subtitle: goldenTracks[2].artist,
      number: goldenTracks[2].trackNumber,
      durationLabel: '4:04',
      isSelected: true,
      menu: ActionMenuButton(
        tooltip: 'More options',
        sections: _menuSections(),
      ),
    ),
  ],
);

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('album cards at 1920x1080', (WidgetTester tester) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(_albumGrid(columns: 6)),
    );
    await expectGolden(tester, key, 'widgets/album_cards_wide.png');
  });

  testWidgets('album cards at compact', (WidgetTester tester) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: compactSize,
      child: _app(_albumGrid(columns: 2)),
    );
    await expectGolden(tester, key, 'widgets/album_cards_compact.png');
  });

  testWidgets('track rows: normal, playing, selected', (
    WidgetTester tester,
  ) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(_trackList()),
    );
    await expectGolden(tester, key, 'widgets/track_rows_wide.png');
  });

  testWidgets('track rows at compact', (WidgetTester tester) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: compactSize,
      child: _app(_trackList()),
    );
    await expectGolden(tester, key, 'widgets/track_rows_compact.png');
  });

  testWidgets('action menu on desktop', (WidgetTester tester) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(
        Center(
          child: ActionMenuButton(
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    await tester.tap(find.byIcon(AzuroseIcons.moreVert));
    await tester.pumpAndSettle();
    await expectGolden(tester, key, 'widgets/action_menu_wide.png');
  });

  testWidgets('action menu as a bottom sheet on compact', (
    WidgetTester tester,
  ) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: compactSize,
      child: _app(
        Center(
          child: ActionMenuButton(
            tooltip: 'More options',
            sections: _menuSections(),
          ),
        ),
      ),
    );
    await tester.tap(find.byIcon(AzuroseIcons.moreVert));
    await tester.pumpAndSettle();
    await expectGolden(tester, key, 'widgets/action_menu_compact.png');
  });

  testWidgets('snackbar with Undo', (WidgetTester tester) async {
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: ProviderScope(
        child: MaterialApp(
          theme: _theme(),
          debugShowCheckedModeBanner: false,
          home: const Scaffold(
            body: ActionSnackBarHost(bottomInset: 96, child: SizedBox.expand()),
          ),
        ),
      ),
    );
    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(ActionSnackBarHost)),
    );
    container
        .read(actionSnackBarProvider)
        .show(
          SnackMessage(
            text: 'Removed “First Light” from the queue',
            actionLabel: 'Undo',
            onAction: () {},
          ),
        );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    await expectGolden(tester, key, 'widgets/snackbar_undo.png');
  });
}
