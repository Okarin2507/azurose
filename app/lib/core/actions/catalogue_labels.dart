/// Resolves a catalogue entry's ARB key to its localized label.
///
/// The catalogue keeps ARB keys, not strings, so a test can assert the wording
/// key without a build context and a translator sees every menu entry.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';

/// The label for [key]; an unknown key is a programming error, and the key is
/// returned so it is visible in a test rather than silently empty.
String catalogueLabel(AppLocalizations l10n, String key) => switch (key) {
  'playerPlay' => l10n.playerPlay,
  'playerShuffle' => l10n.playerShuffle,
  'actionPlayNext' => l10n.actionPlayNext,
  'actionAddToQueue' => l10n.actionAddToQueue,
  'actionAddToFavorites' => l10n.actionAddToFavorites,
  'actionRemoveFromFavorites' => l10n.actionRemoveFromFavorites,
  'actionAddToPlaylist' => l10n.actionAddToPlaylist,
  'actionRemoveFromPlaylist' => l10n.actionRemoveFromPlaylist,
  'actionRemoveFromQueue' => l10n.actionRemoveFromQueue,
  'actionMoveUp' => l10n.actionMoveUp,
  'actionMoveDown' => l10n.actionMoveDown,
  'actionPlayNow' => l10n.actionPlayNow,
  'actionGoToAlbum' => l10n.actionGoToAlbum,
  'actionGoToArtist' => l10n.actionGoToArtist,
  'actionEditTags' => l10n.actionEditTags,
  'actionEditAlbumTags' => l10n.actionEditAlbumTags,
  'actionRemoveFromLibrary' => l10n.actionRemoveFromLibrary,
  'actionOpen' => l10n.actionOpen,
  'actionNewPlaylist' => l10n.actionNewPlaylist,
  'actionNewSmartPlaylist' => l10n.actionNewSmartPlaylist,
  'actionRename' => l10n.actionRename,
  'actionChangeCover' => l10n.actionChangeCover,
  'actionRemoveCover' => l10n.actionRemoveCover,
  'actionEditRules' => l10n.actionEditRules,
  'actionExportM3U8' => l10n.actionExportM3U8,
  'actionExportZip' => l10n.actionExportZip,
  'actionDeletePlaylist' => l10n.actionDeletePlaylist,
  'actionChangePicture' => l10n.actionChangePicture,
  'actionResetPicture' => l10n.actionResetPicture,
  'actionRefreshPicture' => l10n.actionRefreshPicture,
  'actionScanReplayGain' => l10n.actionScanReplayGain,
  _ => key,
};
