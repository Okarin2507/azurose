/// Player's public surface: its routes, entry widgets and lifecycle hook (§3.8 Dart rule 1).
library;

export 'package:azurose/features/player/application/video_texture_controller.dart'
    show videoTextureControllerProvider;
export 'package:azurose/features/player/presentation/pages/full_player_page.dart';
export 'package:azurose/features/player/presentation/widgets/full_player/full_player_layer.dart';
export 'package:azurose/features/player/presentation/widgets/full_player/lyrics_tab.dart';
export 'package:azurose/features/player/presentation/widgets/bar/player_bar.dart';
export 'package:azurose/features/player/presentation/widgets/queue/up_next_tab.dart';

/// Player routes (UX_SPEC §3.1: S11 is a layer on wide windows, a route on compact).
abstract final class PlayerRoutes {
  /// The compact full player.
  static const String fullPlayer = '/player';
}
