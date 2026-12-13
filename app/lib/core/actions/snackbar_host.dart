/// The host that turns [ActionSnackBarService] messages into official
/// `SnackBar`s (WP5.0, UX_SPEC §10.4, O12).
///
/// It shows one at a time, 4 s (6 s with an action), above the player bar or
/// mini player and as a polite live region. The app shell installs it; the
/// catalogue only enqueues messages.
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Hosts the queue above [child].
class ActionSnackBarHost extends ConsumerStatefulWidget {
  const ActionSnackBarHost({
    required this.child,
    this.bottomInset = 8,
    super.key,
  });

  final Widget child;

  /// Space kept free at the bottom so the bar sits above the player bar or
  /// mini player, never over it (UX_SPEC §10.4 rule 2).
  final double bottomInset;

  @override
  ConsumerState<ActionSnackBarHost> createState() => _ActionSnackBarHostState();
}

class _ActionSnackBarHostState extends ConsumerState<ActionSnackBarHost> {
  ActionSnackBarService? _service;
  SnackMessage? _showing;

  @override
  void initState() {
    super.initState();
    _service = ref.read(actionSnackBarProvider);
    _service!.current.addListener(_onMessage);
  }

  @override
  void dispose() {
    _service?.current.removeListener(_onMessage);
    super.dispose();
  }

  void _onMessage() {
    final ActionSnackBarService? service = _service;
    if (!mounted || service == null) {
      return;
    }
    final SnackMessage? message = service.current.value;
    if (message == null || identical(message, _showing)) {
      return;
    }
    final ScaffoldMessengerState? messenger = ScaffoldMessenger.maybeOf(
      context,
    );
    if (messenger == null) {
      // No scaffold yet (the first frame): drop it rather than leak a listener.
      service.completed(message);
      return;
    }
    _showing = message;
    messenger.hideCurrentSnackBar();
    final ScaffoldFeatureController<SnackBar, SnackBarClosedReason> controller =
        messenger.showSnackBar(
          SnackBar(
            content: Semantics(
              liveRegion: true,
              container: true,
              child: Text(message.text),
            ),
            action: message.actionLabel == null
                ? null
                : SnackBarAction(
                    label: message.actionLabel!,
                    onPressed: message.onAction ?? () {},
                  ),
            duration: Duration(seconds: message.actionLabel == null ? 4 : 6),
            behavior: SnackBarBehavior.floating,
            margin: EdgeInsets.fromLTRB(16, 0, 16, widget.bottomInset),
          ),
        );
    controller.closed.then((SnackBarClosedReason reason) {
      if (!mounted) {
        return;
      }
      if (identical(_showing, message)) {
        _showing = null;
      }
      service.completed(message);
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
