/// Settings → Appearance (UX_SPEC §6.2 group 5): theme, accent from cover, animations and
/// the desktop window buttons.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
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
          SettingsSwitchRow(
            title: l10n.settingsAccentFromCover,
            description: l10n.settingsAccentFromCoverDescription,
            value: settings.accentFromCover,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(accentFromCover: value),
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
