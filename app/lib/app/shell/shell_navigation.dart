/// Shell-level navigation into the full player (WP5.3 review round 1):
/// the player-bar buttons and cover tap, extracted from `app_shell.dart`
/// for the §3.8 size limits. The width decides layer (≥ 840 dp, UX-D7)
/// vs pushed route; layer decisions use the one
/// [fullPlayerLayerVisible] predicate, never `layerOpen` alone.
library;

import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// The player bar's Queue/Lyrics buttons (`Q`/`L` shell-side, §2.4):
/// pane toggle on wide windows, tab switch inside the visible layer,
/// pushed route on the requested tab below wide.
void paneKeyAction(BuildContext context, WidgetRef ref, SupportingPaneTab tab) {
  final double width = MediaQuery.sizeOf(context).width;
  final FullPlayerTab playerTab = tab == SupportingPaneTab.lyrics
      ? FullPlayerTab.lyrics
      : FullPlayerTab.upNext;
  if (fullPlayerLayerVisible(ref.read(fullPlayerProvider), width)) {
    ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
  } else if (width >= 840) {
    ref.read(supportingPaneProvider.notifier).toggle(tab);
  } else {
    ref.read(fullPlayerProvider.notifier).selectTab(playerTab);
    context.push(PlayerRoutes.fullPlayer);
  }
}

/// Cover tap / overflow "Full player": the wide layer on wide windows
/// (UX-D7), the pushed route below them; both reopen on the last tab.
void openFullPlayerAction(BuildContext context, WidgetRef ref) {
  if (MediaQuery.sizeOf(context).width >= 840) {
    ref.read(fullPlayerProvider.notifier).openLayer();
  } else {
    context.push(PlayerRoutes.fullPlayer);
  }
}
