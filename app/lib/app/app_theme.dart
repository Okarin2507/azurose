/// The live theme (WP5.1, D-13): the seed follows the playing cover's accent
/// and the colour-scheme preference follows the saved setting, without a
/// restart.
///
/// The composition root bootstraps from the stored preferences (first frame,
/// no engine wait); this controller then derives the effective theme from the
/// projection snapshot: the engine's last `AccentPaletteChanged` palette
/// (already extracted in Rust) supplies the seed per `scheme_seed` (D-13),
/// `Settings::Saved` re-reads the live colour preferences through the bridge,
/// and the snapshot's `systemDark` drives the System preference. Track
/// changes re-seed only when the new accent arrives; a stale palette for the
/// previous track falls back to the default accent instead of lingering.
///
/// The controller is a family over the bootstrap [ThemeSetup] so the shot
/// harness can force light/dark by rebuilding the app with a new setup
/// (WP4.5), exactly as before WP5.1.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/wallpaper_accent.dart';
import 'package:azurose/core/state/accent_source.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The default accent (`CoverPalette::DEFAULT` in Rust, §3.6 colour): the
/// seed when accent-from-cover is off or the cover has no vivid hue.
const int defaultAccentSeed = 0xFF6B35;

/// Page transitions that honour `MediaQuery.disableAnimations` (WP5.8 power tier,
/// review r1): the composition root forces the flag when animations are off (setting
/// or power saver), and this builder returns the page unanimated instead of delegating
/// to the stock FadeForwards transition. Dialogs keep their own short entrance except
/// where a call site zeroes it (the close prompt); material-internal micro-animations
/// (ripples, switches) are framework behaviour the flag cannot reach.
final class AnimationsAwarePageTransitionsBuilder
    extends PageTransitionsBuilder {
  const AnimationsAwarePageTransitionsBuilder({
    PageTransitionsBuilder delegate =
        const FadeForwardsPageTransitionsBuilder(),
  }) : _delegate = delegate;

  final PageTransitionsBuilder _delegate;

  @override
  Widget buildTransitions<T>(
    PageRoute<T> route,
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    if (MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    return _delegate.buildTransitions(
      route,
      context,
      animation,
      secondaryAnimation,
      child,
    );
  }
}

/// The effective theme the app builds its schemes from.
final class AppThemeState {
  const AppThemeState({
    required this.seed,
    required this.accentFromCover,
    required this.colorScheme,
    this.accentSource,
    this.systemDark,
  });

  /// The effective theme for a bootstrap [ThemeSetup] before any snapshot.
  factory AppThemeState.fromSetup(ThemeSetup setup) => AppThemeState(
    seed: setup.seed,
    accentFromCover: setup.accentFromCover,
    colorScheme: setup.colorScheme,
  );

  /// `0xRRGGBB` seed for `ColorScheme.fromSeed` (Tonal Spot, D-13).
  final int seed;
  final bool accentFromCover;

  /// Explicit Material accent source override (`ui.accentSource`), or null to
  /// derive from [accentFromCover].
  final AccentSource? accentSource;

  /// The resolved accent source driving [seed].
  AccentSource get effectiveAccentSource => AccentSource.resolve(
    override: accentSource,
    accentFromCover: accentFromCover,
  );

  final ColorSchemePreference colorScheme;

  /// The desktop's reported colour-scheme preference (`true` = dark), or
  /// null before the platform reports one. Only read for the System
  /// preference.
  final bool? systemDark;

  AppThemeState copyWith({
    int? seed,
    bool? accentFromCover,
    AccentSource? accentSource,
    bool clearAccentSource = false,
    ColorSchemePreference? colorScheme,
    bool? systemDark,
  }) => AppThemeState(
    seed: seed ?? this.seed,
    accentFromCover: accentFromCover ?? this.accentFromCover,
    accentSource: clearAccentSource
        ? null
        : (accentSource ?? this.accentSource),
    colorScheme: colorScheme ?? this.colorScheme,
    systemDark: systemDark ?? this.systemDark,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AppThemeState &&
          seed == other.seed &&
          accentFromCover == other.accentFromCover &&
          accentSource == other.accentSource &&
          colorScheme == other.colorScheme &&
          systemDark == other.systemDark;

  @override
  int get hashCode =>
      Object.hash(seed, accentFromCover, accentSource, colorScheme, systemDark);
}

/// Resolves the `0xRRGGBB` seed for [source] (Default / Cover / Wallpaper), or
/// returns null to hold the current seed while waiting for an accent update.
int? seedForAccentSource({
  required AccentSource source,
  required bool explicitSource,
  required AccentState? accent,
  required String? currentTrackKey,
  required int? wallpaperSeed,
  bool wallpaperResolved = true,
}) => switch (source) {
  AccentSource.defaultAccent =>
    explicitSource
        ? defaultAccentSeed
        : seedForAccent(
            accent: accent,
            currentTrackKey: currentTrackKey,
            accentFromCover: false,
          ),
  AccentSource.cover => seedForAccent(
    accent: accent,
    currentTrackKey: currentTrackKey,
    accentFromCover: true,
  ),
  AccentSource.wallpaper =>
    wallpaperResolved ? (wallpaperSeed ?? defaultAccentSeed) : null,
};

/// The seed Rust's `scheme_seed` derives for [accent], or null to keep the
/// current seed (no accent reported yet).
///
/// Mirrors the Rust rule for the current track: the palette accent wins only
/// when accent-from-cover is on and the palette is vivid; a palette that
/// belongs to a different track than [currentTrackKey] is held (returns null)
/// until the new track's palette arrives.
int? seedForAccent({
  required AccentState? accent,
  required String? currentTrackKey,
  required bool accentFromCover,
}) {
  // Nothing reported yet: keep the bootstrap seed (in production it already
  // is the default accent; the engine's first accent replaces it live).
  if (accent == null) {
    return null;
  }
  if (!accentFromCover) {
    return defaultAccentSeed;
  }
  if (accent.trackId != null && accent.trackId != currentTrackKey) {
    // Hold the previous track's seed until the new track's AccentPaletteChanged arrives
    // (the engine immediately sends `palette: None` for tracks without artwork), avoiding
    // a transient flash to the default orange accent on every track change.
    return null;
  }
  final CoverPalette? palette = accent.palette;
  if (palette == null || !palette.vivid) {
    return defaultAccentSeed;
  }
  return palette.accent;
}

/// Derives the live theme from the projection store and the saved settings.
final class AppThemeController extends Notifier<AppThemeState> {
  AppThemeController(this._initial);

  /// The bootstrap setup this family entry starts from.
  final ThemeSetup _initial;

  bool _disposed = false;

  /// The settings generation last re-read; null until the first snapshot
  /// seeds it (review WP5.1 I7: the seed path must not refresh, or a
  /// bootstrap-forced theme would be overwritten by the file's values).
  int? _handledSettingsGeneration;

  @override
  AppThemeState build() {
    ref.onDispose(() => _disposed = true);
    // Select only the theme-relevant snapshot fields so queue edits, scans,
    // play/pause and notices never wake the theme controller.
    ref.listen<(AccentState?, String?, bool?, int?)>(
      projectionProvider.select(
        (ProjectionState s) => (
          s.snapshot?.platform.accent,
          s.snapshot?.playback.current?.key,
          s.snapshot?.platform.systemDark,
          s.snapshot?.settingsGeneration,
        ),
      ),
      (_, _) => _onProjection(ref.read(projectionProvider).snapshot),
    );
    ref.listen<AccentSource?>(accentSourceProvider, _onAccentSource);
    ref.listen<WallpaperAccentState>(
      wallpaperAccentProvider,
      _onWallpaperAccent,
    );
    // A snapshot may already exist when this provider is first read; sync
    // after the build returns (state does not exist yet inside build, so a
    // fireImmediately listener would throw).
    scheduleMicrotask(() {
      if (!_disposed) {
        _onAccentSource(null, ref.read(accentSourceProvider));
        _onProjection(ref.read(projectionProvider).snapshot);
      }
    });
    return AppThemeState.fromSetup(_initial);
  }

  void _syncWallpaperWatcher(AccentSource effective) {
    ref
        .read(wallpaperAccentProvider.notifier)
        .setActive(effective == AccentSource.wallpaper);
  }

  void _onAccentSource(AccentSource? previous, AccentSource? next) {
    final AppSnapshot? snapshot = ref.read(projectionProvider).snapshot;
    final AccentSource effective = AccentSource.resolve(
      override: next,
      accentFromCover: state.accentFromCover,
    );
    _syncWallpaperWatcher(effective);
    final WallpaperAccentState wallpaper = ref.read(wallpaperAccentProvider);
    final int? seed = seedForAccentSource(
      source: effective,
      explicitSource: next != null,
      accent: snapshot?.platform.accent,
      currentTrackKey: snapshot?.playback.current?.key,
      wallpaperSeed: wallpaper.seed,
      wallpaperResolved: wallpaper.resolved,
    );
    final AppThemeState updated = state.copyWith(
      seed: seed ?? state.seed,
      accentSource: next,
      clearAccentSource: next == null,
    );
    if (updated != state) {
      state = updated;
    }
  }

  void _onWallpaperAccent(
    WallpaperAccentState? previous,
    WallpaperAccentState next,
  ) {
    if (state.effectiveAccentSource != AccentSource.wallpaper ||
        !next.resolved) {
      return;
    }
    final int nextSeed = next.seed ?? defaultAccentSeed;
    if (nextSeed != state.seed) {
      state = state.copyWith(seed: nextSeed);
    }
  }

  void _onProjection(AppSnapshot? snapshot) {
    if (snapshot == null) {
      return;
    }
    final WallpaperAccentState wallpaper = ref.read(wallpaperAccentProvider);
    final int? seed = seedForAccentSource(
      source: state.effectiveAccentSource,
      explicitSource: state.accentSource != null,
      accent: snapshot.platform.accent,
      currentTrackKey: snapshot.playback.current?.key,
      wallpaperSeed: wallpaper.seed,
      wallpaperResolved: wallpaper.resolved,
    );
    final AppThemeState updated = state.copyWith(
      seed: seed ?? state.seed,
      systemDark: snapshot.platform.systemDark ?? state.systemDark,
    );
    final int? handled = _handledSettingsGeneration;
    if (handled == null) {
      // First snapshot: seed only. A redundant colorPreferences() re-read
      // here would overwrite a bootstrap-forced setup (the shot harness's
      // light/dark steps) with the settings file's values (review I7).
      _handledSettingsGeneration = snapshot.settingsGeneration;
    } else if (snapshot.settingsGeneration != handled) {
      _handledSettingsGeneration = snapshot.settingsGeneration;
      unawaited(_refreshPreferences());
    }
    if (updated != state) {
      state = updated;
    }
  }

  /// Re-reads the live colour preferences after `Settings::Saved`.
  Future<void> _refreshPreferences() async {
    try {
      final ColorPreferences prefs = await ref
          .read(bridgeProvider)
          .colorPreferences();
      if (_disposed) {
        return;
      }
      final AppSnapshot? snapshot = ref.read(projectionProvider).snapshot;
      final AccentSource? override = ref.read(accentSourceProvider);
      final AccentSource effective = AccentSource.resolve(
        override: override,
        accentFromCover: prefs.accentFromCover,
      );
      _syncWallpaperWatcher(effective);
      final WallpaperAccentState wallpaper = ref.read(wallpaperAccentProvider);
      final int? seed = seedForAccentSource(
        source: effective,
        explicitSource: override != null,
        accent: snapshot?.platform.accent,
        currentTrackKey: snapshot?.playback.current?.key,
        wallpaperSeed: wallpaper.seed,
        wallpaperResolved: wallpaper.resolved,
      );
      state = state.copyWith(
        seed: seed ?? state.seed,
        accentFromCover: prefs.accentFromCover,
        accentSource: override,
        clearAccentSource: override == null,
        colorScheme: prefs.colorScheme,
        systemDark: snapshot?.platform.systemDark ?? state.systemDark,
      );
    } on Object catch (error) {
      // A failed re-read keeps the previous theme; the next save retries.
      debugPrint('AppThemeController: colour preferences failed: $error');
    }
  }
}

/// The live theme, keyed by the bootstrap setup (see the file doc).
final appThemeProvider =
    NotifierProvider.family<AppThemeController, AppThemeState, ThemeSetup>(
      AppThemeController.new,
      name: 'appTheme',
    );

/// The saved `EnableAnimations` setting, refreshed on every settings save (WP5.8).
///
/// Deliberately separate from the settings feature's controller: the composition root
/// reads this one bool for the power-tier animation gate, and watching the whole
/// settings controller here would force its load (and stale copy) at app start.
final class EnableAnimationsController extends Notifier<bool> {
  bool _disposed = false;
  int? _handledSettingsGeneration;

  @override
  bool build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<int?>(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.settingsGeneration,
      ),
      (_, int? generation) => _onSettingsGeneration(generation),
    );
    scheduleMicrotask(() {
      if (!_disposed) {
        _onSettingsGeneration(
          ref.read(projectionProvider).snapshot?.settingsGeneration,
        );
      }
    });
    return true;
  }

  void _onSettingsGeneration(int? generation) {
    if (generation == null || generation == _handledSettingsGeneration) {
      return;
    }
    _handledSettingsGeneration = generation;
    unawaited(_refresh());
  }

  Future<void> _refresh() async {
    try {
      final AppSettings settings = await ref.read(bridgeProvider).settings();
      if (!_disposed && settings.enableAnimations != state) {
        state = settings.enableAnimations;
      }
    } on Object catch (error) {
      // A failed re-read keeps the previous value; the next save retries.
      debugPrint('EnableAnimationsController: settings failed: $error');
    }
  }
}

/// The live `EnableAnimations` setting (default true until the first read lands).
final enableAnimationsSettingProvider =
    NotifierProvider<EnableAnimationsController, bool>(
      EnableAnimationsController.new,
      name: 'enableAnimationsSetting',
    );
