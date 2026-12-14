/// Applies and verifies the `AZUROSE_SHOT` steps (WP4.5).
///
/// The driver uses exactly what a user would: the go_router instance, the library's first-album
/// provider and the player controller. It never calls the bridge to fake UI state. After each
/// step the host calls [verify], so a controller that swallowed a failed command (play, toggle,
/// next) or a navigation that did not happen fails the run instead of producing a misleading
/// PNG.
library;

import 'dart:async';
import 'dart:io';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shot/shot_plan.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Drives one shot-plan step through the running app.
final class ShotDriver {
  ShotDriver(this._ref);

  final WidgetRef _ref;

  /// How long a step waits for the album list before failing.
  static const Duration albumTimeout = Duration(seconds: 20);

  GoRouter get _router => _ref.read(routerProvider);

  /// Applies [step]; [setTheme] lets `light`/`dark` rebuild the host's theme.
  Future<void> apply(
    ShotStep step,
    ThemeSetup base,
    void Function(ThemeSetup) setTheme,
  ) async {
    switch (step.name) {
      case 'lib':
        _router.go(LibraryRoutes.library);
      case 'lib-artists':
        _router.go(LibraryRoutes.libraryTab('artists'));
      case 'lib-tracks':
        _router.go(LibraryRoutes.libraryTab('tracks'));
      case 'artist':
        _router.go(LibraryRoutes.artist(await _firstArtistKey()));
      case 'detail':
        _router.go(LibraryRoutes.album(await _firstAlbumKey()));
      case 'back':
        if (_router.canPop()) {
          _router.pop();
        } else {
          _router.go(LibraryRoutes.library);
        }
      case 'play':
        await _ref
            .read(libraryPlaybackProvider)
            .playAlbum(await _firstAlbumKey());
      case 'toggle':
        await _ref.read(playerControllerProvider).togglePlayPause();
      case 'next':
        await _ref.read(playerControllerProvider).next();
      case 'search':
        _router.go(SearchRoutes.search);
        // WP5.12: the capture must show results, not the idle page. The
        // one-letter query matches almost any seeded library; the shot
        // host's settle (1.5 s) covers the 200 ms debounce.
        _ref.read(searchControllerProvider.notifier).setQuery('a');
      case 'onboarding':
        _router.go(OnboardingRoutes.onboarding);
      case 'stats':
        _router.go(StatsRoutes.stats);
      case 'stats-recap':
        _router.go(
          StatsRoutes.recapFor(RecapPeriod.year(DateTime.now().year - 1)),
        );
      case 'pane':
        _openPane(SupportingPaneTab.upNext);
      case 'pane-lyrics':
        _openPane(SupportingPaneTab.lyrics);
      case 'player':
        // WP5.3: wide windows show the content layer (UX-D7), compact
        // the route — the capture must show what a user sees at this size.
        if (_logicalWidth >= 840) {
          _ref.read(fullPlayerProvider.notifier).openLayer();
        } else {
          _router.push(PlayerRoutes.fullPlayer);
        }
      case 'settings':
        _router.go(SettingsRoutes.settings);
      case 'settings-eq':
        _router.go(SettingsRoutes.group('equalizer'));
      case 'light':
        setTheme(_withScheme(base, ColorSchemePreference.light));
      case 'dark':
        setTheme(_withScheme(base, ColorSchemePreference.dark));
      default:
        throw StateError('unknown shot step "${step.name}"');
    }
  }

  /// Fails when [step] did not have the effect the vocabulary promises.
  void verify(ShotStep step, PlaybackState? before) {
    final PlaybackState? now = _ref.read(projectionProvider).snapshot?.playback;
    switch (step.name) {
      case 'play':
        if (now?.current == null || now?.playing != true) {
          throw StateError(
            'play did not start a track (the engine rejected the command)',
          );
        }
      case 'toggle':
        final bool? was = before?.playing;
        final bool? isNow = now?.playing;
        if (was == null || isNow == null) {
          throw StateError('toggle needs a loaded track');
        }
        if (was == isNow) {
          if (Platform.environment['AZUROSE_SILENT_BACKEND'] == '1') {
            // SilentBackend has no pause event; the engine keeps `playing` unchanged. The
            // screenshot is still honest for that backend, but a real run must change state.
            stderr.writeln(
              'Azurose shot: toggle is a no-op under AZUROSE_SILENT_BACKEND; '
              'use run-headless.sh --audio for a real toggle capture',
            );
            break;
          }
          throw StateError('toggle did not change the playing state');
        }
      case 'next':
        final String? was = before?.current?.key;
        final String? isNow = now?.current?.key;
        if (was == null || isNow == null || was == isNow) {
          throw StateError('next did not change the current track');
        }
      case 'lib':
        _expectPath(LibraryRoutes.library);
      case 'lib-artists':
        _expectTab('artists');
      case 'lib-tracks':
        _expectTab('tracks');
      case 'artist':
        if (!_currentPath.startsWith('${LibraryRoutes.library}/artists/')) {
          throw StateError('artist did not open an artist route');
        }
      case 'detail':
        if (!_currentPath.startsWith('${LibraryRoutes.library}/albums/')) {
          throw StateError('detail did not open an album route');
        }
      case 'search':
        _expectPath(SearchRoutes.search);
      case 'onboarding':
        _expectPath(OnboardingRoutes.onboarding);
      case 'stats':
        _expectPath(StatsRoutes.stats);
      case 'stats-recap':
        if (!_currentPath.startsWith('${StatsRoutes.stats}/recap/')) {
          throw StateError('stats-recap did not open a recap route');
        }
      case 'pane':
        _expectPane(SupportingPaneTab.upNext);
      case 'pane-lyrics':
        _expectPane(SupportingPaneTab.lyrics);
      case 'player':
        if (_logicalWidth >= 840) {
          if (!_ref.read(fullPlayerProvider).layerOpen) {
            throw StateError('player step did not open the wide layer');
          }
        } else {
          // Pushed route (fix 9): uri.path stays at the page underneath;
          // the top match's location is the player.
          final matches = _router.routerDelegate.currentConfiguration.matches;
          if (matches.isEmpty ||
              matches.last.matchedLocation != PlayerRoutes.fullPlayer) {
            throw StateError(
              'player step did not push the player route '
              '(top: ${matches.lastOrNull?.matchedLocation})',
            );
          }
        }
      case 'settings':
        _expectPath(SettingsRoutes.settings);
      case 'settings-eq':
        _expectPath(SettingsRoutes.group('equalizer'));
      case 'back':
      case 'light':
      case 'dark':
        break;
      default:
        throw StateError('unknown shot step "${step.name}"');
    }
  }

  String get _currentPath =>
      _router.routerDelegate.currentConfiguration.uri.path;

  /// The window width in logical pixels (the runner sizes it once).
  double get _logicalWidth {
    final view = WidgetsBinding.instance.platformDispatcher.views.first;
    return view.physicalSize.width / view.devicePixelRatio;
  }

  /// Opens the supporting pane on [tab] the way `Q` / `L` do (WP5.1): the
  /// shot window is wide, so the pane itself is what the capture must show.
  void _openPane(SupportingPaneTab tab) {
    final SupportingPaneController notifier = _ref.read(
      supportingPaneProvider.notifier,
    );
    if (!_ref.read(supportingPaneProvider).isOpen) {
      notifier.toggle(tab);
    } else {
      notifier.select(tab);
    }
  }

  void _expectPane(SupportingPaneTab tab) {
    final SupportingPaneState pane = _ref.read(supportingPaneProvider);
    if (!pane.isOpen || pane.tab != tab) {
      throw StateError(
        'pane step did not open the pane on $tab '
        '(isOpen: ${pane.isOpen}, tab: ${pane.tab})',
      );
    }
  }

  void _expectTab(String expected) {
    _expectPath(LibraryRoutes.library);
    final String? tab =
        _router.routerDelegate.currentConfiguration.uri.queryParameters['tab'];
    if (tab != expected) {
      throw StateError('expected library tab "$expected", found "$tab"');
    }
  }

  void _expectPath(String expected) {
    if (_currentPath != expected) {
      throw StateError('expected route "$expected", found "$_currentPath"');
    }
  }

  Future<String> _firstAlbumKey() async {
    final AlbumsState state = await _ref
        .read(albumsProvider.future)
        .timeout(albumTimeout);
    if (state.albums.isEmpty) {
      throw StateError(
        'step needs an album, but the seeded library is empty (AZUROSE_APPDIR)',
      );
    }
    return state.albums.first.key;
  }

  Future<String> _firstArtistKey() async {
    final ArtistsState state = await _ref
        .read(artistsProvider.future)
        .timeout(albumTimeout);
    if (state.artists.isEmpty) {
      throw StateError(
        'step needs an artist, but the seeded library is empty (AZUROSE_APPDIR)',
      );
    }
    return state.artists.first.key;
  }

  ThemeSetup _withScheme(ThemeSetup base, ColorSchemePreference scheme) =>
      ThemeSetup(
        seed: base.seed,
        accentFromCover: base.accentFromCover,
        colorScheme: scheme,
      );
}
