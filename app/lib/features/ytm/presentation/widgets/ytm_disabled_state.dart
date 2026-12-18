/// The clean empty state shown when `/ytm*` is opened while the feature is off
/// (either not compiled or `ytmEnabled` is false), with a jump to Settings →
/// Online sources.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A centered card explaining that YouTube Music is off.
class YtmDisabledState extends StatelessWidget {
  const YtmDisabledState({required this.onOpenSettings, super.key});

  final VoidCallback onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 460),
          child: Card.filled(
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  CircleAvatar(
                    radius: 30,
                    backgroundColor: scheme.secondaryContainer,
                    foregroundColor: scheme.onSecondaryContainer,
                    child: const Icon(AzuroseIcons.musicNote, size: 28),
                  ),
                  const SizedBox(height: 16),
                  Text(
                    l10n.ytmDisabledTitle,
                    textAlign: TextAlign.center,
                    style: text.titleMedium,
                  ),
                  const SizedBox(height: 8),
                  Text(
                    l10n.ytmDisabledBody,
                    textAlign: TextAlign.center,
                    style: text.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 16),
                  FilledButton(
                    onPressed: onOpenSettings,
                    child: Text(l10n.ytmOpenOnlineSources),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
