/// Search (S8, UX_SPEC §2.5): the destination and (on compact/touch) its
/// field; P5 queries the engine. On medium/wide desktop windows the field
/// lives in the title bar (§2.5) and this page renders only the results
/// body — no duplicate `SearchBar`, and no focus steal (review WP5.1 I4).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The global search destination.
class SearchPage extends ConsumerStatefulWidget {
  const SearchPage({super.key});

  @override
  ConsumerState<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends ConsumerState<SearchPage> {
  final FocusNode _focusNode = FocusNode(debugLabel: 'search');
  final TextEditingController _controller = TextEditingController();

  /// Whether the title bar owns the search field at the current size
  /// (medium/wide desktop, §2.5). Read after the first frame so the
  /// inherited MediaQuery is available.
  bool _titleBarOwnsField() =>
      MediaQuery.sizeOf(context).width >= 600 &&
      ref.read(capabilitiesProvider).isDesktop;

  @override
  void initState() {
    super.initState();
    // UX_SPEC §2.5: opening the destination focuses the field — the page's
    // own field on compact/touch; on wide desktop the title-bar field keeps
    // focus and this page must not steal it (review WP5.1 I4).
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && !_titleBarOwnsField()) {
        _focusNode.requestFocus();
      }
    });
  }

  @override
  void dispose() {
    _focusNode.dispose();
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // A shortcut while Search is already open bumps the counter instead of
    // rebuilding the route. On wide desktop the counter is never bumped
    // (the shortcuts focus the title-bar field, review WP5.1 I4), so this
    // listener only serves compact/touch.
    ref.listen<int>(searchFocusProvider, (int? previous, int next) {
      if (next != previous && !_titleBarOwnsField()) {
        _focusNode.requestFocus();
      }
    });
    if (_titleBarOwnsField()) {
      // §2.5: the field stays in the title bar; results fill the content.
      return const PlaceholderBody();
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.all(16),
          child: SearchBar(
            controller: _controller,
            focusNode: _focusNode,
            hintText: l10n.searchHint,
            onSubmitted: (_) {},
          ),
        ),
        const Expanded(child: PlaceholderBody()),
      ],
    );
  }
}
