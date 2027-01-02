/// Onboarding (S16, UX_SPEC §4.10): the centered first-run screen.
///
/// One shared state message (icon in a tonal surface, title, one sentence,
/// one FilledButton, one TextButton — §8): on desktop "Choose folders" opens
/// the picker and starts the scan; iOS also offers "Add files…", because its
/// folder and file pickers are separate; on Android (WP6.5) the same slot asks
/// for media access and refreshes the MediaStore/SAF feed. "Skip for now" lands in
/// Library's empty state and is not repeated. While the picker / prompt is
/// open a thin progress line tops the screen (§8.2 rule 1); a failure swaps
/// the body for its sentence and the same button retries, except when no
/// system picker exists at all — then there is no useless retry, only Skip.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The first-run folder picker / Android permission screen.
class OnboardingPage extends ConsumerWidget {
  const OnboardingPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final OnboardingState state = ref.watch(onboardingControllerProvider);
    final OnboardingController controller = ref.read(
      onboardingControllerProvider.notifier,
    );
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final bool android = caps.isAndroid;
    final bool ios = caps.isIos;
    final String title = android
        ? l10n.onboardingAndroidTitle
        : ios
        ? l10n.onboardingIosTitle
        : l10n.onboardingTitle;
    final String rawBody = android
        ? (state.androidDenied
              ? l10n.onboardingAndroidDeniedBody
              : state.androidRefreshFailed
              ? l10n.onboardingAndroidRefreshFailedBody
              : l10n.onboardingAndroidBody)
        : state.pickUnavailable
        ? l10n.onboardingPickerUnavailableBody
        : state.pickFailed
        ? l10n.onboardingPickFailedBody
        : state.filesFailed
        ? l10n.libraryAddFilesFailed
        : ios
        ? l10n.onboardingIosBody
        : l10n.onboardingBody;
    final String body =
        (state.pickFailed || state.filesFailed) &&
            state.pickErrorCode != null &&
            state.pickErrorCode!.isNotEmpty
        ? '$rawBody (${state.pickErrorCode})'
        : rawBody;
    final VoidCallback? onChooseFolders = state.pickUnavailable
        ? null
        : controller.pickFolders;
    return Scaffold(
      body: SafeArea(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (state.picking) const AzuroseLinearProgress(),
            Expanded(
              child: StateMessage(
                icon: AzuroseIcons.libraryMusic,
                title: title,
                body: body,
                // No FileChooser portal on desktop: a retry cannot work, so
                // only Skip stays (WP5.13 review). Android always offers Allow.
                actionLabel: android
                    ? l10n.onboardingAndroidAllow
                    : state.pickUnavailable
                    ? null
                    : ios
                    ? l10n.onboardingIosChooseFolder
                    : l10n.onboardingChooseFolders,
                onAction: android
                    ? controller.requestAndroidAccess
                    : onChooseFolders,
                alternativeLabel: ios ? l10n.settingsAddFiles : null,
                onAlternative: ios && !state.pickUnavailable
                    ? controller.pickIosFiles
                    : null,
                secondaryLabel: l10n.onboardingSkip,
                onSecondary: controller.skip,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
