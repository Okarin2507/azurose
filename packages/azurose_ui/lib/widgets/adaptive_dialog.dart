/// Shared responsive dialog and modal bottom sheet hosts for Azurose overlays.
///
/// Opens a `Dialog.fullscreen` below the 600 dp compact breakpoint and a
/// size-constrained centered `Dialog` on Medium and wider windows, honoring
/// `MediaQuery.disableAnimations` consistently across every dialog and sheet.
library;

import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:material_ui/material_ui.dart';

/// Animation style that snaps open and closed when reduced motion is enabled.
AnimationStyle? azuroseDialogAnimationStyle(BuildContext context) =>
    MediaQuery.disableAnimationsOf(context)
    ? const AnimationStyle(
        duration: Duration.zero,
        reverseDuration: Duration.zero,
      )
    : null;

/// Opens a Material 3 modal bottom sheet with unified drag handle, safe-area
/// handling, height cap, and reduced-motion support.
Future<T?> showAzuroseBottomSheet<T>(
  BuildContext context, {
  required WidgetBuilder builder,
  double maxHeightFraction = 0.85,
  bool isScrollControlled = true,
  bool useRootNavigator = false,
  bool isDismissible = true,
  bool enableDrag = true,
}) {
  return showModalBottomSheet<T>(
    context: context,
    useSafeArea: true,
    showDragHandle: true,
    isScrollControlled: isScrollControlled,
    useRootNavigator: useRootNavigator,
    isDismissible: isDismissible,
    enableDrag: enableDrag,
    sheetAnimationStyle: azuroseDialogAnimationStyle(context),
    builder: (BuildContext sheetContext) => ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(sheetContext).height * maxHeightFraction,
      ),
      child: builder(sheetContext),
    ),
  );
}

/// Shows [child] fullscreen on compact windows (`width < 600`) or constrained
/// to [maxWidth] × [maxHeight] inside a centered [Dialog] on wider windows.
Future<T?> showAzuroseAdaptiveDialog<T>(
  BuildContext context, {
  required Widget child,
  double maxWidth = 620,
  double maxHeight = 720,
  bool barrierDismissible = true,
}) {
  final AnimationStyle? style = azuroseDialogAnimationStyle(context);
  if (MediaQuery.sizeOf(context).width <
      WindowSizeClass.compact.maxWidthExclusive) {
    return showDialog<T>(
      context: context,
      barrierDismissible: barrierDismissible,
      animationStyle: style,
      builder: (BuildContext dialogContext) => Dialog.fullscreen(child: child),
    );
  }
  return showDialog<T>(
    context: context,
    barrierDismissible: barrierDismissible,
    animationStyle: style,
    builder: (BuildContext dialogContext) => Dialog(
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth, maxHeight: maxHeight),
        child: child,
      ),
    ),
  );
}
