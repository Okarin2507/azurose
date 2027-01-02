/// The idle Search page (UX_SPEC §4.5, §8.1 S8): recent searches — up to
/// ten, each removable, plus "Clear recent searches" — or the
/// "Search your library" state when there are none yet.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Recent searches, or the empty-query state.
class SearchRecentsSection extends StatelessWidget {
  const SearchRecentsSection({
    required this.recents,
    required this.onSelect,
    required this.onRemove,
    required this.onClearAll,
    this.wide,
    super.key,
  });

  final List<String> recents;

  /// Runs the tapped recent search again.
  final ValueChanged<String> onSelect;

  /// Removes one recent search.
  final ValueChanged<String> onRemove;

  /// Removes every recent search.
  final VoidCallback onClearAll;

  /// Optional desktop-wide flag from [SearchResultsSection].
  final bool? wide;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    if (recents.isEmpty) {
      return StateMessage(icon: AzuroseIcons.search, title: l10n.searchHint);
    }
    final TextTheme text = Theme.of(context).textTheme;
    final bool isWide = wide ?? MediaQuery.sizeOf(context).width >= 600;
    final double horizontal = isWide ? 24 : 16;
    return ListView(
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
      padding: EdgeInsets.zero,
      children: <Widget>[
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1168),
            child: Padding(
              padding: EdgeInsets.fromLTRB(horizontal, 8, horizontal, 16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  Text(l10n.searchRecentTitle, style: text.titleSmall),
                  for (final String recent in recents)
                    ListTile(
                      leading: const Icon(AzuroseIcons.history),
                      title: Text(
                        recent,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      trailing: IconButton(
                        icon: const Icon(AzuroseIcons.close),
                        tooltip: l10n.searchRemoveRecent,
                        onPressed: () => onRemove(recent),
                      ),
                      onTap: () => onSelect(recent),
                    ),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton(
                      onPressed: onClearAll,
                      child: Text(l10n.searchClearRecents),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
