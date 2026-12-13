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
typedef SettingsRowVisibility = bool Function(
  PlatformCapabilities capabilities,
  PlatformState platform,
);

bool _always(PlatformCapabilities caps, PlatformState platform) => true;
bool _desktop(PlatformCapabilities caps, PlatformState platform) =>
    caps.isDesktop;
bool _linux(PlatformCapabilities caps, PlatformState platform) =>
    caps.os == HostOs.linux;

/// The tray switch hides when the platform reports no tray (UX_SPEC §6.2 group 7).
bool _tray(PlatformCapabilities caps, PlatformState platform) =>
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

/// The catalogue, in group order (UX_SPEC §6.2). YTM rows are deliberately absent: they stay
/// hidden until P10 (UX_SPEC §6.4), and UI-state keys never appear (§6.6).
const List<SettingsRowDef> settingsCatalog = <SettingsRowDef>[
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
    keywords: <String>['folders', 'music folders', 'paths'],
    visible: _desktop,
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
    keywords: <String>['accent', 'cover color', 'tint'],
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

/// The rows of [group] that render for this host, in catalogue order.
List<SettingsRowDef> visibleRows(
  SettingsGroupId group,
  PlatformCapabilities capabilities,
  PlatformState platform,
) => settingsCatalog
    .where(
      (SettingsRowDef row) =>
          row.group == group && row.visible(capabilities, platform),
    )
    .toList(growable: false);

/// The groups with at least one visible row, in catalogue order.
List<SettingsGroupId> visibleGroups(
  PlatformCapabilities capabilities,
  PlatformState platform,
) => SettingsGroupId.values
    .where(
      (SettingsGroupId group) => settingsCatalog.any(
        (SettingsRowDef row) =>
            row.group == group && row.visible(capabilities, platform),
      ),
    )
    .toList(growable: false);

/// Whether [row] renders for this host.
bool rowVisible(
  SettingsRowDef row,
  PlatformCapabilities capabilities,
  PlatformState platform,
) => row.visible(capabilities, platform);

/// Normalizes text for search matching: lowercase, trimmed, single-spaced.
String normalizeSettingsSearchText(String text) =>
    text.toLowerCase().trim().replaceAll(RegExp(r'\s+'), ' ');

/// Whether [query] matches a row whose combined title, description, group title and
/// keywords are [haystack]: every query word must appear (UX_SPEC §4.8: the index is the
/// ARB label, description and a keyword list per row, in Dart, no engine call).
bool settingsQueryMatches(String query, String haystack) {
  final String normalizedQuery = normalizeSettingsSearchText(query);
  if (normalizedQuery.isEmpty) {
    return false;
  }
  final String normalizedHaystack = normalizeSettingsSearchText(haystack);
  return normalizedQuery
      .split(' ')
      .every((String word) => normalizedHaystack.contains(word));
}
