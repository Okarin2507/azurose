/// The minimise / maximise-restore / close buttons shared by the two desktop
/// bars (`TitleBar` and `DesktopTopNav`).
///
/// Official `IconButton`s, sized down from the 24 dp default: the glyphs match
/// the 18 dp icons of the top bar's Add music and Settings pills.
library;

import 'package:azurose/app/shell/window_close.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The three window buttons of the borderless desktop window.
class WindowButtons extends ConsumerWidget {
  const WindowButtons({super.key});

  static const double _iconSize = 18;
  static const Size _buttonSize = Size.square(32);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final WindowControls controls = ref.read(windowControlsProvider);
    final ButtonStyle style = IconButton.styleFrom(
      iconSize: _iconSize,
      minimumSize: _buttonSize,
      maximumSize: _buttonSize,
      padding: EdgeInsets.zero,
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      foregroundColor: Theme.of(context).colorScheme.onSurfaceVariant,
    );

    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 4,
      children: <Widget>[
        IconButton(
          style: style,
          icon: const Icon(AzuroseIcons.minimize),
          tooltip: l10n.windowMinimize,
          onPressed: () => controls.minimize().ignore(),
        ),
        ValueListenableBuilder<bool>(
          valueListenable: controls.maximized,
          builder: (BuildContext context, bool maximized, Widget? _) =>
              IconButton(
                style: style,
                icon: Icon(
                  maximized
                      ? AzuroseIcons.filterNone
                      : AzuroseIcons.cropSquare,
                ),
                tooltip: maximized ? l10n.windowRestore : l10n.windowMaximize,
                onPressed: () => controls.toggleMaximized().ignore(),
              ),
        ),
        IconButton(
          style: style,
          icon: const Icon(AzuroseIcons.close),
          tooltip: l10n.windowClose,
          onPressed: closeWindow,
        ),
      ],
    );
  }
}
