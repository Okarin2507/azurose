/// The leading cell of a [TrackRow]: number, cover or playing equalizer.
///
/// Package-internal helper; the row is the public widget.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

class TrackRowLeading extends StatelessWidget {
  const TrackRowLeading({
    required this.number,
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    required this.playingSemanticLabel,
    required this.isPlaying,
    required this.playingColor,
    super.key,
  });

  final int? number;
  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;
  final String? playingSemanticLabel;
  final bool isPlaying;
  final Color playingColor;

  @override
  Widget build(BuildContext context) {
    if (isPlaying) {
      return Icon(
        AzuroseIcons.equalizer,
        fill: 1,
        color: playingColor,
        semanticLabel: playingSemanticLabel,
      );
    }
    if (coverPath != null) {
      return CoverImage(
        path: coverPath,
        letter: coverLetter,
        semanticLabel: coverSemanticLabel,
        decodeExtent: 40,
      );
    }
    if (number != null) {
      return Center(
        child: Text(
          '${number!}',
          textAlign: TextAlign.end,
          style: Theme.of(context).textTheme.labelMedium,
        ),
      );
    }
    return const Icon(AzuroseIcons.musicNote);
  }
}
