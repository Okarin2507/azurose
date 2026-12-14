/// Onboarding (S16, UX_SPEC §4.10): the centered first-run screen.
///
/// One shared state message (icon in a tonal surface, title, one sentence,
/// one FilledButton, one TextButton — §8): "Choose folders" opens the
/// desktop picker and starts the scan, "Skip for now" lands in Library's
/// empty state and is not repeated. While the picker is open a thin progress
/// line tops the screen (§8.2 rule 1); a picker failure swaps the body for
/// its failure sentence and the same button retries, except when no system
/// picker exists at all — then there is no useless retry, only Skip.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The first-run folder picker screen.
class OnboardingPage extends ConsumerWidget {
  const OnboardingPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final OnboardingState state = ref.watch(onboardingControllerProvider);
    final OnboardingController controller = ref.read(
      onboardingControllerProvider.notifier,
    );
    return Scaffold(
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          if (state.picking) const LinearProgressIndicator(),
          Expanded(
            child: StateMessage(
              icon: AzuroseIcons.libraryMusic,
              title: l10n.onboardingTitle,
              body: state.pickUnavailable
                  ? l10n.onboardingPickerUnavailableBody
                  : state.pickFailed
                  ? l10n.onboardingPickFailedBody
                  : l10n.onboardingBody,
              // No FileChooser portal: a retry cannot work, so only Skip
              // stays (WP5.13 review).
              actionLabel: state.pickUnavailable
                  ? null
                  : l10n.onboardingChooseFolders,
              onAction: state.pickUnavailable ? null : controller.pickFolders,
              secondaryLabel: l10n.onboardingSkip,
              onSecondary: controller.skip,
            ),
          ),
        ],
      ),
    );
  }
}
