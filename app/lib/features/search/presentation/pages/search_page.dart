/// Search (S8, UX_SPEC §2.5): P4 owns the field and its focus; P5 queries the engine.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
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

  @override
  void initState() {
    super.initState();
    // UX_SPEC §2.5: opening the destination focuses the field. `SearchBar` exposes no
    // `autofocus`, so the focus node is focused after the first frame.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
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
    // A shortcut while Search is already open bumps the counter instead of rebuilding the route.
    ref.listen<int>(searchFocusProvider, (int? previous, int next) {
      if (next != previous) {
        _focusNode.requestFocus();
      }
    });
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
