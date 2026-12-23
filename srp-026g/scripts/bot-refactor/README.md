# bot-refactor

Gates for refactors of the bot code (`srp-026g/servers/match-server/src/v026g/bots/`): changes that must
leave every bot decision as it was. A behaviour change (a fix, a new mode) has its own A/B bench gate
(`../bot-bench/`), not this one.

- `gate.sh`: the per-PR gate, run from the repository root in the dev shell:
  `nix develop ./srp-026g --command bash srp-026g/scripts/bot-refactor/gate.sh`
  1. `cfg_boundary.py` on the working tree against the merge-base with `BASE` (the branch the PR goes into; default the
     newest `origin/refactor/bots-*`);
  1b. `tools/checks/bot_map_keys.sh` with a `mapdata-srchash` built here: `crates/mapdata/built-keys.tsv` must still match
     the tree's digests (SRC_GRID, SRC_SIGHT, and SRC_TACTICS, a text digest of `bots/tactics.rs`, `bots/tactics/` without
     its tests, and `hazards.rs`), so a move that changes one re-records it in the same PR (#3576 moved `tactics.rs`'s tests and
     did not); `SKIP_KEYS=1` skips it;
  2. clippy `--release --no-deps` of the match-server lib and bins **without** `cfg(test)` (the decision digests prove
     only the test build, so the server's own build is checked on its own), and a check of the lib's tests with the
     test-only features (`client-test`, `jump-test`);
  3. clippy of the lib's tests, the release test binary, and the unit tests of `TESTS` (default `v026g::bots::`),
     failing when a filter ran 0 tests (`TEST_THREADS`, default 4, after the same memory wait as the builds);
  4. the test names (`tests.txt`, `ignored.txt`); with `SAME_TESTS=1` they must equal the base run's (a pure move).
  `BASE_RUN=<the base's own gate run>`: a clippy finding or a failing test the base had too does not fail the PR (the
  dev shell's toolchain may not be the one the base was kept clean with); a clippy failure its findings do not explain
  (a crate that did not build, a killed compiler) always fails. `SRP_COMPILE_LOCK` and `SRP_MIN_AVAIL_MB` make every
  cargo call wait for a shared compile lock and free memory.
- `ratchet.py`: refuses a branch that grows a file of `bots/` over 3,000 production lines, a production function over 300
  lines of code, or a function that is a list of stages now past its own limit (`tools/check bot-ratchet`; on a PR into
  another branch than main `tools/check --base origin/<branch> bot-ratchet`). A growth that belongs there is said in a commit
  message of the branch, `Ratchet-exception: <file> <function> +<lines>: <why>`; a squash that drops the message drops the
  exception. `bots/ARCHITECTURE.md`, "The ratchet", says what to do when it refuses.
- `cfg_boundary.py`: refuses a diff that adds, removes or moves a line across a `#[cfg(test)]` /
  `#[cfg(not(test))]` boundary, a `bench!(..)` hook's included (its header says how a line's context is found). `--allow-gated` reports without
  failing, for the step whose job is to move the bench hooks.
- `clippy_diff.py`: clippy's findings by message and file, and the ones beyond the base run's (`BASE_RUN`): the gate's
  dev shell may run another clippy than the one a tree was kept clean with, and a refactor must add none.
- `RECORD=1` makes the base's own run, which records its findings and failing tests for `BASE_RUN`.
- `test_counts.py`: passed/failed counts of a libtest log; a filter that matched nothing reports 0 passed and
  exits 0, so gates read the count.
- `move_tests.py`: moves a bot file's inline `#[cfg(test)]` modules out to `<stem>/<module>.rs`, and `--check` shows
  a move is one (string literals byte-equal, the rest equal up to whitespace width).
- `explicit_imports.py`: replaces a bot file's `use super::*;` with the names it uses from there, found by `cargo check`
  (its header says how test modules and child files get theirs).
- `glob_imports.py`: replaces a module file's `use <child>::*;` (`bots/mod.rs`'s `commander`, `drive`, `search`) with
  one `use <child>::<name>;` line per name used anywhere under it, the names only test code uses under `#[cfg(test)]`.
- `move_items.py`: moves named column-0 items (a type with its `impl` blocks, or a `fn`) with their doc comments and
  attributes, verbatim, from one bot file to the end of another; imports and paths are the next commit's.
- `split_fields.py` with `field-maps/*.tsv`: renames the accesses of fields that moved into a sub-state (below).
- `test_*.py`: unit tests (`tools/check bot-refactor`).

## Moves

A pure-move PR (tests out to a sibling file, a file split by seam, explicit imports) is one commit that only
moves, separate from any edit, so `git log --follow` and `git blame -C -C` keep the history. It ships its
**move script** in the PR body or as `moves/<pr>.sh`: a script that, run from the repository root on any tip,
makes the same move (`git mv`, and for a split the line ranges by their first and last lines' text, not by
line numbers). A branch still open when the move lands runs the script on its own tip, commits that, and then
merges: git follows whole-file renames, but not a file split into several. The gate's `SAME_TESTS=1` check shows
the test names did not change.

`moves/ffa-p0-side-renames.py` renames the names that said "side" (`Bot::side` and `BotFacts::side` are `map_side`,
`know::units::Side` is `UnitOwner`, `death_log::Side` is `Party`), driven by `cargo check`; its header says how, and how a branch
from before it uses it.

`moves/ffa-s1-sides-in-tests.py` makes test code say a `Side` where it said a team byte, driven by `cargo check` in the same way:
the production code's `team: u8` became a `side: Side` by hand, and a branch from before that runs this for its own tests after
the merge.

`moves/ffa-s2a-side-states-in-tests.py` makes test code reach a side's state through `SideStates` (`bots.teams[0]` is
`bots.sides.of(Side::FIRST)`, a team's commander clock `clock.next`, `TeamTunings` `CrewTunings`), by its text alone; what it
cannot tell (an index of a number of its own, a state changed through a method, an import) `cargo check` names for a hand.

`moves/ffa-s3-standing-in-tests.py` makes test code set the view's score through `Standing` (`s.view.points = X` is
`s.view.standing.set_points(X)`, the same for `can_respawn`) and give the score gap as an `Option` (`score_gap: Some(2.0)`), by
its text alone; a `MatchView` literal's `points`, an assertion on a gap and an import `cargo check` names for a hand.

`moves/ffa-m1a-mode-nested.py` nests the bots' `Mode` by the match's shape (`Mode::Batteries` is
`Mode::Teams(TeamMode::Batteries)`) with its imports, by its text alone: nothing is left for a hand. A branch from before it runs it
on its own lines after the merge.

## A branch from before the sub-states

The fields of `Bot`, `Motor`, `Reflex` and `TeamKnowledge` are in sub-states now: `bot.route` is `bot.routing.route`.
`field-maps/<bot|motor|reflex|know>.tsv` say which field is where. A branch written before that takes main and lets the script
rename its own lines:

1. Merge main (or rebase). In a conflict where main only renamed, keep the branch's lines with their old names.
2. Give a new field of the branch its place by hand: in a sub-state, not in the struct (`bots/ARCHITECTURE.md`, "Add a `Bot`
   field"). Add it to a copy of the map if the branch's code reads it by its old place.
3. Check and rename, from the repository root in the dev shell, until the script ends with exit 0:

   ```bash
   (cd srp-026g && cargo check -p match-server --tests --message-format=json) > plain.json
   (cd srp-026g && cargo check -p match-server --tests --features client-test,jump-test --message-format=json) > features.json
   cd srp-026g/scripts/bot-refactor
   for s in Bot:bot Motor:motor Reflex:reflex TeamKnowledge:know; do
     python3 split_fields.py --struct "${s%:*}" --map "field-maps/${s#*:}.tsv" --root ../.. --apply ../../../plain.json ../../../features.json
   done
   ```

   One check is good for all four: each struct's edits are at other places, but they move the bytes of a file, so a file with
   two structs' fields is left alone (exit 2, `PLACE`) until the next check.
4. Edit what it prints as `HAND` (a struct literal, a pattern), and the fields that the head of `field-maps/bot.tsv`
   names as gone. Commit the script's output by itself.

A commit of nothing but such renames goes into `.git-blame-ignore-revs` at the repository root, so that `git blame` looks through it
(`git config blame.ignoreRevsFile .git-blame-ignore-revs`; GitHub does so by itself).
