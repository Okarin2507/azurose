/// Library (S2, UX_SPEC §3.1): the destination that owns albums, artists and tracks.
library;

import 'package:azurose/features/library/presentation/layouts/library_layout.dart';
import 'package:flutter/widgets.dart';

/// The Library destination.
class LibraryPage extends StatelessWidget {
  const LibraryPage({this.initialTab, super.key});

  /// The route's `?tab=` value (`albums`, `artists` or `tracks`); anything
  /// else (or nothing) opens Albums.
  final String? initialTab;

  int get _initialTabIndex => switch (initialTab) {
    'artists' => 1,
    'tracks' => 2,
    _ => 0,
  };

  @override
  Widget build(BuildContext context) =>
      LibraryLayout(initialTabIndex: _initialTabIndex);
}
