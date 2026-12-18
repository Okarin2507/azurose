# YTM

**Purpose.** YouTube Music destination (WP10.2c, D-30/D-31): Home, Explore, Search, the
signed-in Library, album/playlist/artist details, sign-in (Android WebView + cookie
import) and strict local-library isolation.

**Routes.** `/ytm`; `/ytm/collection/:browseId?kind=album|playlist&title=…`;
`/ytm/artist/:browseId?name=…`. A disabled `/ytm*` shows the off card with a link to
Settings → Online sources.

**Commands sent.** `ytmHome`, `ytmExplore`, `ytmLibrary`, `ytmSearch`,
`ytmAlbumDetail`, `ytmPlaylistDetail`, `ytmArtistDetail`, `ytmDetectBrowsers`,
`ytmImportCookiesBrowser`, `ytmImportCookiesFile`, `ytmImportCookiesHeader`,
`ytmSignOut`, `ytmDismissReauthNotice`, `ytmSetLikeStatus`, `ytmOpenInBrowser`,
`ytmPlayTracks`, `ytmPlayNext`, `ytmAddToQueue`, `ytmStartRadio` — never local
library/playlist mutations. Banner dismissal saves `ytmConnectBannerDismissed`.

**Events read.** `Ytm::AuthUpdated`, `Ytm::AuthImporting` (projection `ytmAuth`,
`authEpoch` refresh) and playback current key for the playing row.

**Selectors.** `ytmFeedControllerProvider` (feed/library/search),
`ytmDetailControllerProvider` (details, actions, liked ids),
`ytmAuthControllerProvider` (sign-in dialog/banners), `ytmEnabledProvider` and the
projection's `ytmAuth`/`ytmCompiled`/current track.

**Structure.** `application/` holds the pure state, feed/detail/auth controllers;
`presentation/pages`, `sections`, `widgets` hold the screens and dumb widgets.
