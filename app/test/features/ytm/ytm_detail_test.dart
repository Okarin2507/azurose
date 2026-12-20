/// YouTube Music collection & artist detail pages (WP10.2c): album/playlist
/// metadata, Play / Shuffle / Start radio, overflow actions, like toggling,
/// playlist continuation and strict no-local-mutation isolation.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';
import 'ytm_test_support.dart';

void _expectNoLocalMutations(FakeBridge bridge) {
  for (final String forbidden in <String>[
    'playTracks',
    'playAlbum',
    'playScope',
    'insertPlayNext',
    'addToQueue',
    'toggleLikeTracks',
    'togglePlaylistTracks',
  ]) {
    expect(
      bridge.calls.where((BridgeCall c) => c.name == forbidden),
      isEmpty,
      reason: '$forbidden must never run for YTM',
    );
  }
}

Future<void> _openTrackMenu(WidgetTester tester, int index) async {
  final Finder menus = find.descendant(
    of: find.byType(YtmCollectionDetailPage),
    matching: find.byType(ActionMenuButton),
  );
  await tester.tap(menus.at(index));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('album detail shows header and dispatches YTM actions only', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmAlbumResponder = (_) => ytmAlbumDetail;
        b.ytmFeedResult = ytmHomeFeed;
      },
      location: YtmRoutes.collection(
        'MPREb_album_one',
        kind: YtmCollectionKind.album,
        title: 'Album One',
      ),
    );
    expect(find.byType(YtmCollectionDetailPage), findsOneWidget);
    expect(find.text('Album One'), findsWidgets);
    expect(find.text('An album description'), findsOneWidget);
    expect(find.text('2024 · 2 tracks'), findsOneWidget);
    expect(
      bridge.calls
          .singleWhere((BridgeCall c) => c.name == 'ytmAlbumDetail')
          .argument,
      'MPREb_album_one',
    );

    await tester.tap(find.text('First Song'));
    await tester.pumpAndSettle();
    final BridgeCall play = bridge.calls.singleWhere(
      (BridgeCall c) => c.name == 'ytmPlayTracks',
    );
    expect((play.argument! as Map<String, Object?>)['startIndex'], 0);
    expect(
      (play.argument! as Map<String, Object?>)['sourceTitle'],
      'Album One',
    );
    expect(
      ((play.argument! as Map<String, Object?>)['tracks']! as List<Object?>),
      hasLength(2),
    );

    await tester.tap(find.text('Start radio'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmStartRadio'),
      hasLength(1),
    );

    await _openTrackMenu(tester, 0);
    expect(find.text('Play next'), findsOneWidget);
    expect(find.text('Add to queue'), findsOneWidget);
    expect(find.text('Start radio'), findsWidgets);
    expect(find.text('Open in YouTube Music'), findsOneWidget);
    expect(find.text('Like'), findsNothing);
    await tester.tap(find.text('Play next'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmPlayNext'),
      hasLength(1),
    );

    await _openTrackMenu(tester, 0);
    await tester.tap(find.text('Add to queue'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmAddToQueue'),
      hasLength(1),
    );

    await _openTrackMenu(tester, 0);
    await tester.tap(find.text('Open in YouTube Music'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls
          .singleWhere((BridgeCall c) => c.name == 'ytmOpenInBrowser')
          .argument,
      'dQw4w9WgXcQ',
    );
    _expectNoLocalMutations(bridge);
  });

  testWidgets('signed-in track menu toggles Like / Unlike', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      signedIn: true,
      configure: (FakeBridge b) {
        b.ytmAlbumResponder = (_) => ytmAlbumDetail;
        b.ytmFeedResult = ytmHomeFeed;
      },
      location: YtmRoutes.collection(
        'MPREb_album_one',
        kind: YtmCollectionKind.album,
        title: 'Album One',
      ),
    );
    await _openTrackMenu(tester, 0);
    await tester.tap(find.text('Like'));
    await tester.pumpAndSettle();
    BridgeCall like = bridge.calls.singleWhere(
      (BridgeCall c) => c.name == 'ytmSetLikeStatus',
    );
    expect(like.argument, <String, Object>{
      'videoId': 'dQw4w9WgXcQ',
      'liked': true,
    });

    await _openTrackMenu(tester, 0);
    expect(find.text('Unlike'), findsOneWidget);
    await tester.tap(find.text('Unlike'));
    await tester.pumpAndSettle();
    final List<BridgeCall> likes = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmSetLikeStatus')
        .toList(growable: false);
    expect(likes, hasLength(2));
    expect(likes.last.argument, <String, Object>{
      'videoId': 'dQw4w9WgXcQ',
      'liked': false,
    });
    _expectNoLocalMutations(bridge);
  });

  testWidgets('playlist detail loads continuation pages', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmPlaylistResponder = (String id, String? continuation) {
          if (continuation == null) {
            return ytmPlaylistDetail;
          }
          return const YtmCollectionDetail(
            browseId: 'VLPL123',
            title: 'Mix Playlist',
            subtitle: 'Artist A',
            description: 'A playlist description',
            isAlbum: false,
            tracks: <YtmTrack>[ytmTrack3],
          );
        };
        b.ytmFeedResult = ytmHomeFeed;
      },
      location: YtmRoutes.collection(
        'VLPL123',
        kind: YtmCollectionKind.playlist,
        title: 'Mix Playlist',
      ),
    );
    expect(find.text('Mix Playlist'), findsWidgets);
    expect(find.text('Load more'), findsOneWidget);
    expect(find.text('Third Song'), findsNothing);

    await tester.tap(find.text('Load more'));
    await tester.pumpAndSettle();
    expect(find.text('Third Song'), findsOneWidget);
    expect(find.text('Load more'), findsNothing);
    final List<Object?> continuations = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmPlaylistDetail')
        .map(
          (BridgeCall c) =>
              (c.argument! as Map<String, Object?>)['continuation'],
        )
        .toList(growable: false);
    expect(continuations, <Object?>[null, 'playlist-more']);
  });

  testWidgets(
    'artist detail shows Top songs, Albums and Singles and navigates',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpYtm(
        tester,
        configure: (FakeBridge b) {
          b.ytmArtistResponder = (_) => ytmArtistDetail;
          b.ytmAlbumResponder = (_) => ytmAlbumDetail;
          b.ytmFeedResult = ytmHomeFeed;
        },
        location: YtmRoutes.artist('UC_artist_a', name: 'Artist A'),
      );
      expect(find.text('Artist A'), findsWidgets);
      expect(find.text('An artist biography'), findsOneWidget);
      expect(find.text('1.2M subscribers'), findsOneWidget);
      expect(find.text('Top songs'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(YtmArtistDetailPage),
          matching: find.text('Albums'),
        ),
        findsOneWidget,
      );
      expect(find.text('Singles & EPs'), findsOneWidget);
      expect(find.text('Single One'), findsOneWidget);
      expect(
        bridge.calls
            .singleWhere((BridgeCall c) => c.name == 'ytmArtistDetail')
            .argument,
        'UC_artist_a',
      );

      await tester.tap(find.text('First Song'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmPlayTracks'),
        hasLength(1),
      );
      await tester.tap(find.text('Start radio'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmStartRadio'),
        hasLength(1),
      );

      await tester.tap(find.text('Album One').first);
      await tester.pumpAndSettle();
      expect(find.byType(YtmCollectionDetailPage), findsOneWidget);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'ytmAlbumDetail'),
        hasLength(1),
      );
      _expectNoLocalMutations(bridge);
    },
  );

  testWidgets('detail route keeps browseId through the router', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    containerOf(tester)
        .read(routerProvider)
        .go(
          '/ytm/collection/album%2Fspecial?kind=album&title=Weird%20%26%20Title',
        );
    await tester.pumpAndSettle();
    expect(
      tester
          .widget<YtmCollectionDetailPage>(find.byType(YtmCollectionDetailPage))
          .browseId,
      'album/special',
    );
  });
}
