/// YouTube Music sign-in, sign-out and banner state (WP10.2c).
///
/// Handles the dismissible connect banner (`ytmConnectBannerDismissed`),
/// browser cookie import (Linux/desktop), cookies.txt / pasted Cookie headers
/// (Linux and Android), the embedded Android WebView sign-in, and sign-out.
/// Raw cookie values are only forwarded to the engine and are never stored in
/// state, logged or displayed.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The YouTube Music auth controller.
final class YtmAuthController extends Notifier<YtmAuthUiState> {
  bool _disposed = false;
  int? _handledSettingsGeneration;

  @override
  YtmAuthUiState build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final int? generation = next.snapshot?.settingsGeneration;
      if (generation == null) {
        return;
      }
      if (_handledSettingsGeneration == null) {
        _handledSettingsGeneration = generation;
        return;
      }
      if (generation != _handledSettingsGeneration) {
        _handledSettingsGeneration = generation;
        unawaited(_loadBannerFlag());
      }
    });
    scheduleMicrotask(() {
      if (!_disposed) {
        _handledSettingsGeneration = ref
            .read(projectionProvider)
            .snapshot
            ?.settingsGeneration;
        unawaited(_loadBannerFlag());
      }
    });
    return const YtmAuthUiState();
  }

  Future<void> _loadBannerFlag() async {
    try {
      final AppSettings settings = await ref.read(bridgeProvider).settings();
      if (!_disposed &&
          settings.ytmConnectBannerDismissed != state.connectBannerDismissed) {
        state = state.copyWith(
          connectBannerDismissed: settings.ytmConnectBannerDismissed,
        );
      }
    } on Object catch (error) {
      final YtmErrorKind kind = ytmErrorKindOf(error);
      debugPrint('YtmAuthController: settings failed: ${kind.name}');
    }
  }

  /// Clears a previous action failure (called when the sign-in dialog opens).
  void clearError() {
    if (!_disposed && state.error != null) {
      state = state.copyWith(clearError: true);
    }
  }

  /// Detects desktop browsers whose cookies can be imported (`ytmDetectBrowsers`).
  Future<void> detectBrowsers({bool force = false}) async {
    if (_disposed || state.detectingBrowsers) {
      return;
    }
    if (!force && state.browsers.isNotEmpty) {
      return;
    }
    state = state.copyWith(detectingBrowsers: true);
    try {
      final List<YtmBrowserSource> browsers = await ref
          .read(bridgeProvider)
          .ytmDetectBrowsers();
      if (_disposed) {
        return;
      }
      state = state.copyWith(browsers: browsers, detectingBrowsers: false);
    } on Object catch (error) {
      if (_disposed) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      debugPrint('YtmAuthController.detectBrowsers failed: ${kind.name}');
      state = state.copyWith(
        browsers: const <YtmBrowserSource>[],
        detectingBrowsers: false,
      );
    }
  }

  /// Imports cookies from [source] (the chosen detected browser).
  Future<bool> importFromBrowser(YtmBrowserSource source) => _import(
    () => ref.read(bridgeProvider).ytmImportCookiesBrowser(<YtmBrowserSource>[
      source,
    ]),
  );

  /// Imports a Netscape `cookies.txt` file at [path].
  Future<bool> importCookieFile(String path) {
    final String trimmed = path.trim();
    if (trimmed.isEmpty) {
      return Future<bool>.value(false);
    }
    return _import(
      () => ref.read(bridgeProvider).ytmImportCookiesFile(trimmed),
    );
  }

  /// Imports a raw `Cookie:` header. The value is never stored or logged.
  Future<bool> importCookieHeader(String raw) {
    final String trimmed = raw.trim();
    if (trimmed.isEmpty) {
      return Future<bool>.value(false);
    }
    return _import(
      () => ref.read(bridgeProvider).ytmImportCookiesHeader(trimmed),
    );
  }

  /// Launches the embedded Android WebView sign-in and forwards its cookie header.
  Future<bool> signInWithAndroidWebView() async {
    if (_disposed || state.submitting) {
      return false;
    }
    state = state.copyWith(submitting: true, clearError: true);
    try {
      final String? cookie = await AndroidPlatform.signInYtm();
      if (_disposed) {
        return false;
      }
      if (cookie == null || cookie.trim().isEmpty) {
        state = state.copyWith(submitting: false);
        return false;
      }
      await ref.read(bridgeProvider).ytmImportCookiesHeader(cookie.trim());
      if (_disposed) {
        return true;
      }
      state = state.copyWith(submitting: false);
      return true;
    } on Object catch (error) {
      if (_disposed) {
        return false;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      debugPrint(
        'YtmAuthController.signInWithAndroidWebView failed: ${kind.name}',
      );
      state = state.copyWith(submitting: false, error: kind);
      return false;
    }
  }

  /// Signs out of YouTube Music.
  Future<bool> signOut() => _fire(() => ref.read(bridgeProvider).ytmSignOut());

  /// Dismisses the re-auth notice stored by the engine.
  Future<bool> dismissReauthNotice() =>
      _fire(() => ref.read(bridgeProvider).ytmDismissReauthNotice());

  /// Persists `ytmConnectBannerDismissed = true` so the banner stays hidden.
  Future<bool> dismissConnectBanner() async {
    if (_disposed || state.connectBannerDismissed) {
      return true;
    }
    state = state.copyWith(connectBannerDismissed: true, clearError: true);
    try {
      final AppSettings current = await ref.read(bridgeProvider).settings();
      await ref
          .read(bridgeProvider)
          .saveSettings(current.copyWith(ytmConnectBannerDismissed: true));
      return true;
    } on Object catch (error) {
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (!_disposed) {
        state = state.copyWith(connectBannerDismissed: false, error: kind);
      }
      debugPrint('YtmAuthController.dismissConnectBanner failed: ${kind.name}');
      return false;
    }
  }

  Future<bool> _import(Future<void> Function() action) async {
    if (_disposed || state.submitting) {
      return false;
    }
    state = state.copyWith(submitting: true, clearError: true);
    try {
      await action();
      if (!_disposed) {
        state = state.copyWith(submitting: false);
      }
      return true;
    } on Object catch (error) {
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (!_disposed) {
        state = state.copyWith(submitting: false, error: kind);
      }
      debugPrint('YtmAuthController import failed: ${kind.name}');
      return false;
    }
  }

  Future<bool> _fire(Future<void> Function() action) async {
    if (_disposed || state.submitting) {
      return false;
    }
    state = state.copyWith(submitting: true, clearError: true);
    try {
      await action();
      if (!_disposed) {
        state = state.copyWith(submitting: false);
      }
      return true;
    } on Object catch (error) {
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (!_disposed) {
        state = state.copyWith(submitting: false, error: kind);
      }
      debugPrint('YtmAuthController action failed: ${kind.name}');
      return false;
    }
  }
}

/// The YouTube Music auth controller provider.
final NotifierProvider<YtmAuthController, YtmAuthUiState>
ytmAuthControllerProvider = NotifierProvider<YtmAuthController, YtmAuthUiState>(
  YtmAuthController.new,
  name: 'ytmAuth',
);
