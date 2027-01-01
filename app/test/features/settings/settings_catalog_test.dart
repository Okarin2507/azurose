/// Settings catalogue and search matching (UX_SPEC §6, §4.8, §2.7): capability-hidden
/// rows are not indexed, YTM rows do not exist yet, and every query word must match.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations_en.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose/features/settings/application/settings_search_controller.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  final AppLocalizationsEn l10n = AppLocalizationsEn();

  List<String> searchIds(
    String query, {
    HostOs os = HostOs.linux,
    PlatformState platform = const PlatformState.empty(),
    bool ytmCompiled = false,
  }) => searchSettingsRows(
    query: query,
    l10n: l10n,
    capabilities: PlatformCapabilities(os),
    platform: platform,
    ytmCompiled: ytmCompiled,
  ).map((SettingsRowDef row) => row.id).toList(growable: false);

  group('search matching', () {
    test('matches title, description, group and keywords, word by word', () {
      expect(searchIds('tray'), contains('enableTray'));
      expect(searchIds('volume keys'), contains('directVolumeBridge'));
      expect(searchIds('crossfade'), contains('crossfade'));
      expect(searchIds('playback crossfade'), contains('crossfade'));
      expect(searchIds('loudness'), contains('replayGain'));
      expect(searchIds('eq'), contains('eqEnabled'));
      expect(searchIds('wallpaper'), contains('accentFromCover'));
      expect(searchIds('scale'), contains('appScale'));
      expect(searchIds('zoom'), contains('appScale'));
    });

    test('every query word must match', () {
      expect(searchIds('crossfade tray'), isEmpty);
      expect(searchIds('zzzznope'), isEmpty);
    });

    test('an empty query matches nothing (browse mode)', () {
      expect(searchIds(''), isEmpty);
      expect(searchIds('   '), isEmpty);
    });

    test('matching is case-insensitive', () {
      expect(searchIds('TRAY'), contains('enableTray'));
      expect(searchIds('ReplayGain'), contains('autoReplayGain'));
    });
  });

  group('capability visibility', () {
    test('Linux rows vanish off Linux and leave the index', () {
      expect(searchIds('volume keys'), contains('directVolumeBridge'));
      expect(
        searchIds('volume keys', os: HostOs.android),
        isNot(contains('directVolumeBridge')),
      );
      expect(searchIds('gpu', os: HostOs.linux), contains('gpuPreference'));
      expect(
        searchIds('gpu', os: HostOs.windows),
        isNot(contains('gpuPreference')),
      );
      expect(
        searchIds('wayland', os: HostOs.android),
        isNot(contains('displayBackend')),
      );
    });

    test('integrations and audio groups are desktop-only', () {
      final List<SettingsGroupId> androidGroups = visibleGroups(
        const PlatformCapabilities(HostOs.android),
        const PlatformState.empty(),
      );
      expect(androidGroups, isNot(contains(SettingsGroupId.integrations)));
      expect(androidGroups, isNot(contains(SettingsGroupId.audioOutput)));
      expect(androidGroups, isNot(contains(SettingsGroupId.advanced)));
      expect(androidGroups, contains(SettingsGroupId.playback));
      expect(androidGroups, contains(SettingsGroupId.about));
    });

    test('the tray switch hides when the platform reports no tray', () {
      const PlatformState noTray = PlatformState(trayAvailable: false);
      expect(
        searchIds('tray', platform: noTray),
        isNot(contains('enableTray')),
      );
      expect(
        searchIds('tray', platform: const PlatformState(trayAvailable: true)),
        contains('enableTray'),
      );
    });

    test('group order follows UX_SPEC §6.1 on Linux', () {
      expect(
        visibleGroups(
          const PlatformCapabilities(HostOs.linux),
          const PlatformState.empty(),
        ),
        SettingsGroupId.values,
      );
    });
  });

  group('hidden surfaces', () {
    test('YTM rows are hidden and unindexed until the engine compiles YTM', () {
      final List<SettingsRowDef> ytmRows = settingsCatalog
          .where((SettingsRowDef row) => row.id.toLowerCase().contains('ytm'))
          .toList(growable: false);
      expect(ytmRows, hasLength(7));
      expect(searchIds('youtube'), isEmpty);
      expect(searchIds('ytm'), isEmpty);

      expect(
        searchIds('youtube', ytmCompiled: true),
        containsAll(<String>[
          'ytmEnabled',
          'ytmAccount',
          'ytmQuality',
          'ytmAutoplayRadio',
          'ytmVideoMaxHeight',
          'ytmVideoAutoplay',
          'ytmDiscordButton',
        ]),
      );
      expect(
        searchIds('youtube', os: HostOs.android, ytmCompiled: true),
        contains('ytmEnabled'),
      );
    });

    test('UI-state keys have no row (UX_SPEC §6.6)', () {
      for (final String id in <String>[
        'volume',
        'librarySort',
        'sidebarVisible',
      ]) {
        expect(
          settingsCatalog.where((SettingsRowDef row) => row.id == id),
          isEmpty,
          reason: '$id must never appear in Settings or its search',
        );
      }
    });

    test('every catalogue row has localized text', () {
      for (final SettingsRowDef row in settingsCatalog) {
        final SettingsRowText text = settingsRowText(l10n, row.id);
        expect(text.title, isNot(row.id), reason: '${row.id} has no title');
        expect(
          text.description,
          isNotEmpty,
          reason: '${row.id} has no description',
        );
      }
    });
  });
}
