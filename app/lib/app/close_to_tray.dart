/// Close-to-tray (WP5.8, UX_SPEC §6.2 group 7 + overlay O11): what closing the window
/// means, and the first-close "Background play" prompt.
///
/// The decision mirrors the legacy `request_close_main`: with a tray available, an unset
/// choice (`MinimizeToTray == null`) asks, `true` hides the window to the tray (playback
/// continues, the engine stays up), and everything else quits through the shutdown
/// observer's flush-then-exit path. Without a tray there is nowhere to hide to, so the
/// window always quits.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

/// What a window close should do.
enum CloseAction {
  /// Run the engine shutdown and exit.
  quit,

  /// Hide the window to the tray; the engine keeps playing.
  hideToTray,

  /// Ask first (the O11 prompt): the user picks minimize or quit, optionally remembered.
  ask,
}

/// The pure close decision (legacy `request_close_main`).
CloseAction resolveCloseAction({
  required bool? minimizeToTray,
  required bool trayAvailable,
}) {
  if (!trayAvailable) {
    return CloseAction.quit;
  }
  return switch (minimizeToTray) {
    true => CloseAction.hideToTray,
    null => CloseAction.ask,
    false => CloseAction.quit,
  };
}

/// The user's answer to the first-close prompt.
final class CloseChoice {
  const CloseChoice({required this.minimize, required this.remember});

  /// True: minimize to the tray. False: quit.
  final bool minimize;

  /// Persist the choice into `MinimizeToTray` (the legacy "Remember my choice").
  final bool remember;
}

/// Shows the O11 "Background play" prompt on the root navigator and returns the choice,
/// or null when dismissed (Esc / barrier), which the caller reads as "stay open".
///
/// The shutdown observer lives above `MaterialApp`, so it has no route context of its
/// own; the router's navigator key is the one context that is always mounted. When
/// animations are disabled (setting off / power saver, WP5.8 r1) the dialog's entrance
/// animation is zeroed instead of playing.
Future<CloseChoice?> showClosePrompt() {
  final BuildContext? context = appNavigatorKey.currentContext;
  if (context == null) {
    return Future<CloseChoice?>.value(null);
  }
  final bool animationsDisabled = MediaQuery.disableAnimationsOf(context);
  return showDialog<CloseChoice>(
    context: context,
    animationStyle: animationsDisabled
        ? const AnimationStyle(duration: Duration.zero)
        : null,
    builder: (BuildContext context) => const _ClosePromptDialog(),
  );
}

/// Dismisses a showing close prompt without a choice (review r1: the engine stopped
/// underneath it). The dialog's own navigator is tracked at build time, so this pops
/// exactly the prompt route and never a page underneath it.
void dismissClosePrompt() {
  _promptNavigator?.pop();
}

NavigatorState? _promptNavigator;

class _ClosePromptDialog extends StatefulWidget {
  const _ClosePromptDialog();

  @override
  State<_ClosePromptDialog> createState() => _ClosePromptDialogState();
}

class _ClosePromptDialogState extends State<_ClosePromptDialog> {
  bool _remember = false;

  @override
  void initState() {
    super.initState();
    _promptNavigator = Navigator.of(context);
  }

  @override
  void dispose() {
    _promptNavigator = null;
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return AlertDialog(
      title: Text(l10n.closePromptTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Text(l10n.closePromptBody),
          CheckboxListTile(
            title: Text(l10n.closePromptRemember),
            value: _remember,
            onChanged: (bool? value) =>
                setState(() => _remember = value ?? false),
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () =>
              Navigator.of(context)
                  .pop(CloseChoice(minimize: false, remember: _remember)),
          child: Text(l10n.closePromptQuit),
        ),
        FilledButton(
          onPressed: () =>
              Navigator.of(context)
                  .pop(CloseChoice(minimize: true, remember: _remember)),
          child: Text(l10n.closePromptMinimize),
        ),
      ],
    );
  }
}
