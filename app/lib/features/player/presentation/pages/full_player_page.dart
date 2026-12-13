/// The compact full player (S11, UX_SPEC §3.1): P4 ships the route and the transport; P5 builds
/// the cover, lyrics and queue tabs.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The full-screen player route.
class FullPlayerPage extends ConsumerWidget {
  const FullPlayerPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String title = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.title ?? '',
      ),
    );
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(title.isEmpty ? l10n.playerNothingPlaying : title),
      ),
      body: const PlaceholderBody(),
    );
  }
}
