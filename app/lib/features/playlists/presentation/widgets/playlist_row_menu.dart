/// One S5 row's `PlaylistActions.menu` (UX_SPEC §4.4, §7.1): the official `MenuAnchor` presenter
/// with a controller the row shares with `CatalogueKeyShortcuts` (`Menu` / `Shift+F10`).
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/widgets.dart';

/// The row's overflow menu.
class PlaylistRowMenu extends StatefulWidget {
  const PlaylistRowMenu({
    required this.target,
    required this.commands,
    required this.tooltip,
    this.controller,
    super.key,
  });

  final PlaylistTarget target;
  final CatalogueCommands commands;
  final String tooltip;

  /// The row's shared controller, so `Menu` / `Shift+F10` opens this menu.
  final ActionMenuController? controller;

  @override
  State<PlaylistRowMenu> createState() => _PlaylistRowMenuState();
}

class _PlaylistRowMenuState extends State<PlaylistRowMenu> {
  final ActionMenuController _fallback = ActionMenuController();

  ActionMenuController get _controller => widget.controller ?? _fallback;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return ActionMenuButton(
      controller: _controller,
      tooltip: widget.tooltip,
      sectionsBuilder: () =>
          PlaylistActions.menu(widget.commands, l10n, widget.target),
    );
  }
}
