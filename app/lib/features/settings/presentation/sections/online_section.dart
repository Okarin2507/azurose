/// Settings → Online sources (UX_SPEC §6.2 group 6): artwork, artist picture and lyrics
/// provider switches in their fixed priority order (no reordering, UX-D28), the cover and
/// artist-picture refresh actions, and the collapsed API-keys expander.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_action_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_api_key_field.dart';
import 'package:azurose/features/settings/presentation/widgets/lyrics_batch_dialog.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:azurose/features/settings/presentation/sections/ytm_settings_section.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Online sources group section.
class OnlineSection extends ConsumerWidget {
  const OnlineSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  bool _showAny(List<String> ids) =>
      onlyRowIds == null || ids.any(onlyRowIds!.contains);

  Widget _providerSwitch(
    BuildContext context,
    WidgetRef ref, {
    required String id,
    required String title,
    required bool value,
    required AppSettings Function(AppSettings settings, bool value) change,
  }) {
    if (!_show(id)) {
      return const SizedBox.shrink();
    }
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    return SettingsSwitchRow(
      title: title,
      description: '',
      value: value,
      onChanged: (bool next) => runSettingsSave(
        context,
        () => actions.apply((AppSettings s) => change(s, next)),
      ),
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final AppSettings s = settings;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_showAny(const <String>[
          'artworkItunes',
          'artworkDeezer',
          'artworkMusicbrainz',
          'artworkDiscogs',
          'resyncCovers',
        ])) ...<Widget>[
          ListTile(
            title: Text(l10n.settingsArtworkProviders),
            subtitle: Text(l10n.settingsArtworkProvidersDescription),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artworkItunes',
            title: l10n.settingsArtworkItunes,
            value: s.artworkItunes,
            change: (AppSettings v, bool next) =>
                v.copyWith(artworkItunes: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artworkDeezer',
            title: l10n.settingsArtworkDeezer,
            value: s.artworkDeezer,
            change: (AppSettings v, bool next) =>
                v.copyWith(artworkDeezer: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artworkMusicbrainz',
            title: l10n.settingsArtworkMusicbrainz,
            value: s.artworkMusicbrainz,
            change: (AppSettings v, bool next) =>
                v.copyWith(artworkMusicbrainz: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artworkDiscogs',
            title: l10n.settingsArtworkDiscogs,
            value: s.artworkDiscogs,
            change: (AppSettings v, bool next) =>
                v.copyWith(artworkDiscogs: next),
          ),
          if (_show('resyncCovers'))
            SettingsActionRow(
              title: l10n.settingsResyncCovers,
              description: l10n.settingsResyncCoversDescription,
              actionLabel: l10n.settingsResyncCovers,
              onPressed: () => runSettingsSave(context, actions.resyncCovers),
            ),
        ],
        if (_showAny(const <String>[
          'artistDeezer',
          'artistNetease',
          'artistTheaudiodb',
          'artistFanart',
          'artistDiscogs',
          'refreshArtistPictures',
        ])) ...<Widget>[
          ListTile(
            title: Text(l10n.settingsArtistPictures),
            subtitle: Text(l10n.settingsArtistPicturesDescription),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artistDeezer',
            title: l10n.settingsArtistDeezer,
            value: s.artistDeezer,
            change: (AppSettings v, bool next) =>
                v.copyWith(artistDeezer: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artistNetease',
            title: l10n.settingsArtistNetease,
            value: s.artistNetease,
            change: (AppSettings v, bool next) =>
                v.copyWith(artistNetease: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artistTheaudiodb',
            title: l10n.settingsArtistTheaudiodb,
            value: s.artistTheaudiodb,
            change: (AppSettings v, bool next) =>
                v.copyWith(artistTheaudiodb: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artistFanart',
            title: l10n.settingsArtistFanart,
            value: s.artistFanart,
            change: (AppSettings v, bool next) =>
                v.copyWith(artistFanart: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'artistDiscogs',
            title: l10n.settingsArtistDiscogs,
            value: s.artistDiscogs,
            change: (AppSettings v, bool next) =>
                v.copyWith(artistDiscogs: next),
          ),
          if (_show('refreshArtistPictures'))
            SettingsActionRow(
              title: l10n.settingsRefreshArtistPictures,
              description: l10n.settingsRefreshArtistPicturesDescription,
              actionLabel: l10n.settingsRefreshArtistPictures,
              onPressed: () {
                final BackgroundJobsController jobs = ref.read(
                  backgroundJobsProvider.notifier,
                );
                jobs.start(
                  id: BackgroundJobIds.artistPicturesRefresh,
                  title: l10n.settingsRefreshArtistPictures,
                );
                runSettingsSave(context, () async {
                  final bool ok = await actions.refreshArtistPictures();
                  if (!ok) {
                    jobs.finish(BackgroundJobIds.artistPicturesRefresh);
                  }
                  return ok;
                });
              },
            ),
        ],
        if (_showAny(const <String>[
          'lyricsLrclib',
          'lyricsNetease',
          'lyricsKugou',
          'lyricsOvh',
          'lyricsBatch',
        ])) ...<Widget>[
          ListTile(
            title: Text(l10n.settingsLyricsProviders),
            subtitle: Text(l10n.settingsLyricsProvidersDescription),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'lyricsLrclib',
            title: l10n.settingsLyricsLrclib,
            value: s.lyricsLrclib,
            change: (AppSettings v, bool next) =>
                v.copyWith(lyricsLrclib: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'lyricsNetease',
            title: l10n.settingsLyricsNetease,
            value: s.lyricsNetease,
            change: (AppSettings v, bool next) =>
                v.copyWith(lyricsNetease: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'lyricsKugou',
            title: l10n.settingsLyricsKugou,
            value: s.lyricsKugou,
            change: (AppSettings v, bool next) => v.copyWith(lyricsKugou: next),
          ),
          _providerSwitch(
            context,
            ref,
            id: 'lyricsOvh',
            title: l10n.settingsLyricsOvh,
            value: s.lyricsOvh,
            change: (AppSettings v, bool next) => v.copyWith(lyricsOvh: next),
          ),
          if (_show('lyricsBatch'))
            SettingsActionRow(
              title: l10n.lyricsBatchOpen,
              description: l10n.lyricsBatchOpenDescription,
              actionLabel: l10n.lyricsBatchOpen,
              onPressed: () => showLyricsBatchDialog(context),
            ),
        ],
        if (_show('apiKeys'))
          ExpansionTile(
            title: Text(l10n.settingsApiKeys),
            subtitle: Text(l10n.settingsApiKeysDescription),
            children: <Widget>[
              SettingsApiKeyField(
                label: l10n.settingsDiscogsToken,
                value: s.discogsToken,
                helper: _keyHelper(l10n, s.discogsToken, builtIn: false),
                onCommit: (String text) => runSettingsSave(
                  context,
                  () => actions.apply(
                    (AppSettings s) => s.copyWith(discogsToken: text),
                  ),
                ),
              ),
              SettingsApiKeyField(
                label: l10n.settingsTheaudiodbKey,
                value: s.theaudiodbKey,
                helper: _keyHelper(l10n, s.theaudiodbKey, builtIn: true),
                onCommit: (String text) => runSettingsSave(
                  context,
                  () => actions.apply(
                    (AppSettings s) => s.copyWith(theaudiodbKey: text),
                  ),
                ),
              ),
              SettingsApiKeyField(
                label: l10n.settingsFanartKey,
                value: s.fanartKey,
                helper: _keyHelper(l10n, s.fanartKey, builtIn: true),
                onCommit: (String text) => runSettingsSave(
                  context,
                  () => actions.apply(
                    (AppSettings s) => s.copyWith(fanartKey: text),
                  ),
                ),
              ),
            ],
          ),
        if (ref.watch(
              projectionProvider.select(
                (ProjectionState state) => state.ytmCompiled,
              ),
            ) &&
            _showAny(const <String>[
              'ytmEnabled',
              'ytmAccount',
              'ytmQuality',
              'ytmAutoplayRadio',
              'ytmVideoMaxHeight',
              'ytmVideoAutoplay',
              'ytmDiscordButton',
            ]))
          YtmSettingsSection(settings: s, onlyRowIds: onlyRowIds),
      ],
    );
  }

  String _keyHelper(
    AppLocalizations l10n,
    String value, {
    required bool builtIn,
  }) {
    if (value.isNotEmpty) {
      return l10n.settingsKeyUsingYours;
    }
    return builtIn ? l10n.settingsKeyUsingBuiltin : l10n.settingsKeyNeedsKey;
  }
}
