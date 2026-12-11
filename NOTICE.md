# Notice

Azurose
Copyright (c) 2026 Okarin2507

Licensed under the EUPL, version 1.2 only (the "Licence"). You may not use this work except in
compliance with the Licence. You may obtain a copy of the Licence in the [`LICENSE`](LICENSE) file or at
<https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12>.

Unless required by applicable law or agreed to in writing, software distributed under the Licence is
distributed on an "AS IS" basis, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
implied. See the Licence for the specific language governing permissions and limitations under the
Licence.

SPDX-License-Identifier: EUPL-1.2

---

## Third-party code

### Kopuz (EUPL-1.2)

The YouTube signature / `n` deciphering helpers in `rust/azurose-core/src/ytm/decipher.rs` are
ported from Kopuz (<https://github.com/Kopuz-org/kopuz>), `daemon/server/src/ytmusic/decipher/`,
Copyright (c) the Kopuz contributors, licensed under the EUPL-1.2.

### yt-dlp `ejs` solver (The Unlicense)

`rust/azurose-core/src/ytm/solver/lib.min.js` and `core.min.js` are vendored unmodified from
yt-dlp's `yt_dlp_ejs` package (<https://github.com/yt-dlp/ejs>), dedicated to the public domain
under The Unlicense. `lib.min.js` bundles:

- **meriyah** (<https://github.com/meriyah/meriyah>), ISC License
- **astring** (<https://github.com/davidbonnet/astring>), MIT License

See `rust/azurose-core/src/ytm/solver/NOTICE`.
