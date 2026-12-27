/// Lazy sliver builders for one search result group (UX_SPEC §4.5):
/// heading with hit count, optional "Show all N" expansion, virtualized rows,
/// and the truncation line when the engine capped the group. Dumb: every label
/// arrives built.
library;

import 'package:material_ui/material_ui.dart';

/// Focuses [node] immediately if mounted; otherwise jumps [scrollController]
/// toward [index] within [total] items and focuses post-frame while [isCurrent]
/// still holds.
void revealAndFocusSearchHit({
  required FocusNode node,
  required ScrollController scrollController,
  required int index,
  required int total,
  required bool Function() isCurrent,
}) {
  final BuildContext? ctx = node.context;
  if (ctx != null) {
    node.requestFocus();
    Scrollable.ensureVisible(ctx);
    return;
  }
  if (!scrollController.hasClients) {
    return;
  }
  final ScrollPosition pos = scrollController.position;
  final double target = total <= 1
      ? pos.minScrollExtent
      : index == 0
      ? pos.minScrollExtent
      : index == total - 1
      ? pos.maxScrollExtent
      : pos.maxScrollExtent * (index / (total - 1));
  pos.jumpTo(target.clamp(pos.minScrollExtent, pos.maxScrollExtent));
  WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!isCurrent()) {
      return;
    }
    final BuildContext? mountedCtx = node.context;
    if (mountedCtx != null) {
      node.requestFocus();
      Scrollable.ensureVisible(mountedCtx);
    }
  });
}

/// Builds the header, lazy row list, and optional truncation line slivers for
/// one search result group.
List<Widget> searchGroupSlivers({
  required BuildContext context,
  required String heading,
  required int itemCount,
  required IndexedWidgetBuilder itemBuilder,
  required double outerHorizontalPadding,
  String? showAllLabel,
  VoidCallback? onShowAll,
  String? truncatedLabel,
  bool? wide,
}) {
  final TextTheme text = Theme.of(context).textTheme;
  final ColorScheme scheme = Theme.of(context).colorScheme;
  // Large text on compact screens needs an ellipsizing heading row; desktop
  // and 100% compact keep the exact wireframe layout.
  final bool tightHeading =
      MediaQuery.sizeOf(context).width < 600 &&
      MediaQuery.textScalerOf(context).scale(1) > 1.3;
  final bool isWide = wide ?? MediaQuery.sizeOf(context).width >= 600;
  final double side = outerHorizontalPadding + (isWide ? 24 : 16);
  final double top = isWide ? 20 : 16;
  final double bottom = isWide ? 8 : 4;
  final TextStyle? headingStyle = text.titleSmall?.copyWith(
    fontWeight: FontWeight.w700,
    color: scheme.onSurfaceVariant,
  );
  final Widget header = tightHeading
      ? Row(
          children: <Widget>[
            Expanded(
              child: Text(
                heading,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: headingStyle,
              ),
            ),
            if (showAllLabel != null && onShowAll != null)
              Flexible(
                child: TextButton(
                  onPressed: onShowAll,
                  child: Text(
                    showAllLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
          ],
        )
      : Row(
          children: <Widget>[
            Text(heading, style: headingStyle),
            const Spacer(),
            if (showAllLabel != null && onShowAll != null)
              TextButton(onPressed: onShowAll, child: Text(showAllLabel)),
          ],
        );
  return <Widget>[
    SliverPadding(
      padding: EdgeInsets.fromLTRB(side, top, side, 0),
      sliver: SliverToBoxAdapter(child: header),
    ),
    SliverPadding(
      padding: EdgeInsets.fromLTRB(
        side,
        0,
        side,
        truncatedLabel == null ? bottom : 0,
      ),
      sliver: SliverList.builder(
        itemCount: itemCount,
        addAutomaticKeepAlives: false,
        itemBuilder: itemBuilder,
      ),
    ),
    if (truncatedLabel != null)
      SliverPadding(
        padding: EdgeInsets.fromLTRB(side, 4, side, 8 + bottom),
        sliver: SliverToBoxAdapter(
          child: Text(
            truncatedLabel,
            style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ),
      ),
  ];
}
