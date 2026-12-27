/// Shared frame for YouTube Music artist and collection detail pages:
/// manages request lifecycle, `authEpoch` reload, back navigation, disabled /
/// loading / error states, and action failure snackbars.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_disabled_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_track_row.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Runs a YTM action future and shows a localised error snackbar on failure.
Future<void> handleYtmAction(
  BuildContext context,
  Future<YtmErrorKind?> Function() action, {
  required bool Function() isMounted,
}) async {
  final YtmErrorKind? failure = await action();
  if (!isMounted() || failure == null || !context.mounted) {
    return;
  }
  final AppLocalizations l10n = AppLocalizations.of(context);
  final String message = switch (failure) {
    YtmErrorKind.notSignedIn ||
    YtmErrorKind.authExpired ||
    YtmErrorKind.offline ||
    YtmErrorKind.disabled => ytmErrorTitle(l10n, failure),
    _ => l10n.ytmActionFailed,
  };
  ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
}

/// Builds a [YtmTrackRow] wired to [detail] with standard failure snackbars.
Widget buildYtmDetailTrackRow({
  required BuildContext context,
  required YtmDetailController detail,
  required List<YtmTrack> tracks,
  required int index,
  required String sourceTitle,
  required bool signedIn,
  required Set<String> likedIds,
  required String? playingKey,
  required bool Function() isMounted,
}) {
  final YtmTrack track = tracks[index];
  void run(Future<YtmErrorKind?> Function() action) =>
      unawaited(handleYtmAction(context, action, isMounted: isMounted));
  return YtmTrackRow(
    track: track,
    signedIn: signedIn,
    isLiked: likedIds.contains(track.videoId),
    isPlaying: playingKey == track.key,
    onPlay: () => run(
      () => detail.playTracks(
        tracks,
        startIndex: index,
        sourceTitle: sourceTitle,
      ),
    ),
    onPlayNext: () => run(() => detail.playNext(track)),
    onAddToQueue: () => run(() => detail.addToQueue(track)),
    onStartRadio: () => run(() => detail.startRadio(track)),
    onToggleLike: () => run(() => detail.toggleLike(track)),
    onOpenInBrowser: () => run(() => detail.openInBrowser(track)),
  );
}

/// Shared detail scaffold handling request latch, auth-epoch reloads, and
/// disabled/loading/error chrome.
class YtmDetailScaffold<T> extends ConsumerStatefulWidget {
  const YtmDetailScaffold({
    required this.requestKey,
    required this.title,
    required this.remote,
    required this.onRequest,
    required this.onRetry,
    required this.builder,
    super.key,
  });

  /// Changing this key resets the load latch and triggers a fresh [onRequest].
  final Object requestKey;
  final String title;
  final YtmRemote<T>? remote;
  final Future<void> Function(YtmDetailController detail) onRequest;
  final Future<void> Function(YtmDetailController detail) onRetry;
  final Widget Function(
    BuildContext context,
    AppLocalizations l10n,
    YtmDetailController detail,
    T value,
    String? playingKey,
    bool signedIn,
    Set<String> likedIds,
    bool Function() isMounted,
  )
  builder;

  @override
  ConsumerState<YtmDetailScaffold<T>> createState() =>
      _YtmDetailScaffoldState<T>();
}

class _YtmDetailScaffoldState<T> extends ConsumerState<YtmDetailScaffold<T>> {
  bool _requested = false;

  YtmDetailController get _detail =>
      ref.read(ytmDetailControllerProvider.notifier);

  @override
  void initState() {
    super.initState();
    _request();
  }

  @override
  void didUpdateWidget(covariant YtmDetailScaffold<T> oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.requestKey != widget.requestKey) {
      _requested = false;
      _request();
    }
  }

  void _request() {
    if (_requested || !ref.read(ytmEnabledProvider)) {
      return;
    }
    _requested = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(widget.onRequest(_detail));
      }
    });
  }

  void _back() {
    if (context.canPop()) {
      context.pop();
    } else {
      context.go(YtmRoutes.ytm);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<int>(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.authEpoch),
      (int? previous, int next) {
        if (previous != null && previous != next) {
          _requested = false;
          _request();
        }
      },
    );
    final bool enabled = ref.watch(ytmEnabledProvider);
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final bool signedIn = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.signedIn),
    );
    final Set<String> likedIds = ref.watch(
      ytmDetailControllerProvider.select((YtmDetailState s) => s.likedVideoIds),
    );
    if (enabled && !_requested) {
      _requested = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          unawaited(widget.onRequest(_detail));
        }
      });
    }
    final YtmRemote<T>? remote = widget.remote;
    final T? value = remote?.value;
    final Widget body;
    if (!enabled) {
      body = YtmDisabledState(
        onOpenSettings: () => context.go(SettingsRoutes.group('online')),
      );
    } else if (value == null) {
      body = remote?.error != null
          ? YtmErrorView(
              kind: remote!.error!,
              onRetry: () => unawaited(widget.onRetry(_detail)),
              onSignIn: () => unawaited(showYtmSignInDialog(context)),
              onOpenSettings: () => context.go(SettingsRoutes.group('online')),
            )
          : const Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                AzuroseLinearProgress(),
                SizedBox(height: 24),
                ExcludeSemantics(child: Center(child: AzuroseCircularProgress())),
              ],
            );
    } else {
      body = widget.builder(
        context,
        l10n,
        _detail,
        value,
        playingKey,
        signedIn,
        likedIds,
        () => mounted,
      );
    }
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navYtMusic),
          onPressed: _back,
        ),
        title: Text(widget.title, maxLines: 1, overflow: TextOverflow.ellipsis),
      ),
      body: body,
    );
  }
}
