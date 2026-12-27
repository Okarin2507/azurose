/// Shared responsive dialog host for Azurose overlays.
///
/// Opens a `Dialog.fullscreen` below the 600 dp compact breakpoint and a
/// size-constrained centered `Dialog` on Medium and wider windows.
library;

import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:material_ui/material_ui.dart';

/// Shows [child] fullscreen on compact windows (`width < 600`) or constrained
/// to [maxWidth] × [maxHeight] inside a centered [Dialog] on wider windows.
Future<T?> showAzuroseAdaptiveDialog<T>(
  BuildContext context, {
  required Widget child,
  double maxWidth = 620,
  double maxHeight = 720,
  bool barrierDismissible = true,
}) {
  if (MediaQuery.sizeOf(context).width <
      WindowSizeClass.compact.maxWidthExclusive) {
    return showDialog<T>(
      context: context,
      barrierDismissible: barrierDismissible,
      builder: (BuildContext dialogContext) => Dialog.fullscreen(child: child),
    );
  }
  return showDialog<T>(
    context: context,
    barrierDismissible: barrierDismissible,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth, maxHeight: maxHeight),
        child: child,
      ),
    ),
  );
}
