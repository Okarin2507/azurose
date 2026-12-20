/// Desktop Playlists parity (WP-DESK-3): 272 dp master sidebar, rounded
/// `secondaryContainer` selection pills, crisp detail header, and the
/// master/detail transition both with animations on and
/// `MediaQuery.disableAnimations` on.
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/pages/playlist_detail_page.dart';
import 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_detail_header_section.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_master_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_selection_tile.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlists_pane_switcher.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

const List<TrackRow> _rows = <TrackRow>[
  TrackRow(
    key: '/music/one.flac',
    title: 'One',
    artist: 'Artist',
    album: 'Album',
    durationS: 200,
    trackNumber: 1,
    discNumber: 1,
  ),
  TrackRow(
    key: '/music/two.flac',
    title: 'Two',
    artist: 'Artist',
    album: 'Album',
    durationS: 210,
    trackNumber: 2,
    discNumber: 1,
  ),
];

CollectionsSnapshot _collections() => const CollectionsSnapshot(
  generation: 1,
  liked: <String>['/music/one.flac'],
  playlists: <PlaylistData>[
    PlaylistData(
      id: 7,
      name: 'Road trip',
      trackIds: <String>['/music/one.flac', '/music/two.flac'],
    ),
  ],
  smart: <SmartPlaylistData>[
    SmartPlaylistData(
      id: 3,
      name: 'Recently added',
      matchAll: true,
      rules: <SmartRuleData>[
        SmartRuleData(field: 'added', op: 'within', value: '30d'),
      ],
      sort: 'added_desc',
      limit: 50,
    ),
  ],
);

Future<FakeBridge> _pumpPlaylists(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(seq: 1),
    playlistTracks: <int, List<TrackRow>>{7: _rows},
    smartPlaylistTracks: <int, List<TrackRow>>{3: _rows},
    likedTracks: _rows,
  );
  bridge.collectionsResult = _collections();
  addTearDown(bridge.dispose);
  final ProviderContainer container = ProviderContainer(
    overrides: [
      bridgeProvider.overrideWithValue(bridge),
      bridgeInfoProvider.overrideWithValue(testBridgeInfo),
    ],
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: const MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Scaffold(body: PlaylistsPage()),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  testWidgets(
    'wide layout uses the 272 dp master sidebar and selection pills',
    (WidgetTester tester) async {
      await _pumpPlaylists(tester);

      expect(find.byType(PlaylistMasterSection), findsOneWidget);
      expect(
        tester.getSize(find.byType(PlaylistMasterSection)).width,
        closeTo(272, 0.5),
      );

      final Finder tiles = find.byType(PlaylistSelectionTile);
      expect(tiles, findsNWidgets(3));
      final Finder selectedTile = tiles.first;
      final PlaylistSelectionTile selected = tester.widget(selectedTile);
      expect(selected.selected, isTrue);
      final ThemeData theme = Theme.of(tester.element(selectedTile));
      final AnimatedContainer pill = tester.widget(
        find.descendant(
          of: selectedTile,
          matching: find.byType(AnimatedContainer),
        ),
      );
      final ShapeDecoration decoration = pill.decoration! as ShapeDecoration;
      expect(decoration.color, theme.colorScheme.secondaryContainer);
      expect(decoration.shape, const StadiumBorder());
      expect(pill.duration, greaterThan(Duration.zero));

      final AnimatedSwitcher switcher = tester.widget(
        find
            .descendant(
              of: find.byType(PlaylistsPaneSwitcher),
              matching: find.byType(AnimatedSwitcher),
            )
            .first,
      );
      expect(switcher.duration, greaterThan(Duration.zero));
    },
  );

  testWidgets(
    'switching playlists animates the detail pane and header is bold',
    (WidgetTester tester) async {
      await _pumpPlaylists(tester);

      await tester.tap(find.text('Road trip').first);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(
        find.byType(PlaylistDetailPage),
        findsNWidgets(2),
        reason: 'fade + slide keeps the outgoing detail briefly',
      );
      await tester.pumpAndSettle();
      expect(find.byType(PlaylistDetailPage), findsOneWidget);
      final PlaylistDetailPage detail = tester.widget(
        find.byType(PlaylistDetailPage),
      );
      expect(detail.playlist, const PlaylistRef.custom(7));

      final Finder header = find.byType(PlaylistDetailHeaderSection);
      expect(header, findsOneWidget);
      final Text title = tester.widget(
        find.descendant(of: header, matching: find.text('Road trip')),
      );
      final ThemeData theme = Theme.of(tester.element(header));
      expect(title.style?.fontWeight, FontWeight.w700);
      expect(title.style?.fontSize, theme.textTheme.headlineSmall?.fontSize);
    },
  );

  testWidgets('disableAnimations snaps the pane switch and selection pill', (
    WidgetTester tester,
  ) async {
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    await _pumpPlaylists(tester);

    expect(
      find.descendant(
        of: find.byType(PlaylistsPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsNothing,
      reason: 'disableAnimations bypasses the transition entirely',
    );
    final AnimatedContainer pill = tester.widget(
      find
          .descendant(
            of: find.byType(PlaylistSelectionTile).first,
            matching: find.byType(AnimatedContainer),
          )
          .first,
    );
    expect(pill.duration, Duration.zero);

    await tester.tap(find.text('Recently added').first);
    await tester.pumpAndSettle();
    expect(
      tester
          .widget<PlaylistDetailPage>(find.byType(PlaylistDetailPage))
          .playlist,
      const PlaylistRef.smart(3),
    );
  });
}
