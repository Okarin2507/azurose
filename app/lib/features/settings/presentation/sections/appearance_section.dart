/// Settings → Appearance (UX_SPEC §6.2 group 5): theme, Material color source
/// (default / cover / wallpaper), interface scale, animations, desktop window
/// buttons and language.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/accent_source.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/core/state/app_scale.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/app_scale_control.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Appearance group section.
class AppearanceSection extends ConsumerWidget {
  const AppearanceSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AppLanguage language = ref.watch(appLanguageProvider);
    final AccentSource accentSource = AccentSource.resolve(
      override: ref.watch(accentSourceProvider),
      accentFromCover: settings.accentFromCover,
    );
    final double appScale = ref.watch(appScaleProvider);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('colorScheme'))
          SettingsControlRow(
            title: l10n.settingsTheme,
            description: l10n.settingsThemeDescription,
            child: SegmentedButton<ColorSchemePreference>(
              segments: <ButtonSegment<ColorSchemePreference>>[
                ButtonSegment<ColorSchemePreference>(
                  value: ColorSchemePreference.system,
                  label: Text(l10n.settingsThemeSystem),
                ),
                ButtonSegment<ColorSchemePreference>(
                  value: ColorSchemePreference.light,
                  label: Text(l10n.settingsThemeLight),
                ),
                ButtonSegment<ColorSchemePreference>(
                  value: ColorSchemePreference.dark,
                  label: Text(l10n.settingsThemeDark),
                ),
              ],
              selected: <ColorSchemePreference>{settings.colorScheme},
              onSelectionChanged: (Set<ColorSchemePreference> selected) =>
                  runSettingsSave(
                    context,
                    () => actions.apply(
                      (AppSettings s) =>
                          s.copyWith(colorScheme: selected.single),
                    ),
                  ),
            ),
          ),
        if (_show('accentFromCover'))
          SettingsControlRow(
            title: l10n.settingsAccentSource,
            description: l10n.settingsAccentSourceDescription,
            child: SegmentedButton<AccentSource>(
              segments: <ButtonSegment<AccentSource>>[
                ButtonSegment<AccentSource>(
                  value: AccentSource.defaultAccent,
                  label: Text(l10n.settingsAccentSourceDefault),
                ),
                ButtonSegment<AccentSource>(
                  value: AccentSource.cover,
                  label: Text(l10n.settingsAccentSourceCover),
                ),
                ButtonSegment<AccentSource>(
                  value: AccentSource.wallpaper,
                  label: Text(l10n.settingsAccentSourceWallpaper),
                ),
              ],
              selected: <AccentSource>{accentSource},
              onSelectionChanged: (Set<AccentSource> selected) {
                final AccentSource next = selected.single;
                runSettingsSave(context, () async {
                  final bool uiSaved = await ref
                      .read(accentSourceProvider.notifier)
                      .select(next);
                  if (!uiSaved) {
                    return false;
                  }
                  final bool wantCover = next == AccentSource.cover;
                  if (settings.accentFromCover == wantCover) {
                    return true;
                  }
                  return actions.apply(
                    (AppSettings s) => s.copyWith(accentFromCover: wantCover),
                  );
                });
              },
            ),
          ),
        if (_show('appScale'))
          SettingsControlRow(
            title: l10n.settingsAppScale,
            description: l10n.settingsAppScaleDescription,
            child: AppScaleControl(
              scale: appScale,
              onCommit: (double next) => runSettingsSave(
                context,
                () => ref.read(appScaleProvider.notifier).setScale(next),
              ),
              onReset: () => runSettingsSave(
                context,
                () => ref.read(appScaleProvider.notifier).reset(),
              ),
            ),
          ),
        if (_show('enableAnimations'))
          SettingsSwitchRow(
            title: l10n.settingsEnableAnimations,
            description: l10n.settingsEnableAnimationsDescription,
            value: settings.enableAnimations,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(enableAnimations: value),
              ),
            ),
          ),
        if (_show('showTitlebar'))
          SettingsSwitchRow(
            title: l10n.settingsShowTitlebar,
            description: l10n.settingsShowTitlebarDescription,
            value: settings.showTitlebar,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(showTitlebar: value),
              ),
            ),
          ),
        if (_show('language'))
          SettingsControlRow(
            title: l10n.settingsLanguage,
            description: l10n.settingsLanguageDescription,
            child: SegmentedButton<AppLanguage>(
              segments: <ButtonSegment<AppLanguage>>[
                ButtonSegment<AppLanguage>(
                  value: AppLanguage.system,
                  label: Text(l10n.settingsLanguageSystem),
                ),
                ButtonSegment<AppLanguage>(
                  value: AppLanguage.english,
                  label: Text(l10n.settingsLanguageEnglish),
                ),
                ButtonSegment<AppLanguage>(
                  value: AppLanguage.vietnamese,
                  label: Text(l10n.settingsLanguageVietnamese),
                ),
              ],
              selected: <AppLanguage>{language},
              onSelectionChanged: (Set<AppLanguage> selected) =>
                  runSettingsSave(
                    context,
                    () => ref
                        .read(appLanguageProvider.notifier)
                        .select(selected.single),
                  ),
            ),
          ),
      ],
    );
  }
}
