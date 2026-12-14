/// What a desktop drag carries (WP5.14, UX_SPEC §5.4).
///
/// One payload covers the three sources — a single track, a multi-selection
/// and one or more albums — so every drop target reads the same value: track
/// keys for tracks already in hand, or album keys that the command layer
/// resolves at drop time. The feedback strings are already localised by the
/// source.
library;

import 'package:flutter/foundation.dart';

/// One dragged track, selection or album set.
@immutable
final class CatalogueDrag {
  const CatalogueDrag({
    this.trackKeys = const <String>[],
    this.albumKeys = const <String>[],
    required this.title,
    this.subtitle,
    required this.count,
  });

  /// The dragged tracks, in the order the source showed them.
  final List<String> trackKeys;

  /// Albums to resolve into their track keys at drop time; empty for tracks.
  ///
  /// More than one key is a multi-album selection: the drop resolves every
  /// album in this order.
  final List<String> albumKeys;

  /// The feedback's first line: a track title, an album name or "N tracks".
  final String title;

  /// The feedback's second line (artist, track count), already localised.
  final String? subtitle;

  /// How many tracks the drag covers (the feedback's badge).
  final int count;

  bool get isAlbum => albumKeys.isNotEmpty;
}
