/// `ScrollGlideScope`: active scrolling state for hover suppression.
///
/// Each scrollable's behavior wraps its subtree in a [ScrollGlideScope]. The
/// scope combines this scrollable's notifications (and Lenis glide state) with
/// ancestor scopes so nested lists report a single active-scrolling state.
library;

import 'package:flutter/foundation.dart' show ValueListenable;
import 'package:flutter/widgets.dart';

/// Exposes whether any ancestor scrollable is currently scrolling or gliding.
///
/// [isScrollingOf] deliberately uses `getInheritedWidgetOfExactType` rather
/// than `dependOnInheritedWidgetOfExactType`: event callbacks (hover, pointer
/// enters) can ask cheaply without registering a rebuild dependency.
class ScrollGlideScope extends InheritedWidget {
  const ScrollGlideScope({
    required this.scrolling,
    required super.child,
    super.key,
  });

  /// The active scrolling state of this scrollable and its ancestors.
  final ValueListenable<bool> scrolling;

  /// Whether an ancestor scrollable is scrolling/gliding right now.
  static bool isScrollingOf(BuildContext context) {
    final ScrollGlideScope? scope = context
        .getInheritedWidgetOfExactType<ScrollGlideScope>();
    return scope?.scrolling.value ?? false;
  }

  @override
  bool updateShouldNotify(ScrollGlideScope oldWidget) =>
      !identical(scrolling, oldWidget.scrolling);
}

/// Tracks active scroll notifications for one scrollable (internal helper).
class ScrollGlideTracker extends StatefulWidget {
  const ScrollGlideTracker({required this.child, this.external, super.key});

  final Widget child;
  final ValueListenable<bool>? external;

  @override
  State<ScrollGlideTracker> createState() => ScrollGlideTrackerState();
}

class ScrollGlideTrackerState extends State<ScrollGlideTracker> {
  final ValueNotifier<bool> _scrolling = ValueNotifier<bool>(false);
  ValueListenable<bool>? _parent;
  bool _self = false;

  @override
  void initState() {
    super.initState();
    widget.external?.addListener(_update);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final ValueListenable<bool>? parent = context
        .dependOnInheritedWidgetOfExactType<ScrollGlideScope>()
        ?.scrolling;
    if (!identical(parent, _parent)) {
      _parent?.removeListener(_update);
      _parent = parent;
      _parent?.addListener(_update);
    }
    _update();
  }

  @override
  void didUpdateWidget(covariant ScrollGlideTracker oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.external, widget.external)) {
      oldWidget.external?.removeListener(_update);
      widget.external?.addListener(_update);
      _update();
    }
  }

  void _update() {
    final bool value =
        _self || (widget.external?.value ?? false) || (_parent?.value ?? false);
    if (_scrolling.value != value) {
      _scrolling.value = value;
    }
  }

  bool _onNotification(ScrollNotification notification) {
    if (notification.depth != 0) {
      return false;
    }
    if (notification is ScrollStartNotification ||
        notification is ScrollUpdateNotification) {
      _self = true;
    } else if (notification is ScrollEndNotification) {
      _self = false;
    } else {
      return false;
    }
    _update();
    return false;
  }

  @override
  void dispose() {
    widget.external?.removeListener(_update);
    _parent?.removeListener(_update);
    _scrolling.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ScrollGlideScope(
      scrolling: _scrolling,
      child: NotificationListener<ScrollNotification>(
        onNotification: _onNotification,
        child: widget.child,
      ),
    );
  }
}
