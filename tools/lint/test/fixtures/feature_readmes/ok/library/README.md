# Library

**Purpose.** Albums, artists and tracks.

**Routes.** `/library`, `/library/albums/:key`.

**Commands sent.** `playAlbum(key)`.

**Events read.** `Library::Changed`, `Transport::QueueChanged`.

**Selectors.** `projectionProvider`, `albumsProvider`.

**P5 TODO.** Artists and Tracks tabs.
