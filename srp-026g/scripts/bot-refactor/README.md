# bot-refactor

Gates for refactors of the bot code (`srp-026g/servers/match-server/src/v026g/bots/`): changes that must
leave every bot decision as it was. A behaviour change (a fix, a new mode) has its own A/B bench gate
(`../bot-bench/`), not this one.

- `gate.sh`: the per-PR gate, run from the repository root in the dev shell:
  `nix develop ./srp-026g --command bash srp-026g/scripts/bot-refactor/gate.sh`
  1. `cfg_boundary.py` on the working tree against the merge-base with `BASE` (the branch the PR goes into; default the
     newest `origin/refactor/bots-*`);
  1b. `tools/checks/bot_map_keys.sh` with a `mapdata-srchash` built here: `crates/mapdata/built-keys.tsv` must still match
     the tree's digests (SRC_GRID, SRC_SIGHT, and SRC_TACTICS, a text digest of `bots/tactics.rs` and `hazards.rs` whole,
     tests included), so a move that changes one re-records it in the same PR (#3576 moved `tactics.rs`'s tests and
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
- `ratchet.py`: refuses a branch that grows a file of `bots/` over 3,000 production lines, or a function that was split
  into stages, past its size at the merge-base with main and a small allowance (`tools/check bot-ratchet`).
- `cfg_boundary.py`: refuses a diff that adds, removes or moves a line across a `#[cfg(test)]` /
  `#[cfg(not(test))]` boundary (its header says how a line's context is found). `--allow-gated` reports without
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
- `test_*.py`: unit tests (`tools/check bot-refactor`).

## Moves

A pure-move PR (tests out to a sibling file, a file split by seam, explicit imports) is one commit that only
moves, separate from any edit, so `git log --follow` and `git blame -C -C` keep the history. It ships its
**move script** in the PR body or as `moves/<pr>.sh`: a script that, run from the repository root on any tip,
makes the same move (`git mv`, and for a split the line ranges by their first and last lines' text, not by
line numbers). A branch still open when the move lands runs the script on its own tip, commits that, and then
merges: git follows whole-file renames, but not a file split into several. The gate's `SAME_TESTS=1` check shows
the test names did not change.
