/// Tapping outside a text field hides the iOS on-screen keyboard.
///
/// Flutter keeps the focus on a touch outside a field in a native mobile app,
/// and iPhones have no key or system gesture that hides the keyboard, so it
/// would cover the results for good. Every field asks its ancestors through
/// [EditableTextTapOutsideIntent]; this answers for the whole app.
library;

import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Unfocuses the active text field on a tap or scroll outside it (iOS only).
class KeyboardDismiss extends ConsumerWidget {
  const KeyboardDismiss({required this.child, super.key});

  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!ref.watch(capabilitiesProvider).isIos) {
      return child;
    }
    return Actions(
      actions: <Type, Action<Intent>>{
        EditableTextTapOutsideIntent:
            CallbackAction<EditableTextTapOutsideIntent>(
              onInvoke: (EditableTextTapOutsideIntent intent) {
                intent.focusNode.unfocus();
                return null;
              },
            ),
      },
      child: child,
    );
  }
}
