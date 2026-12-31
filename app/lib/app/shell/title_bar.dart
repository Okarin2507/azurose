/// The borderless desktop title bar (S1, UX_SPEC §4.1, O-06, WP5.1).
///
/// A `surfaceContainerLow` region with a bottom hairline divider that carries
/// the window drag and the official minimise / maximise-restore / close
/// `IconButton`s. The GTK operations behind the buttons live in the Linux
/// runner (`azurose/window` channel, `window_controls.dart`); double-clicking
/// the drag area toggles maximisation, like a native title bar. The close
/// button runs the embedder's cancelable exit request itself
/// (`handleRequestAppExit`, then `exitApplication(required)` only on an exit
/// answer) (review r1: `SystemNavigator.pop` on Linux quits the GTK app
/// directly, bypassing the shutdown observer's flush and close-to-tray).
///
/// Used on compact desktop windows and on the full-player route; wide desktop
/// windows use `DesktopTopNav`, and touch platforms have no title bar.
library;

import 'package:azurose/app/shell/window_close.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_logo.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The top-bar search field's focus node (WP5.1 review I4).
///
/// One node for the app's lifetime, owned here so the global shortcuts can
/// focus the top search field directly on medium/wide desktop windows
/// (`Ctrl+F` / `/`): UX_SPEC §2.5 keeps the field in the top bar there, and
/// the Search page must not steal focus back with a duplicate field.
/// Compact and touch windows use the Search page's own field instead.
final Provider<FocusNode> titleSearchFocusProvider = Provider<FocusNode>((
  Ref ref,
) {
  final FocusNode node = FocusNode(debugLabel: 'title-search');
  ref.onDispose(node.dispose);
  return node;
}, name: 'titleSearchFocus');

/// The borderless title bar: app logo and name, drag area, window buttons.
class TitleBar extends ConsumerStatefulWidget {
  const TitleBar({required this.showWindowButtons, super.key});

  /// Whether the minimise / maximise / close buttons show (`ShowTitlebar`).
  ///
  /// The drag area stays either way (UX_SPEC §4.1).
  final bool showWindowButtons;

  /// The bar's height in dp (UX_SPEC §4.1 wireframe).
  static const double height = 48;

  @override
  ConsumerState<TitleBar> createState() => _TitleBarState();
}

class _TitleBarState extends ConsumerState<TitleBar> {
  @override
  void initState() {
    super.initState();
    ref.read(windowControlsProvider).ensureListener();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    if (!ref.watch(capabilitiesProvider).isDesktop) {
      return const SizedBox.shrink();
    }
    final WindowControls controls = ref.read(windowControlsProvider);
    final double width = MediaQuery.sizeOf(context).width;

    final Widget windowButtons = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        IconButton(
          icon: const Icon(AzuroseIcons.minimize),
          tooltip: l10n.windowMinimize,
          onPressed: () => controls.minimize().ignore(),
        ),
        ValueListenableBuilder<bool>(
          valueListenable: controls.maximized,
          builder: (BuildContext context, bool maximized, Widget? _) =>
              IconButton(
                icon: Icon(
                  maximized ? AzuroseIcons.filterNone : AzuroseIcons.cropSquare,
                ),
                tooltip: maximized ? l10n.windowRestore : l10n.windowMaximize,
                onPressed: () => controls.toggleMaximized().ignore(),
              ),
        ),
        IconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: l10n.windowClose,
          onPressed: closeWindow,
        ),
      ],
    );

    return Material(
      // Tonal title bar that reads as one piece with the shell below it.
      color: scheme.surfaceContainerLow,
      child: DecoratedBox(
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(
              color: scheme.outlineVariant.withValues(alpha: 0.45),
            ),
          ),
        ),
        child: SizedBox(
          height: TitleBar.height,
          child: Stack(
            children: <Widget>[
              // The drag region fills the bar behind the controls: a pan moves
              // the window, a double-click toggles maximisation (native
              // title-bar behaviour). Window buttons sit above it and keep
              // their own hits.
              Positioned.fill(
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onPanStart: (DragStartDetails details) => controls
                      .startMove(
                        details.globalPosition.dx,
                        details.globalPosition.dy,
                      )
                      .ignore(),
                  onDoubleTap: () => controls.toggleMaximized().ignore(),
                  child: const SizedBox.expand(),
                ),
              ),
              Row(
                children: <Widget>[
                  const SizedBox(width: 16),
                  // The logo joins the name from 480 dp up; below that (with
                  // 200 % text) name + window buttons already fill the bar, so
                  // the bare name keeps the compact bar overflow-free.
                  if (width >= 480) ...<Widget>[
                    const AzuroseLogo(size: 22),
                    const SizedBox(width: 8),
                  ],
                  Text(
                    l10n.appTitle,
                    style: text.titleSmall?.copyWith(color: scheme.onSurface),
                  ),
                  const Spacer(),
                  if (widget.showWindowButtons) windowButtons,
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
