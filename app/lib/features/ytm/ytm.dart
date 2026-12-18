/// YouTube Music's public surface: its routes and entry widgets only (§3.8).
library;

import 'package:azurose/features/ytm/application/ytm_state.dart'
    show YtmCollectionKind;

export 'package:azurose/features/ytm/application/ytm_state.dart'
    show YtmCollectionKind;
export 'package:azurose/features/ytm/presentation/pages/ytm_artist_detail_page.dart';
export 'package:azurose/features/ytm/presentation/pages/ytm_collection_detail_page.dart';
export 'package:azurose/features/ytm/presentation/pages/ytm_page.dart';
export 'package:azurose/features/ytm/presentation/widgets/ytm_sign_in_dialog.dart'
    show YtmSignInDialog, showYtmSignInDialog;

/// YouTube Music's routes (D-30, WP10.2c).
abstract final class YtmRoutes {
  /// The dedicated YouTube Music destination.
  static const String ytm = '/ytm';

  /// An album or playlist detail page.
  static String collection(
    String browseId, {
    required YtmCollectionKind kind,
    String? title,
  }) {
    final Uri uri = Uri(
      pathSegments: <String>['ytm', 'collection', browseId],
      queryParameters: <String, String>{
        'kind': kind.name,
        if (title != null && title.isNotEmpty) 'title': title,
      },
    );
    return uri.toString();
  }

  /// An artist detail page.
  static String artist(String browseId, {String? name}) {
    final Uri uri = Uri(
      pathSegments: <String>['ytm', 'artist', browseId],
      queryParameters: name == null || name.isEmpty
          ? null
          : <String, String>{'name': name},
    );
    return uri.toString();
  }
}
