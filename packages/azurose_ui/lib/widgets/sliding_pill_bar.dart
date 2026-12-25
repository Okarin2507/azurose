/// A horizontal tab row with an expressive sliding stadium pill behind the
/// active item (legacy iced `motion::tab_indicator(..., Marker::Pill)`).
///
/// The pill glides and resizes with the official Material 3 Expressive spring
/// (`AzuroseMotion.spatialDefault`), fades/scale out when [activeIndex] is
/// null (for example on Search or Settings) and snaps without any ticker when
/// `MediaQuery.disableAnimationsOf` is true. It composes official TextButtons
/// and a scheme-coloured `StadiumBorder` surface; no custom painting.
library;

import 'package:azurose_ui/theme/motion.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

/// One clickable item in a [SlidingPillBar].
@immutable
class SlidingPillItem {
  const SlidingPillItem({
    required this.label,
    required this.onTap,
    this.tooltip,
  });

  /// Visible label (already localised by the caller).
  final String label;
  final VoidCallback onTap;
  final String? tooltip;
}

/// A row of pill tabs with one sliding active indicator.
class SlidingPillBar extends StatefulWidget {
  const SlidingPillBar({
    required this.items,
    required this.activeIndex,
    this.height = 38,
    this.spacing = 4,
    this.pillColor,
    this.activeForegroundColor,
    this.foregroundColor,
    super.key,
  }) : assert(items.length > 0);

  final List<SlidingPillItem> items;

  /// Index of the active tab, or null to fade the pill out.
  final int? activeIndex;
  final double height;
  final double spacing;
  final Color? pillColor;
  final Color? activeForegroundColor;
  final Color? foregroundColor;

  /// The key of the sliding pill, for testing and ancestor lookups.
  static const Key pillKey = ValueKey<String>('sliding-pill');

  @override
  State<SlidingPillBar> createState() => _SlidingPillBarState();
}

class _SlidingPillBarState extends State<SlidingPillBar>
    with TickerProviderStateMixin {
  final GlobalKey _stackKey = GlobalKey();
  final List<GlobalKey> _keys = <GlobalKey>[];
  late final AnimationController _slide = AnimationController.unbounded(
    vsync: this,
  );
  late final AnimationController _presence = AnimationController.unbounded(
    vsync: this,
  );
  late final Listenable _motion = Listenable.merge(<Listenable>[
    _slide,
    _presence,
  ]);
  List<Rect> _rects = const <Rect>[];
  Rect _from = Rect.zero;
  Rect _to = Rect.zero;
  bool _hasRect = false;
  bool _disabled = false;
  bool _syncScheduled = false;
  SpringDescription _spring = Springs.expressiveDefaultSpatial;
  double _presenceTarget = 0;
  int _slideGen = 0;
  int _presenceGen = 0;
  @override
  void initState() {
    super.initState();
    _resetKeys();
    _scheduleSync();
  }

  @override
  void didUpdateWidget(covariant SlidingPillBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    final bool same =
        oldWidget.items.length == widget.items.length &&
        !Iterable<int>.generate(widget.items.length)
            .any((int i) => oldWidget.items[i].label != widget.items[i].label);
    final bool layoutChanged =
        oldWidget.spacing != widget.spacing ||
        oldWidget.height != widget.height;
    if (!same) {
      _resetKeys();
      _slideGen++;
      _slide.stop();
      _scheduleSync();
    } else if (layoutChanged || oldWidget.activeIndex != widget.activeIndex) {
      _scheduleSync();
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // Subscribe to text scale changes so tab pills re-measure automatically.
    MediaQuery.textScalerOf(context);
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    _spring = motion.spatialDefault;
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    if (disabled && !_disabled) _stopAll();
    _disabled = disabled;
    _scheduleSync();
  }

  @override
  void dispose() {
    _slide.dispose();
    _presence.dispose();
    super.dispose();
  }

  void _resetKeys() => _keys
    ..clear()
    ..addAll(List<GlobalKey>.generate(widget.items.length, (_) => GlobalKey()));
  void _scheduleSync() {
    if (_syncScheduled) return;
    _syncScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _syncScheduled = false;
      if (!mounted) return;
      _measure();
      _sync();
    });
  }

  void _measure() {
    final RenderBox? stack =
        _stackKey.currentContext?.findRenderObject() as RenderBox?;
    if (stack == null || !stack.hasSize) return;
    final List<Rect> rects = <Rect>[];
    for (final GlobalKey key in _keys) {
      final RenderBox? box =
          key.currentContext?.findRenderObject() as RenderBox?;
      if (box == null || !box.hasSize) return;
      rects.add(box.localToGlobal(Offset.zero, ancestor: stack) & box.size);
    }
    if (!listEquals(_rects, rects)) setState(() => _rects = rects);
  }

  Rect _currentRect() => Rect.lerp(_from, _to, _slide.value) ?? _to;
  void _stopAll() {
    _slideGen++;
    _presenceGen++;
    _slide.stop();
    _presence.stop();
  }

  void _run(
    AnimationController c,
    double start,
    double end,
    bool Function() live,
  ) {
    c.stop();
    c.value = start;
    c
        .animateWith(SpringSimulation(_spring, start, end, 0))
        .whenCompleteOrCancel(() {
          if (mounted && live()) c.value = end;
        });
  }

  void _animateSlide() {
    final int gen = ++_slideGen;
    _run(_slide, 0, 1, () => gen == _slideGen);
  }

  void _animatePresence(double target) {
    final int gen = ++_presenceGen;
    final double start = _presence.value.clamp(0.0, 1.0).toDouble();
    _run(_presence, start, target, () => gen == _presenceGen);
  }

  void _sync() {
    final int? active = widget.activeIndex;
    final Rect? target = active != null && active >= 0 && active < _rects.length
        ? _rects[active]
        : null;
    if (_disabled) {
      _stopAll();
      _presenceTarget = target == null ? 0 : 1;
      _presence.value = _presenceTarget;
      if (target != null) {
        _from = _to = target;
        _hasRect = true;
        _slide.value = 1;
      }
      return;
    }
    final double pTarget = target == null ? 0 : 1;
    if (pTarget != _presenceTarget) {
      _presenceTarget = pTarget;
      _animatePresence(pTarget);
    }
    if (target == null) {
      if (!_hasRect) return;
      final Rect frozen = _currentRect();
      _slideGen++;
      _slide.stop();
      _from = _to = frozen;
      _slide.value = 1;
      return;
    }
    if (_hasRect && _to == target) return;
    final bool hidden =
        !_hasRect || (_presence.value <= 0.001 && !_presence.isAnimating);
    if (hidden) {
      _slideGen++;
      _slide.stop();
      _from = _to = target;
      _hasRect = true;
      _slide.value = 1;
    } else {
      _from = _currentRect();
      _to = target;
      _hasRect = true;
      _animateSlide();
    }
  }

  Widget _tab(BuildContext context, int index) {
    final SlidingPillItem item = widget.items[index];
    final bool active = widget.activeIndex == index;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextStyle? labelStyle = Theme.of(context).textTheme.labelLarge
        ?.copyWith(fontWeight: FontWeight.w700);
    final Widget button = TextButton(
      onPressed: item.onTap,
      style: TextButton.styleFrom(
        foregroundColor: active
            ? widget.activeForegroundColor ?? scheme.onSecondaryContainer
            : widget.foregroundColor ?? scheme.onSurfaceVariant,
        visualDensity: VisualDensity.standard,
        minimumSize: Size(0, widget.height),
        maximumSize: Size(double.infinity, widget.height),
        padding: const EdgeInsets.symmetric(horizontal: 14),
        shape: const StadiumBorder(),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        alignment: Alignment.center,
        textStyle: labelStyle,
      ),
      child: Text(item.label, maxLines: 1, softWrap: false),
    );
    final Widget semantic = Semantics(selected: active, child: button);
    return item.tooltip == null
        ? semantic
        : Tooltip(message: item.tooltip!, child: semantic);
  }

  @override
  Widget build(BuildContext context) {
    final Color pillColor =
        widget.pillColor ?? Theme.of(context).colorScheme.secondaryContainer;
    final Widget row = NotificationListener<SizeChangedLayoutNotification>(
      onNotification: (SizeChangedLayoutNotification _) {
        _scheduleSync();
        return false;
      },
      child: SizeChangedLayoutNotifier(
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: widget.spacing,
          children: <Widget>[
            for (int i = 0; i < widget.items.length; i++)
              KeyedSubtree(key: _keys[i], child: _tab(context, i)),
          ],
        ),
      ),
    );
    return RepaintBoundary(
      child: SizedBox(
        height: widget.height,
        child: ListenableBuilder(
          listenable: _motion,
          child: row,
          builder: (BuildContext context, Widget? tabsRow) {
            final int? active = widget.activeIndex;
            final bool hasActive =
                active != null && active >= 0 && active < _rects.length;
            final double presence = _disabled
                ? (hasActive ? 1.0 : 0.0)
                : _presence.value.clamp(0.0, 1.0).toDouble();
            final Rect? rect = _disabled
                ? (hasActive ? _rects[active] : null)
                : (_hasRect && presence > 0.001 ? _currentRect() : null);
            final Widget? pill =
                rect != null && presence > 0.001 && rect.width > 0.5
                ? Positioned(
                    left: rect.left,
                    top: rect.top,
                    width: rect.width,
                    height: rect.height,
                    child: IgnorePointer(
                      key: SlidingPillBar.pillKey,
                      child: Opacity(
                        opacity: presence,
                        child: Transform.scale(
                          scale: 0.92 + 0.08 * presence,
                          child: DecoratedBox(
                            decoration: ShapeDecoration(
                              color: pillColor,
                              shape: const StadiumBorder(),
                            ),
                          ),
                        ),
                      ),
                    ),
                  )
                : null;
            return Stack(
              key: _stackKey,
              alignment: Alignment.center,
              clipBehavior: Clip.none,
              children: <Widget>[?pill, tabsRow!],
            );
          },
        ),
      ),
    );
  }
}
