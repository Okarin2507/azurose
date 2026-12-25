/// Responsive layout sweep for YouTube Music (WP10.2c): Desktop 1920×1080 and
/// Compact 360×800 at DPR 1×/2× in English and Vietnamese, with no overflow.
library;

import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/features/settings/presentation/sections/online_section.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';
import 'ytm_test_support.dart';

void _expectNoOverflow(WidgetTester tester, String stage) {
  final Object? exception = tester.takeException();
  expect(exception, isNull, reason: '$stage: $exception');
}

Future<void> _sweepYtm(
  WidgetTester tester, {
  required Size size,
  required double dpr,
  required String locale,
}) async {
  await pumpYtm(
    tester,
    size: size,
    devicePixelRatio: dpr,
    signedIn: true,
    uiState: <String, String>{languageUiKey: jsonEncode(locale)},
    configure: (FakeBridge b) {
      b.ytmFeedResult = ytmHomeFeed;
      b.ytmExploreResult = ytmExploreFeed;
      b.ytmLibraryResult = ytmLibraryFixture;
      b.ytmSearchResult = ytmSearchFixture;
      b.ytmAlbumResponder = (_) => ytmAlbumDetail;
      b.ytmPlaylistResponder = (_, _) => ytmPlaylistDetail;
      b.ytmArtistResponder = (_) => ytmArtistDetail;
    },
  );
  _expectNoOverflow(tester, 'home $size $locale');

  // Library with all four sections.
  await tester.tap(
    find.descendant(
      of: find.byType(YtmPage),
      matching: find.text(locale == 'vi' ? 'Thư viện' : 'Library'),
    ),
  );
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'library $size $locale');

  // Search.
  await tester.enterText(
    find.descendant(of: find.byType(YtmPage), matching: find.byType(SearchBar)),
    'query',
  );
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'search $size $locale');
  await tester.tap(
    find.byTooltip(locale == 'vi' ? 'Xóa tìm kiếm' : 'Clear search'),
  );
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'cleared search $size $locale');

  // Collection detail (album & playlist).
  containerOf(tester)
      .read(routerProvider)
      .go(
        YtmRoutes.collection(
          'MPREb_album_one',
          kind: YtmCollectionKind.album,
          title: 'Album One',
        ),
      );
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'album detail $size $locale');

  containerOf(tester)
      .read(routerProvider)
      .go(
        YtmRoutes.collection(
          'VLPL123',
          kind: YtmCollectionKind.playlist,
          title: 'Mix Playlist',
        ),
      );
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'playlist detail $size $locale');

  // Artist detail.
  containerOf(tester)
      .read(routerProvider)
      .go(YtmRoutes.artist('UC_artist_a', name: 'Artist A'));
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'artist detail $size $locale');

  // Settings → Online sources YTM controls.
  containerOf(tester).read(routerProvider).go('/settings/online');
  await tester.pumpAndSettle();
  _expectNoOverflow(tester, 'settings online $size $locale');
  expect(find.byType(OnlineSection), findsOneWidget);
}

void main() {
  for (final String locale in <String>['en', 'vi']) {
    testWidgets('desktop 1920x1080 $locale layout has no overflow', (
      WidgetTester tester,
    ) async {
      await _sweepYtm(
        tester,
        size: const Size(1920, 1080),
        dpr: 1,
        locale: locale,
      );
    });

    for (final double dpr in <double>[1, 2]) {
      testWidgets('compact 360x800 @${dpr}x $locale layout has no overflow', (
        WidgetTester tester,
      ) async {
        await _sweepYtm(
          tester,
          size: const Size(360, 800),
          dpr: dpr,
          locale: locale,
        );
      });
    }
  }

  for (final bool signedIn in <bool>[false, true]) {
    testWidgets(
      'non-compact 600x800 header has no overflow (signedIn=$signedIn)',
      (WidgetTester tester) async {
        await pumpYtm(
          tester,
          size: const Size(600, 800),
          signedIn: signedIn,
          configure: (FakeBridge b) {
            b.ytmFeedResult = ytmHomeFeed;
            b.ytmExploreResult = ytmExploreFeed;
            b.ytmLibraryResult = ytmLibraryFixture;
          },
        );
        _expectNoOverflow(tester, '600x800 signedIn=$signedIn');
      },
    );
  }
}
