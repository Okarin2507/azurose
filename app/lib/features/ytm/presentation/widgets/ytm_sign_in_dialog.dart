/// The YouTube Music sign-in dialog (WP10.2c / WP8.7): embedded WebView/WebView2
/// sign-in on Android, iOS, and Windows, detected desktop browsers on Linux,
/// plus the cookies.txt and Cookie header fallbacks on every platform. Raw
/// cookie values are only forwarded to the engine; the dialog never logs or
/// displays them after submission.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/ytm/application/ytm_auth_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_cookie_header_dialog.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_cookie_path_dialog.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Shows the YouTube Music sign-in dialog and resolves when it closes.
Future<void> showYtmSignInDialog(BuildContext context) => showDialog<void>(
  context: context,
  builder: (BuildContext context) => const YtmSignInDialog(),
);

/// The YouTube Music sign-in dialog.
class YtmSignInDialog extends ConsumerStatefulWidget {
  const YtmSignInDialog({super.key});

  @override
  ConsumerState<YtmSignInDialog> createState() => _YtmSignInDialogState();
}

class _YtmSignInDialogState extends ConsumerState<YtmSignInDialog> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      final YtmAuthController controller = ref.read(
        ytmAuthControllerProvider.notifier,
      );
      controller.clearError();
      if (!ref.read(capabilitiesProvider).supportsEmbeddedYtmSignIn) {
        unawaited(controller.detectBrowsers(force: true));
      }
    });
  }

  Future<void> _run(Future<bool> Function() action) async {
    await action();
  }

  Future<void> _importCookieFile() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? path = await showDialog<String>(
      context: context,
      builder: (BuildContext context) => YtmCookiePathDialog(
        title: l10n.ytmCookiesFileTitle,
        label: l10n.ytmCookiesFileLabel,
        hint: l10n.ytmCookiesFileHint,
        confirmLabel: l10n.ytmImport,
      ),
    );
    if (path == null || path.trim().isEmpty || !mounted) {
      return;
    }
    await _run(
      () => ref.read(ytmAuthControllerProvider.notifier).importCookieFile(path),
    );
  }

  Future<void> _importCookieHeader() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? raw = await showDialog<String>(
      context: context,
      builder: (BuildContext context) => YtmCookieHeaderDialog(
        title: l10n.ytmPasteCookiesTitle,
        body: l10n.ytmPasteCookiesBody,
        placeholder: l10n.ytmPasteCookiesPlaceholder,
        confirmLabel: l10n.ytmImport,
      ),
    );
    if (raw == null || raw.trim().isEmpty || !mounted) {
      return;
    }
    await _run(
      () =>
          ref.read(ytmAuthControllerProvider.notifier).importCookieHeader(raw),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final YtmAuthUiState authUi = ref.watch(ytmAuthControllerProvider);
    final YtmAuthState account = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmAuth),
    );
    final bool embeddedSignIn = ref
        .watch(capabilitiesProvider)
        .supportsEmbeddedYtmSignIn;
    final bool busy = authUi.submitting || account.authImporting;
    ref.listen<YtmAuthState>(
      projectionProvider.select((ProjectionState s) => s.ytmAuth),
      (YtmAuthState? previous, YtmAuthState next) {
        if (mounted && next.signedIn && previous?.signedIn != true) {
          Navigator.of(context).maybePop();
        }
      },
    );
    return Dialog(
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Row(
                children: <Widget>[
                  Expanded(
                    child: Text(
                      l10n.ytmSignInDialogTitle,
                      style: text.headlineSmall,
                    ),
                  ),
                  IconButton(
                    icon: const Icon(AzuroseIcons.close),
                    tooltip: l10n.ytmCloseDialog,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
              const SizedBox(height: 4),
              Text(
                l10n.ytmSignInIntro,
                style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
              ),
              if (busy || account.authImporting) ...<Widget>[
                const SizedBox(height: 12),
                const AzuroseLinearProgress(),
                const SizedBox(height: 8),
                Text(l10n.settingsYtmSigningIn, style: text.bodySmall),
              ],
              if (authUi.error != null) ...<Widget>[
                const SizedBox(height: 12),
                Text(
                  ytmErrorTitle(l10n, authUi.error!),
                  style: text.titleSmall?.copyWith(color: scheme.error),
                ),
                const SizedBox(height: 2),
                Text(
                  ytmErrorBody(l10n, authUi.error!),
                  style: text.bodySmall?.copyWith(color: scheme.error),
                ),
              ],
              const SizedBox(height: 16),
              if (embeddedSignIn) ...<Widget>[
                FilledButton.icon(
                  onPressed: busy
                      ? null
                      : () => _run(
                          () => ref
                              .read(ytmAuthControllerProvider.notifier)
                              .signInWithAndroidWebView(),
                        ),
                  icon: const Icon(AzuroseIcons.person),
                  label: Text(l10n.ytmSignInWithYoutubeMusic),
                ),
                const SizedBox(height: 8),
                Text(
                  l10n.ytmSignInWebViewHint,
                  style: text.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(height: 16),
                const Divider(),
                const SizedBox(height: 8),
              ] else ...<Widget>[
                Text(l10n.ytmDetectedBrowsers, style: text.titleSmall),
                const SizedBox(height: 8),
                if (authUi.detectingBrowsers)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        const AzuroseLinearProgress(),
                        const SizedBox(height: 6),
                        Text(l10n.ytmDetectingBrowsers, style: text.bodySmall),
                      ],
                    ),
                  )
                else if (authUi.browsers.isEmpty)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Text(
                      l10n.ytmNoBrowsersDetected,
                      style: text.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  )
                else
                  for (final YtmBrowserSource browser in authUi.browsers)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 8),
                      child: Card.filled(
                        margin: EdgeInsets.zero,
                        child: Padding(
                          padding: const EdgeInsets.all(12),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: <Widget>[
                              Text(browser.label, style: text.titleSmall),
                              if (browser.install != 'native')
                                Text(
                                  browser.install,
                                  style: text.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                                ),
                              const SizedBox(height: 8),
                              FilledButton.tonal(
                                onPressed: busy
                                    ? null
                                    : () => _run(
                                        () => ref
                                            .read(
                                              ytmAuthControllerProvider
                                                  .notifier,
                                            )
                                            .importFromBrowser(browser),
                                      ),
                                child: Text(l10n.ytmImportFromBrowser),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                const SizedBox(height: 8),
                const Divider(),
                const SizedBox(height: 8),
              ],
              Text(l10n.ytmSignInFallbacks, style: text.titleSmall),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: <Widget>[
                  OutlinedButton.icon(
                    onPressed: busy ? null : _importCookieFile,
                    icon: const Icon(AzuroseIcons.folderOpen),
                    label: Text(l10n.ytmImportCookiesFile),
                  ),
                  OutlinedButton.icon(
                    onPressed: busy ? null : _importCookieHeader,
                    icon: const Icon(AzuroseIcons.person),
                    label: Text(l10n.ytmPasteCookieHeader),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Text(
                l10n.ytmSignInPrivacyNote,
                style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
              ),
              const SizedBox(height: 8),
              Align(
                alignment: AlignmentDirectional.centerEnd,
                child: TextButton(
                  onPressed: () => Navigator.of(context).pop(),
                  child: Text(l10n.ytmClose),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
