/// Desktop drag sources (WP5.14, UX_SPEC §5.4): album cards and album track
/// rows carry a [CatalogueDrag], a multi-selection drags as one item with a
/// count badge, and the existing tap/menu/modifier gestures still work.
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/sections/album_track_list_section.dart';
import 'package:azurose/features/library/presentation/widgets/album_entry.dart';
import 'package:azurose/features/library/presentation/widgets/album_track_row.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

Future<void> _pump(
  WidgetTester tester,
  Widget child, {
  bool desktop = true,
  FakeBridge? bridge,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(900, 700);
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        if (bridge != null) bridgeProvider.overrideWithValue(bridge),
        if (!desktop)
          capabilitiesProvider.overrideWithValue(
            const PlatformCapabilities(HostOs.android),
          ),
      ],
      child: MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Scaffold(body: child),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

AlbumEntry _albumEntry({
  bool grid = true,
  List<String>? dragAlbumKeys,
  int? dragCount,
  ActionMenuController? menuController,
  VoidCallback? onOpen,
}) => AlbumEntry(
  album: testAlbum,
  grid: grid,
  cardSubtitle: 'Artist · 2020',
  listSubtitle: 'Artist · 2020 · 2 tracks',
  durationLabel: '4 min',
  onOpen: onOpen ?? () {},
  onPlay: () {},
  onToggleSelected: () {},
  onPlayNext: () {},
  onAddToQueue: () {},
  dragAlbumKeys: dragAlbumKeys,
  dragCount: dragCount,
  menuController: menuController,
);

AlbumTrackRow _trackRow({
  List<String>? dragTrackKeys,
  ActionMenuController? menuController,
  VoidCallback? onTap,
}) => AlbumTrackRow(
  track: testTrackRow,
  index: 0,
  albumKey: testAlbum.key,
  albumArtist: 'Artist',
  mixedQuality: false,
  isPlaying: false,
  isSelected: false,
  onTap: onTap ?? () {},
  onToggleSelected: () {},
  dragTrackKeys: dragTrackKeys,
  menuController: menuController,
);

CatalogueDrag _dataOf(WidgetTester tester, {int index = 0}) => tester
    .widgetList<Draggable<CatalogueDrag>>(find.byType(Draggable<CatalogueDrag>))
    .elementAt(index)
    .data!;

const List<TrackRow> _albumRows = <TrackRow>[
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

Future<void> _pumpTrackList(
  WidgetTester tester, {
  required Set<int> selection,
}) async {
  final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
  addTearDown(bridge.dispose);
  await _pump(
    tester,
    AlbumTrackListSection(
      state: const AlbumTracksState(
        tracks: _albumRows,
        total: 2,
        generation: 1,
      ),
      albumKey: testAlbum.key,
      selection: LibrarySelection(selected: selection, anchor: 0),
      onTapRow: (_) {},
      onToggleRow: (_) {},
      onClearSelection: () {},
      menuControllerFor: (String key) => ActionMenuController(),
    ),
    bridge: bridge,
  );
}

void main() {
  testWidgets('an album card drags its album key and track count', (
    WidgetTester tester,
  ) async {
    await _pump(tester, Center(child: _albumEntry()));

    final CatalogueDrag drag = _dataOf(tester);
    expect(drag.albumKeys, <String>[testAlbum.key]);
    expect(drag.title, 'Album');
    expect(drag.count, testAlbum.trackCount);
    expect(drag.isAlbum, isTrue);
  });

  testWidgets('a multi-album card drags every key and the summed count', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      Center(
        child: _albumEntry(
          dragAlbumKeys: <String>['a\u001Fa', 'b\u001Fb'],
          dragCount: 5,
        ),
      ),
    );

    final CatalogueDrag drag = _dataOf(tester);
    expect(drag.albumKeys, <String>['a\u001Fa', 'b\u001Fb']);
    expect(drag.count, 5);
  });

  testWidgets('dragging an album shows the Material feedback with the count', (
    WidgetTester tester,
  ) async {
    await _pump(tester, Center(child: _albumEntry()));

    final TestGesture gesture = await tester.startGesture(
      tester.getCenter(find.text('Album')),
    );
    await gesture.moveBy(const Offset(40, 20));
    await tester.pump();

    expect(find.byType(Badge), findsOneWidget);
    expect(find.text('2 tracks'), findsOneWidget);

    await gesture.up();
    await tester.pumpAndSettle();
  });

  testWidgets('a single track row drags only its own key', (
    WidgetTester tester,
  ) async {
    await _pump(tester, _trackRow());

    final CatalogueDrag drag = _dataOf(tester);
    expect(drag.trackKeys, <String>[testTrackRow.key]);
    expect(drag.albumKeys, isEmpty);
    expect(drag.count, 1);
    expect(drag.title, 'One');
  });

  testWidgets('a selected row drags the whole multi-selection', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      _trackRow(
        dragTrackKeys: const <String>[
          '/music/one.flac',
          '/music/two.flac',
          '/music/three.flac',
        ],
      ),
    );

    final CatalogueDrag drag = _dataOf(tester);
    expect(drag.trackKeys, hasLength(3));
    expect(drag.count, 3);
    expect(drag.title, '3 tracks');
  });

  testWidgets('the album track list drags a multi-selection from any row', (
    WidgetTester tester,
  ) async {
    await _pumpTrackList(tester, selection: const <int>{0, 1});

    expect(_dataOf(tester, index: 0).trackKeys, <String>[
      '/music/one.flac',
      '/music/two.flac',
    ]);
    expect(_dataOf(tester, index: 1).trackKeys, <String>[
      '/music/one.flac',
      '/music/two.flac',
    ]);
  });

  testWidgets('an unselected album track row drags only itself', (
    WidgetTester tester,
  ) async {
    await _pumpTrackList(tester, selection: const <int>{0});

    expect(_dataOf(tester, index: 0).trackKeys, <String>['/music/one.flac']);
    expect(_dataOf(tester, index: 1).trackKeys, <String>['/music/two.flac']);
  });

  testWidgets('non-desktop hosts get no drag source', (
    WidgetTester tester,
  ) async {
    await _pump(tester, Center(child: _albumEntry()), desktop: false);

    expect(find.byType(Draggable<CatalogueDrag>), findsNothing);
    expect(find.text('Album'), findsOneWidget);
  });

  testWidgets('a plain tap still opens the album', (WidgetTester tester) async {
    int opened = 0;
    await _pump(
      tester,
      Center(child: _albumEntry(grid: false, onOpen: () => opened++)),
    );

    await tester.tap(find.text('Album'));
    await tester.pumpAndSettle();

    expect(opened, 1);
  });

  testWidgets('a Ctrl-click on a track row still reaches the row callback', (
    WidgetTester tester,
  ) async {
    int taps = 0;
    await _pump(tester, _trackRow(onTap: () => taps++));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.tap(find.text('One'));
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(taps, 1);
  });

  testWidgets('a right-click still opens the track row menu', (
    WidgetTester tester,
  ) async {
    final ActionMenuController controller = ActionMenuController();
    await _pump(tester, _trackRow(menuController: controller));

    await tester.tapAt(
      tester.getCenter(find.text('One')),
      buttons: kSecondaryButton,
    );
    await tester.pumpAndSettle();

    expect(find.text('Play'), findsWidgets);
  });
}
