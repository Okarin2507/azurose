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
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/queue/up_next_tab.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The wide layer's two tabs over the shared queue/lyrics bodies.
class FullPlayerTabs extends ConsumerStatefulWidget {
  const FullPlayerTabs({super.key});

  @override
  ConsumerState<FullPlayerTabs> createState() => _FullPlayerTabsState();
}

class _FullPlayerTabsState extends ConsumerState<FullPlayerTabs>
    with TickerProviderStateMixin {
  TabController? _tabs;
  Duration? _tabDuration;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final Duration next = motion.resolveDuration(
      context,
      motion.mediumDuration,
    );
    if (_tabs != null && next == _tabDuration) {
      return;
    }
    _tabDuration = next;
    final int index =
        _tabs?.index ?? fullPlayerWideIndex(ref.read(fullPlayerProvider).tab);
    _tabs?.removeListener(_onTabChanged);
    _tabs?.dispose();
    _tabs = TabController(
      length: 2,
      vsync: this,
      initialIndex: index,
      animationDuration: next,
    )..addListener(_onTabChanged);
  }

  @override
  void dispose() {
    _tabs?.removeListener(_onTabChanged);
    _tabs?.dispose();
    super.dispose();
  }

  void _onTabChanged() {
    final TabController? tabs = _tabs;
    if (tabs == null || tabs.indexIsChanging) {
      return;
    }
    final FullPlayerTab tab = fullPlayerTabFromWideIndex(tabs.index);
    if (tab != ref.read(fullPlayerProvider).tab) {
      ref.read(fullPlayerProvider.notifier).selectTab(tab);
    }
  }

  @override
  Widget build(BuildContext context) {
    final TabController tabs = _tabs!;
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    // Q/L (or the routes beside this layer) can switch the tab under us.
    ref.listen<FullPlayerState>(fullPlayerProvider, (
      FullPlayerState? previous,
      FullPlayerState next,
    ) {
      if (tabs.index != fullPlayerWideIndex(next.tab)) {
        final AzuroseMotion motion =
            Theme.of(context).extension<AzuroseMotion>() ??
            AzuroseMotion.expressive;
        tabs.animateTo(
          fullPlayerWideIndex(next.tab),
          curve: motion.emphasizedDecelerate,
        );
      }
    });
    final bool onUpNext =
        ref.watch(fullPlayerProvider.select((FullPlayerState s) => s.tab)) !=
        FullPlayerTab.lyrics;
    final int upcoming = ref.watch(
      queuePaneProvider.select((AsyncValue<QueuePaneState> async) {
        final QueuePaneState? pane = async.value;
        return pane == null ? 0 : pane.playNextTotal + pane.sourceTotal;
      }),
    );
    final TextStyle? tabLabel = text.labelLarge?.copyWith(
      fontWeight: FontWeight.w700,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 10),
          child: Row(
            children: <Widget>[
              Expanded(
                child: TabBar(
                  controller: tabs,
                  isScrollable: true,
                  tabAlignment: TabAlignment.start,
                  indicatorSize: TabBarIndicatorSize.label,
                  indicatorWeight: 3,
                  dividerHeight: 0,
                  labelPadding: const EdgeInsets.symmetric(horizontal: 10),
                  labelStyle: tabLabel,
                  unselectedLabelStyle: tabLabel,
                  tabs: <Widget>[
                    Tab(text: l10n.paneUpNext),
                    Tab(text: l10n.paneLyrics),
                  ],
                ),
              ),
              if (onUpNext && upcoming > 0)
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: Text(
                    l10n.queueFooterTracks(upcoming),
                    style: text.labelSmall?.copyWith(
                      color: scheme.onSurfaceVariant.withValues(alpha: 0.72),
                    ),
                  ),
                ),
            ],
          ),
        ),
        Divider(
          height: 1,
          thickness: 1,
          color:
              Theme.of(context).tabBarTheme.dividerColor ??
              scheme.outlineVariant.withValues(alpha: 0.35),
        ),
        Expanded(
          child: TabBarView(
            controller: tabs,
            children: const <Widget>[UpNextTab(minimal: true), LyricsTab()],
          ),
        ),
      ],
    );
  }
}
