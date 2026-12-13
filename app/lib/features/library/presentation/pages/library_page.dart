/// Library (S2, UX_SPEC §3.1): the destination that owns albums, artists and tracks.
library;

import 'package:azurose/features/library/presentation/layouts/library_layout.dart';
import 'package:flutter/widgets.dart';

/// The Library destination.
class LibraryPage extends StatelessWidget {
  const LibraryPage({super.key});

  @override
  Widget build(BuildContext context) => const LibraryLayout();
}
