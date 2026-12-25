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
    required this.onAccountTap,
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
  final VoidCallback onAccountTap;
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
    final Widget titleWithStatus = _YtmTitleWithAuthDot(
      title: l10n.ytmTitle,
      style:
          (compact
                  ? Theme.of(context).textTheme.titleLarge
                  : Theme.of(context).textTheme.headlineSmall)
              ?.copyWith(fontWeight: FontWeight.w700),
      account: account,
      compact: compact,
      l10n: l10n,
      onAccountTap: onAccountTap,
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
                Expanded(child: titleWithStatus),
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
                    Expanded(child: titleWithStatus),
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

/// Destination title paired with a subtle tappable status dot indicating
/// signed-in (soft primary halo), expired (error halo) or guest (faint ring).
class _YtmTitleWithAuthDot extends StatelessWidget {
  const _YtmTitleWithAuthDot({
    required this.title,
    required this.style,
    required this.account,
    required this.compact,
    required this.l10n,
    required this.onAccountTap,
  });

  final String title;
  final TextStyle? style;
  final YtmAuthState account;
  final bool compact;
  final AppLocalizations l10n;
  final VoidCallback onAccountTap;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool needsReauth = account.needsReauth != null;
    final String? accountName = account.accountName?.trim();
    final String tooltip = needsReauth
        ? l10n.settingsYtmAccountExpired
        : account.signedIn
        ? (accountName != null && accountName.isNotEmpty
              ? l10n.settingsYtmAccountSignedIn(accountName)
              : l10n.ytmAccount)
        : l10n.ytmSignIn;

    final Widget dot;
    if (needsReauth || account.signedIn) {
      final Color tone = needsReauth ? scheme.error : scheme.primary;
      dot = Container(
        width: 14,
        height: 14,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: tone.withValues(alpha: 0.18),
        ),
        alignment: Alignment.center,
        child: Container(
          width: 7,
          height: 7,
          decoration: BoxDecoration(shape: BoxShape.circle, color: tone),
        ),
      );
    } else {
      dot = Container(
        width: 8,
        height: 8,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(
            color: scheme.onSurfaceVariant.withValues(alpha: 0.55),
            width: 1.5,
          ),
        ),
      );
    }

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Flexible(
          child: Text(
            title,
            style: style,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
        ),
        const SizedBox(width: 4),
        Tooltip(
          message: tooltip,
          excludeFromSemantics: true,
          child: Semantics(
            button: true,
            label: tooltip,
            child: InkResponse(
              onTap: onAccountTap,
              radius: compact ? 24 : 14,
              child: SizedBox(
                width: compact ? 48 : 24,
                height: compact ? 48 : 24,
                child: Center(child: dot),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
