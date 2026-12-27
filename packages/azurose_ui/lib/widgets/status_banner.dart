/// Shared elevated surface card for floating non-blocking status banners
/// (scan progress, missing tracks, lyrics batch).
library;

import 'package:material_ui/material_ui.dart';

/// Tonal floating card matching the shell's bottom-right notice stack.
class StatusBannerCard extends StatelessWidget {
  const StatusBannerCard({
    required this.child,
    this.padding = const EdgeInsets.fromLTRB(14, 10, 10, 10),
    super.key,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerHigh,
      elevation: 6,
      shadowColor: scheme.shadow.withValues(alpha: 0.35),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.65)),
      ),
      clipBehavior: Clip.antiAlias,
      child: Padding(padding: padding, child: child),
    );
  }
}
