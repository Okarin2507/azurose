/// YouTube Music models in the app's own vocabulary (WP10.2).
///
/// No generated `src/rust` type appears here (§3.8 Dart rule 1): the frb bridge maps DTOs to these
/// plain immutable models. Artwork stays a URL or a cached local path, never raw image bytes.
library;

/// One YouTube Music track (`ytm:<videoId>` is its RAM-only queue key).
final class YtmTrack {
  const YtmTrack({
    required this.videoId,
    required this.title,
    required this.artist,
    required this.album,
    required this.durationS,
    this.artworkUrl,
    this.artistBrowseId,
    this.albumBrowseId,
    this.playlistId,
  });

  final String videoId;
  final String title;
  final String artist;
  final String album;
  final double durationS;
  final String? artworkUrl;
  final String? artistBrowseId;
  final String? albumBrowseId;
  final String? playlistId;

  String get key => 'ytm:$videoId';
}

/// One YouTube Music album card.
final class YtmAlbumCard {
  const YtmAlbumCard({
    required this.browseId,
    required this.title,
    required this.artist,
    this.year,
    this.artworkUrl,
  });

  final String browseId;
  final String title;
  final String artist;
  final String? year;
  final String? artworkUrl;
}

/// One YouTube Music artist card.
final class YtmArtistCard {
  const YtmArtistCard({
    required this.browseId,
    required this.name,
    required this.subtitle,
    this.artworkUrl,
  });

  final String browseId;
  final String name;
  final String subtitle;
  final String? artworkUrl;
}

/// One YouTube Music playlist card.
final class YtmPlaylistCard {
  const YtmPlaylistCard({
    required this.browseId,
    required this.title,
    required this.subtitle,
    this.artworkUrl,
  });

  final String browseId;
  final String title;
  final String subtitle;
  final String? artworkUrl;
}

/// Which payload a [YtmShelfItem] carries.
enum YtmShelfItemKind { track, album, artist, playlist }

/// One item of a Home / Explore shelf.
final class YtmShelfItem {
  const YtmShelfItem({
    required this.kind,
    this.track,
    this.album,
    this.artist,
    this.playlist,
  });

  final YtmShelfItemKind kind;
  final YtmTrack? track;
  final YtmAlbumCard? album;
  final YtmArtistCard? artist;
  final YtmPlaylistCard? playlist;
}

/// One titled shelf of the Home or Explore feed.
final class YtmShelf {
  const YtmShelf({required this.title, required this.items});

  final String title;
  final List<YtmShelfItem> items;
}

/// One page of the Home or Explore feed.
final class YtmFeed {
  const YtmFeed({required this.shelves, this.continuation});

  final List<YtmShelf> shelves;
  final String? continuation;
}

/// Which result group a YouTube Music search returns.
enum YtmSearchFilter { songs, albums, artists, playlists }

/// One page of search results.
final class YtmSearchResults {
  const YtmSearchResults({
    required this.tracks,
    required this.albums,
    required this.artists,
    required this.playlists,
    this.continuation,
  });

  final List<YtmTrack> tracks;
  final List<YtmAlbumCard> albums;
  final List<YtmArtistCard> artists;
  final List<YtmPlaylistCard> playlists;
  final String? continuation;
}

/// One album or playlist detail page.
final class YtmCollectionDetail {
  const YtmCollectionDetail({
    required this.browseId,
    required this.title,
    required this.subtitle,
    required this.description,
    this.thumbnailUrl,
    this.year,
    required this.isAlbum,
    this.artistBrowseId,
    required this.tracks,
    this.continuation,
  });

  final String browseId;
  final String title;
  final String subtitle;
  final String description;
  final String? thumbnailUrl;
  final String? year;
  final bool isAlbum;
  final String? artistBrowseId;
  final List<YtmTrack> tracks;
  final String? continuation;
}

/// One artist detail page.
final class YtmArtistDetail {
  const YtmArtistDetail({
    required this.browseId,
    required this.name,
    required this.description,
    this.subscribers,
    this.thumbnailUrl,
    required this.songs,
    required this.albums,
    required this.singles,
  });

  final String browseId;
  final String name;
  final String description;
  final String? subscribers;
  final String? thumbnailUrl;
  final List<YtmTrack> songs;
  final List<YtmAlbumCard> albums;
  final List<YtmAlbumCard> singles;
}

/// The signed-in YouTube Music library landing page.
final class YtmLibrary {
  const YtmLibrary({
    required this.playlists,
    required this.albums,
    required this.artists,
    required this.likedSongs,
    this.likedContinuation,
  });

  final List<YtmPlaylistCard> playlists;
  final List<YtmAlbumCard> albums;
  final List<YtmArtistCard> artists;
  final List<YtmTrack> likedSongs;
  final String? likedContinuation;
}

/// One detected desktop browser whose cookies can be imported.
final class YtmBrowserSource {
  const YtmBrowserSource({
    required this.id,
    required this.label,
    required this.install,
    this.profileRoot,
  });

  /// Stable browser id (`brave`, `chrome`, `firefox`, ...); pass it back to import.
  final String id;
  final String label;

  /// `native`, `flatpak` or `snap`.
  final String install;
  final String? profileRoot;
}

/// The YouTube Music sign-in state folded into the projection store.
final class YtmAuthState {
  const YtmAuthState({
    required this.signedIn,
    this.accountName,
    this.needsReauth,
    this.authImporting = false,
    this.authEpoch = 0,
  });

  static const YtmAuthState signedOut = YtmAuthState(signedIn: false);

  final bool signedIn;
  final String? accountName;
  final String? needsReauth;
  final bool authImporting;
  final int authEpoch;

  YtmAuthState copyWith({
    bool? signedIn,
    String? accountName,
    bool clearAccountName = false,
    String? needsReauth,
    bool clearNeedsReauth = false,
    bool? authImporting,
    int? authEpoch,
  }) => YtmAuthState(
    signedIn: signedIn ?? this.signedIn,
    accountName: clearAccountName ? null : (accountName ?? this.accountName),
    needsReauth: clearNeedsReauth ? null : (needsReauth ?? this.needsReauth),
    authImporting: authImporting ?? this.authImporting,
    authEpoch: authEpoch ?? this.authEpoch,
  );
}

/// The current YouTube Music track's music-video state.
final class YtmVideoInfo {
  const YtmVideoInfo({
    this.key,
    this.available = false,
    this.loading = false,
    this.mvAudio = false,
    this.shown = false,
    this.aspect,
  });

  static const YtmVideoInfo none = YtmVideoInfo();

  /// Runtime key (`ytm:<videoId>`) of the track this state describes.
  final String? key;
  final bool available;
  final bool loading;
  final bool mvAudio;
  final bool shown;
  final double? aspect;
}
