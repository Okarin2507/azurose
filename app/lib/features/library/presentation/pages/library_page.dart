/// Library (S2, UX_SPEC §3.1): the destination that owns albums, artists and tracks.
library;

import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/features/library/presentation/layouts/library_layout.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';

/// The Library destination.
class LibraryPage extends ConsumerWidget {
  const LibraryPage({this.initialTab, this.showStatsAction, super.key});

  /// The route's `?tab=` value (`albums`, `artists` or `tracks`); anything
  /// else (or nothing) opens Albums.
  final String? initialTab;

  /// Overrides whether the compact header exposes the Stats action (YTM takes
  /// slot 4 when [ytmEnabledProvider] is true, D-30 / P10).
  final bool? showStatsAction;

  int get _initialTabIndex => switch (initialTab) {
    'artists' => 1,
    'tracks' => 2,
    _ => 0,
  };

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bool ytmEnabled = ref.watch(ytmEnabledProvider);
    return LibraryLayout(
      initialTabIndex: _initialTabIndex,
      showStatsAction: showStatsAction ?? ytmEnabled,
    );
  }
}
