/// An inline YouTube Music failure line with a Retry action (a failed "load more"
/// or refresh while the already-loaded content stays visible), or Sign in when
/// the failure is an auth issue.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:material_ui/material_ui.dart';

/// A compact error row for partial pages.
class YtmInlineError extends StatelessWidget {
  const YtmInlineError({
    required this.kind,
    required this.onRetry,
    this.onSignIn,
    super.key,
  });

  final YtmErrorKind kind;
  final VoidCallback onRetry;
  final VoidCallback? onSignIn;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool needsSignIn =
        kind == YtmErrorKind.notSignedIn || kind == YtmErrorKind.authExpired;
    final VoidCallback? action = needsSignIn ? onSignIn : onRetry;
    final String actionLabel = needsSignIn ? l10n.ytmSignIn : l10n.ytmRetry;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Text(
              ytmErrorTitle(l10n, kind),
              style: Theme.of(context).textTheme.bodyMedium
                  ?.copyWith(color: scheme.error),
            ),
          ),
          if (action != null) ...<Widget>[
            const SizedBox(width: 8),
            TextButton(onPressed: action, child: Text(actionLabel)),
          ],
        ],
      ),
    );
  }
}
