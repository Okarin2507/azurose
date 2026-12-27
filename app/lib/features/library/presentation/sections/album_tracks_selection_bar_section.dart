/// The album detail selection bar (UX_SPEC §4.3); delegates to [TrackSelectionBarSection].
library;

import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/presentation/sections/track_selection_bar_section.dart';
import 'package:flutter/widgets.dart';

/// Selection bar for the currently selected shown album tracks.
class AlbumTracksSelectionBarSection extends StatelessWidget {
  const AlbumTracksSelectionBarSection({
    required this.state,
    required this.selection,
    required this.onClear,
    super.key,
  });

  final AlbumTracksState state;
  final LibrarySelection selection;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) => TrackSelectionBarSection(
    tracks: state.tracks,
    selection: selection,
    onClear: onClear,
  );
}
