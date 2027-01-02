/// Localizes engine [Notice] events from their stable [NoticeCode] and
/// [Notice.params] into ARB strings (`Guideline.md` §4).
///
/// Notices handled by dedicated banners or inline feature UIs return `null` so
/// [AppSnackBarHost] does not emit duplicate or unwanted toasts.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';

/// Returns the localized user-facing message for [notice], or `null` when the
/// notice is already surfaced by a dedicated banner or inline UI.
String? localizeEngineNotice(Notice notice, AppLocalizations l10n) {
  final NoticeCode? code = notice.code;
  if (code == null) {
    final String fallback = notice.text.trim();
    return fallback.isEmpty ? null : fallback;
  }
  int? intParam(String key) {
    final String? raw = notice.param(key);
    return raw == null ? null : int.tryParse(raw);
  }

  return switch (code) {
    // Dedicated banners or feature-local toasts/inline errors handle these.
    NoticeCode.playbackFailed ||
    NoticeCode.scanFinished ||
    NoticeCode.scanCancelled ||
    NoticeCode.replayGainStarted ||
    NoticeCode.missingTracks ||
    NoticeCode.tracksQueued ||
    NoticeCode.playlistDeleted ||
    NoticeCode.lyricsSaved ||
    NoticeCode.tagsSaved ||
    NoticeCode.tagsSaveFailed => null,

    NoticeCode.scanFailed => l10n.noticeScanFailed,
    NoticeCode.scanInProgress => l10n.noticeScanInProgress,
    NoticeCode.libraryError => l10n.noticeLibraryError,
    NoticeCode.replayGainFinished => _replayGainFinished(
      l10n,
      tagged: intParam('tagged') ?? 0,
    ),
    NoticeCode.replayGainCancelled => _replayGainCancelled(
      l10n,
      tagged: intParam('tagged') ?? 0,
    ),
    NoticeCode.replayGainFailed => l10n.noticeReplayGainFailed,
    NoticeCode.replayGainNotAvailable => l10n.noticeReplayGainNotAvailable,
    NoticeCode.replayGainEmpty => l10n.noticeReplayGainEmpty,
    NoticeCode.replayGainAlbumNotFound => l10n.noticeReplayGainAlbumNotFound,
    NoticeCode.lyricsNotSaved => l10n.noticeLyricsNotSaved,
    NoticeCode.lyricsBatchFinished => l10n.noticeLyricsBatchFinished(
      intParam('saved') ?? 0,
    ),
    NoticeCode.lyricsBatchCancelled => l10n.noticeLyricsBatchCancelled,
    NoticeCode.coverSet => l10n.noticeCoverSet,
    NoticeCode.coverFailed => l10n.noticeCoverFailed,
    NoticeCode.artistPictureSet => l10n.noticeArtistPictureSet,
    NoticeCode.artistPictureReset => l10n.noticeArtistPictureReset,
    NoticeCode.artistPictureRefreshed => l10n.noticeArtistPictureRefreshed,
    NoticeCode.artistPictureNotFound => l10n.noticeArtistPictureNotFound,
    NoticeCode.artistPictureFailed => l10n.noticeArtistPictureFailed,
    NoticeCode.artistPicturesCleared => l10n.noticeArtistPicturesCleared,
    NoticeCode.backupExported => l10n.noticeBackupExported,
    NoticeCode.playlistExported => l10n.noticePlaylistExported,
    NoticeCode.exportFailed => l10n.noticeExportFailed,
    NoticeCode.backupImported => l10n.noticeBackupImported,
    NoticeCode.playlistImported => _playlistImported(
      l10n,
      name: notice.param('name'),
    ),
    NoticeCode.importFailed => l10n.noticeImportFailed,
    NoticeCode.importEmpty => l10n.noticeImportEmpty,
    NoticeCode.importInProgress => l10n.noticeImportInProgress,
    NoticeCode.outputDeviceLost => _outputDeviceLost(
      l10n,
      device: notice.param('device_name'),
    ),
    NoticeCode.outputSwitchFailed => l10n.noticeOutputSwitchFailed,
    NoticeCode.audioEngineFailed => l10n.noticeAudioEngineFailed,
    NoticeCode.crossfadeFailed => l10n.noticeCrossfadeFailed,
    NoticeCode.directVolumeLocked => l10n.noticeDirectVolumeLocked,
    NoticeCode.listensImported => l10n.noticeListensImported(
      intParam('added') ?? 0,
    ),
    NoticeCode.listensExported => l10n.noticeListensExported(
      intParam('count') ?? 0,
    ),
    NoticeCode.listensImportFailed => l10n.noticeListensImportFailed,
  };
}

String _replayGainFinished(AppLocalizations l10n, {required int tagged}) =>
    tagged > 0
    ? l10n.noticeReplayGainFinished(tagged)
    : l10n.noticeReplayGainUpToDate;

String _replayGainCancelled(AppLocalizations l10n, {required int tagged}) =>
    tagged > 0
    ? l10n.noticeReplayGainCancelledPartial(tagged)
    : l10n.noticeReplayGainCancelled;

String _playlistImported(AppLocalizations l10n, {String? name}) =>
    name != null && name.trim().isNotEmpty
    ? l10n.noticePlaylistImported(name.trim())
    : l10n.noticePlaylistImportedGeneric;

String _outputDeviceLost(AppLocalizations l10n, {String? device}) =>
    device != null && device.trim().isNotEmpty
    ? l10n.noticeOutputDeviceLost(device.trim())
    : l10n.noticeOutputDeviceLostGeneric;
