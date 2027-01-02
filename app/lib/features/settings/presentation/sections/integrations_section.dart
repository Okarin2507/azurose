/// Settings → Integrations (UX_SPEC §6.2 group 7, desktop only): tray icon, close
/// behavior, Discord rich presence and its artwork.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Integrations group section.
class IntegrationsSection extends ConsumerWidget {
  const IntegrationsSection({
    required this.settings,
    this.onlyRowIds,
    super.key,
  });

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final DiscordRpcStatus? discordStatus = ref.watch(
      snapshotProvider.select((AppSnapshot? s) => s?.platform.discordStatus),
    );
    final String discordSubtitle = switch (discordStatus) {
      DiscordRpcStatus.connected => l10n.settingsDiscordConnected,
      DiscordRpcStatus.waitingForDiscord => l10n.settingsDiscordWaiting,
      DiscordRpcStatus.rejected => l10n.settingsDiscordRejected,
      DiscordRpcStatus.disabled ||
      null => l10n.settingsEnableDiscordRpcDescription,
    };

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('enableTray'))
          SettingsSwitchRow(
            title: l10n.settingsEnableTray,
            description: l10n.settingsEnableTrayDescription,
            value: settings.enableTray,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(enableTray: value),
              ),
            ),
          ),
        if (_show('minimizeToTray'))
          SettingsControlRow(
            title: l10n.settingsMinimizeToTray,
            description: l10n.settingsMinimizeToTrayDescription,
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                return DropdownMenu<bool?>(
                  key: ValueKey<bool?>(settings.minimizeToTray),
                  width: constraints.maxWidth,
                  initialSelection: settings.minimizeToTray,
                  requestFocusOnTap: false,
                  enableSearch: false,
                  label: Text(l10n.settingsMinimizeToTray),
                  dropdownMenuEntries: <DropdownMenuEntry<bool?>>[
                    DropdownMenuEntry<bool?>(
                      value: null,
                      label: l10n.settingsCloseAsk,
                    ),
                    DropdownMenuEntry<bool?>(
                      value: true,
                      label: l10n.settingsCloseMinimizeToTray,
                    ),
                    DropdownMenuEntry<bool?>(
                      value: false,
                      label: l10n.settingsCloseQuit,
                    ),
                  ],
                  onSelected: (bool? value) => runSettingsSave(
                    context,
                    () => actions.apply(
                      (AppSettings s) => s.copyWith(minimizeToTray: value),
                    ),
                  ),
                );
              },
            ),
          ),
        if (_show('enableDiscordRpc'))
          SettingsSwitchRow(
            title: l10n.settingsEnableDiscordRpc,
            description: discordSubtitle,
            value: settings.enableDiscordRpc,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(enableDiscordRpc: value),
              ),
            ),
          ),
        if (_show('discordFetchArtwork'))
          SettingsSwitchRow(
            title: l10n.settingsDiscordFetchArtwork,
            description: l10n.settingsDiscordFetchArtworkDescription,
            value: settings.discordFetchArtwork,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(discordFetchArtwork: value),
              ),
            ),
          ),
      ],
    );
  }
}
