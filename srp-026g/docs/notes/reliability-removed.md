# Reliability removed

The "Надежность" (Reliability) modification changed nothing but an item's wear
(`degrade_per_match`, `_per_use`, `_per_death`), and items wear nothing since #35. It stopped
rolling on 2026-10-23; the owner, 2026-12-04: "just remove it completely from the game".

- **Which:** 1200..1204 on gear (type 32) and 2090..2094 on weapons (type 10), name
  `st_modify_reliability`, the lobby's property 123 (`st_multiplicative_reliability_modifier`),
  which nothing else shows.
- **The data:** `scripts/content-edit/no-reliability-1.json` takes the ten rows out of
  `modifications.options` and property 123 out of `ui_properties` (after `three-grades-1.json`,
  before `modifications.tsv`, which has no reliability row). Type 32 is out of every gear mask
  (`armor.tsv`'s `mods`), type 10 out of every weapon mask (`weapon-stats.tsv`'s `mods`, the
  weapons' masks as a column since this change). The lobby's `BonusOrder.tsv` lost its row 123.
  The localization keys stay: the text build keeps every source key.
- **The check:** srp's start and `srp-check-game-data` refuse data with a row of type 10 or 32 (or
  of those ids) or an item whose mask takes one (`survarium::v026g::retired_rolls::REMOVED_KINDS`,
  `check`). The test archive is laid so too (`game_data::with_removed_kinds`).
- **Owned ones** (the owner, 2026-12-04: "replace with something, doesn't matter what ... make sure
  we don't duplicate bonuses"): at each account load each becomes the lowest grade of a kind the
  item rolls and holds none of (by its other own modifications and its defaults), the kind drawn
  by an Rng seeded with the item's id, so every load draws the same and the item keeps its rank
  (the lobby's gold: three own modifications). An item with no such kind left loses it
  (`session::v026g::items_rules::replace_retired_rolls`). The one changed last follows it; a
  waiting reroll offer of an item that held or was offered one is drawn again for the modification
  it replaces (paid for already), or ends when nothing can be offered. A kept results screen's
  items lose theirs when it is restored (`rewards::replace_retired_rolls`, which also gives a
  removed grade its kept row). The start's check of what the data lacks (`known::Lacking`) passes
  the ids the load replaces, in accounts and kept reports.
- **Dry run:** `cargo run --release -p session --example retired-rolls -- <srp.db>
  <server-game-data.db>` (on a copy; then the start's whole load of it).
- **Not changed:** what a match computes (wear is not simulated), so no `simulation_changes.tsv` row.
