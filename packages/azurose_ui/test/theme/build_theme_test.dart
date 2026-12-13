import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  const Color seed = Color(0xFFFF6B35);

  group('buildTheme', () {
    test('builds the light Tonal Spot scheme from the seed', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.light,
      );

      expect(theme.brightness, Brightness.light);
      expect(theme.colorScheme.brightness, Brightness.light);
      expect(
        theme.colorScheme.primary,
        ColorScheme.fromSeed(
          seedColor: seed,
          brightness: Brightness.light,
          dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
        ).primary,
      );
    });

    test('keeps Tonal Spot as the default and accepts an O-14 variant', () {
      final ThemeData byDefault = buildTheme(
        seed: seed,
        brightness: Brightness.light,
      );
      final ThemeData tonalSpot = buildTheme(
        seed: seed,
        brightness: Brightness.light,
        variant: DynamicSchemeVariant.tonalSpot,
      );
      final ThemeData vibrant = buildTheme(
        seed: seed,
        brightness: Brightness.light,
        variant: DynamicSchemeVariant.vibrant,
      );
      final ThemeData expressive = buildTheme(
        seed: seed,
        brightness: Brightness.light,
        variant: DynamicSchemeVariant.expressive,
      );

      expect(byDefault.colorScheme.primary, tonalSpot.colorScheme.primary);
      expect(
        vibrant.colorScheme.primary,
        ColorScheme.fromSeed(
          seedColor: seed,
          brightness: Brightness.light,
          dynamicSchemeVariant: DynamicSchemeVariant.vibrant,
        ).primary,
      );
      // The variants re-map the seed's chroma; the O-14 evidence exists to show the difference.
      expect(
        expressive.colorScheme.primary,
        isNot(tonalSpot.colorScheme.primary),
      );
    });

    test('builds the dark Tonal Spot scheme from the same seed', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.dark,
      );

      expect(theme.brightness, Brightness.dark);
      expect(
        theme.colorScheme.primary,
        ColorScheme.fromSeed(
          seedColor: seed,
          brightness: Brightness.dark,
          dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
        ).primary,
      );
      // The Tonal Spot variant keeps the seed's hue rather than re-mapping it
      // to a fixed baseline, so light and dark primaries differ.
      expect(
        theme.colorScheme.primary,
        isNot(
          buildTheme(
            seed: seed,
            brightness: Brightness.light,
          ).colorScheme.primary,
        ),
      );
    });

    testWidgets(
      'uses the Material 3 type scale with the bundled Roboto family',
      (WidgetTester tester) async {
        late TextTheme text;

        await tester.pumpWidget(
          MaterialApp(
            theme: buildTheme(seed: seed, brightness: Brightness.light),
            home: Builder(
              builder: (BuildContext context) {
                // The type scale geometry comes from the localized theme that
                // MaterialApp installs, not from the bare ThemeData.
                text = Theme.of(context).textTheme;
                return const SizedBox.shrink();
              },
            ),
          ),
        );

        expect(text.displayLarge?.fontSize, 57);
        expect(text.headlineSmall?.fontSize, 24);
        expect(text.bodyMedium?.fontSize, 14);
        expect(text.labelLarge?.fontSize, 14);
        expect(text.labelLarge?.fontWeight, FontWeight.w500);
        expect(text.bodyMedium?.fontWeight, FontWeight.w400);
        expect(
          text.bodyMedium?.fontFamily,
          'packages/${AzuroseTypography.package}/${AzuroseTypography.family}',
        );
        expect(text.displayLarge?.fontFamily, text.bodyMedium?.fontFamily);
      },
    );

    test('uses the packaged family without a theme-level fallback list', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.light,
      );

      expect(
        theme.textTheme.bodyMedium?.fontFamily,
        AzuroseTypography.assetFamily,
      );
      // Non-Latin scripts are a fontconfig policy (app/linux/azurose-fonts.conf), not a
      // family list in every TextStyle: a list maps its fonts into PSS even for Latin-only
      // libraries.
      expect(theme.textTheme.bodyMedium?.fontFamilyFallback, isNull);
    });

    test('opts every button with a variant into the Expressive style', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.dark,
      );

      expect(theme.iconButtonTheme.variant, StyleVariant.material3Expressive);
      expect(theme.filledButtonTheme.variant, StyleVariant.material3Expressive);
      expect(
        theme.elevatedButtonTheme.variant,
        StyleVariant.material3Expressive,
      );
      expect(
        theme.outlinedButtonTheme.variant,
        StyleVariant.material3Expressive,
      );
    });

    test('exposes the official Expressive spring tokens', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.light,
      );
      final AzuroseMotion? motion = theme.extension<AzuroseMotion>();

      expect(motion, isNotNull);
      expect(motion?.scheme, AzuroseMotionScheme.expressive);
      expect(motion?.spatialDefault, Springs.expressiveDefaultSpatial);
      expect(motion?.spatialFast, Springs.expressiveFastSpatial);
      expect(motion?.spatialSlow, Springs.expressiveSlowSpatial);
      expect(motion?.effectsDefault, Springs.expressiveDefaultEffects);
      expect(motion?.effectsFast, Springs.expressiveFastEffects);
      expect(motion?.effectsSlow, Springs.expressiveSlowEffects);
    });

    testWidgets(
      'the theme resolves the Expressive variant in the widget tree',
      (WidgetTester tester) async {
        late StyleVariant iconButtonVariant;
        late AzuroseMotion resolvedMotion;

        await tester.pumpWidget(
          MaterialApp(
            theme: buildTheme(seed: seed, brightness: Brightness.light),
            home: Builder(
              builder: (BuildContext context) {
                iconButtonVariant = IconButtonTheme.variantOf(context);
                resolvedMotion = AzuroseMotion.of(context);
                return const SizedBox.shrink();
              },
            ),
          ),
        );

        expect(iconButtonVariant, StyleVariant.material3Expressive);
        expect(resolvedMotion.scheme, AzuroseMotionScheme.expressive);
      },
    );
  });

  group('AzuroseMotion', () {
    test('standard and expressive sets come from the official token table', () {
      expect(AzuroseMotion.standard.scheme, AzuroseMotionScheme.standard);
      expect(
        AzuroseMotion.standard.spatialDefault,
        Springs.standardDefaultSpatial,
      );
      expect(AzuroseMotion.standard.effectsSlow, Springs.standardSlowEffects);
      expect(
        AzuroseMotion.expressive.spatialSlow,
        Springs.expressiveSlowSpatial,
      );
      expect(
        AzuroseMotion.expressive.effectsFast,
        Springs.expressiveFastEffects,
      );
    });

    test('lerp switches token sets at the halfway point', () {
      expect(
        AzuroseMotion.expressive.lerp(AzuroseMotion.standard, 0.49).scheme,
        AzuroseMotionScheme.expressive,
      );
      expect(
        AzuroseMotion.expressive.lerp(AzuroseMotion.standard, 0.5).scheme,
        AzuroseMotionScheme.standard,
      );
      expect(
        AzuroseMotion.expressive.lerp(null, 1).scheme,
        AzuroseMotionScheme.expressive,
      );
    });
  });
}
