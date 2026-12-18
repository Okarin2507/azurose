/// YouTube Music search (WP10.2c): filter chips (All / Songs / Albums /
/// Artists / Playlists), debounced input, clear to return, continuation and
/// strict YTM-only playback.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import 'ytm_test_support.dart';

Finder _ytmSearchBar() =>
    find.descendant(of: find.byType(YtmPage), matching: find.byType(SearchBar));

void main() {
  testWidgets('search chips and All/single-scope results', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResult = ytmSearchFixture;
      },
    );

    await tester.enterText(_ytmSearchBar(), 'daft punk');
    await tester.pumpAndSettle();

    for (final String chip in <String>[
      'All',
      'Songs',
      'Albums',
      'Artists',
      'Playlists',
    ]) {
      expect(find.widgetWithText(FilterChip, chip), findsOneWidget);
    }

    final List<BridgeCall> calls = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmSearch')
        .toList(growable: false);
    expect(calls, hasLength(4));
    expect(
      calls.map(
        (BridgeCall c) => (c.argument! as Map<String, Object?>)['filter'],
      ),
      containsAll(<String>['songs', 'albums', 'artists', 'playlists']),
    );
    expect(find.text('First Song'), findsOneWidget);
    expect(find.text('Album One'), findsWidgets);
    expect(find.text('Artist A'), findsWidgets);
    expect(find.text('Mix Playlist'), findsOneWidget);

    bridge.calls.clear();
    await tester.tap(find.widgetWithText(FilterChip, 'Albums'));
    await tester.pumpAndSettle();
    final List<BridgeCall> albumCalls = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmSearch')
        .toList(growable: false);
    expect(albumCalls, hasLength(1));
    expect(
      (albumCalls.single.argument! as Map<String, Object?>)['filter'],
      'albums',
    );
    expect(find.text('Album One'), findsWidgets);
    expect(find.text('First Song'), findsNothing);

    await tester.tap(find.byTooltip('Clear search'));
    await tester.pumpAndSettle();
    expect(find.text('Made for you'), findsOneWidget);
    expect(_ytmSearchBar(), findsOneWidget);
  });

  testWidgets('debounced input only searches the latest query', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResult = ytmSearchFixture;
        b.ytmSearchResponder =
            (String query, YtmSearchFilter filter, String? continuation) =>
                YtmSearchResults(
                  tracks: filter == YtmSearchFilter.songs
                      ? const <YtmTrack>[ytmTrack1]
                      : const <YtmTrack>[],
                  albums: const <YtmAlbumCard>[],
                  artists: const <YtmArtistCard>[],
                  playlists: const <YtmPlaylistCard>[],
                );
      },
    );
    await tester.enterText(_ytmSearchBar(), 'a');
    await tester.pump(const Duration(milliseconds: 100));
    await tester.enterText(_ytmSearchBar(), 'ab');
    await tester.pumpAndSettle();

    final List<String> queries = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmSearch')
        .map(
          (BridgeCall c) =>
              (c.argument! as Map<String, Object?>)['query']! as String,
        )
        .toList(growable: false);
    expect(queries, isNotEmpty);
    expect(queries.toSet(), <String>{'ab'});
    expect(find.text('First Song'), findsOneWidget);
  });

  testWidgets('continuation loads the next page and dedupes', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResponder =
            (String query, YtmSearchFilter filter, String? continuation) {
              if (filter != YtmSearchFilter.songs) {
                return const YtmSearchResults(
                  tracks: <YtmTrack>[],
                  albums: <YtmAlbumCard>[],
                  artists: <YtmArtistCard>[],
                  playlists: <YtmPlaylistCard>[],
                );
              }
              if (continuation == null) {
                return const YtmSearchResults(
                  tracks: <YtmTrack>[ytmTrack1],
                  albums: <YtmAlbumCard>[],
                  artists: <YtmArtistCard>[],
                  playlists: <YtmPlaylistCard>[],
                  continuation: 'search-next',
                );
              }
              return const YtmSearchResults(
                tracks: <YtmTrack>[ytmTrack2],
                albums: <YtmAlbumCard>[],
                artists: <YtmArtistCard>[],
                playlists: <YtmPlaylistCard>[],
              );
            };
      },
    );
    await tester.enterText(_ytmSearchBar(), 'query');
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilterChip, 'Songs'));
    await tester.pumpAndSettle();
    expect(find.text('First Song'), findsOneWidget);
    expect(find.text('Load more'), findsOneWidget);

    bridge.calls.clear();
    await tester.tap(find.text('Load more'));
    await tester.pumpAndSettle();
    expect(find.text('First Song'), findsOneWidget);
    expect(find.text('Second Song'), findsOneWidget);
    expect(find.text('Load more'), findsNothing);
    final List<Object?> continuations = bridge.calls
        .where((BridgeCall c) => c.name == 'ytmSearch')
        .map(
          (BridgeCall c) =>
              (c.argument! as Map<String, Object?>)['continuation'],
        )
        .toList(growable: false);
    expect(continuations, <Object?>['search-next']);
  });

  testWidgets(
    'multi-filter pagination only requests filters with continuations',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpYtm(
        tester,
        configure: (FakeBridge b) {
          b.ytmFeedResult = ytmHomeFeed;
          b.ytmSearchResponder =
              (String query, YtmSearchFilter filter, String? continuation) {
                if (filter == YtmSearchFilter.songs) {
                  if (continuation == null) {
                    return const YtmSearchResults(
                      tracks: <YtmTrack>[ytmTrack1],
                      albums: <YtmAlbumCard>[],
                      artists: <YtmArtistCard>[],
                      playlists: <YtmPlaylistCard>[],
                      continuation: 'songs-next',
                    );
                  }
                  return const YtmSearchResults(
                    tracks: <YtmTrack>[ytmTrack2],
                    albums: <YtmAlbumCard>[],
                    artists: <YtmArtistCard>[],
                    playlists: <YtmPlaylistCard>[],
                  );
                }
                return const YtmSearchResults(
                  tracks: <YtmTrack>[],
                  albums: <YtmAlbumCard>[],
                  artists: <YtmArtistCard>[],
                  playlists: <YtmPlaylistCard>[],
                );
              };
        },
      );
      await tester.enterText(_ytmSearchBar(), 'query');
      await tester.pumpAndSettle();
      expect(find.text('First Song'), findsOneWidget);
      expect(find.text('Load more'), findsOneWidget);

      bridge.calls.clear();
      await tester.tap(find.text('Load more'));
      await tester.pumpAndSettle();
      expect(find.text('First Song'), findsOneWidget);
      expect(find.text('Second Song'), findsOneWidget);
      expect(find.text('Load more'), findsNothing);
      final List<BridgeCall> calls = bridge.calls
          .where((BridgeCall c) => c.name == 'ytmSearch')
          .toList(growable: false);
      expect(calls, hasLength(1));
      final Map<String, Object?> args =
          calls.single.argument! as Map<String, Object?>;
      expect(args['filter'], 'songs');
      expect(args['continuation'], 'songs-next');
    },
  );

  testWidgets('a repeated continuation token is dropped', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResponder =
            (String query, YtmSearchFilter filter, String? continuation) {
              if (filter != YtmSearchFilter.songs) {
                return const YtmSearchResults(
                  tracks: <YtmTrack>[],
                  albums: <YtmAlbumCard>[],
                  artists: <YtmArtistCard>[],
                  playlists: <YtmPlaylistCard>[],
                );
              }
              return const YtmSearchResults(
                tracks: <YtmTrack>[ytmTrack1],
                albums: <YtmAlbumCard>[],
                artists: <YtmArtistCard>[],
                playlists: <YtmPlaylistCard>[],
                continuation: 'same-token',
              );
            };
      },
    );
    await tester.enterText(_ytmSearchBar(), 'query');
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilterChip, 'Songs'));
    await tester.pumpAndSettle();
    expect(find.text('Load more'), findsOneWidget);

    bridge.calls.clear();
    await tester.tap(find.text('Load more'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'ytmSearch'),
      hasLength(1),
    );
    expect(find.text('Load more'), findsNothing);
  });

  testWidgets('search surfaces a partial authExpired failure', (
    WidgetTester tester,
  ) async {
    await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResponder =
            (String query, YtmSearchFilter filter, String? continuation) {
              if (filter == YtmSearchFilter.albums) {
                throw const rust_engine.BridgeError(
                  code: rust_engine.BridgeErrorCode.ytmAuthExpired,
                  message: 'expired',
                );
              }
              if (filter == YtmSearchFilter.songs) {
                return const YtmSearchResults(
                  tracks: <YtmTrack>[ytmTrack1],
                  albums: <YtmAlbumCard>[],
                  artists: <YtmArtistCard>[],
                  playlists: <YtmPlaylistCard>[],
                );
              }
              return const YtmSearchResults(
                tracks: <YtmTrack>[],
                albums: <YtmAlbumCard>[],
                artists: <YtmArtistCard>[],
                playlists: <YtmPlaylistCard>[],
              );
            };
      },
    );
    await tester.enterText(_ytmSearchBar(), 'query');
    await tester.pumpAndSettle();
    expect(find.text('Your YouTube Music sign-in expired'), findsOneWidget);
    expect(find.text('Sign in'), findsOneWidget);
  });

  testWidgets('search surfaces offline when every result list is empty', (
    WidgetTester tester,
  ) async {
    await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResponder =
            (String query, YtmSearchFilter filter, String? continuation) {
              if (filter == YtmSearchFilter.albums) {
                throw const rust_engine.BridgeError(
                  code: rust_engine.BridgeErrorCode.ytmOffline,
                  message: 'offline',
                );
              }
              return const YtmSearchResults(
                tracks: <YtmTrack>[],
                albums: <YtmAlbumCard>[],
                artists: <YtmArtistCard>[],
                playlists: <YtmPlaylistCard>[],
              );
            };
      },
    );
    await tester.enterText(_ytmSearchBar(), 'query');
    await tester.pumpAndSettle();
    expect(find.text("Can't reach YouTube Music"), findsOneWidget);
  });

  testWidgets('a leading space typed in the field is not deleted', (
    WidgetTester tester,
  ) async {
    await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResult = ytmSearchFixture;
      },
    );
    Finder editable() => find.descendant(
      of: _ytmSearchBar(),
      matching: find.byType(EditableText),
    );
    await tester.enterText(_ytmSearchBar(), ' ');
    await tester.pumpAndSettle();
    expect(
      tester.widget<EditableText>(editable()).controller.text,
      ' ',
      reason: 'whitespace-only input stays as typed',
    );
    await tester.enterText(_ytmSearchBar(), ' song');
    await tester.pumpAndSettle();
    expect(tester.widget<EditableText>(editable()).controller.text, ' song');
  });

  testWidgets('tapping a song result plays only through YTM bridge methods', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpYtm(
      tester,
      configure: (FakeBridge b) {
        b.ytmFeedResult = ytmHomeFeed;
        b.ytmSearchResult = ytmSearchFixture;
      },
    );
    await tester.enterText(_ytmSearchBar(), 'song');
    await tester.pumpAndSettle();
    await tester.tap(find.text('First Song'));
    await tester.pumpAndSettle();

    final BridgeCall playCall = bridge.calls.singleWhere(
      (BridgeCall c) => c.name == 'ytmPlayTracks',
    );
    expect((playCall.argument! as Map<String, Object?>)['startIndex'], 0);
    expect((playCall.argument! as Map<String, Object?>)['sourceTitle'], 'song');
    for (final String forbidden in <String>[
      'playTracks',
      'insertPlayNext',
      'addToQueue',
      'toggleLikeTracks',
      'playScope',
    ]) {
      expect(
        bridge.calls.where((BridgeCall c) => c.name == forbidden),
        isEmpty,
        reason: '$forbidden must never be called for YTM tracks',
      );
    }
  });
}
