/// The multi-select shortcuts shared by the library lists (UX_SPEC §9.3):
/// Ctrl+A selects every shown row, Esc clears the selection.
///
/// Both actions are **guarded** (the `_GuardedAction` pattern from
/// `app/shortcuts`): Ctrl+A yields to a focused text field (where it means
/// select-all-text), and Esc only fires while a selection exists and focus
/// is outside a text field — otherwise it bubbles up to the shell, which
/// uses Esc to close the supporting pane (UX_SPEC §2.3).
library;

import 'package:azurose/core/actions/focus_guards.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart';

class _SelectAllIntent extends Intent {
  const _SelectAllIntent();
}

class _ClearSelectionIntent extends Intent {
  const _ClearSelectionIntent();
}

/// An [Action] whose enablement is decided when the key is pressed.
class _GuardedSelectionAction<I extends Intent> extends Action<I> {
  _GuardedSelectionAction({required this.onInvoke, required this.enabled});

  final Object? Function(I intent) onInvoke;
  final bool Function() enabled;

  @override
  bool isEnabled(I intent) => enabled();

  @override
  Object? invoke(I intent) => onInvoke(intent);
}

/// Wraps a selectable list section with guarded Ctrl+A / Esc handling.
class SelectionShortcuts extends StatelessWidget {
  const SelectionShortcuts({
    required this.child,
    required this.onSelectAll,
    required this.onClear,
    this.clearEnabled = _alwaysEnabled,
    super.key,
  });

  final Widget child;
  final VoidCallback onSelectAll;
  final VoidCallback onClear;

  /// Whether clearing may fire (a selection exists); evaluated per key press.
  final bool Function() clearEnabled;

  static bool _alwaysEnabled() => true;

  @override
  Widget build(BuildContext context) {
    return Shortcuts(
      shortcuts: <ShortcutActivator, Intent>{
        const SingleActivator(LogicalKeyboardKey.keyA, control: true):
            const _SelectAllIntent(),
        const SingleActivator(LogicalKeyboardKey.escape):
            const _ClearSelectionIntent(),
      },
      child: Actions(
        actions: <Type, Action<Intent>>{
          _SelectAllIntent: _GuardedSelectionAction<_SelectAllIntent>(
            enabled: () => !textFieldHasFocus(),
            onInvoke: (_SelectAllIntent intent) {
              onSelectAll();
              return null;
            },
          ),
          _ClearSelectionIntent: _GuardedSelectionAction<_ClearSelectionIntent>(
            enabled: () => clearEnabled() && !textFieldHasFocus(),
            onInvoke: (_ClearSelectionIntent intent) {
              onClear();
              return null;
            },
          ),
        },
        child: child,
      ),
    );
  }
}
