# World Pack Schema — Version 1

A world pack is a directory of five human-editable JSON files. It is the
interchange format for generated worlds, community databases, and save files.
Packs are decoupled from the simulation engine: JSON uses stable string slugs,
while SQLite and `sim-core` use dense numeric ids assigned at import time.

```
world-pack/
├── manifest.json
├── nations.json
├── leagues.json
├── clubs.json
└── players.json
```

Schema version **1** is the only version this build reads. An unsupported
`schema_version` is a validation error, not a silent best-effort import.

## Slug rules

Every `id` and every cross-file reference is a slug:

- 1–120 characters.
- Lowercase ASCII letters, digits, and single hyphens.
- Cannot start or end with `-` and cannot contain `--`.
- Unique within its own file.

Exports generate slugs from names (and nation codes for nations), assigning a
deterministic `-2`, `-3`, … suffix when two entities would otherwise collide.
Import maps slugs to numeric ids in file-array order.

## Numeric bounds and JSON types

All integers are JSON numbers. The importer validates ranges before converting
to the narrower Rust/SQLite types, so an out-of-range value is reported as a
structured validation error rather than a parse failure.

Objects reject unknown fields. A misspelled key is a JSON parse error for that
file, reported alongside any other file's errors.

| Field family | Range |
| --- | --- |
| Visible attributes | `1..=20` |
| `current_ability`, `potential` | `1..=200` |
| `consistency`, `injury_proneness` | `1..=20` |
| Nation/league/club `reputation` | `1..=20` |
| `morale`, `form` | `1..=20` |
| `fitness` | `0..=100` |
| `age` | `14..=50` |
| `squad_number` | `1..=99`, unique within a club |
| League `tier` | `1..=255` |
| Promotion/relegation spots | `0..=20` |
| `wage`, `wage_budget`, stadium `capacity` | `1..=u32::MAX` |
| Club `balance` | `>= 0` |

Colors are strings in `#RRGGBB` form. Both uppercase and lowercase hex digits
are accepted; exports use uppercase.

Dates are `YYYY-MM-DD` calendar dates and must be real dates (leap years
included).

## manifest.json

```json
{
  "schema_version": 1,
  "pack_id": "openfootie-world",
  "name": "OpenFootie World",
  "author": "OpenFootie",
  "start_date": "2025-08-09",
  "currency": "GBP",
  "description": "A procedurally generated universe.",
  "seed": 15729022,
  "season_start_year": 2025
}
```

| Field | Type | Required | Default / notes |
| --- | --- | --- | --- |
| `schema_version` | integer | yes | Must be `1`. |
| `pack_id` | slug | yes | Identifier for this pack, not an entity id. |
| `name` | string | yes | World name; must not be blank. |
| `author` | string | no | Defaults to `"Unknown"`. Must not be blank if supplied. |
| `start_date` | date | yes | First matchday. Fixtures run weekly from this date. |
| `currency` | string | no | Defaults to `"GBP"`. 1–16 characters. |
| `description` | string | no | Defaults to `""`. At most 4000 characters. |
| `seed` | integer | no | Defaults to `0`. Stored as `World.seed`. |
| `season_start_year` | integer | no | Defaults to the year in `start_date`. If supplied, it must match that year and be `1..=9999`. |

`start_date` is the first matchday, not the career start date. Export uses the
earliest fixture date in the current season, or 9 August of
`season_start_year` when no fixtures remain.

## nations.json

```json
[
  {
    "id": "alb",
    "name": "Albion",
    "code": "ALB",
    "reputation": 18
  }
]
```

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `id` | slug | yes | Unique within `nations.json`. |
| `name` | string | yes | Must not be blank. |
| `code` | string | yes | Must not be blank, at most 8 characters, unique within the file. |
| `reputation` | integer | yes | `1..=20`. |

## leagues.json

```json
[
  {
    "id": "albion-premier-division",
    "nation_id": "alb",
    "name": "Albion Premier Division",
    "tier": 1,
    "reputation": 18,
    "promotion_spots": 0,
    "relegation_spots": 3,
    "promotion_league_id": null,
    "relegation_league_id": "albion-first-division"
  }
]
```

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `id` | slug | yes | Unique within `leagues.json`. |
| `nation_id` | slug | yes | Must exist in `nations.json`. |
| `name` | string | yes | Must not be blank. |
| `tier` | integer | yes | `1..=255`; `1` is the top flight. |
| `reputation` | integer | yes | `1..=20`. |
| `promotion_spots` | integer | yes | `0..=20`. |
| `relegation_spots` | integer | yes | `0..=20`. |
| `promotion_league_id` | slug or `null` | no | Defaults to `null`. Must reference a league in this file and cannot be self-referential. |
| `relegation_league_id` | slug or `null` | no | Defaults to `null`. Same rules. |

A nation may have at most one league per tier. Every league needs an even number
of at least two clubs so a double round-robin can be generated.

The simulation currently uses `promotion_spots` and `relegation_spots` for its
league rules. The two link fields are optional pack metadata for pyramids that
want to describe explicit links between divisions. Export infers them from the
spot counts and adjacent tiers when the database has no stored links, and
preserves explicit `null` values from an imported pack.

## clubs.json

```json
[
  {
    "id": "ashford-united",
    "league_id": "albion-premier-division",
    "nation_id": "alb",
    "name": "Ashford United",
    "short_name": "ASH",
    "reputation": 17,
    "balance": 72500000,
    "wage_budget": 580000,
    "stadium": {
      "name": "Ashford Park",
      "capacity": 32400
    },
    "colors": {
      "primary": "#123456",
      "secondary": "#FEDCBA"
    },
    "badge_shape": "heater",
    "badge_pattern": "vertical_stripes",
    "badge_motif": "monogram",
    "home_kit_pattern": "stripes",
    "away_primary_color": "#FACC15",
    "away_secondary_color": "#111827",
    "away_kit_pattern": "contrast_sleeves",
    "badge_established": 1898,
    "badge_text": "UNITED"
  }
]
```

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `id` | slug | yes | Unique within `clubs.json`. |
| `league_id` | slug | yes | Must exist in `leagues.json`. |
| `nation_id` | slug | yes | Must exist in `nations.json` and match the league's nation. |
| `name` | string | yes | Must not be blank. |
| `short_name` | string | yes | Must not be blank; used by dense tables. |
| `reputation` | integer | yes | `1..=20`. |
| `balance` | integer | yes | `>= 0`, whole currency units. |
| `wage_budget` | integer | yes | `> 0`, weekly, whole currency units. |
| `stadium.name` | string | yes | Must not be blank. |
| `stadium.capacity` | integer | yes | `> 0`. |
| `colors.primary` | string | yes | `#RRGGBB`. |
| `colors.secondary` | string | yes | `#RRGGBB`. |
| `badge_shape` | string | no | `heater`, `modern_crest`, `roundel`, `pointed`, `classic_shield`. Missing values are seeded deterministically from the club id and colours. |
| `badge_pattern` | string | no | `solid`, `halves`, `vertical_stripes`, `sash`, `quarters`, `chevron`. |
| `badge_motif` | string | no | `monogram`, `star`, `crown`, `ball`, `laurel`, `lion`, `eagle`, `stag`, `anchor`, `oak`, `none`. |
| `home_kit_pattern` | string | no | `solid`, `stripes`, `hoops`, `sash`, `halves`, `contrast_sleeves`. |
| `away_primary_color` | string | no | `#RRGGBB`. Seeded with strong contrast against the home kit when omitted. |
| `away_secondary_color` | string | no | `#RRGGBB`. Seeded with strong contrast against the away primary when omitted. |
| `away_kit_pattern` | string | no | Same values as `home_kit_pattern`. |
| `badge_established` | integer | no | `1800..=2100`. Established year printed on the badge. Seeded deterministically when omitted. |
| `badge_text` | string | no | 1–20 characters. Short inscription such as `UNITED` or `F.C.`. Seeded from the club name when omitted. |

All visual identity fields are optional so existing v1 packs keep importing.
When they are omitted together, the importer derives them deterministically
from the club's numeric id and home colours, including a high-contrast away
kit. Exports always write complete visual identity values.

Every club must have at least 16 players in `players.json`, including at least
one goalkeeper. See [Squad minimum and autofill](#squad-minimum-and-autofill).

## players.json

```json
[
  {
    "id": "joe-bloggs",
    "club_id": "ashford-united",
    "nation_id": "alb",
    "name": "Joe Bloggs",
    "age": 24,
    "position": "striker",
    "squad_number": 9,
    "attributes": {
      "finishing": 16,
      "passing": 11,
      "dribbling": 14,
      "tackling": 5,
      "marking": 4,
      "crossing": 9,
      "goalkeeping": 2,
      "decisions": 13,
      "vision": 11,
      "composure": 15,
      "work_rate": 12,
      "leadership": 9,
      "pace": 15,
      "stamina": 13,
      "strength": 12
    },
    "hidden": {
      "current_ability": 132,
      "potential": 152,
      "consistency": 14,
      "injury_proneness": 7
    },
    "morale": 14,
    "form": 11,
    "fitness": 96,
    "wage": 8400,
    "contract_expires": "2028-06-30",
    "archetype": "poacher"
  }
]
```

| Field | Type | Required | Default / notes |
| --- | --- | --- | --- |
| `id` | slug | yes | Unique within `players.json`. |
| `club_id` | slug or `null` | no | `null` or omitted means free agent. Otherwise must exist in `clubs.json`. |
| `nation_id` | slug | yes | Must exist in `nations.json`. This is the player's nationality. |
| `name` | string | yes | Must not be blank. |
| `age` | integer | yes | `14..=50`. |
| `position` | string | yes | See [Positions](#positions). |
| `squad_number` | integer or `null` | no | `1..=99`; unique within a club. Free agents may omit it. |
| `attributes` | object | yes | All 15 visible attributes, each `1..=20`. |
| `hidden` | object or `null` | no | Missing fields are derived. See [Hidden defaults](#hidden-defaults). |
| `morale` | integer | no | Defaults to `10`. `1..=20`. |
| `form` | integer | no | Defaults to `10`. `1..=20`. |
| `fitness` | integer | no | Defaults to `100`. `0..=100`. |
| `wage` | integer | no | Defaults to `max(500, current_ability * 100)`. Must be `> 0` if supplied. Weekly, whole currency units. |
| `contract_expires` | date | no | Defaults to `30 June` of `season_start_year + 1`. |
| `archetype` | string | no | Defaults to `"squad_player"`. See [Archetypes](#archetypes). |

`potential` must always be at least `current_ability`, whether the values are
supplied or derived.

### Visible attributes

The `attributes` object must contain all fifteen fields:

| Technical | Mental | Physical |
| --- | --- | --- |
| `finishing` | `decisions` | `pace` |
| `passing` | `vision` | `stamina` |
| `dribbling` | `composure` | `strength` |
| `tackling` | `work_rate` | |
| `marking` | `leadership` | |
| `crossing` | | |
| `goalkeeping` | | |

### Positions

Canonical values exported by the tool:

| Value | Meaning |
| --- | --- |
| `goalkeeper` | GK |
| `centre_back` | DC |
| `left_back` | DL |
| `right_back` | DR |
| `defensive_midfielder` | DM |
| `centre_midfielder` | MC |
| `attacking_midfielder` | AM |
| `left_wing` | AML |
| `right_wing` | AMR |
| `striker` | ST |

The short CM codes (`GK`, `DC`, `DL`, `DR`, `DM`, `MC`, `AM`, `AML`, `AMR`,
`ST`) are also accepted on import, case-insensitively. Exports always use the
canonical snake_case value.

### Archetypes

`wonderkid`, `cult_hero`, `poacher`, `free_agent_bargain`, `academy_graduate`,
`star`, `squad_player`.

Archetypes are story tags. The match engine does not branch on them.

### Hidden defaults

If the `hidden` object or any of its fields are missing, each field is derived
deterministically:

- `current_ability` = the position-weighted 1–200 attribute score
  (`Attributes::position_ability`).
- `potential` = `current_ability + growth`, capped at 200, where growth is:

  | Age | Growth |
  | --- | --- |
  | 17 and under | 60 |
  | 18–19 | 50 |
  | 20–21 | 40 |
  | 22–23 | 30 |
  | 24–25 | 20 |
  | 26–27 | 12 |
  | 28–29 | 6 |
  | 30–31 | 2 |
  | 32 and over | 0 |

- `consistency` = `(decisions + composure) / 2`, clamped to `1..=20`.
- `injury_proneness` = `10 + (age - 24) / 4 - (stamina - 10) / 3`, clamped to
  `1..=20`, using integer division.

The same pack always produces the same values. No randomness is involved.

## Squad minimum and autofill

Every club in every pack league must have:

- at least 16 players whose `club_id` points at it;
- at least one player whose position is `goalkeeper`.

By default (`ImportOptions { allow_autofill: false }`), short squads are
validation errors. With `allow_autofill: true`, the importer appends
deterministic youth players until both rules pass:

- ids are `<club-id>-youth-1`, `<club-id>-youth-2`, …;
- positions fill the missing goalkeeper first, then a balanced outfield spread;
- ages are 16–18;
- visible attributes and hidden values are derived from a stable hash of the
  player id;
- squad numbers are the lowest unused numbers in `1..=99`;
- wages and contracts use the normal omitted-field defaults.

Autofill never removes or rewrites existing players.

## Validation

The validator collects **all** problems before returning. `PackValidationError`
contains a list of `PackValidationIssue` values, each with:

- `file` — one of `manifest.json`, `nations.json`, `leagues.json`,
  `clubs.json`, `players.json`;
- `entity_id` — the offending slug, when the issue belongs to an entity;
- `field` — the JSON field, when applicable;
- `message` — a human-readable description.

Checks include:

- schema version, required strings, date formats, slug syntax;
- duplicate ids within each file, duplicate nation codes, and duplicate
  `(nation_id, tier)` league pairs;
- every foreign key: `nation_id`, `league_id`, promotion/relegation links,
  player `nation_id`, and non-null player `club_id`;
- club/league/nation consistency;
- all numeric ranges above, hex colors, and enum strings;
- unique squad numbers within a club;
- `potential >= current_ability`;
- each league's club count is even and at least two;
- squad minimums unless `allow_autofill` is enabled.

Parse and file-I/O errors are also returned in the same structured report, one
issue per file.

## Import behaviour

`import_world_pack(pack_dir, db_path, options)`:

1. Reads and parses all five files.
2. Validates the complete graph.
3. Applies youth autofill when allowed and needed.
4. Assigns numeric ids in JSON array order, starting at 1 for each entity kind.
5. Generates a complete double round-robin fixture list for every league.
   Matchday 1 starts on `start_date`; each following matchday is seven days
   later. Fixture ids are assigned sequentially in league order.
6. Creates a fresh SQLite database at `db_path`, replacing any existing file
   and its `-wal`/`-shm` companions.
7. Writes every world row, the manifest metadata, the league links, and the
   fixtures in **one transaction**.

Free agents are players with `club_id: null`; they are imported normally and are
not assigned to a club.

Package metadata (`pack_id`, `author`, `currency`, `description`, `start_date`)
and explicit league links are stored so a later export reproduces the same
pack. They do not change simulation behaviour.

## Export behaviour

`export_world_pack(db_path, out_dir)`:

- Uses the first `worlds` row in the database. If the database has no stored
  world (the normal desktop layout stores careers in `game_saves`), it exports
  the latest career save's world.
- Writes the five files to `out_dir`, creating it when missing.
- Emits entities in ascending numeric-id order and assigns slugs deterministically.
- Includes all persisted nation, league, club, and player fields.
- Omits fixtures, match results, league tables, player season stats, injuries,
  inbox messages, and other career/runtime state. Fixtures are regenerated on
  import.

Because the format is lossless for static world definition, exporting an
imported pack again produces identical files, provided no career state was
changed in between.

## CLI and IPC

Generate a world and export the five-file pack:

```sh
cargo run -p db --bin cli-worldgen -- --seed 42 --out world.db --pack world-pack
```

Tauri commands (generated bindings in `ui/src/bindings.ts`):

- `inspectWorldPack({ packDir, allowAutofill })` → `WorldPackPreviewView`
- `newGameFromWorldPack({ packDir, managerName, managerNationality?, clubId, allowAutofill, editorEnabled })` → `GameView`
- `exportCurrentWorldPack({ outDir })` → `WorldPackExportView`

`inspectWorldPack` validates a pack and returns every structured issue plus the
club selector without changing the running career. `newGameFromWorldPack`
imports the pack into an isolated scratch database, lifts its world into a fresh
career, and removes the scratch database. `exportCurrentWorldPack` writes the
active in-memory world to the five-file pack directory.
