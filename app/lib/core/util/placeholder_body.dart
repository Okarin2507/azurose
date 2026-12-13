/// The body of a destination that P5 builds.
///
/// P4 ships the shell, the router and the library/player pieces the phase exit needs; the other
/// destinations are reachable but empty. This widget says exactly that, with the shared state
/// parts (UX_SPEC §8.2), so a placeholder never looks like a broken screen.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A "coming soon" state message.
class PlaceholderBody extends StatelessWidget {
  const PlaceholderBody({super.key});

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return StateMessage(
      icon: AzuroseIcons.musicNote,
      title: l10n.placeholderTitle,
      body: l10n.placeholderBody,
    );
  }
}
