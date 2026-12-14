/// The wide layer's "Up next | Lyrics" tabs (WP5.3, UX_SPEC §4.7).
///
/// The same two tab bodies as the supporting pane (one implementation,
/// §4.6) — `UpNextTab` and `LyricsTab` — hosted here because the layer has
/// no pane chrome of its own. The selected tab is the controller's last
/// tab (through the wide mapping); switching writes it back so the
/// compact route reopens where the user left it.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/up_next_tab.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The wide layer's two tabs over the shared queue/lyrics bodies.
class FullPlayerTabs extends ConsumerStatefulWidget {
  const FullPlayerTabs({super.key});

  @override
  ConsumerState<FullPlayerTabs> createState() => _FullPlayerTabsState();
}

class _FullPlayerTabsState extends ConsumerState<FullPlayerTabs>
    with SingleTickerProviderStateMixin {
  late final TabController _tabs;

  @override
  void initState() {
    super.initState();
    _tabs = TabController(
      length: 2,
      vsync: this,
      initialIndex: fullPlayerWideIndex(ref.read(fullPlayerProvider).tab),
    );
    _tabs.addListener(_onTabChanged);
  }

  @override
  void dispose() {
    _tabs.removeListener(_onTabChanged);
    _tabs.dispose();
    super.dispose();
  }

  void _onTabChanged() {
    if (_tabs.indexIsChanging) {
      return;
    }
    final FullPlayerTab tab = fullPlayerTabFromWideIndex(_tabs.index);
    if (tab != ref.read(fullPlayerProvider).tab) {
      ref.read(fullPlayerProvider.notifier).selectTab(tab);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // Q/L (or the routes beside this layer) can switch the tab under us.
    ref.listen<FullPlayerState>(fullPlayerProvider, (
      FullPlayerState? previous,
      FullPlayerState next,
    ) {
      if (_tabs.index != fullPlayerWideIndex(next.tab)) {
        _tabs.animateTo(fullPlayerWideIndex(next.tab));
      }
    });
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        TabBar(
          controller: _tabs,
          tabs: <Widget>[
            Tab(text: l10n.paneUpNext),
            Tab(text: l10n.paneLyrics),
          ],
        ),
        Expanded(
          child: TabBarView(
            controller: _tabs,
            children: const <Widget>[UpNextTab(), LyricsTab()],
          ),
        ),
      ],
    );
  }
}
