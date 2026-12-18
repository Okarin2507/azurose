/// YouTube Music side of the bridge interface (WP10.2), split out of [bridge_api.dart] for the
/// file-size rule (§3.8 Dart rule 3).
///
/// Queries are async reads the YT Music screen awaits; commands are fire-and-forget and their
/// results arrive as `Event::Ytm` and the attach snapshot.
library;

import 'package:azurose/core/bridge/bridge_ytm_models.dart';

/// YouTube Music browse/search queries, auth actions and queue control.
abstract interface class YtmBridge {
  /// Whether the running engine was compiled with YouTube Music support.
  Future<bool> ytmCompiled();

  /// Probes the YouTube Music tool status; `Event::Ytm` announces it.
  Future<void> ytmProbeTools();

  /// Imports a Netscape `cookies.txt` file.
  Future<void> ytmImportCookiesFile(String path);

  /// Imports a raw `Cookie:` header.
  Future<void> ytmImportCookiesHeader(String raw);

  /// Imports cookies from the first source with a signed-in YouTube session.
  Future<void> ytmImportCookiesBrowser(List<YtmBrowserSource> sources);

  /// Signs out of YouTube Music.
  Future<void> ytmSignOut();

  /// Dismisses the re-auth notice.
  Future<void> ytmDismissReauthNotice();

  /// One page of the YouTube Music Home feed.
  Future<YtmFeed> ytmHome({String? continuation});

  /// One page of the YouTube Music Explore feed.
  Future<YtmFeed> ytmExplore({String? continuation});

  /// The signed-in YouTube Music library (playlists, albums/artists, liked songs).
  ///
  /// `albums` and `artists` are always empty until WP10.2c adds the `InnertubeClient` parsers
  /// for those library shelves.
  Future<YtmLibrary> ytmLibrary();

  /// Searches YouTube Music, or continues a previous search page.
  Future<YtmSearchResults> ytmSearch({
    required String query,
    required YtmSearchFilter filter,
    String? continuation,
  });

  /// One album detail page.
  Future<YtmCollectionDetail> ytmAlbumDetail(String browseId);

  /// One playlist detail page, or its next continuation page.
  Future<YtmCollectionDetail> ytmPlaylistDetail(
    String playlistId, {
    String? continuation,
  });

  /// One artist detail page.
  Future<YtmArtistDetail> ytmArtistDetail(String browseId);

  /// Likes or unlikes one video in the signed-in YouTube Music account.
  Future<void> ytmSetLikeStatus({required String videoId, required bool liked});

  /// Detects desktop browsers whose cookies can be imported (empty off Linux).
  Future<List<YtmBrowserSource>> ytmDetectBrowsers();

  /// Opens a validated YouTube Music watch URL in the desktop browser (Linux only).
  Future<void> ytmOpenInBrowser(String videoId);

  /// Plays YouTube Music tracks as the queue source (never the local library).
  Future<void> ytmPlayTracks({
    required List<YtmTrack> tracks,
    required int startIndex,
    required String sourceTitle,
  });

  /// Inserts one YouTube Music track at the front of the user "Play next" section.
  Future<void> ytmPlayNext(YtmTrack track);

  /// Appends one YouTube Music track to the end of the user "Play next" section.
  Future<void> ytmAddToQueue(YtmTrack track);

  /// Starts radio / up-next from [track].
  Future<void> ytmStartRadio(YtmTrack track);

  /// Fullscreen Now Playing opened/closed: look up the current track's music video.
  Future<void> ytmSetVideoView(bool open);

  /// Cover / Video toggle; turning video off keeps the music video's audio playing.
  Future<void> ytmSetVideoActive(bool on);
}
