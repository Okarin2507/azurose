/// What an item catalogue acts on (WP5.0, UX_SPEC §7.1).
///
/// Targets are plain data plus the UI callbacks the app already owns (a route
/// change is UI only, per §7.0), so the catalogue stays free of feature code.
/// A null callback hides the matching entry on that surface.
library;

import 'package:flutter/foundation.dart';

import 'package:azurose/core/bridge/bridge.dart';

/// One track row or card.
final class TrackTarget {
  const TrackTarget({
    required this.trackKey,
    required this.title,
    this.albumKey,
    this.albumStart,
    this.contextTrackKeys,
    this.contextStart,
    this.sourceKind = PlaySourceKind.library,
    this.sourceTitle,
    this.sourceKey,
    this.fromPlaylist = false,
    this.queueSection,
    this.queueIndex,
    this.onGoToAlbum,
    this.onGoToArtist,
  });

  /// The opaque track key.
  final String trackKey;

  /// The title, for "Removed “{title}” from the queue" (UX_SPEC §10.4).
  final String title;

  /// The album, when the row belongs to one.
  final String? albumKey;

  /// The row's index in the album; Play starts there (`playAlbum(start:)`).
  final int? albumStart;

  /// The list the row belongs to; Play starts from this row in it.
  final List<String>? contextTrackKeys;
  final int? contextStart;
  final PlaySourceKind sourceKind;
  final String? sourceTitle;
  final String? sourceKey;

  final bool fromPlaylist;

  /// Set on queue rows.
  final QueueSection? queueSection;
  final int? queueIndex;

  final VoidCallback? onGoToAlbum;
  final VoidCallback? onGoToArtist;
}

/// One album card or row.
final class AlbumTarget {
  const AlbumTarget({
    required this.albumKey,
    this.trackCount = 1,
    this.onOpen,
    this.onGoToArtist,
  });

  final String albumKey;

  /// Rows in the album; used only for the queue confirmation plural.
  final int trackCount;
  final VoidCallback? onOpen;
  final VoidCallback? onGoToArtist;
}

/// One artist row or detail header.
final class ArtistTarget {
  const ArtistTarget({required this.name, this.onOpen});

  final String name;
  final VoidCallback? onOpen;
}

/// Which kind of playlist a row is (UX_SPEC §7.1 "Playlist, Favorites, Smart").
enum PlaylistKind { custom, liked, smart }

/// One playlist row or detail header.
final class PlaylistTarget {
  const PlaylistTarget({
    required this.name,
    required this.kind,
    this.playlistId,
    this.onOpen,
    this.onEditRules,
  });

  final String name;
  final PlaylistKind kind;

  /// The custom or smart playlist id; null for Favorites.
  final int? playlistId;
  final VoidCallback? onOpen;

  /// Smart playlists only: open S7 (Ctrl+E).
  final VoidCallback? onEditRules;
}

/// One queue row (S9).
final class QueueTarget {
  const QueueTarget({
    required this.title,
    required this.section,
    required this.index,
    this.canMoveUp = true,
    this.canMoveDown = true,
    this.onGoToAlbum,
    this.onGoToArtist,
  });

  final String title;
  final QueueSection section;
  final int index;
  final bool canMoveUp;
  final bool canMoveDown;
  final VoidCallback? onGoToAlbum;
  final VoidCallback? onGoToArtist;
}

/// A multi-selection of tracks (UX_SPEC §7.1 "Selection"). Mixed selections
/// are not allowed; albums use their own selection path.
final class SelectionTarget {
  const SelectionTarget({required this.trackKeys});

  final List<String> trackKeys;
}
