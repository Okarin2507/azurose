/// The settings catalogue: every row Settings shows, its group, its search keywords and the
/// capability predicate that hides it (UX_SPEC §6, §2.7).
///
/// The catalogue is the single source for three things: the group pages (which rows, in which
/// order), the settings search index (a row hidden by capabilities is not indexed), and the
/// group list (a group with no visible row disappears). Row ids are stable strings; sections
/// render the row with their `onlyRowIds` filter, so search results show the real controls
/// (UX_SPEC §4.8), never links.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';

/// One settings group (UX_SPEC §6.1 order). [slug] is the `/settings/:group` segment.
enum SettingsGroupId {
  playback('playback'),
  audioOutput('audio'),
  equalizer('equalizer'),
  library('library'),
  appearance('appearance'),
  online('online'),
  integrations('integrations'),
  history('history'),
  backup('backup'),
  advanced('advanced'),
  about('about');

  const SettingsGroupId(this.slug);

  /// The route segment for this group.
  final String slug;

  /// The group for a route segment, or null when the segment names no group.
  static SettingsGroupId? fromSlug(String? slug) {
    for (final SettingsGroupId group in SettingsGroupId.values) {
      if (group.slug == slug) {
        return group;
      }
    }
    return null;
  }
}

/// Whether a row renders for this host (UX_SPEC §2.7 capability-driven visibility).
///
/// [ytmCompiled] is the engine's compile-time YouTube Music gate: YTM rows are
/// hidden (and unindexed) on builds without it (P10, D-31).
typedef SettingsRowVisibility = bool Function(
  PlatformCapabilities capabilities,
  PlatformState platform,
  bool ytmCompiled,
);

bool _always(PlatformCapabilities caps, PlatformState platform, bool ytm) =>
    true;
bool _desktop(PlatformCapabilities caps, PlatformState platform, bool ytm) =>
    caps.isDesktop;
bool _desktopOrIos(
  PlatformCapabilities caps,
  PlatformState platform,
  bool ytm,
) => caps.isDesktop || caps.isIos;
bool _linux(PlatformCapabilities caps, PlatformState platform, bool ytm) =>
    caps.os == HostOs.linux;
bool _android(PlatformCapabilities caps, PlatformState platform, bool ytm) =>
    caps.isAndroid;

/// The tray switch hides when the platform reports no tray (UX_SPEC §6.2 group 7).
bool _tray(PlatformCapabilities caps, PlatformState platform, bool ytm) =>
    caps.hasTray && platform.trayAvailable != false;

/// One settings row: the control a section renders under this id.
final class SettingsRowDef {
  const SettingsRowDef(
    this.id,
    this.group, {
    this.keywords = const <String>[],
    this.visible = _always,
  });

  /// Stable row id (sections filter on it; the text resolver switches on it).
  final String id;

  final SettingsGroupId group;

  /// Extra search terms (lowercase), beyond the localized title and description.
  final List<String> keywords;

  final SettingsRowVisibility visible;
}

/// Catalogue rows before the YouTube Music group (UX_SPEC §6.2, groups 1-6 through API keys).
const List<SettingsRowDef> settingsCatalogBeforeYtm = <SettingsRowDef>[
  // 1 Playback (§6.2).
  SettingsRowDef(
    'replayGain',
    SettingsGroupId.playback,
    keywords: <String>['loudness', 'normalize', 'volume matching'],
  ),
  SettingsRowDef(
    'crossfade',
    SettingsGroupId.playback,
    keywords: <String>['fade', 'gapless', 'transition', 'overlap'],
  ),
  SettingsRowDef(
    'autoReplayGain',
    SettingsGroupId.playback,
    keywords: <String>['automatic', 'rsgain', 'tags'],
  ),
  SettingsRowDef(
    'scanReplayGain',
    SettingsGroupId.playback,
    keywords: <String>['scan', 'measure', 'loudness', 'tags'],
  ),
  // 2 Audio output (§6.2): device rows exist on Linux and Windows in P5.
  SettingsRowDef(
    'outputDevice',
    SettingsGroupId.audioOutput,
    keywords: <String>[
      'device',
      'sink',
      'speaker',
      'headphones',
      'alsa',
      'pipewire',
      'pulse',
    ],
    visible: _desktop,
  ),
  SettingsRowDef(
    'directVolumeBridge',
    SettingsGroupId.audioOutput,
    keywords: <String>[
      'volume keys',
      'direct',
      'alsa',
      'pipewire bridge',
      'bit-perfect',
    ],
    visible: _linux,
  ),
  // 3 Equalizer (§6.2): the page's own parts.
  SettingsRowDef(
    'eqEnabled',
    SettingsGroupId.equalizer,
    keywords: <String>['equalizer', 'eq', 'peq'],
  ),
  SettingsRowDef(
    'peqProfile',
    SettingsGroupId.equalizer,
    keywords: <String>[
      'preset',
      'profile',
      'apo',
      'autoeq',
      'import',
      'export',
    ],
  ),
  SettingsRowDef(
    'peqPreamp',
    SettingsGroupId.equalizer,
    keywords: <String>['preamp', 'gain', 'boost', 'clipping'],
  ),
  SettingsRowDef(
    'peqBands',
    SettingsGroupId.equalizer,
    keywords: <String>['band', 'frequency', 'filter', 'parametric'],
  ),
  // 4 Library (§6.2).
  SettingsRowDef(
    'libraryFolders',
    SettingsGroupId.library,
    keywords: <String>[
      'folders',
      'music folders',
      'paths',
      'ios',
      'files',
      'documents',
    ],
    visible: _desktopOrIos,
  ),
  // Android 13+ runtime media / notification permissions (WP6.5).
  SettingsRowDef(
    'androidPermissions',
    SettingsGroupId.library,
    keywords: <String>['permission', 'media access', 'notifications', 'allow'],
    visible: _android,
  ),
  SettingsRowDef(
    'watchFolders',
    SettingsGroupId.library,
    keywords: <String>['watch', 'monitor', 'automatic'],
    visible: _desktop,
  ),
  SettingsRowDef(
    'scanOnStartup',
    SettingsGroupId.library,
    keywords: <String>['startup', 'launch', 'boot'],
  ),
  SettingsRowDef(
    'rescanLibrary',
    SettingsGroupId.library,
    keywords: <String>['rescan', 'scan again', 'reload'],
  ),
  // "Remove missing tracks…" opens the O9 dialog (WP5.6), which needs the missing-tracks
  // state in the projection store first; it has no catalogue row until then.
  // 5 Appearance (§6.2).
  SettingsRowDef(
    'colorScheme',
    SettingsGroupId.appearance,
    keywords: <String>['theme', 'dark', 'light', 'colors'],
  ),
  SettingsRowDef(
    'accentFromCover',
    SettingsGroupId.appearance,
    keywords: <String>[
      'accent',
      'cover color',
      'wallpaper',
      'material',
      'dynamic color',
      'tint',
      'hình nền',
      'màu nền',
    ],
  ),
  SettingsRowDef(
    'appScale',
    SettingsGroupId.appearance,
    keywords: <String>[
      'scale',
      'zoom',
      'size',
      'dpi',
      'ui scale',
      'tỷ lệ',
      'phóng to',
      'thu nhỏ',
    ],
  ),
  SettingsRowDef(
    'enableAnimations',
    SettingsGroupId.appearance,
    keywords: <String>['motion', 'animation', 'reduce motion'],
  ),
  SettingsRowDef(
    'showTitlebar',
    SettingsGroupId.appearance,
    keywords: <String>[
      'window buttons',
      'title bar',
      'minimize maximize close',
    ],
    visible: _desktop,
  ),
  // WP5.17: the UI language. UX_SPEC §6.1 has no General group, so the row lives
  // with the other live UI preferences in Appearance.
  SettingsRowDef(
    'language',
    SettingsGroupId.appearance,
    keywords: <String>[
      'language',
      'locale',
      'english',
      'vietnamese',
      'ngôn ngữ',
      'tiếng việt',
    ],
  ),
  // 6 Online sources (§6.2): providers in their fixed priority order.
  SettingsRowDef(
    'artworkItunes',
    SettingsGroupId.online,
    keywords: <String>['itunes', 'cover', 'artwork'],
  ),
  SettingsRowDef(
    'artworkDeezer',
    SettingsGroupId.online,
    keywords: <String>['deezer', 'cover', 'artwork'],
  ),
  SettingsRowDef(
    'artworkMusicbrainz',
    SettingsGroupId.online,
    keywords: <String>['musicbrainz', 'cover art', 'artwork'],
  ),
  SettingsRowDef(
    'artworkDiscogs',
    SettingsGroupId.online,
    keywords: <String>['discogs', 'cover', 'artwork'],
  ),
  SettingsRowDef(
    'resyncCovers',
    SettingsGroupId.online,
    keywords: <String>['covers', 'extract', 'cache'],
  ),
  SettingsRowDef(
    'artistDeezer',
    SettingsGroupId.online,
    keywords: <String>['deezer', 'artist photo'],
  ),
  SettingsRowDef(
    'artistNetease',
    SettingsGroupId.online,
    keywords: <String>['netease', 'artist photo'],
  ),
  SettingsRowDef(
    'artistTheaudiodb',
    SettingsGroupId.online,
    keywords: <String>['theaudiodb', 'artist photo'],
  ),
  SettingsRowDef(
    'artistFanart',
    SettingsGroupId.online,
    keywords: <String>['fanart', 'artist photo'],
  ),
  SettingsRowDef(
    'artistDiscogs',
    SettingsGroupId.online,
    keywords: <String>['discogs', 'artist photo'],
  ),
  SettingsRowDef(
    'refreshArtistPictures',
    SettingsGroupId.online,
    keywords: <String>['artist photos', 'refetch'],
  ),
  SettingsRowDef(
    'lyricsLrclib',
    SettingsGroupId.online,
    keywords: <String>['lrclib', 'lyrics'],
  ),
  SettingsRowDef(
    'lyricsNetease',
    SettingsGroupId.online,
    keywords: <String>['netease', 'lyrics'],
  ),
  SettingsRowDef(
    'lyricsKugou',
    SettingsGroupId.online,
    keywords: <String>['kugou', 'lyrics'],
  ),
  SettingsRowDef(
    'lyricsOvh',
    SettingsGroupId.online,
    keywords: <String>['lyrics.ovh', 'musixmatch', 'lyrics'],
  ),
  SettingsRowDef(
    'lyricsBatch',
    SettingsGroupId.online,
    keywords: <String>['lyrics', 'batch', 'fetch', 'download'],
  ),
  SettingsRowDef(
    'apiKeys',
    SettingsGroupId.online,
    keywords: <String>[
      'token',
      'api key',
      'discogs token',
      'fanart key',
      'theaudiodb key',
    ],
  ),
];

/// Catalogue rows after the YouTube Music group (UX_SPEC §6.2, groups 7-11).
const List<SettingsRowDef> settingsCatalogAfterYtm = <SettingsRowDef>[
  // 7 Integrations (§6.2): desktop only.
  SettingsRowDef(
    'enableTray',
    SettingsGroupId.integrations,
    keywords: <String>['tray', 'taskbar', 'notification area', 'background'],
    visible: _tray,
  ),
  SettingsRowDef(
    'minimizeToTray',
    SettingsGroupId.integrations,
    keywords: <String>['close', 'quit', 'background play'],
    visible: _desktop,
  ),
  SettingsRowDef(
    'enableDiscordRpc',
    SettingsGroupId.integrations,
    keywords: <String>['discord', 'rich presence', 'rpc'],
    visible: _desktop,
  ),
  SettingsRowDef(
    'discordFetchArtwork',
    SettingsGroupId.integrations,
    keywords: <String>['discord', 'covers', 'rich presence'],
    visible: _desktop,
  ),
  // 8 History and recaps (§6.2).
  SettingsRowDef(
    'listeningStats',
    SettingsGroupId.history,
    keywords: <String>['listening history', 'stats', 'record'],
  ),
  SettingsRowDef(
    'recapPopups',
    SettingsGroupId.history,
    keywords: <String>['recap', 'monthly', 'yearly'],
  ),
  SettingsRowDef(
    'importHistory',
    SettingsGroupId.history,
    keywords: <String>['import', 'listens', 'jsonl', 'csv'],
  ),
  SettingsRowDef(
    'exportHistory',
    SettingsGroupId.history,
    keywords: <String>['export', 'listens', 'jsonl', 'csv', 'backup'],
  ),
  SettingsRowDef(
    'clearHistory',
    SettingsGroupId.history,
    keywords: <String>['delete', 'erase', 'listens'],
  ),
  // 9 Backup and restore (§6.2).
  SettingsRowDef(
    'exportBackup',
    SettingsGroupId.backup,
    keywords: <String>['backup', 'zip', 'export', 'collections'],
  ),
  SettingsRowDef(
    'importBackup',
    SettingsGroupId.backup,
    keywords: <String>['restore', 'zip', 'm3u8', 'playlist import', 'merge'],
  ),
  // 10 Advanced (§6.2): graphics on Linux in P5.
  SettingsRowDef(
    'gpuPreference',
    SettingsGroupId.advanced,
    keywords: <String>[
      'gpu',
      'graphics',
      'integrated',
      'discrete',
      'hardware acceleration',
    ],
    visible: _linux,
  ),
  SettingsRowDef(
    'displayBackend',
    SettingsGroupId.advanced,
    keywords: <String>['display', 'wayland', 'x11', 'compositor'],
    visible: _linux,
  ),
  // 11 About (§6.2).
  SettingsRowDef(
    'aboutVersion',
    SettingsGroupId.about,
    keywords: <String>['version', 'build'],
  ),
  SettingsRowDef(
    'openSourceLicenses',
    SettingsGroupId.about,
    keywords: <String>['license', 'licenses', 'eupl', 'open source'],
  ),
  SettingsRowDef(
    'projectLink',
    SettingsGroupId.about,
    keywords: <String>['project', 'github', 'source code'],
  ),
  SettingsRowDef(
    'keyboardShortcuts',
    SettingsGroupId.about,
    keywords: <String>['keyboard', 'shortcuts', 'keys', 'hotkeys'],
  ),
];
