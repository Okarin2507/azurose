/// Focus guards for the global keyboard map (UX_SPEC §9.1).
///
/// Extracted from `app_shortcuts.dart` (WP5.3 review round 1, file size):
/// the tier tests the shortcut actions share. A modal dialog/menu/sheet
/// over the page counts as an interactive focus (fix 2): tier-1 keys
/// (`F`, `Q`, `L`, Space, arrows) must never fire underneath one, exactly
/// as `Esc` already yielded to `PopupRoute`s.
library;

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart'
    show InkResponse, MenuController, Scaffold, ScaffoldState;

/// True when primary focus is on the shell, not on an interactive widget
/// (UX_SPEC §9.1): no text field, no control/list/grid focus, and no
/// modal layer open above the page.
bool shellHasFocus() => !interactiveFocus();

/// True while a text field does **not** have primary focus. The tier-2
/// transport chords stop at a text field, where they move or select by
/// word (§9.1 rule 2); only `Ctrl+F` stays available there.
bool notInTextField() => !textFieldHasFocus();

/// Whether a modal route (dialog, menu, bottom sheet) or a scaffold
/// drawer is open over the focused widget — the check `Esc` has always
/// used to yield to the top-most layer (§2.3, review WP5.1 R2 I1).
/// An open `MenuAnchor` menu counts too (round 2 nit): menus live in an
/// overlay portal, not a `PopupRoute`, so without this F could close
/// the layer from under an open queue menu.
bool modalLayerOpen() {
  final BuildContext? focusCtx = FocusManager.instance.primaryFocus?.context;
  if (focusCtx == null) {
    return false;
  }
  if (MenuController.maybeOf(focusCtx)?.isOpen ?? false) {
    return true;
  }
  if (ModalRoute.of(focusCtx) is PopupRoute) {
    return true;
  }
  final ScaffoldState? scaffold = Scaffold.maybeOf(focusCtx);
  return scaffold != null &&
      (scaffold.isDrawerOpen || scaffold.isEndDrawerOpen);
}

bool textFieldHasFocus() {
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    return false;
  }
  if (context.widget is EditableText) {
    return true;
  }
  bool inTextField = false;
  context.visitAncestorElements((Element element) {
    if (element.widget is EditableText) {
      inTextField = true;
      return false;
    }
    return true;
  });
  return inTextField;
}

/// Whether the focused widget is a control, list item, grid item or text
/// field — or a modal layer is open above it (review round 1 fix 2).
///
/// Flutter's Material controls all sit on one of three focus
/// implementations: `EditableText` (text fields), `InkResponse` (buttons,
/// list tiles, cards, navigation items) or `FocusableActionDetector`
/// (sliders and other custom controls). An ancestor check covers the
/// `Focus` widget each of them builds.
bool interactiveFocus() {
  if (textFieldHasFocus() || modalLayerOpen()) {
    return true;
  }
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    // No widget has focus (or only the root scope): the shell owns the keys.
    return false;
  }
  bool interactive = false;
  context.visitAncestorElements((Element element) {
    final Widget widget = element.widget;
    if (widget is FocusableActionDetector || widget is InkResponse) {
      interactive = true;
      return false;
    }
    return true;
  });
  return interactive;
}
