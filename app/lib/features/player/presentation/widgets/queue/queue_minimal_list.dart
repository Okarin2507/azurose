/// Simplified legacy-iced-style Up next list for the full player glass card.
///
/// Matches `legacy/desktop-iced/src/features/fullscreen/view.rs`: shows only
/// the upcoming tracks in clean compact rows (1-based relative index, title,
/// artist, subtle remove `×` button) with no duplicate Now playing block, no
/// verbose section headers, no drag handles, no `0:00` durations, and no
/// footer bar.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Compact upcoming-tracks list styled after legacy iced's fullscreen panel.
class QueueMinimalList extends StatelessWidget {
  const QueueMinimalList({
    required this.pane,
    required this.scrollController,
    required this.onJump,
    required this.onRemove,
    required this.onShowMore,
    super.key,
  });

  final QueuePaneState pane;
  final ScrollController scrollController;
  final ValueChanged<QueueRef> onJump;
  final void Function(QueueRef rowRef, String title) onRemove;
  final ValueChanged<QueueSection> onShowMore;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<_MinimalEntry> entries = <_MinimalEntry>[];
    int rowNumber = 0;
    for (final QueueItem item in pane.playNextItems) {
      entries.add(_MinimalEntry.row(item: item, number: ++rowNumber));
    }
    if (pane.hasMorePlayNext) {
      entries.add(const _MinimalEntry.showMore(QueueSection.playNext));
    }
    for (final QueueItem item in pane.sourceItems) {
      entries.add(_MinimalEntry.row(item: item, number: ++rowNumber));
    }
    if (pane.hasMoreSource) {
      entries.add(const _MinimalEntry.showMore(QueueSection.source));
    }
    if (entries.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Text(
            l10n.queueEndOfQueue,
            style: text.bodySmall?.copyWith(
              fontStyle: FontStyle.italic,
              color: scheme.onSurfaceVariant.withValues(alpha: 0.72),
            ),
          ),
        ),
      );
    }
    return ListView.builder(
      controller: scrollController,
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      itemCount: entries.length,
      itemBuilder: (BuildContext context, int index) {
        final _MinimalEntry entry = entries[index];
        final QueueSection? moreSection = entry.showMoreSection;
        if (moreSection != null) {
          return Center(
            child: TextButton(
              onPressed: () => onShowMore(moreSection),
              child: Text(l10n.queueShowMore),
            ),
          );
        }
        final QueueItem item = entry.item!;
        return _MinimalQueueRow(
          key: ValueKey<QueueRef>(item.ref),
          index: entry.number,
          track: item.track,
          removeTooltip: l10n.actionRemoveFromQueue,
          onTap: () => onJump(item.ref),
          onRemove: () => onRemove(item.ref, item.track.title),
        );
      },
    );
  }
}

final class _MinimalEntry {
  const _MinimalEntry.row({required QueueItem this.item, required this.number})
    : showMoreSection = null;

  const _MinimalEntry.showMore(QueueSection this.showMoreSection)
    : item = null,
      number = 0;

  final QueueItem? item;
  final int number;
  final QueueSection? showMoreSection;
}

class _MinimalQueueRow extends StatelessWidget {
  const _MinimalQueueRow({
    required this.index,
    required this.track,
    required this.removeTooltip,
    required this.onTap,
    required this.onRemove,
    super.key,
  });

  final int index;
  final Track track;
  final String removeTooltip;
  final VoidCallback onTap;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    return Row(
      children: <Widget>[
        Expanded(
          child: InkWell(
            borderRadius: BorderRadius.circular(8),
            onTap: onTap,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              child: Row(
                children: <Widget>[
                  SizedBox(
                    width: 24,
                    child: Text(
                      '$index',
                      textAlign: TextAlign.center,
                      style: text.labelSmall?.copyWith(
                        color: scheme.onSurfaceVariant.withValues(alpha: 0.7),
                        fontFeatures: const <FontFeature>[
                          FontFeature.tabularFigures(),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          track.title,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: text.bodyMedium?.copyWith(
                            color: scheme.onSurface,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                        if (track.artist.trim().isNotEmpty)
                          Text(
                            track.artist,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: text.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant.withValues(
                                alpha: 0.78,
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        IconButton(
          icon: Icon(
            AzuroseIcons.delete,
            size: 16,
            color: scheme.onSurfaceVariant.withValues(alpha: 0.72),
          ),
          visualDensity: VisualDensity.compact,
          constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
          padding: EdgeInsets.zero,
          tooltip: removeTooltip,
          onPressed: onRemove,
        ),
      ],
    );
  }
}
