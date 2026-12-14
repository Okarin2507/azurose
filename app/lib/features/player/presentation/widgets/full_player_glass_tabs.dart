/// The wide full player's translucent glass tab card (WP5.19b).
///
/// Feature-private: the wide and stacked layouts import it directly;
/// it is not part of the player barrel. A shaped `Material` (not a
/// decorated box) so the rows' ink and selected-tile colours paint on
/// it instead of hiding underneath.
library;

import 'package:azurose/features/player/presentation/widgets/full_player_tabs.dart';
import 'package:material_ui/material_ui.dart';

/// The glass card holding the shared "Up next | Lyrics" tabs.
class FullPlayerGlassTabs extends StatelessWidget {
  const FullPlayerGlassTabs({super.key});

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Material(
      color: scheme.surfaceContainerHigh.withValues(alpha: 0.58),
      shape: RoundedRectangleBorder(
        side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.7)),
        borderRadius: BorderRadius.circular(14),
      ),
      clipBehavior: Clip.antiAlias,
      child: const FullPlayerTabs(),
    );
  }
}
