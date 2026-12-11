import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/player.dart';

/// Album grid paged from Rust. Covers are file paths decoded at tile size (§7.3 rule 3).
class AlbumGrid extends StatefulWidget {
  const AlbumGrid({
    super.key,
    required this.controller,
    required this.count,
    required this.onPlay,
  });

  final ScrollController controller;
  final int count;
  final ValueChanged<int> onPlay;

  @override
  State<AlbumGrid> createState() => _AlbumGridState();
}

class _AlbumGridState extends State<AlbumGrid> {
  static const _pageSize = 120;
  final _pages = <int, List<AlbumRow>>{};

  AlbumRow _row(int index) {
    final page = index ~/ _pageSize;
    final rows = _pages.putIfAbsent(
      page,
      () => albumsPage(offset: page * _pageSize, limit: _pageSize),
    );
    return rows[index - page * _pageSize];
  }

  @override
  Widget build(BuildContext context) {
    final dpr = MediaQuery.devicePixelRatioOf(context);
    return GridView.builder(
      controller: widget.controller,
      padding: const EdgeInsets.all(16),
      gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
        maxCrossAxisExtent: 200,
        mainAxisSpacing: 16,
        crossAxisSpacing: 16,
        childAspectRatio: 0.78,
      ),
      itemCount: widget.count,
      itemBuilder: (context, index) {
        final row = _row(index);
        return _AlbumTile(
          row: row,
          cacheWidth: (200 * dpr).round(),
          onTap: () => widget.onPlay(row.index),
        );
      },
    );
  }
}

class _AlbumTile extends StatelessWidget {
  const _AlbumTile({
    required this.row,
    required this.cacheWidth,
    required this.onTap,
  });

  final AlbumRow row;
  final int cacheWidth;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final text = Theme.of(context).textTheme;
    final thumb = row.thumbPath;
    return InkWell(
      borderRadius: BorderRadius.circular(16),
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AspectRatio(
            aspectRatio: 1,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(16),
              child: thumb == null
                  ? ColoredBox(color: scheme.surfaceContainerHighest)
                  : Image.file(
                      File(thumb),
                      cacheWidth: cacheWidth,
                      fit: BoxFit.cover,
                      gaplessPlayback: true,
                      errorBuilder: (_, _, _) =>
                          ColoredBox(color: scheme.surfaceContainerHighest),
                    ),
            ),
          ),
          const SizedBox(height: 8),
          Text(
            row.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: text.titleSmall,
          ),
          Text(
            row.artist,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}
