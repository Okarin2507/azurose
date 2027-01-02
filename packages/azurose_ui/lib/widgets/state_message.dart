/// The shared state message from UX_SPEC §8.2: one icon in a tonal surface, a title, at most one
/// sentence of body copy, at most one `FilledButton` (the primary action) and one `TextButton`.
/// Only iOS onboarding adds a tonal button, for its second picker.
///
/// Every empty, error and "not applicable" state uses these parts instead of inventing its own
/// shape (UX_SPEC §8: "State widgets are one set of parts").
library;

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// A centred state message.
class StateMessage extends StatelessWidget {
  const StateMessage({
    required this.icon,
    required this.title,
    this.body,
    this.actionLabel,
    this.onAction,
    this.alternativeLabel,
    this.onAlternative,
    this.secondaryLabel,
    this.onSecondary,
    this.detail,
    this.copyDetailLabel,
    super.key,
  });

  final IconData icon;
  final String title;
  final String? body;

  /// Label and callback of the single primary action (usually `FilledButton`).
  final String? actionLabel;
  final VoidCallback? onAction;

  /// Label and callback of another way to do what the primary action does (`FilledButton.tonal`).
  final String? alternativeLabel;
  final VoidCallback? onAlternative;

  /// Label and callback of the single secondary action (usually `TextButton`).
  final String? secondaryLabel;
  final VoidCallback? onSecondary;

  /// Technical detail hidden behind [copyDetailLabel] (§8.2 rule 2: an error
  /// never shows a raw string as its message; the detail is copyable instead).
  /// Rendered only when both are set, as the one `TextButton` when there is no
  /// [secondaryLabel].
  final String? detail;
  final String? copyDetailLabel;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 420),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Container(
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  color: scheme.secondaryContainer,
                  shape: BoxShape.circle,
                ),
                child: Icon(icon, size: 28, color: scheme.onSecondaryContainer),
              ),
              const SizedBox(height: 16),
              Text(title, textAlign: TextAlign.center, style: text.titleMedium),
              if (body != null) ...<Widget>[
                const SizedBox(height: 4),
                Text(
                  body!,
                  textAlign: TextAlign.center,
                  style: text.bodyMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
              if (actionLabel != null && onAction != null) ...<Widget>[
                const SizedBox(height: 16),
                FilledButton(onPressed: onAction, child: Text(actionLabel!)),
              ],
              if (alternativeLabel != null &&
                  onAlternative != null) ...<Widget>[
                const SizedBox(height: 8),
                FilledButton.tonal(
                  onPressed: onAlternative,
                  child: Text(alternativeLabel!),
                ),
              ],
              if (secondaryLabel != null && onSecondary != null) ...<Widget>[
                const SizedBox(height: 8),
                TextButton(
                  onPressed: onSecondary,
                  child: Text(secondaryLabel!),
                ),
              ],
              if (detail != null && copyDetailLabel != null) ...<Widget>[
                const SizedBox(height: 8),
                TextButton(
                  onPressed: () =>
                      Clipboard.setData(ClipboardData(text: detail!)).ignore(),
                  child: Text(copyDetailLabel!),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
