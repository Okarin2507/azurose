/// Search (S8, UX_SPEC §2.5): the destination and (on compact/touch) its
/// field. On medium/wide desktop windows the field lives in the title bar
/// (§2.5) and this page renders only the results body — no duplicate
/// `SearchBar`, and no focus steal (review WP5.1 I4).
library;

import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/search/presentation/layouts/search_layout.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The global search destination.
class SearchPage extends ConsumerWidget {
  const SearchPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final bool titleBarOwnsField =
        MediaQuery.sizeOf(context).width >= 600 &&
        ref.watch(capabilitiesProvider).isDesktop;
    return SearchLayout(showField: !titleBarOwnsField);
  }
}
