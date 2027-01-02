/// Structured YouTube Music failure copy (WP10.2c) and the shared state card
/// using the app's one state-message vocabulary (UX_SPEC §8.2).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The localized title for a YouTube Music failure [kind].
String ytmErrorTitle(AppLocalizations l10n, YtmErrorKind kind) =>
    switch (kind) {
      YtmErrorKind.disabled => l10n.ytmErrorDisabledTitle,
      YtmErrorKind.notSignedIn => l10n.ytmErrorNotSignedInTitle,
      YtmErrorKind.authExpired => l10n.ytmErrorAuthExpiredTitle,
      YtmErrorKind.offline => l10n.ytmErrorOfflineTitle,
      YtmErrorKind.unsupported => l10n.ytmErrorUnsupportedTitle,
      YtmErrorKind.cancelled ||
      YtmErrorKind.generic => l10n.ytmErrorGenericTitle,
    };

/// The localized one-sentence explanation for a YouTube Music failure [kind].
String ytmErrorBody(AppLocalizations l10n, YtmErrorKind kind) => switch (kind) {
  YtmErrorKind.disabled => l10n.ytmErrorDisabledBody,
  YtmErrorKind.notSignedIn => l10n.ytmErrorNotSignedInBody,
  YtmErrorKind.authExpired => l10n.ytmErrorAuthExpiredBody,
  YtmErrorKind.offline => l10n.ytmErrorOfflineBody,
  YtmErrorKind.unsupported => l10n.ytmErrorUnsupportedBody,
  YtmErrorKind.cancelled || YtmErrorKind.generic => l10n.ytmErrorGenericBody,
};

/// The full-screen YouTube Music error state with its recovery action.
class YtmErrorView extends StatelessWidget {
  const YtmErrorView({
    required this.kind,
    this.onRetry,
    this.onSignIn,
    this.onOpenSettings,
    super.key,
  });

  final YtmErrorKind kind;
  final VoidCallback? onRetry;
  final VoidCallback? onSignIn;
  final VoidCallback? onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool needsSignIn =
        kind == YtmErrorKind.notSignedIn || kind == YtmErrorKind.authExpired;
    final String? actionLabel = switch (kind) {
      YtmErrorKind.notSignedIn ||
      YtmErrorKind.authExpired => onSignIn == null ? null : l10n.ytmSignIn,
      YtmErrorKind.offline ||
      YtmErrorKind.generic => onRetry == null ? null : l10n.ytmRetry,
      YtmErrorKind.disabled =>
        onOpenSettings == null ? null : l10n.ytmOpenOnlineSources,
      YtmErrorKind.unsupported || YtmErrorKind.cancelled => null,
    };
    final VoidCallback? action = needsSignIn
        ? onSignIn
        : switch (kind) {
            YtmErrorKind.offline || YtmErrorKind.generic => onRetry,
            YtmErrorKind.disabled => onOpenSettings,
            _ => null,
          };
    return StateMessage(
      icon: switch (kind) {
        YtmErrorKind.disabled => AzuroseIcons.musicNote,
        YtmErrorKind.notSignedIn ||
        YtmErrorKind.authExpired => AzuroseIcons.person,
        YtmErrorKind.offline => AzuroseIcons.close,
        YtmErrorKind.unsupported => AzuroseIcons.musicNote,
        YtmErrorKind.cancelled || YtmErrorKind.generic => AzuroseIcons.close,
      },
      title: ytmErrorTitle(l10n, kind),
      body: ytmErrorBody(l10n, kind),
      actionLabel: actionLabel,
      onAction: action,
    );
  }
}
