/// First-load placeholder for the playlists list (WP5.19a): skeleton rows in
/// place of a blank flash while the collections snapshot arrives.
library;

import 'package:azurose_ui/widgets/skeleton_box.dart';
import 'package:material_ui/material_ui.dart';

/// Five skeleton playlist rows.
class PlaylistsLoadingSkeleton extends StatelessWidget {
  const PlaylistsLoadingSkeleton({super.key});

  @override
  Widget build(BuildContext context) => SkeletonPulseScope(
    child: ListView(
      padding: const EdgeInsets.all(16),
      children: const <Widget>[
        SkeletonBox(height: 56),
        SizedBox(height: 12),
        SkeletonBox(height: 56),
        SizedBox(height: 12),
        SkeletonBox(height: 56),
        SizedBox(height: 12),
        SkeletonBox(height: 56),
        SizedBox(height: 12),
        SkeletonBox(height: 56),
      ],
    ),
  );
}
