/// Shared elevated surface card for floating non-blocking status banners
/// (scan progress, missing tracks, lyrics batch, background imports/exports).
library;

import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/animated_presence.dart';
import 'package:material_ui/material_ui.dart';

/// Tonal floating card matching the shell's bottom-right notice stack, with
/// spring-driven entrance and smooth height transitions.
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
    final AzuroseMotion motion = AzuroseMotion.of(context);
    final bool wide = MediaQuery.sizeOf(context).width >= 600;
    return AzuroseAnimatedPresence(
      visible: true,
      animateInitial: true,
      fast: true,
      builder: (BuildContext context, double t, Widget card) => Opacity(
        opacity: t,
        child: Transform.translate(
          offset: Offset(wide ? 18 * (1 - t) : 0, wide ? 0 : 12 * (1 - t)),
          child: Transform.scale(
            scale: 0.96 + 0.04 * t,
            alignment: wide ? Alignment.bottomRight : Alignment.bottomCenter,
            child: card,
          ),
        ),
      ),
      child: Material(
        color: scheme.surfaceContainerHigh,
        elevation: 6,
        shadowColor: scheme.shadow.withValues(alpha: 0.35),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: BorderSide(
            color: scheme.outlineVariant.withValues(alpha: 0.65),
          ),
        ),
        clipBehavior: Clip.antiAlias,
        child: AnimatedSize(
          duration: motion.resolveDuration(context, motion.standardDuration),
          curve: motion.emphasizedDecelerate,
          alignment: Alignment.topCenter,
          child: Padding(padding: padding, child: child),
        ),
      ),
    );
  }
}
