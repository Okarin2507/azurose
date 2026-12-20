/// Desktop Library visual + expressive-animation parity (WP-DESK-2):
/// spring tab switching, the collapsible header panel, the artists card
/// grid, and the wide album/artist detail heroes.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/layouts/library_layout.dart';
import 'package:azurose/features/library/presentation/sections/album_grid_section.dart';
import 'package:azurose/features/library/presentation/sections/tracks_section.dart';
import 'package:azurose/features/library/presentation/sections/album_header_section.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/widgets/artist_detail_header.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

List<AlbumSummary> _albums(int count) => List<AlbumSummary>.generate(
  count,
  (int i) => AlbumSummary(
    key: 'Album $i\u001FArtist',
    name: 'Album $i',
    artist: 'Artist',
    year: 2020,
    trackCount: 1,
    durationS: 240,
  ),
);

const List<ArtistSummary> _artists = <ArtistSummary>[
  ArtistSummary(
    key: 'artist',
    name: 'Artist',
    albumCount: 1,
    trackCount: 2,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'second',
    name: 'Second Artist',
    albumCount: 2,
    trackCount: 5,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'third',
    name: 'Third Artist',
    albumCount: 3,
    trackCount: 9,
    newestAddedAt: 0,
  ),
];

const TrackRow _trackOne = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
  quality: 'FLAC / 24BIT / 96KHZ',
  artistKey: 'artist',
);

const TrackRow _trackTwo = TrackRow(
  key: '/music/two.flac',
  title: 'Two',
  artist: 'Artist',
  album: 'Album',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
  quality: 'FLAC / 24BIT / 96KHZ',
  artistKey: 'artist',
);

const AlbumSummary _detailAlbum = AlbumSummary(
  key: 'Album\u001FArtist',
  name: 'Album',
  artist: 'Artist',
  year: 2020,
  trackCount: 2,
  durationS: 440,
  artistKey: 'artist',
);

Finder _inTopBar(Finder matching) =>
    find.descendant(of: find.byType(DesktopTopNav), matching: matching);

Future<FakeBridge> _pumpDesktop(
  WidgetTester tester, {
  Size size = const Size(1000, 800),
  List<AlbumSummary>? albums,
  AppSettings? settings,
}) => pumpApp(
  tester,
  size: size,
  albums: albums ?? const <AlbumSummary>[_detailAlbum],
  artists: _artists,
  libraryTracks: const <TrackRow>[_trackOne, _trackTwo],
  albumTracks: <String, List<TrackRow>>{
    testAlbum.key: const <TrackRow>[_trackOne, _trackTwo],
  },
  artistTracks: <String, List<TrackRow>>{
    'artist': const <TrackRow>[_trackOne, _trackTwo],
  },
  settings: settings,
);

void main() {
  testWidgets(
    'desktop tabs cross-fade, settle, and preserve scroll state',
    (WidgetTester tester) async {
      await _pumpDesktop(tester, albums: _albums(60));
      final ScrollableState scrollable = tester.state<ScrollableState>(
        find.descendant(
          of: find.byType(GridView),
          matching: find.byType(Scrollable),
        ),
      );
      scrollable.position.jumpTo(240);
      await tester.pumpAndSettle();
      final double offset = scrollable.position.pixels;
      expect(offset, greaterThan(0));

      await tester.tap(_inTopBar(find.text('Artists')));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 40));
      expect(
        find.byType(ArtistListSection),
        findsOneWidget,
        reason: 'incoming tab is already built during the transition',
      );
      expect(
        find.byType(AlbumGridSection),
        findsOneWidget,
        reason: 'outgoing tab stays visible while the spring plays',
      );

      await tester.pumpAndSettle();
      expect(find.byType(ArtistListSection), findsOneWidget);
      expect(find.byType(AlbumGridSection), findsNothing);

      await tester.tap(_inTopBar(find.text('Albums')));
      await tester.pumpAndSettle();
      final ScrollableState restored = tester.state<ScrollableState>(
        find.descendant(
          of: find.byType(GridView),
          matching: find.byType(Scrollable),
        ),
      );
      expect(restored.position.pixels, closeTo(offset, 0.5));
    },
  );

  testWidgets('desktop tab switcher obeys disableAnimations', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(
      tester,
      settings: AppSettings.defaults().copyWith(enableAnimations: false),
    );
    expect(
      MediaQuery.disableAnimationsOf(tester.element(find.byType(LibraryLayout))),
      isTrue,
    );

    await tester.tap(_inTopBar(find.text('Artists')));
    await tester.pump();
    expect(find.byType(ArtistListSection), findsOneWidget);
    expect(find.byType(AlbumGridSection), findsNothing);
  });

  testWidgets('DesktopLibraryHeader animates its collapsible panel', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester);
    final Finder header = find.byType(DesktopLibraryHeader);
    final double closedHeight = tester.getSize(header).height;
    final AnimatedSize size = tester.widget<AnimatedSize>(
      find.descendant(of: header, matching: find.byType(AnimatedSize)),
    );
    expect(size.duration, const Duration(milliseconds: 320));
    Finder headerField() => find.descendant(
      of: header,
      matching: find.byType(TextField),
    );
    expect(headerField(), findsNothing);

    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));
    final double midHeight = tester.getSize(header).height;
    expect(headerField(), findsOneWidget);
    expect(midHeight, greaterThan(closedHeight));
    await tester.pumpAndSettle();
    final double openHeight = tester.getSize(header).height;
    expect(openHeight, greaterThan(midHeight));
    expect(find.text('Filter albums'), findsOneWidget);

    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));
    expect(
      headerField(),
      findsOneWidget,
      reason: 'the panel stays mounted while its collapse animation plays',
    );
    await tester.pumpAndSettle();
    expect(headerField(), findsNothing);
  });

  testWidgets('DesktopLibraryHeader panel snaps when animations are disabled', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(
      tester,
      settings: AppSettings.defaults().copyWith(enableAnimations: false),
    );
    final Finder header = find.byType(DesktopLibraryHeader);
    expect(
      find.descendant(of: header, matching: find.byType(AnimatedSize)),
      findsNothing,
      reason: 'reduce motion renders the panel without animation wrappers',
    );
    Finder headerField() => find.descendant(
      of: header,
      matching: find.byType(TextField),
    );

    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pump();
    expect(headerField(), findsOneWidget);
    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pump();
    expect(headerField(), findsNothing);
  });

  testWidgets('wide desktop artists render as tonal cards in list-detail', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester, size: const Size(1000, 800));
    await tester.tap(_inTopBar(find.text('Artists')));
    await tester.pumpAndSettle();

    final Finder section = find.byType(ArtistListSection);
    final Finder list = find.descendant(
      of: section,
      matching: find.byType(ListView),
    );
    expect(list, findsOneWidget);
    final List<Card> cards = tester
        .widgetList<Card>(
          find.descendant(of: list, matching: find.byType(Card)),
        )
        .toList();
    expect(cards, hasLength(3));
    final ColorScheme scheme = Theme.of(
      tester.element(section),
    ).colorScheme;
    expect(cards.first.color, scheme.surfaceContainerLow);
    final List<CoverImage> covers = tester
        .widgetList<CoverImage>(
          find.descendant(of: list, matching: find.byType(CoverImage)),
        )
        .toList();
    expect(covers, isNotEmpty);
    expect(covers.every((CoverImage c) => c.decodeExtent == 48), isTrue);
  });

  testWidgets('compact mobile artists stay list rows', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester, size: const Size(400, 800));
    await tester.tap(find.text('Artists'));
    await tester.pumpAndSettle();

    final Finder section = find.byType(ArtistListSection);
    expect(
      find.descendant(of: section, matching: find.byType(GridView)),
      findsNothing,
    );
    expect(
      find.descendant(of: section, matching: find.byType(ListView)),
      findsOneWidget,
    );
    expect(
      find.descendant(of: section, matching: find.byType(ListTile)),
      findsNWidgets(3),
    );
  });

  testWidgets('wide album detail hero is polished with a bottom divider', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester);
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(testAlbum.key));
    await tester.pumpAndSettle();

    final Finder header = find.byType(AlbumHeaderSection);
    final ColorScheme scheme = Theme.of(
      tester.element(header),
    ).colorScheme;
    final TextTheme text = Theme.of(tester.element(header)).textTheme;
    final Text title = tester.widget<Text>(
      find.descendant(of: header, matching: find.text('Album')).first,
    );
    expect(title.style?.fontWeight, FontWeight.w700);
    expect(title.style?.fontSize, text.headlineMedium?.fontSize);
    final TextButton artistLink = tester.widget<TextButton>(
      find.descendant(
        of: header,
        matching: find.widgetWithText(TextButton, 'Artist'),
      ),
    );
    expect(artistLink.onPressed, isNotNull);
    expect(
      find.descendant(
        of: header,
        matching: find.textContaining('2020 · 2 tracks'),
      ),
      findsOneWidget,
    );
    final Chip quality = tester.widget<Chip>(
      find.descendant(of: header, matching: find.byType(Chip)),
    );
    expect(quality.backgroundColor, scheme.secondaryContainer);
    expect(
      find.descendant(of: header, matching: find.byType(Divider)),
      findsOneWidget,
    );
    final CoverImage cover = tester.widget<CoverImage>(
      find.descendant(of: header, matching: find.byType(CoverImage)).first,
    );
    expect(cover.decodeExtent, 220);
  });

  testWidgets('wide artist detail hero uses a generous circular portrait', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester);
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.artist('artist'));
    await tester.pumpAndSettle();

    final Finder header = find.byType(ArtistDetailHeader);
    final CoverImage portrait = tester.widget<CoverImage>(
      find.descendant(of: header, matching: find.byType(CoverImage)).first,
    );
    expect(portrait.decodeExtent, 200);
    final Text name = tester.widget<Text>(
      find.descendant(of: header, matching: find.text('Artist')),
    );
    expect(name.style?.fontWeight, FontWeight.w700);
    expect(
      find.descendant(
        of: header,
        matching: find.text('1 album · 2 tracks'),
      ),
      findsOneWidget,
    );
    expect(
      find.descendant(of: header, matching: find.byType(Divider)),
      findsOneWidget,
    );
    expect(
      find.descendant(of: header, matching: find.byType(Card)),
      findsOneWidget,
    );
  });

  testWidgets('compact detail heroes keep the gradient, no desktop divider', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester, size: const Size(400, 800));
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(testAlbum.key));
    await tester.pumpAndSettle();
    expect(
      find.descendant(
        of: find.byType(AlbumHeaderSection),
        matching: find.byType(Divider),
      ),
      findsNothing,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.artist('artist'));
    await tester.pumpAndSettle();
    expect(
      find.descendant(
        of: find.byType(ArtistDetailHeader),
        matching: find.byType(Divider),
      ),
      findsNothing,
    );
  });

  testWidgets('wide Tracks rows sit inside the 24 dp desktop gutter', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();
    final Finder listView = find.descendant(
      of: find.byType(TracksSection),
      matching: find.byType(ListView),
    );
    final ListView widget = tester.widget<ListView>(listView);
    expect(widget.padding, const EdgeInsets.fromLTRB(8, 8, 8, 24));
  });

  testWidgets('albums filter state survives a desktop tab round trip', (
    WidgetTester tester,
  ) async {
    await _pumpDesktop(tester);
    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pumpAndSettle();
    final Finder headerField = find.descendant(
      of: find.byType(DesktopLibraryHeader),
      matching: find.byType(TextField),
    );
    await tester.enterText(headerField, 'Album');
    await tester.pumpAndSettle();

    await tester.tap(_inTopBar(find.text('Artists')));
    await tester.pumpAndSettle();
    await tester.tap(_inTopBar(find.text('Albums')));
    await tester.pumpAndSettle();

    final TextField restored = tester.widget<TextField>(
      find.descendant(
        of: find.byType(DesktopLibraryHeader),
        matching: find.byType(TextField),
      ),
    );
    expect(restored.controller?.text, 'Album');
  });
}
