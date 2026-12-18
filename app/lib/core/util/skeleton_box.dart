/// A lightweight M3 skeleton placeholder (WP5.19a): a tonal block that gently
/// pulses while its page's first data loads, so switching top-level tabs
/// never flashes a blank or spinner-only body.
///
/// Static when animations are disabled (`MediaQuery.disableAnimationsOf` —
/// the app forces that off in power-saver tiers and from the
/// `EnableAnimations` setting): the box then renders as a plain static tonal
/// container and no ticker runs. Tickers also stop automatically while the
/// route is hidden (`TickerMode`, §7.3). Colours and shape come from the
/// theme only (§3.6: scheme roles, no hard-coded colours); the pulse is a
/// colour lerp between two `surfaceContainer` roles over one local
/// `AnimationController` (§7.3: rebuilds stay inside this box, behind a
/// `RepaintBoundary`). Decorative: excluded from semantics, the page's own
/// heading/progress remains the accessible signal.
library;

import 'package:material_ui/material_ui.dart';

/// One skeleton block: size it like the content it stands in for.
class SkeletonBox extends StatefulWidget {
  const SkeletonBox({
    this.width,
    this.height,
    this.borderRadius = const BorderRadius.all(Radius.circular(12)),
    super.key,
  });

  /// The block's width in dp, or null to stretch (in a stretched column).
  final double? width;

  /// The block's height in dp.
  final double? height;

  /// The corner radius; defaults to the 12 dp card corner the placeholder
  /// blocks stand in for.
  final BorderRadiusGeometry? borderRadius;

  @override
  State<SkeletonBox> createState() => _SkeletonBoxState();
}

class _SkeletonBoxState extends State<SkeletonBox>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse;
  bool _pulsing = false;

  @override
  void initState() {
    super.initState();
    _pulse = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 1400),
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    if (disabled) {
      if (_pulsing) {
        _pulse.stop();
        _pulsing = false;
      }
    } else if (!_pulsing) {
      _pulse.repeat(reverse: true);
      _pulsing = true;
    }
  }

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  Widget _box(Color color) {
    return Container(
      width: widget.width,
      height: widget.height,
      decoration: BoxDecoration(
        color: color,
        borderRadius: widget.borderRadius,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    return ExcludeSemantics(
      child: RepaintBoundary(
        child: disabled
            ? _box(scheme.surfaceContainerHighest)
            : AnimatedBuilder(
                animation: _pulse,
                builder: (BuildContext context, Widget? _) => _box(
                  Color.lerp(
                    scheme.surfaceContainerHighest,
                    scheme.surfaceContainerLow,
                    _pulse.value,
                  )!,
                ),
              ),
      ),
    );
  }
}
