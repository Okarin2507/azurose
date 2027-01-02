/// Settings → Online sources → YouTube Music (WP10.2c, D-30/D-31): the enable
/// switch, account status and sign-in/out, audio quality, autoplay radio,
/// music-video height and autoplay, and the Discord button. Hidden entirely when
/// the engine was not compiled with YouTube Music.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The YouTube Music group inside Settings → Online sources.
class YtmSettingsSection extends ConsumerStatefulWidget {
  const YtmSettingsSection({
    required this.settings,
    this.onlyRowIds,
    super.key,
  });

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  @override
  ConsumerState<YtmSettingsSection> createState() => _YtmSettingsSectionState();
}

class _YtmSettingsSectionState extends ConsumerState<YtmSettingsSection> {
  bool _busy = false;

  static const List<String> _rowIds = <String>[
    'ytmEnabled',
    'ytmAccount',
    'ytmQuality',
    'ytmAutoplayRadio',
    'ytmVideoMaxHeight',
    'ytmVideoAutoplay',
    'ytmDiscordButton',
  ];

  bool _show(String id) =>
      widget.onlyRowIds == null || widget.onlyRowIds!.contains(id);

  Future<void> _signOut() async {
    if (_busy) {
      return;
    }
    setState(() => _busy = true);
    final bool ok = await ref
        .read(settingsControllerProvider.notifier)
        .ytmSignOut();
    if (!mounted) {
      return;
    }
    setState(() => _busy = false);
    if (!ok) {
      final AppLocalizations l10n = AppLocalizations.of(context);
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(l10n.ytmSignOutFailed)));
    }
  }

  Future<void> _dismissReauth() async {
    await ref
        .read(settingsControllerProvider.notifier)
        .ytmDismissReauthNotice();
  }

  Future<void> _setYtmEnabled(
    BuildContext context,
    SettingsController actions,
    bool value,
  ) async {
    if (value && ref.read(capabilitiesProvider).isIos) {
      final AppLocalizations l10n = AppLocalizations.of(context);
      final bool? confirmed = await showDialog<bool>(
        context: context,
        animationStyle: azuroseDialogAnimationStyle(context),
        builder: (BuildContext dialogContext) => AlertDialog(
          title: Text(l10n.settingsYtmIosWarningTitle),
          content: Text(l10n.settingsYtmIosWarningBody),
          actions: <Widget>[
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: Text(l10n.dialogCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: Text(l10n.settingsYtmIosWarningConfirm),
            ),
          ],
        ),
      );
      if (confirmed != true || !context.mounted) {
        return;
      }
    }
    if (!context.mounted) {
      return;
    }
    await runSettingsSave(
      context,
      () => actions.apply(
        (AppSettings current) => current.copyWith(ytmEnabled: value),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final bool ytmCompiled = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmCompiled),
    );
    if (!ytmCompiled || !_rowIds.any(_show)) {
      return const SizedBox.shrink();
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final AppSettings s = widget.settings;
    final YtmAuthState auth = ref.watch(
      projectionProvider.select((ProjectionState state) => state.ytmAuth),
    );
    final String accountStatus;
    if (auth.signedIn) {
      final String? name = auth.accountName;
      accountStatus = name == null || name.trim().isEmpty
          ? l10n.settingsYtmAccountSignedInGeneric
          : l10n.settingsYtmAccountSignedIn(name);
    } else if (auth.needsReauth != null) {
      accountStatus = l10n.settingsYtmAccountExpired;
    } else {
      accountStatus = l10n.settingsYtmAccountSignedOut;
    }
    final bool signingIn = auth.authImporting || _busy;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        ListTile(
          leading: const Icon(AzuroseIcons.musicNote),
          title: Text(l10n.settingsYtmGroupTitle),
          subtitle: Text(l10n.settingsYtmGroupDescription),
        ),
        if (_show('ytmEnabled'))
          SettingsSwitchRow(
            title: l10n.settingsYtmEnable,
            description: l10n.settingsYtmEnableDescription,
            value: s.ytmEnabled,
            onChanged: (bool value) =>
                unawaited(_setYtmEnabled(context, actions, value)),
          ),
        if (_show('ytmAccount')) ...<Widget>[
          ListTile(
            leading: const Icon(AzuroseIcons.person),
            title: Text(l10n.settingsYtmAccount),
            subtitle: Text(
              accountStatus,
              style: auth.needsReauth != null
                  ? TextStyle(color: Theme.of(context).colorScheme.error)
                  : null,
            ),
          ),
          if (signingIn)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  const AzuroseLinearProgress(),
                  const SizedBox(height: 4),
                  Text(
                    l10n.settingsYtmSigningIn,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 8),
                ],
              ),
            ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
            child: Wrap(
              spacing: 8,
              runSpacing: 8,
              children: <Widget>[
                if (auth.signedIn)
                  OutlinedButton.icon(
                    onPressed: signingIn ? null : _signOut,
                    icon: const Icon(AzuroseIcons.close),
                    label: Text(l10n.settingsYtmSignOut),
                  )
                else
                  FilledButton.icon(
                    onPressed: signingIn
                        ? null
                        : () => unawaited(showYtmSignInDialog(context)),
                    icon: const Icon(AzuroseIcons.person),
                    label: Text(
                      auth.needsReauth != null
                          ? l10n.settingsYtmSignInAgain
                          : l10n.settingsYtmSignIn,
                    ),
                  ),
                if (auth.needsReauth != null)
                  TextButton(
                    onPressed: signingIn
                        ? null
                        : () => unawaited(_dismissReauth()),
                    child: Text(l10n.settingsYtmDismissNotice),
                  ),
              ],
            ),
          ),
        ],
        if (_show('ytmQuality'))
          SettingsControlRow(
            title: l10n.settingsYtmQuality,
            description: l10n.settingsYtmQualityDescription,
            child: SegmentedButton<YtmQuality>(
              showSelectedIcon: false,
              segments: <ButtonSegment<YtmQuality>>[
                ButtonSegment<YtmQuality>(
                  value: YtmQuality.low,
                  label: Text(l10n.settingsYtmQualityLow),
                ),
                ButtonSegment<YtmQuality>(
                  value: YtmQuality.normal,
                  label: Text(l10n.settingsYtmQualityNormal),
                ),
                ButtonSegment<YtmQuality>(
                  value: YtmQuality.high,
                  label: Text(l10n.settingsYtmQualityHigh),
                ),
              ],
              selected: <YtmQuality>{s.ytmQuality},
              onSelectionChanged: (Set<YtmQuality> selected) => runSettingsSave(
                context,
                () => actions.apply(
                  (AppSettings current) =>
                      current.copyWith(ytmQuality: selected.single),
                ),
              ),
            ),
          ),
        if (_show('ytmAutoplayRadio'))
          SettingsSwitchRow(
            title: l10n.settingsYtmAutoplayRadio,
            description: l10n.settingsYtmAutoplayRadioDescription,
            value: s.ytmAutoplayRadio,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings current) =>
                    current.copyWith(ytmAutoplayRadio: value),
              ),
            ),
          ),
        if (_show('ytmVideoMaxHeight'))
          SettingsControlRow(
            title: l10n.settingsYtmVideoMaxHeight,
            description: l10n.settingsYtmVideoMaxHeightDescription,
            child: SegmentedButton<YtmVideoMaxHeight>(
              showSelectedIcon: false,
              segments: <ButtonSegment<YtmVideoMaxHeight>>[
                ButtonSegment<YtmVideoMaxHeight>(
                  value: YtmVideoMaxHeight.p480,
                  label: Text(l10n.settingsYtmVideoHeight480),
                ),
                ButtonSegment<YtmVideoMaxHeight>(
                  value: YtmVideoMaxHeight.p720,
                  label: Text(l10n.settingsYtmVideoHeight720),
                ),
                ButtonSegment<YtmVideoMaxHeight>(
                  value: YtmVideoMaxHeight.p1080,
                  label: Text(l10n.settingsYtmVideoHeight1080),
                ),
              ],
              selected: <YtmVideoMaxHeight>{s.ytmVideoMaxHeight},
              onSelectionChanged: (Set<YtmVideoMaxHeight> selected) =>
                  runSettingsSave(
                    context,
                    () => actions.apply(
                      (AppSettings current) =>
                          current.copyWith(ytmVideoMaxHeight: selected.single),
                    ),
                  ),
            ),
          ),
        if (_show('ytmVideoAutoplay'))
          SettingsSwitchRow(
            title: l10n.settingsYtmVideoAutoplay,
            description: l10n.settingsYtmVideoAutoplayDescription,
            value: s.ytmVideoAutoplay,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings current) =>
                    current.copyWith(ytmVideoAutoplay: value),
              ),
            ),
          ),
        if (_show('ytmDiscordButton'))
          SettingsSwitchRow(
            title: l10n.settingsYtmDiscordButton,
            description: l10n.settingsYtmDiscordButtonDescription,
            value: s.ytmDiscordButton,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings current) =>
                    current.copyWith(ytmDiscordButton: value),
              ),
            ),
          ),
      ],
    );
  }
}
