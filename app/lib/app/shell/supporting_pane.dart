/// The supporting pane host (S9/S10, UX_SPEC §2.4, §4.6, WP5.1).
///
/// A 360 dp right-hand surface with the official `TabBar` — "Up next" and
/// "Lyrics" — built once here so WP5.4 fills both tabs instead of growing a
/// second pane inside the full player. WP5.1 ships the host with placeholder
/// tab bodies; the queue rows, drag reorder and synced lyrics are WP5.4's.
///
/// The shell decides where the pane lives (inline pushes the content;
/// narrower windows get it as a modal overlay — §2.2's pane rule). This
/// widget only renders it and keeps the `TabBar` in step with
/// [supportingPaneProvider], so `Q` / `L` switch tabs without a rebuild of
/// the page beside it.
library;

import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The pane's width in dp (UX_SPEC §2.2).
const double supportingPaneWidth = 360;

/// The "Up next | Lyrics" supporting pane.
class SupportingPane extends ConsumerStatefulWidget {
  const SupportingPane({this.elevation = 0, super.key});

  /// Elevation of the pane surface: 0 inline, raised when it overlays the
  /// content as a modal side sheet.
  final double elevation;

  @override
  ConsumerState<SupportingPane> createState() => _SupportingPaneState();
}

class _SupportingPaneState extends ConsumerState<SupportingPane>
    with SingleTickerProviderStateMixin {
  late final TabController _tabs;

  @override
  void initState() {
    super.initState();
    _tabs = TabController(
      length: 2,
      vsync: this,
      initialIndex: ref.read(supportingPaneProvider).tab.index,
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
    // Review WP5.1 Nit 1: sync on taps and TabBarView swipes alike (the
    // indexIsChanging guard missed swipe-settled tabs). The provider
    // round-trip is guarded by inequality, so this cannot loop with the
    // build-time listener that animates the controller.
    final SupportingPaneTab tab = SupportingPaneTabIndex.fromIndex(_tabs.index);
    if (tab != ref.read(supportingPaneProvider).tab) {
      ref.read(supportingPaneProvider.notifier).select(tab);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // Q/L (or the player bar) can switch the tab under us; keep the bar in
    // step without stealing focus from the page (§4.6).
    ref.listen<SupportingPaneState>(supportingPaneProvider, (
      SupportingPaneState? previous,
      SupportingPaneState next,
    ) {
      if (_tabs.index != next.tab.index) {
        _tabs.animateTo(next.tab.index);
      }
    });
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerLow,
      elevation: widget.elevation,
      child: SizedBox(
        width: supportingPaneWidth,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: TabBar(
                    controller: _tabs,
                    tabs: <Widget>[
                      Tab(text: l10n.paneUpNext),
                      Tab(text: l10n.paneLyrics),
                    ],
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.paneClose,
                  onPressed: () =>
                      ref.read(supportingPaneProvider.notifier).close(),
                ),
              ],
            ),
            Expanded(
              // WP5.4 builds the queue and lyrics bodies here.
              child: TabBarView(
                controller: _tabs,
                children: const <Widget>[PlaceholderBody(), PlaceholderBody()],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
