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

    test('keeps page titles at the start on iOS too', () {
      final ThemeData theme = buildTheme(
        seed: seed,
        brightness: Brightness.light,
      ).copyWith(platform: TargetPlatform.iOS);

      expect(theme.appBarTheme.centerTitle, isFalse);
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
    test('styles the official component themes with scheme roles', () {
      for (final Brightness brightness in Brightness.values) {
        final ThemeData theme = buildTheme(seed: seed, brightness: brightness);
        final ColorScheme scheme = theme.colorScheme;

        final SearchBarThemeData search = theme.searchBarTheme;
        expect(search.elevation!.resolve(<WidgetState>{}), 0);
        expect(
          search.backgroundColor!.resolve(<WidgetState>{}),
          scheme.surfaceContainerHigh,
        );
        expect(
          search.surfaceTintColor!.resolve(<WidgetState>{}),
          Colors.transparent,
        );
        expect(search.shape!.resolve(<WidgetState>{}), isA<StadiumBorder>());
        expect(search.side!.resolve(<WidgetState>{}), BorderSide.none);
        expect(
          search.side!.resolve(<WidgetState>{WidgetState.hovered}),
          BorderSide(color: scheme.outlineVariant),
        );
        expect(
          search.side!.resolve(<WidgetState>{WidgetState.focused}),
          BorderSide(color: scheme.primary, width: 1.5),
        );
        expect(
          search.hintStyle!.resolve(<WidgetState>{})?.color,
          scheme.onSurfaceVariant,
        );

        final SliderThemeData slider = theme.sliderTheme;
        expect(slider.trackHeight, 4);
        expect(slider.padding, isNull);
        expect(slider.activeTrackColor, scheme.primary);
        expect(slider.inactiveTrackColor, scheme.surfaceContainerHighest);
        expect(slider.thumbColor, scheme.primary);
        expect(slider.overlayColor, scheme.primary.withValues(alpha: 0.12));
        final RoundSliderThumbShape thumb =
            slider.thumbShape! as RoundSliderThumbShape;
        expect(thumb.enabledThumbRadius, 7);
        expect(thumb.elevation, 0);
        expect(thumb.pressedElevation, 0);

        final InputDecorationThemeData input = theme.inputDecorationTheme;
        expect(input.filled, isTrue);
        expect(input.fillColor, scheme.surfaceContainerHigh);
        expect(input.contentPadding, isNotNull);
        final OutlineInputBorder border = input.border! as OutlineInputBorder;
        expect(border.borderRadius, BorderRadius.circular(12));
        expect(border.borderSide, BorderSide.none);
        final OutlineInputBorder enabled =
            input.enabledBorder! as OutlineInputBorder;
        expect(enabled.borderRadius, BorderRadius.circular(12));
        expect(enabled.borderSide, BorderSide.none);
        final OutlineInputBorder focused =
            input.focusedBorder! as OutlineInputBorder;
        expect(
          focused.borderSide,
          BorderSide(color: scheme.primary, width: 1.5),
        );
        final OutlineInputBorder error =
            input.errorBorder! as OutlineInputBorder;
        expect(error.borderSide.color, scheme.error);
        final OutlineInputBorder focusedError =
            input.focusedErrorBorder! as OutlineInputBorder;
        expect(
          focusedError.borderSide,
          BorderSide(color: scheme.error, width: 1.5),
        );

        final CardThemeData card = theme.cardTheme;
        expect(card.color, scheme.surfaceContainerLow);
        expect(card.elevation, 0);
        expect(card.surfaceTintColor, Colors.transparent);
        final RoundedRectangleBorder cardShape =
            card.shape! as RoundedRectangleBorder;
        expect(cardShape.borderRadius, BorderRadius.circular(12));

        final ChipThemeData chip = theme.chipTheme;
        expect(chip.backgroundColor, scheme.surfaceContainerLow);
        expect(chip.selectedColor, scheme.secondaryContainer);
        expect(
          WidgetStateProperty.resolveAs<BorderSide?>(chip.side, <WidgetState>{
            WidgetState.selected,
          }),
          BorderSide.none,
        );
        expect(
          WidgetStateProperty.resolveAs<BorderSide?>(
            chip.side,
            <WidgetState>{},
          ),
          BorderSide(color: scheme.outlineVariant),
        );

        expect(
          theme.navigationRailTheme.backgroundColor,
          scheme.surfaceContainerLow,
        );
        expect(
          theme.navigationRailTheme.indicatorColor,
          scheme.secondaryContainer,
        );
        expect(
          theme.navigationBarTheme.backgroundColor,
          scheme.surfaceContainer,
        );
        expect(
          theme.navigationBarTheme.indicatorColor,
          scheme.secondaryContainer,
        );
        expect(theme.navigationBarTheme.surfaceTintColor, Colors.transparent);

        expect(
          theme.tabBarTheme.dividerColor,
          scheme.outlineVariant.withValues(alpha: 0.45),
        );
        expect(theme.tabBarTheme.labelColor, scheme.primary);
        expect(theme.tabBarTheme.unselectedLabelColor, scheme.onSurfaceVariant);
        expect(theme.scrollbarTheme.radius, const Radius.circular(999));
        expect(theme.scrollbarTheme.minThumbLength, 40);

        expect(
          theme.menuTheme.style?.backgroundColor?.resolve(<WidgetState>{}),
          scheme.surfaceContainerHigh,
        );
        expect(
          theme.menuTheme.style?.surfaceTintColor?.resolve(<WidgetState>{}),
          Colors.transparent,
        );
        expect(
          theme.dropdownMenuTheme.inputDecorationTheme?.fillColor,
          scheme.surfaceContainerHigh,
        );
        expect(theme.popupMenuTheme.color, scheme.surfaceContainerHigh);
        expect(
          theme.bottomSheetTheme.backgroundColor,
          scheme.surfaceContainerLow,
        );
        expect(theme.bottomSheetTheme.showDragHandle, isTrue);
        expect(theme.dialogTheme.backgroundColor, scheme.surfaceContainerHigh);
      }
    });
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

    test('simulation builds an official-token spring between endpoints', () {
      final AzuroseMotion motion = AzuroseMotion.expressive;
      final simulation = motion.simulation(
        motion.spatialDefault,
        start: 0,
        end: 1,
      );
      expect(simulation.x(0), 0);
      expect(simulation.x(1), closeTo(1, 0.2));
      expect(simulation.isDone(10), isTrue);
      expect(motion.emphasizedDecelerate, Easing.emphasizedDecelerate);
      expect(motion.emphasizedAccelerate, Easing.emphasizedAccelerate);
      expect(
        AzuroseMotion.standard.emphasizedDecelerate,
        Easing.standardDecelerate,
      );
    });
  });
}
