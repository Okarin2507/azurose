/// What a desktop drag carries (WP5.14, UX_SPEC §5.4).
///
/// One payload covers the three sources — a single track, a multi-selection
/// and an album — so every drop target reads the same value: track keys for
/// tracks already in hand, or an album key that the command layer resolves at
/// drop time. The feedback strings are already localised by the source.
library;

import 'package:flutter/foundation.dart';

/// One dragged track, selection or album.
@immutable
final class CatalogueDrag {
  const CatalogueDrag({
    this.trackKeys = const <String>[],
    this.albumKey,
    required this.title,
    this.subtitle,
    required this.count,
  });

  /// The dragged tracks, in the order the source showed them.
  final List<String> trackKeys;

  /// One album to resolve into its track keys at drop time; null for tracks.
  final String? albumKey;

  /// The feedback's first line: a track title, an album name or "N tracks".
  final String title;

  /// The feedback's second line (artist, track count), already localised.
  final String? subtitle;

  /// How many tracks the drag covers (the feedback's badge).
  final int count;

  bool get isAlbum => albumKey != null;
}
