/// Desktop drag sources (WP5.14, UX_SPEC §5.4): album cards and album track
/// rows carry a [CatalogueDrag], and a multi-selection drags as one item with
/// a count badge.
@TestOn('vm')
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/catalogue_drag.dart';
import 'package:azurose/features/library/presentation/widgets/album_entry.dart';
import 'package:azurose/features/library/presentation/widgets/album_track_row.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/pump_app.dart';

Future<void> _pump(WidgetTester tester, Widget child) async {
  await tester.pumpWidget(
    ProviderScope(
      child: MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Scaffold(body: child),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

AlbumEntry _albumEntry() => AlbumEntry(
  album: testAlbum,
  grid: true,
  cardSubtitle: 'Artist · 2020',
  listSubtitle: 'Artist · 2020 · 2 tracks',
  durationLabel: '4 min',
  onOpen: () {},
  onPlay: () {},
  onToggleSelected: () {},
  onPlayNext: () {},
  onAddToQueue: () {},
);

AlbumTrackRow _trackRow({List<String>? dragTrackKeys}) => AlbumTrackRow(
  track: testTrackRow,
  index: 0,
  albumKey: testAlbum.key,
  albumArtist: 'Artist',
  mixedQuality: false,
  isPlaying: false,
  isSelected: false,
  onTap: () {},
  onToggleSelected: () {},
  dragTrackKeys: dragTrackKeys,
);

void main() {
  testWidgets('an album card drags its album key and track count', (
    WidgetTester tester,
  ) async {
    await _pump(tester, Center(child: _albumEntry()));

    final Finder finder = find.byType(Draggable<CatalogueDrag>);
    expect(finder, findsOneWidget);
    final CatalogueDrag drag = tester
        .widget<Draggable<CatalogueDrag>>(finder)
        .data!;
    expect(drag.albumKey, testAlbum.key);
    expect(drag.title, 'Album');
    expect(drag.count, testAlbum.trackCount);
    expect(drag.isAlbum, isTrue);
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

    final CatalogueDrag drag = tester
        .widget<Draggable<CatalogueDrag>>(find.byType(Draggable<CatalogueDrag>))
        .data!;
    expect(drag.trackKeys, <String>[testTrackRow.key]);
    expect(drag.albumKey, isNull);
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

    final CatalogueDrag drag = tester
        .widget<Draggable<CatalogueDrag>>(find.byType(Draggable<CatalogueDrag>))
        .data!;
    expect(drag.trackKeys, hasLength(3));
    expect(drag.count, 3);
    expect(drag.title, '3 tracks');
  });
}
