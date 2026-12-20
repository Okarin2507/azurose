/// A dismissible YouTube Music notice banner (sign-in prompt, expired session).
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// One tonal banner with an optional action and dismiss control.
class YtmBanner extends StatelessWidget {
  const YtmBanner({
    required this.message,
    this.actionLabel,
    this.onAction,
    this.dismissTooltip,
    this.onDismiss,
    this.isError = false,
    super.key,
  });

  final String message;
  final String? actionLabel;
  final VoidCallback? onAction;
  final String? dismissTooltip;
  final VoidCallback? onDismiss;
  final bool isError;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final Color foreground = isError
        ? scheme.onErrorContainer
        : scheme.onSurfaceVariant;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    return Card.filled(
      margin: EdgeInsets.symmetric(horizontal: compact ? 16 : 24, vertical: 4),
      color: isError ? scheme.errorContainer : scheme.surfaceContainerLow,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 8, 8, 8),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(
              child: Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(
                  message,
                  style: text.bodyMedium?.copyWith(color: foreground),
                ),
              ),
            ),
            if (actionLabel != null && onAction != null)
              Padding(
                padding: const EdgeInsets.only(left: 8),
                child: FilledButton.tonal(
                  onPressed: onAction,
                  child: Text(actionLabel!),
                ),
              ),
            if (onDismiss != null)
              IconButton(
                icon: const Icon(AzuroseIcons.close),
                tooltip: dismissTooltip,
                onPressed: onDismiss,
              ),
          ],
        ),
      ),
    );
  }
}
