/// Settings (S13, UX_SPEC §3.1): P4 keeps the destination reachable; P5 builds the group pages.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The settings index, or one group page when [group] is set.
class SettingsPage extends StatelessWidget {
  const SettingsPage({this.group, super.key});

  /// The group segment of `/settings/:group`, or null for the index.
  final String? group;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? current = group;
    if (current == null) {
      return const PlaceholderBody();
    }
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navSettings),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/settings'),
        ),
        title: Text(l10n.navSettings),
      ),
      body: const PlaceholderBody(),
    );
  }
}
