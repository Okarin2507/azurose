/// Settings (S13, UX_SPEC §3.1, §4.8): 11 groups named by what the user wants to do, a
/// search field at the top that finds the real control, one line per setting saying what
/// it changes, and capability-hidden rows absent from both (§6, §2.7).
///
/// Wide windows are list-detail (group list left, search above the detail, focused on
/// open); compact is an index page (search above the group list) pushing one group page.
/// While the query is live the detail is replaced by the flat matching rows.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose/features/settings/application/settings_search_controller.dart';
import 'package:azurose/features/settings/presentation/layouts/settings_compact_layout.dart';
import 'package:azurose/features/settings/presentation/layouts/settings_wide_layout.dart';
import 'package:azurose/features/settings/presentation/sections/settings_search_results_section.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_list.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_section.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_search_field.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The settings destination: index, or one group page when [group] is set.
class SettingsPage extends ConsumerStatefulWidget {
  const SettingsPage({this.group, super.key});

  /// The group segment of `/settings/:group`, or null for the index.
  final String? group;

  @override
  ConsumerState<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends ConsumerState<SettingsPage> {
  final TextEditingController _queryController = TextEditingController();
  final FocusNode _searchFocus = FocusNode();
  String _query = '';

  @override
  void dispose() {
    _queryController.dispose();
    _searchFocus.dispose();
    super.dispose();
  }

  void _clearQuery() {
    _queryController.clear();
    setState(() => _query = '');
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlatformCapabilities capabilities = ref.watch(capabilitiesProvider);
    final PlatformState platform =
        ref.watch(snapshotProvider)?.platform ?? const PlatformState.empty();
    final List<SettingsGroupId> groups = visibleGroups(capabilities, platform);
    final SettingsGroupId? routed = SettingsGroupId.fromSlug(widget.group);
    final SettingsGroupId? effective = routed != null && groups.contains(routed)
        ? routed
        : (groups.isEmpty ? null : groups.first);
    final bool wide = MediaQuery.sizeOf(context).width >= 840;
    final bool searching = _query.trim().isNotEmpty;

    final Widget searchField = SettingsSearchField(
      controller: _queryController,
      focusNode: _searchFocus,
      autofocus: wide,
      onChanged: (String value) => setState(() => _query = value),
      onClear: _clearQuery,
    );

    Widget bodyFor(AppSettings settings) {
      final List<SettingsRowDef> results = searching
          ? searchSettingsRows(
              query: _query,
              l10n: l10n,
              capabilities: capabilities,
              platform: platform,
            )
          : const <SettingsRowDef>[];
      final Widget resultsView = SettingsSearchResultsSection(
        rows: results,
        query: _query,
        settings: settings,
      );
      final Widget sectionView = effective == null
          ? const SizedBox.shrink()
          : SingleChildScrollView(
              child: SettingsGroupSection(group: effective, settings: settings),
            );

      void selectGroup(SettingsGroupId group) {
        // Tapping a group while searching leaves the flat results for that group's page.
        if (searching) {
          _clearQuery();
        }
        context.go(SettingsRoutes.group(group.slug));
      }

      if (wide) {
        return SettingsWideLayout(
          groupList: SettingsGroupList(
            groups: groups,
            selected: effective,
            onSelect: selectGroup,
          ),
          searchField: searchField,
          content: searching ? resultsView : sectionView,
        );
      }

      final bool isIndex = widget.group == null;
      final Widget compact = SettingsCompactLayout(
        isIndex: isIndex,
        header: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 4),
              child: Text(
                l10n.navSettings,
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
              child: searchField,
            ),
          ],
        ),
        indexBody: searching
            ? resultsView
            : SettingsGroupList(
                groups: groups,
                selected: effective,
                showTrailing: true,
                onSelect: selectGroup,
              ),
        groupBody: sectionView,
      );
      if (isIndex) {
        return compact;
      }
      return Scaffold(
        appBar: AppBar(
          leading: IconButton(
            icon: const Icon(AzuroseIcons.arrowBack),
            tooltip: l10n.backTo(l10n.navSettings),
            onPressed: () =>
                context.canPop() ? context.pop() : context.go('/settings'),
          ),
          title: Text(
            effective == null
                ? l10n.navSettings
                : settingsGroupTitle(l10n, effective),
          ),
        ),
        body: compact,
      );
    }

    return ref
        .watch(settingsControllerProvider)
        .when(
          data: bodyFor,
          loading: () => const Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              LinearProgressIndicator(),
              Expanded(child: SizedBox()),
            ],
          ),
          error: (Object error, StackTrace stack) => StateMessage(
            icon: AzuroseIcons.settings,
            title: l10n.settingsLoadFailed,
            body: l10n.settingsLoadFailedHint,
            actionLabel: l10n.libraryRetry,
            onAction: () => ref.invalidate(settingsControllerProvider),
          ),
        );
  }
}
