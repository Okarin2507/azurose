/// O-14 evidence for the owner (WP4.5): the album grid and player bar rendered with the current
/// Tonal Spot scheme and with `vibrant` and `expressive` from the same seed, light and dark.
///
/// The alternative themes are built here, in the test only, through `buildTheme`'s optional
/// `variant`; the app always builds Tonal Spot. These PNGs are decision material, not assertions
/// on the production path.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shortcuts/app_shortcuts.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/golden_harness.dart';

/// The scheme seed used by the widget tests and the app's default accent.
const Color _seed = Color(0xFF6750A4);

void main() {
  setUpAll(loadGoldenFonts);

  for (final (String name, DynamicSchemeVariant variant)
      in <(String, DynamicSchemeVariant)>[
        ('tonal_spot', DynamicSchemeVariant.tonalSpot),
        ('vibrant', DynamicSchemeVariant.vibrant),
        ('expressive', DynamicSchemeVariant.expressive),
      ]) {
    for (final Brightness brightness in Brightness.values) {
      testWidgets('${name}_${brightness.name}', (WidgetTester tester) async {
        final FakeBridge bridge = FakeBridge(
          currentSnapshot: goldenPlayingSnapshot(),
          albums: goldenAlbums,
        );
        addTearDown(bridge.dispose);
        final GlobalKey key = await pumpInBoundary(
          tester,
          size: desktopSize,
          child: ProviderScope(
            overrides: [bridgeProvider.overrideWithValue(bridge)],
            child: _SchemePreview(variant: variant, brightness: brightness),
          ),
        );

        await expectGolden(
          tester,
          key,
          'scheme_variants/${name}_${brightness.name}.png',
        );
      });
    }
  }
}

/// The app's router, shell and player bar with one test-only scheme variant.
class _SchemePreview extends ConsumerWidget {
  const _SchemePreview({required this.variant, required this.brightness});

  final DynamicSchemeVariant variant;
  final Brightness brightness;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return MaterialApp.router(
      theme: buildTheme(seed: _seed, brightness: brightness, variant: variant),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      routerConfig: ref.watch(routerProvider),
      debugShowCheckedModeBanner: false,
      builder: (BuildContext context, Widget? child) =>
          AppShortcuts(child: child ?? const SizedBox.shrink()),
    );
  }
}
