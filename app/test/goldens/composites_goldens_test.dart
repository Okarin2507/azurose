/// Composite-widget goldens (WP5.0): the album card grid, the track rows in
/// their three states, the action menu on desktop and compact, and the snackbar
/// with Undo.
///
/// They use the shared golden harness (real fonts, fixed sizes, DPR 1) and the
/// app's light theme, so a layout change is an intentional golden update.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'dart:io';
import 'dart:ui' as ui show Codec, Image, instantiateImageCodec;
import 'dart:ui' show Locale, PointerDeviceKind;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart' show AlbumSummary;
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/golden_harness.dart';

ThemeData _theme() =>
    buildTheme(seed: const Color(0xFF6750A4), brightness: Brightness.light);

Widget _app(Widget home) => MaterialApp(
  theme: _theme(),
  debugShowCheckedModeBanner: false,
  home: Scaffold(body: home),
);

List<UiMenuSection> _realMenuSections(ProviderContainer container) {
  final CatalogueCommands commands = container.read(catalogueCommandsProvider);
  final AppLocalizations l10n = lookupAppLocalizations(const Locale('en'));
  return TrackActions.menu(
    commands,
    l10n,
    const TrackTarget(
      trackKey: '/music/one.flac',
      title: 'First Light',
      onGoToAlbum: _noop,
      onGoToArtist: _noop,
    ),
  );
}

void _noop() {}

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

Widget _trackList(List<UiMenuSection> sections) => ListView(
  padding: const EdgeInsets.all(24),
  children: <Widget>[
    TrackRow(
      title: goldenTracks[0].title,
      subtitle: goldenTracks[0].artist,
      number: goldenTracks[0].trackNumber,
      durationLabel: '3:52',
      menu: ActionMenuButton(tooltip: 'More options', sections: sections),
    ),
    TrackRow(
      title: goldenTracks[1].title,
      subtitle: goldenTracks[1].artist,
      number: goldenTracks[1].trackNumber,
      durationLabel: '4:18',
      isPlaying: true,
      playingSemanticLabel: 'Playing',
      menu: ActionMenuButton(tooltip: 'More options', sections: sections),
    ),
    TrackRow(
      title: goldenTracks[2].title,
      subtitle: goldenTracks[2].artist,
      number: goldenTracks[2].trackNumber,
      durationLabel: '4:04',
      isSelected: true,
      menu: ActionMenuButton(tooltip: 'More options', sections: sections),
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

  testWidgets('album card hover and a real fixture cover', (
    WidgetTester tester,
  ) async {
    expect(
      File('test/support/fixtures/cover.png').existsSync(),
      isTrue,
      reason: 'fixture cover must resolve from the app directory',
    );
    final ui.Image cover = (await tester.runAsync(() async {
      final bytes = await File('test/support/fixtures/cover.png').readAsBytes();
      final ui.Codec codec = await ui.instantiateImageCodec(bytes);
      return (await codec.getNextFrame()).image;
    }))!;
    addTearDown(cover.dispose);
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(
        Center(
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              const SizedBox(
                width: 280,
                height: 360,
                child: AlbumCard(
                  title: 'Afterglow',
                  subtitle: 'The Lanterns · 2021',
                  quality: 'FLAC / 24BIT / 96KHZ',
                  letter: 'Afterglow',
                  playTooltip: 'Play',
                  onPlay: _noop,
                ),
              ),
              const SizedBox(width: 32),
              SizedBox(
                width: 280,
                height: 360,
                child: AlbumCard(
                  title: 'Blue Hour',
                  subtitle: 'Mira Vale · 2019',
                  quality: 'FLAC / 16BIT / 44.1KHZ',
                  coverOverride: RawImage(image: cover, fit: BoxFit.cover),
                  letter: 'Blue Hour',
                  onOpen: _noop,
                ),
              ),
            ],
          ),
        ),
      ),
    );
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard).first));
    await tester.pumpAndSettle();
    expect(find.byIcon(AzuroseIcons.playArrow), findsOneWidget);
    await expectGolden(tester, key, 'widgets/album_card_states.png');
  });

  testWidgets('track rows: normal, playing, selected', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(_trackList(_realMenuSections(container))),
    );
    await expectGolden(tester, key, 'widgets/track_rows_wide.png');
  });

  testWidgets('track rows at compact', (WidgetTester tester) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: compactSize,
      child: _app(_trackList(_realMenuSections(container))),
    );
    await expectGolden(tester, key, 'widgets/track_rows_compact.png');
  });

  testWidgets('action menu on desktop', (WidgetTester tester) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: desktopSize,
      child: _app(
        Center(
          child: ActionMenuButton(
            tooltip: 'More options',
            sections: _realMenuSections(container),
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
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final GlobalKey key = await pumpInBoundary(
      tester,
      size: compactSize,
      child: _app(
        Center(
          child: ActionMenuButton(
            tooltip: 'More options',
            sections: _realMenuSections(container),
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
