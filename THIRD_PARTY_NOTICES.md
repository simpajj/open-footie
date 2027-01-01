# Third-Party Notices

OpenFootie is released under the MIT License (see `LICENSE`). Its dependencies
are distributed under their own licenses. This file summarizes the
non-permissive or notice-bearing licenses found in the Rust and npm dependency
graphs at the time of release. It is not an exhaustive license text bundle;
when distributing binaries, retain the license texts and copyright notices of
all bundled dependencies and regenerate this list from `Cargo.lock` and
`ui/package-lock.json`.

## Rust dependencies

Most crates are dual-licensed under MIT and/or Apache-2.0, or under
BSD-3-Clause, Zlib, ISC, 0BSD, or Unlicense terms. License metadata is available
from each crate in `Cargo.lock`.

### MPL-2.0

The following crates are licensed under the Mozilla Public License 2.0
(file-level weak copyleft). Their source is available from crates.io and the
corresponding upstream repositories; retain the MPL-2.0 notice and make the
covered source available when distributing binaries.

- `cssparser` 0.38.0
- `cssparser-macros` 0.7.1
- `dtoa-short` 0.3.5
- `option-ext` 0.2.0
- `selectors` 0.41.0

### Unicode-3.0

The following crates are licensed under Unicode-3.0, which requires retaining
the copyright and permission notice:

- `icu_collections` 2.4.0
- `icu_locale_core` 2.4.0
- `icu_normalizer` 2.4.0
- `icu_normalizer_data` 2.4.0
- `icu_properties` 2.4.0
- `icu_properties_data` 2.4.0
- `icu_provider` 2.4.0
- `litemap` 0.8.3
- `potential_utf` 0.1.6
- `tinystr` 0.8.5
- `writeable` 0.6.4
- `yoke` 0.8.4
- `yoke-derive` 0.8.4
- `zerofrom` 0.1.8
- `zerofrom-derive` 0.1.8
- `zerotrie` 0.2.5
- `zerovec` 0.11.9
- `zerovec-derive` 0.11.7

`unicode-ident` 1.0.27 is licensed under `(MIT OR Apache-2.0) AND Unicode-3.0`.

## npm dependencies

The UI dependency tree is predominantly MIT, Apache-2.0, ISC, BSD-3-Clause,
and 0BSD. The following packages are licensed under MPL-2.0 (used as build-time
CSS tooling through Lightning CSS and Tailwind):

- `lightningcss` 1.33.0
- `lightningcss-android-arm64` 1.33.0
- `lightningcss-darwin-arm64` 1.33.0
- `lightningcss-darwin-x64` 1.33.0
- `lightningcss-freebsd-x64` 1.33.0
- `lightningcss-linux-arm-gnueabihf` 1.33.0
- `lightningcss-linux-arm64-gnu` 1.33.0
- `lightningcss-linux-arm64-musl` 1.33.0
- `lightningcss-linux-x64-gnu` 1.33.0
- `lightningcss-linux-x64-musl` 1.33.0
- `lightningcss-win32-arm64-msvc` 1.33.0
- `lightningcss-win32-x64-msvc` 1.33.0

## Audio samples

The crowd audio files under `ui/public/sfx/` are **excluded from the project's
MIT license** and remain under their respective licenses. These clips were
trimmed/encoded to MP3 for in-game playback.

- `crowd-goal.mp3` — Author: `D.jones`, Source: `https://freesound.org/people/D.jones/sounds/528799/`, License: CC0 1.0 Universal (`https://creativecommons.org/publicdomain/zero/1.0/`)
- `crowd-ooh.mp3` — Author: `Quistard`, Source: `https://freesound.org/people/Quistard/sounds/237684/`, License: Creative Commons Attribution 3.0 / CC BY 3.0 (`https://creativecommons.org/licenses/by/3.0/`)
- `crowd-cheer.mp3` — Author: `Dan_AudioFile`, Source: `https://freesound.org/people/Dan_AudioFile/sounds/654085/`, License: Creative Commons Attribution 4.0 / CC BY 4.0 (`https://creativecommons.org/licenses/by/4.0/`)

