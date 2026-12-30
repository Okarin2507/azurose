/// The YouTube Music header: title with a subtle tappable sign-in status dot,
/// right-aligned search pill and the sign-in / reauth banners. Wide windows use
/// 24 dp horizontal gutters (16 dp compact, unchanged from the phone layout).
library;

import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_banner.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Title, subtle auth indicator, search and auth banners for the YTM destination.
class YtmHeaderSection extends StatelessWidget {
  const YtmHeaderSection({
    required this.feed,
    required this.account,
    required this.authUi,
    required this.searchActive,
    required this.searchController,
    required this.onQueryChanged,
    required this.onSubmitSearch,
    required this.onClearSearch,
    required this.onRefresh,
    required this.onSignIn,
    required this.onDismissReauth,
    required this.onDismissConnect,
    super.key,
  });

  final YtmFeedState feed;
  final YtmAuthState account;
  final YtmAuthUiState authUi;
  final bool searchActive;
  final TextEditingController searchController;
  final ValueChanged<String> onQueryChanged;
  final VoidCallback onSubmitSearch;
  final VoidCallback onClearSearch;
  final VoidCallback onRefresh;
  final VoidCallback onSignIn;
  final VoidCallback onDismissReauth;
  final VoidCallback onDismissConnect;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final double gutter = compact ? 16 : 24;
    final Widget searchBar = SearchBar(
      controller: searchController,
      hintText: l10n.ytmSearchHint,
      leading: const Icon(AzuroseIcons.search),
      trailing: <Widget>[
        if (feed.search.query.isNotEmpty)
          IconButton(
            icon: const Icon(AzuroseIcons.close),
            tooltip: l10n.ytmSearchClear,
            onPressed: onClearSearch,
          ),
      ],
      constraints: compact
          ? null
          : const BoxConstraints(minHeight: 40, maxHeight: 40),
      padding: compact
          ? null
          : const WidgetStatePropertyAll<EdgeInsetsGeometry>(
              EdgeInsets.symmetric(horizontal: 14),
            ),
      onChanged: onQueryChanged,
      onSubmitted: (_) => onSubmitSearch(),
    );
    final Widget titleText = Text(
      l10n.ytmTitle,
      style:
          (compact
                  ? Theme.of(context).textTheme.titleLarge
                  : Theme.of(context).textTheme.headlineSmall)
              ?.copyWith(fontWeight: FontWeight.w700),
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (compact) ...<Widget>[
          Padding(
            padding: EdgeInsets.fromLTRB(gutter, 8, 4, 4),
            child: Row(
              children: <Widget>[
                Expanded(child: titleText),
                IconButton(
                  icon: const Icon(AzuroseIcons.refresh),
                  tooltip: l10n.ytmReload,
                  onPressed: onRefresh,
                ),
              ],
            ),
          ),
          Padding(
            padding: EdgeInsets.fromLTRB(gutter, 4, gutter, 8),
            child: searchBar,
          ),
        ] else
          Padding(
            padding: EdgeInsets.fromLTRB(gutter, 12, gutter, 8),
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                final double searchWidth = math.min(
                  360.0,
                  math.max(180.0, constraints.maxWidth * 0.44),
                );
                return Row(
                  children: <Widget>[
                    Expanded(child: titleText),
                    const SizedBox(width: 16),
                    SizedBox(width: searchWidth, height: 40, child: searchBar),
                  ],
                );
              },
            ),
          ),
        if (account.needsReauth != null)
          YtmBanner(
            message: l10n.ytmReauthBanner,
            actionLabel: l10n.ytmSignIn,
            onAction: onSignIn,
            dismissTooltip: l10n.ytmDismiss,
            onDismiss: onDismissReauth,
            isError: true,
          )
        else if (!account.signedIn &&
            !authUi.connectBannerDismissed &&
            !searchActive)
          YtmBanner(
            message: l10n.ytmSignInBanner,
            actionLabel: l10n.ytmSignIn,
            onAction: onSignIn,
            dismissTooltip: l10n.ytmDismiss,
            onDismiss: onDismissConnect,
          ),
      ],
    );
  }
}
