/// The composition root: `MaterialApp.router`, the theme, the shortcut map and the lifecycle
/// observer. Bootstrapping lives in `main.dart`; this file only composes (§3.8 `app/`).
library;

import 'package:azurose/app/app_theme.dart';
import 'package:azurose/app/ios_shared_files.dart';
import 'package:azurose/app/keyboard_dismiss.dart';
import 'package:azurose/app/lifecycle.dart';
import 'package:azurose/app/router.dart';
import 'package:azurose/app/scaled_app_viewport.dart';
import 'package:azurose/app/shutdown.dart';
import 'package:azurose/app/system_ui.dart';
import 'package:azurose/app/shell/app_snackbar_host.dart';
import 'package:azurose/app/shortcuts/app_shortcuts.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/core/state/app_scale.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/scroll/lenis_scroll.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Caches the most recent `(seed, brightness)` themes independently so cover-accent
/// updates only rebuild the currently active brightness instead of running
/// `ColorScheme.fromSeed` twice.
final class _ThemePairCache {
  int? lightSeed;
  int? darkSeed;
  ThemeData? light;
  ThemeData? dark;
}

final _ThemePairCache _themeCache = _ThemePairCache();

/// The running app.
class AzuroseApp extends ConsumerWidget {
  const AzuroseApp({required this.themeSetup, super.key});

  /// The seed and the colour-scheme preference read at bootstrap; the live
  /// theme controller starts from it and keys its family entry by it.
  final ThemeSetup themeSetup;

  static final PageTransitionsTheme _pageTransitions = () {
    // Review r1: the MediaQuery override alone left page transitions animating; the
    // theme's builder returns pages unanimated when animations are disabled.
    // WP9.7: iOS detail routes keep the native Cupertino horizontal transition and
    // left-edge back-swipe inside the Material 3 Expressive shell (the builder adds
    // the back-gesture detector to MaterialPageRoute); every other platform keeps the
    // animations-aware fade. The Cupertino builder is the stock Material default for
    // iOS, read here without importing a Cupertino widget into the app layer.
    final PageTransitionsBuilder iosPageTransitions =
        const PageTransitionsTheme().builders[TargetPlatform.iOS]!;
    return PageTransitionsTheme(
      builders: <TargetPlatform, PageTransitionsBuilder>{
        for (final TargetPlatform platform in TargetPlatform.values)
          platform: platform == TargetPlatform.iOS
              ? AnimationsAwarePageTransitionsBuilder(
                  delegate: iosPageTransitions,
                )
              : const AnimationsAwarePageTransitionsBuilder(),
      },
    );
  }();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // §3.6: the scheme is seeded from Rust `scheme_seed` (0xRRGGBB) and Tonal
    // Spot. WP5.1: the live theme controller re-seeds from the playing cover's
    // accent and re-reads the colour preferences on `Settings::Saved`; the
    // System preference follows the platform's reported dark mode when the
    // engine has one (the portal report can precede Flutter's own).
    final AppThemeState effective = ref.watch(appThemeProvider(themeSetup));
    // WP5.17: the UI language is UI state (`ui.locale`); null follows the system.
    final Locale? locale = ref.watch(appLanguageProvider).locale;
    // User-configurable interface scale (`ui.appScale`, 80%–125%).
    final double appScale = ref.watch(appScaleProvider);
    // WP5.8 power tier: animations follow the setting, the announced render tier
    // (power-saver pauses them, legacy parity) and the system's reduce-motion flag.
    // The engine already applies the tier's poll interval and scan threads; the
    // animation half lands here as a MediaQuery override the framework honours.
    final bool animationsSetting = ref.watch(enableAnimationsSettingProvider);
    // Review r1: select only the tier's animation flag — watching the whole snapshot
    // here rebuilt MaterialApp (and both themes) on every play/pause (§7.3).
    final bool tierAnimations = ref.watch(
      snapshotProvider.select(
        (AppSnapshot? snapshot) =>
            snapshot?.platform.power?.tier.enableAnimations ?? true,
      ),
    );
    final bool animationsEnabled = animationsSetting && tierAnimations;
    final ThemeMode themeMode = switch (effective.colorScheme) {
      ColorSchemePreference.system =>
        effective.systemDark == null
            ? ThemeMode.system
            : effective.systemDark!
            ? ThemeMode.dark
            : ThemeMode.light,
      ColorSchemePreference.dark => ThemeMode.dark,
      ColorSchemePreference.light => ThemeMode.light,
    };
    final bool isDark = switch (themeMode) {
      ThemeMode.dark => true,
      ThemeMode.light => false,
      ThemeMode.system =>
        MediaQuery.platformBrightnessOf(context) == Brightness.dark,
    };
    final Color seed = Color(0xFF000000 | effective.seed);
    if (isDark) {
      if (_themeCache.darkSeed != effective.seed || _themeCache.dark == null) {
        _themeCache.darkSeed = effective.seed;
        _themeCache.dark = buildTheme(
          seed: seed,
          brightness: Brightness.dark,
        ).copyWith(pageTransitionsTheme: _pageTransitions);
        if (_themeCache.lightSeed != effective.seed) {
          _themeCache.light = null;
          _themeCache.lightSeed = null;
        }
      }
    } else {
      if (_themeCache.lightSeed != effective.seed ||
          _themeCache.light == null) {
        _themeCache.lightSeed = effective.seed;
        _themeCache.light = buildTheme(
          seed: seed,
          brightness: Brightness.light,
        ).copyWith(pageTransitionsTheme: _pageTransitions);
        if (_themeCache.darkSeed != effective.seed) {
          _themeCache.dark = null;
          _themeCache.darkSeed = null;
        }
      }
    }
    final ThemeData light = _themeCache.light ?? _themeCache.dark!;
    final ThemeData dark = _themeCache.dark ?? _themeCache.light!;
    return AppShutdownObserver(
      child: AppLifecycleObserver(
        child: ScaledAppViewport(
          scale: appScale,
          child: MaterialApp.router(
            onGenerateTitle: (BuildContext context) =>
                AppLocalizations.of(context).appTitle,
            theme: light,
            darkTheme: dark,
            // Decision #7 ([MOT-01]): skip the root 200ms AnimatedTheme rebuild storm on every
            // track change; prominent player surfaces (FullPlayerBackdrop, PlayerBar) animate
            // their colours locally without rebuilding the entire widget tree at 60–360 fps.
            themeAnimationDuration: Duration.zero,
            themeMode: themeMode,
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            locale: locale,
            routerConfig: ref.watch(routerProvider),
            scrollBehavior: const AzuroseScrollBehavior(),
            debugShowCheckedModeBanner: false,
            // I2: WidgetsApp installs its own `Shortcuts` for the focus arrows. Ours must sit
            // *below* it (inside the app), otherwise `DirectionalFocusIntent` wins and the transport
            // bindings never fire. The builder wraps the Navigator, so every route is covered.
            // `DefaultTextEditingShortcuts` sits *above* us (it is part of WidgetsApp); a text field
            // keeps its editing keys because our tier-1 actions disable themselves when an
            // interactive widget has focus, so the key falls through to the field.
            // One snackbar host for every route, above the Navigator
            // (WP5.3 review round 2, fix 3), inside the power-tier
            // MediaQuery override (WP5.8).
            builder: (BuildContext context, Widget? child) {
              final MediaQueryData mediaQuery = MediaQuery.of(context);
              final bool appVisible = AppLifecycleObserver.isVisibleOf(context);
              // WP6.5: transparent system bars with icon brightness matching the
              // active theme (light surfaces get dark icons, dark surfaces light).
              return AnnotatedRegion<SystemUiOverlayStyle>(
                value: systemUiOverlayStyleFor(Theme.of(context).brightness),
                child: MediaQuery(
                  data: mediaQuery.copyWith(
                    disableAnimations:
                        mediaQuery.disableAnimations ||
                        !animationsEnabled ||
                        !appVisible,
                  ),
                  child: AppSnackBarHost(
                    child: AppShortcuts(
                      child: KeyboardDismiss(
                        child: IosSharedFiles(
                          child: child ?? const SizedBox.shrink(),
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}

/// Shown when the engine or the bridge fails before the first frame.
class StartupFailureApp extends StatelessWidget {
  const StartupFailureApp({required this.details, super.key});

  /// The error text; also written to `native-error.log` by the bridge's panic hook.
  final String details;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      theme: ThemeData(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: Builder(
          builder: (BuildContext context) {
            final AppLocalizations l10n = AppLocalizations.of(context);
            return StateMessage(
              icon: AzuroseIcons.close,
              title: l10n.startupFailed,
              body: kDebugMode
                  ? '${l10n.startupFailedHint}\n$details'
                  : l10n.startupFailedHint,
            );
          },
        ),
      ),
    );
  }
}
