/// The settings catalogue: every row Settings shows, its group, its search keywords and the
/// capability predicate that hides it (UX_SPEC §6, §2.7).
///
/// The YTM rows (WP10.2c, D-31) were split out of this controller's sibling state file
/// (file-size rule, §3.8 Dart rule 3); the catalogue stays the single source for group pages,
/// settings search and the group list.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/settings/application/settings_catalog_state.dart';

export 'package:azurose/features/settings/application/settings_catalog_state.dart';

/// YouTube Music rows hide when the build has no YTM support (WP10.2c).
bool _ytmCompiled(
  PlatformCapabilities caps,
  PlatformState platform,
  bool ytmCompiled,
) => ytmCompiled;

const List<SettingsRowDef> _ytmSettingsRows = <SettingsRowDef>[
  // YouTube Music (WP10.2c, D-30/D-31): all in Online sources, hidden on builds without
  // the YTM feature (e.g. iOS default-off), and discoverable through Settings search.
  SettingsRowDef(
    'ytmEnabled',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'youtube music',
      'ytm',
      'music',
      'streaming',
      'online',
      'source',
      'bật',
      'nhạc',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmAccount',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'account',
      'sign in',
      'sign out',
      'login',
      'cookies',
      'tài khoản',
      'đăng nhập',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmQuality',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'audio quality',
      'bitrate',
      'opus',
      'stream',
      'chất lượng',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmAutoplayRadio',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'radio',
      'autoplay',
      'queue',
      'similar',
      'tự động',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmVideoMaxHeight',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'video',
      'resolution',
      'height',
      '480p',
      '720p',
      '1080p',
      'độ phân giải',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmVideoAutoplay',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'video',
      'autoplay',
      'music video',
      'tự động phát',
    ],
    visible: _ytmCompiled,
  ),
  SettingsRowDef(
    'ytmDiscordButton',
    SettingsGroupId.online,
    keywords: <String>[
      'youtube',
      'ytm',
      'discord',
      'rich presence',
      'button',
      'rpc',
    ],
    visible: _ytmCompiled,
  ),
  // 7 Integrations are in settings_catalog_state.dart.
];

/// The catalogue, in group order (UX-SPEC §6.2), with the YouTube Music rows
/// present but capability-hidden until the engine reports `ytmCompiled` (D-31).
const List<SettingsRowDef> settingsCatalog = <SettingsRowDef>[
  ...settingsCatalogBeforeYtm,
  ..._ytmSettingsRows,
  ...settingsCatalogAfterYtm,
];
