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
    this.onPlay,
    this.onAddToPlaylist,
    this.onRemoveFromPlaylist,
    this.onMoveUp,
    this.onMoveDown,
    this.onEditTags,
    this.playable = true,
    this.includePlaybackActions = true,
    this.includeFavorite = true,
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

  /// Plays this row in its full list context (a key-based scope the catalogue
  /// cannot express as track keys); when set it wins over the album/context
  /// fallbacks in `TrackActions.play`.
  final VoidCallback? onPlay;

  /// Opens the O3 add-to-playlist picker for this track (WP5.6).
  final VoidCallback? onAddToPlaylist;

  /// Removes this row from the playlist it is shown in (playlist rows only).
  final VoidCallback? onRemoveFromPlaylist;

  /// Moves this row up / down inside an editable playlist (null at edges or read-only).
  final VoidCallback? onMoveUp;
  final VoidCallback? onMoveDown;

  /// Opens the O5 tag editor for this track (WP5.6).
  final VoidCallback? onEditTags;

  /// Whether the row's track can play on this host; false hides Play,
  /// Play next and Add to queue from the catalogue (iOS unsupported formats).
  final bool playable;

  /// Whether Play, Play next and Add to queue appear in the menu. Full-player
  /// overflow menus set this false because transport controls are already on
  /// screen.
  final bool includePlaybackActions;

  /// Whether Add to favorites appears in the menu. Full-player overflow menus
  /// set this false because the heart button is already on screen.
  final bool includeFavorite;
}

/// One album card or row.
final class AlbumTarget {
  const AlbumTarget({
    required this.albumKey,
    this.trackCount = 1,
    this.onOpen,
    this.onGoToArtist,
    this.onEditTags,
    this.onChangeCover,
    this.onRemoveFromLibrary,
  });

  final String albumKey;

  /// Rows in the album; used only for the queue confirmation plural.
  final int trackCount;
  final VoidCallback? onOpen;
  final VoidCallback? onGoToArtist;

  /// Opens the O5 tag editor for the whole album (WP5.6).
  final VoidCallback? onEditTags;

  /// Opens the O5 cover picker for this album (WP5.6).
  final VoidCallback? onChangeCover;

  /// Opens the §8.3 remove-from-library confirmation (WP5.6). Null hides the entry.
  final VoidCallback? onRemoveFromLibrary;
}

/// One artist row or detail header.
final class ArtistTarget {
  const ArtistTarget({
    required this.name,
    this.artistKey,
    this.trackCount = 1,
    this.onOpen,
    this.onChangePicture,
  });

  final String name;

  /// The folded `ArtistSummary.key`; null hides every play-all and picture
  /// entry (a name alone cannot build the key-based scope, GAP-B1).
  final String? artistKey;

  /// Tracks in the artist's scope; used only for queue confirmations.
  final int trackCount;

  final VoidCallback? onOpen;

  /// Opens the picture picker (WP5.6); the bridge call itself is
  /// `CatalogueCommands.changeArtistPicture`. Null hides the entry.
  final VoidCallback? onChangePicture;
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
    this.onRename,
    this.onPlay,
    this.onShuffle,
    this.onPlayNext,
    this.onAddToQueue,
    this.onChangeCover,
    this.onRemoveCover,
    this.onExportM3u8,
    this.onExportZip,
  });

  final String name;
  final PlaylistKind kind;

  /// The custom or smart playlist id; null for Favorites.
  final int? playlistId;
  final VoidCallback? onOpen;

  /// Smart playlists only: open S7 (Ctrl+E).
  final VoidCallback? onEditRules;

  /// Custom playlists only: open the O7 rename field (F2).
  final VoidCallback? onRename;

  /// Play / shuffle the playlist from the detail header's actions.
  final VoidCallback? onPlay;
  final VoidCallback? onShuffle;

  /// Play next / add to queue the whole playlist (key-based scope playback).
  final VoidCallback? onPlayNext;
  final VoidCallback? onAddToQueue;

  /// Custom playlists only: open the cover picker / remove the cover.
  final VoidCallback? onChangeCover;
  final VoidCallback? onRemoveCover;

  /// Export the playlist as M3U8 (all kinds) or a custom playlist as a ZIP.
  final VoidCallback? onExportM3u8;
  final VoidCallback? onExportZip;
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
    this.onAddToPlaylist,
    this.playable = true,
  });

  final String title;
  final QueueSection section;
  final int index;
  final bool canMoveUp;
  final bool canMoveDown;
  final VoidCallback? onGoToAlbum;
  final VoidCallback? onGoToArtist;

  /// Opens the O3 picker for this queue row's track (WP5.15b). Null hides the
  /// entry on surfaces without the picker.
  final VoidCallback? onAddToPlaylist;

  /// Whether the row's track can play on this host; false hides Play now
  /// from the queue catalogue (iOS unsupported formats).
  final bool playable;
}

/// A multi-selection of tracks or of albums (UX_SPEC §7.1 "Selection").
/// Mixed selections are not allowed: a track selection uses [trackKeys],
/// an album selection uses [albumKeys] through `TrackScope.albumKeys`.
final class SelectionTarget {
  const SelectionTarget({
    required this.trackKeys,
    this.albumKeys = const <String>[],
    this.albumTrackCount = 0,
    this.onAddToFavorites,
    this.onAddToPlaylist,
    this.onEditTags,
  });

  final List<String> trackKeys;

  /// Album keys of an album selection, in shown order.
  final List<String> albumKeys;

  /// Total tracks in the selected albums, for queue confirmations.
  final int albumTrackCount;

  /// Toggles every selected track in Favorites (WP5.15b). Null hides the entry
  /// on an album selection, which has no track keys in Dart.
  final VoidCallback? onAddToFavorites;

  /// Opens the O3 picker for every selected track (WP5.15b).
  final VoidCallback? onAddToPlaylist;

  /// Opens the O5 tag editor for one or many selected tracks (WP5.15b).
  final VoidCallback? onEditTags;
}
