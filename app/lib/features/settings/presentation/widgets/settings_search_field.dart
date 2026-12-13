/// The top settings search field (UX_SPEC §4.8): live-filters the real controls by title,
/// description and keywords; `Esc` clears it; on wide windows it takes focus on open.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart' show KeyDownEvent, LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';

/// The settings search field.
class SettingsSearchField extends StatelessWidget {
  const SettingsSearchField({
    required this.controller,
    required this.focusNode,
    required this.autofocus,
    required this.onChanged,
    required this.onClear,
    super.key,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final bool autofocus;
  final ValueChanged<String> onChanged;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // The TextField owns [focusNode]; this ancestor only observes Esc on its way up.
    return Focus(
      canRequestFocus: false,
      onKeyEvent: (FocusNode node, KeyEvent event) {
        if (event is KeyDownEvent &&
            event.logicalKey == LogicalKeyboardKey.escape &&
            controller.text.isNotEmpty) {
          onClear();
          return KeyEventResult.handled;
        }
        return KeyEventResult.ignored;
      },
      child: ValueListenableBuilder<TextEditingValue>(
        valueListenable: controller,
        builder: (BuildContext context, TextEditingValue value, Widget? child) {
          return TextField(
            controller: controller,
            focusNode: focusNode,
            autofocus: autofocus,
            onChanged: onChanged,
            textInputAction: TextInputAction.search,
            decoration: InputDecoration(
              hintText: l10n.settingsSearchHint,
              prefixIcon: const Icon(AzuroseIcons.search),
              suffixIcon: value.text.isEmpty
                  ? null
                  : IconButton(
                      icon: const Icon(AzuroseIcons.close),
                      tooltip: l10n.settingsClearSearch,
                      onPressed: onClear,
                    ),
            ),
          );
        },
      ),
    );
  }
}
