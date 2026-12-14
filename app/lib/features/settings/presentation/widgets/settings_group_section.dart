/// Renders one settings group's section (the dispatcher both the group pages and the
/// search results use, so search always shows the real controls, UX_SPEC §4.8).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/presentation/sections/about_section.dart';
import 'package:azurose/features/settings/presentation/sections/advanced_section.dart';
import 'package:azurose/features/settings/presentation/sections/appearance_section.dart';
import 'package:azurose/features/settings/presentation/sections/audio_output_section.dart';
import 'package:azurose/features/settings/presentation/sections/backup_section.dart';
import 'package:azurose/features/settings/presentation/sections/equalizer_section.dart';
import 'package:azurose/features/settings/presentation/sections/history_section.dart';
import 'package:azurose/features/settings/presentation/sections/integrations_section.dart';
import 'package:azurose/features/settings/presentation/sections/library_section.dart';
import 'package:azurose/features/settings/presentation/sections/online_section.dart';
import 'package:azurose/features/settings/presentation/sections/playback_section.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Material, MaterialType;

/// The section widget for [group], optionally filtered to [onlyRowIds].
class SettingsGroupSection extends StatelessWidget {
  const SettingsGroupSection({
    required this.group,
    required this.settings,
    this.onlyRowIds,
    super.key,
  });

  final SettingsGroupId group;
  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  @override
  Widget build(BuildContext context) => Material(
    // Transparent ink ancestor for the section's tiles: the route transition's
    // ColoredBox sits between them and the shell Material in the ancestor chain.
    type: MaterialType.transparency,
    child: switch (group) {
      SettingsGroupId.playback => PlaybackSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.audioOutput => AudioOutputSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.equalizer => EqualizerSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.library => LibrarySection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.appearance => AppearanceSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.online => OnlineSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.integrations => IntegrationsSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.history => HistorySection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.backup => BackupSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.advanced => AdvancedSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
      SettingsGroupId.about => AboutSection(
        settings: settings,
        onlyRowIds: onlyRowIds,
      ),
    },
  );
}
