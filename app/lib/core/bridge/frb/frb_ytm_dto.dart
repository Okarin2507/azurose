part of 'frb_bridge.dart';

YtmAuthState _ytmAuthFromSnapshotDto(rust_snapshot.YtmAuthStateDto dto) =>
    YtmAuthState(
      signedIn: dto.signedIn,
      accountName: dto.accountName,
      needsReauth: dto.needsReauth,
      authImporting: dto.authImporting,
      authEpoch: dto.authEpoch,
    );

YtmAuthState? _ytmAuthFromEvent(rust_ytm_event.YtmEvent? event) {
  if (event?.kind != rust_ytm_event.YtmEventKind.authUpdated ||
      event?.auth == null) {
    return null;
  }
  final rust_ytm_event.YtmAuthUiState auth = event!.auth!;
  return YtmAuthState(
    signedIn: auth.signedIn,
    accountName: auth.accountName,
    needsReauth: auth.needsReauth,
    authEpoch: auth.authEpoch,
  );
}

YtmVideoInfo _ytmVideoFromDto(rust_ytm_event.YtmVideoState dto) => YtmVideoInfo(
  key: dto.key,
  available: dto.available,
  loading: dto.loading,
  mvAudio: dto.mvAudio,
  shown: dto.shown,
  aspect: dto.aspect,
);

YtmVideoInfo? _ytmVideoFromEvent(rust_ytm_event.YtmEvent? event) {
  if (event?.kind != rust_ytm_event.YtmEventKind.videoState ||
      event?.video == null) {
    return null;
  }
  return _ytmVideoFromDto(event!.video!);
}
