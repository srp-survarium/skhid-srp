#!/usr/bin/env bash
# The gate of a bot refactor PR (a change that must leave every bot decision as it was):
#   1. the cfg-boundary rule (cfg_boundary.py) on the working tree against BASE's merge-base: no line added to,
#      removed from or moved across a #[cfg(test)] / #[cfg(not(test))] boundary;
#   1b. the bot maps' keys (tools/checks/bot_map_keys.sh, with a mapdata-srchash built here): the record
#      (crates/mapdata/built-keys.tsv) still matches the tree's source digests, so a move inside mapdata or
#      bots/tactics.rs, tactics/ or hazards.rs that changes a digest re-records it in the same PR;
#   2. the server's own build: clippy --release of the match-server lib and bins WITHOUT cfg(test) (the decision
#      digests prove only the test build), and a check of the lib's tests with the test-only features
#      (client-test, jump-test) that no other step compiles;
#   3. the test build: clippy --release of the lib's tests, the release test binary, its unit tests (a filter that
#      ran 0 tests fails: a wrong name runs nothing and exits 0);
#   4. the test names (tests.txt, and the ignored ones in ignored.txt); SAME_TESTS=1 requires them identical to the
#      base run's (a pure move).
# Clippy runs with --no-deps (a finding in another crate must not stop the build before match-server is checked).
#
# Run from the repository root of the tree to check, inside the srp-026g dev shell
# (`nix develop ./srp-026g --command bash srp-026g/scripts/bot-refactor/gate.sh`).
#   BASE=<rev>        the branch the PR goes into (default: the refactor branch, origin/refactor/bots-*, newest)
#   BASE_RUN=<dir>    the base's own gate run (its OUT): its clippy findings and its failing tests do not fail this
#                     run (the dev shell's toolchain may not be the one the base was kept clean with)
#   RECORD=1          the base's own run: its clippy findings and failing tests are recorded for BASE_RUN, not failed
#                     (errors clippy's findings do not explain still fail)
#   SAME_TESTS=1      with BASE_RUN: the test names and ignored names must equal the base run's
#   TESTS="f1 f2 .."  unit test filters to run (default: v026g::bots::), each must run >= 1 test
#   TEST_THREADS=<n>  the unit tests' threads (default 4), run after the same memory wait as the builds
#   OUT=<dir>         where logs and lists go (default: srp-026g/target/bot-refactor-gate)
#   SRP_COMPILE_LOCK=<file>  every cargo call runs under flock on it (a machine with one compile slot)
#   SRP_MIN_AVAIL_MB=<n>     and starts only with that much memory available
#   ALLOW_GATED=1     the bench-hook step: report cfg-boundary breaches without failing
#   SKIP_BOUNDARY=1   skip step 1 (a tree that is not a git checkout)
#   SKIP_KEYS=1       skip step 1b (a tree that is only part of the repository)
# Exit 0 only when every step passed; the last line is the verdict.
set -euo pipefail

ROOT=$(pwd)
[ -f srp-026g/Cargo.toml ] || { echo "gate: run from the repository root" >&2; exit 2; }
OUT=${OUT:-$ROOT/srp-026g/target/bot-refactor-gate}
mkdir -p "$OUT"
TESTS=${TESTS:-v026g::bots::}
HERE=$(cd "$(dirname "$0")" && pwd)
BASE_RUN=${BASE_RUN:-}

# Waits until SRP_MIN_AVAIL_MB is available (MemAvailable, checked twice 30 s apart), when it is set.
wait_memory() {
  [ -n "${SRP_MIN_AVAIL_MB:-}" ] || return 0
  avail() { awk '/^MemAvailable:/ {print int($2 / 1024)}' /proc/meminfo; }
  while :; do
    if [ "$(avail)" -ge "$SRP_MIN_AVAIL_MB" ]; then sleep 30; [ "$(avail)" -ge "$SRP_MIN_AVAIL_MB" ] && return 0; fi
    sleep 20
  done
}

# One cargo call, under the machine's compile lock when there is one, and only once enough memory is free
# (SRP_MIN_AVAIL_MB, MemAvailable, checked twice 30 s apart). Returns cargo's exit code; 99 when the lock fails.
cargo_locked() {
  local rc=0
  if [ -n "${SRP_COMPILE_LOCK:-}" ]; then
    exec 7>>"$SRP_COMPILE_LOCK" || return 99
    flock 7 || return 99
  fi
  wait_memory
  cargo "$@" 7>&- || rc=$?
  if [ -n "${SRP_COMPILE_LOCK:-}" ]; then
    exec 7>&-
  fi
  return $rc
}

step() { echo "== $* ($(date -u +%T))"; }
fail() { echo "gate FAILED: $*"; exit 1; }

if [ "${SKIP_BOUNDARY:-0}" != 1 ]; then
  step "1 cfg boundary"
  if [ -z "${BASE:-}" ]; then
    # A refactor PR goes into the refactor branch: the newest origin/refactor/bots-<date>.
    BASE=$(git for-each-ref --sort=-refname --format='%(refname:short)' 'refs/remotes/origin/refactor/bots-*' | head -1)
    [ -n "$BASE" ] || fail "no origin/refactor/bots-* branch: set BASE"
  fi
  args=(--head WORKTREE --base "$BASE")
  [ "${ALLOW_GATED:-0}" = 1 ] && args+=(--allow-gated)
  python3 "$HERE/cfg_boundary.py" "${args[@]}" > "$OUT/cfg-boundary.txt" || { tail -40 "$OUT/cfg-boundary.txt"; fail "cfg boundary"; }
  tail -1 "$OUT/cfg-boundary.txt"
fi

if [ "${SKIP_KEYS:-0}" != 1 ]; then
  step "1b bot maps' keys"
  rc=0
  cargo_locked build --release --manifest-path "$ROOT/srp-026g/Cargo.toml" -p mapdata-srchash --message-format=json \
    > "$OUT/srchash-build.json" 2> "$OUT/srchash-build.log" || rc=$?
  [ "$rc" = 0 ] || { tail -20 "$OUT/srchash-build.log"; fail "mapdata-srchash build (log $OUT/srchash-build.log)"; }
  SRCHASH=$(grep '"executable":"' "$OUT/srchash-build.json" | grep '"name":"mapdata-srchash"' \
    | sed -E 's/.*"executable":"([^"]+)".*/\1/' | tail -1)
  [ -x "$SRCHASH" ] || fail "no mapdata-srchash binary in $OUT/srchash-build.json"
  BOT_MAP_KEYS_ROOT=$ROOT SRP_SRCHASH_BIN=$SRCHASH bash "$ROOT/tools/checks/bot_map_keys.sh" > "$OUT/bot-map-keys.txt" 2>&1 \
    || { cat "$OUT/bot-map-keys.txt"; fail "bot map keys: re-record (tools/checks/bot_map_keys.sh --record) or bump an *_ALGO"; }
  tail -1 "$OUT/bot-map-keys.txt"
fi

# One clippy run; a finding fails the gate unless the base's run had it too, and a failure clippy's findings do not
# explain (a crate that did not build, a killed compiler, a tool error) always fails (clippy_diff.py).
clippy_step() {
  local name=$1 label=$2 rc=0; shift 2
  cargo_locked clippy --no-deps "$@" > "$OUT/$name.log" 2>&1 || rc=$?
  [ "$rc" = 99 ] && fail "$label: the compile lock"
  local args=("$OUT/$name.log")
  if [ "${RECORD:-0}" = 1 ]; then
    args+=(--base "$OUT/$name.log")
  elif [ -n "$BASE_RUN" ]; then
    args+=(--base "$BASE_RUN/$name.log")
  fi
  [ "$rc" != 0 ] && args+=(--failed --crate match-server)
  if python3 "$HERE/clippy_diff.py" "${args[@]}" > "$OUT/$name.findings"; then
    if [ "$rc" = 0 ]; then echo "  $label: clean"; else echo "  $label: $(tail -1 "$OUT/$name.findings") (all in the base's run)"; fi
    return 0
  fi
  grep -E "^(NEW  |ERROR)" "$OUT/$name.findings" | head -20 || true
  grep -E -A5 "^error\[E" "$OUT/$name.log" | head -20 || true
  fail "$label: $(tail -1 "$OUT/$name.findings") (log $OUT/$name.log)"
}

cd "$ROOT/srp-026g"
step "2a non-test build: clippy --release of the match-server lib and bins"
clippy_step clippy-lib "non-test clippy" --release -p match-server --lib --bins -- -D warnings

step "2b the test-only features: check --release of the lib's tests with client-test and jump-test"
rc=0
cargo_locked check --release -p match-server --lib --tests --features client-test,jump-test > "$OUT/check-features.log" 2>&1 || rc=$?
[ "$rc" = 0 ] || { grep -E -A5 "^error" "$OUT/check-features.log" | head -30 || true; fail "the features' check (log $OUT/check-features.log)"; }
echo "  features: built"

step "3a test build: clippy --release of the lib's tests"
clippy_step clippy-tests "test clippy" --release -p match-server --lib --tests -- -D warnings

step "3b test binary"
cargo_locked test --release -p match-server --lib --no-run --message-format=json > "$OUT/build.json" 2> "$OUT/build.log" \
  || { tail -20 "$OUT/build.log"; fail "test build"; }
BIN=$(grep '"executable":"' "$OUT/build.json" | grep '"name":"match_server"' | grep '"test":true' \
  | sed -E 's/.*"executable":"([^"]+)".*/\1/' | tail -1)
[ -x "$BIN" ] || fail "no test binary in $OUT/build.json"
echo "binary $BIN"

step "4 test names"
(cd servers/match-server && "$BIN" --list --format=terse 2>/dev/null) | sed -n 's/: test$//p' | LC_ALL=C sort > "$OUT/tests.txt"
(cd servers/match-server && "$BIN" --list --ignored --format=terse 2>/dev/null) | sed -n 's/: test$//p' | LC_ALL=C sort > "$OUT/ignored.txt"
echo "  $(wc -l < "$OUT/tests.txt") tests, $(wc -l < "$OUT/ignored.txt") of them ignored"
[ -s "$OUT/tests.txt" ] || fail "the binary lists no tests"
if [ "${SAME_TESTS:-0}" = 1 ]; then
  [ -n "$BASE_RUN" ] || fail "SAME_TESTS=1 needs BASE_RUN"
  for list in tests ignored; do
    diff "$BASE_RUN/$list.txt" "$OUT/$list.txt" > "$OUT/$list.diff" || { head -20 "$OUT/$list.diff"; fail "the $list names differ from the base run's"; }
  done
  echo "  test and ignored names identical to the base run's"
fi

step "3c unit tests"
total=0
: > "$OUT/failed.txt"
for filter in $TESTS; do
  log="$OUT/test-$(echo "$filter" | tr -c 'A-Za-z0-9_\n' '_').log"
  rc=0
  wait_memory
  (cd servers/match-server && "$BIN" "$filter" --test-threads="${TEST_THREADS:-4}" > "$log" 2>&1) || rc=$?
  read -r passed failed < <(python3 "$HERE/test_counts.py" "$log")
  sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$log" >> "$OUT/failed.txt"
  echo "  $filter: $passed passed, $failed failed (rc $rc)"
  [ "$passed" != 0 ] || fail "$filter ran 0 tests (a wrong name runs nothing and exits 0)"
  if [ "$rc" != 0 ] && [ "$failed" = 0 ]; then
    tail -5 "$log"; fail "$filter: the test binary failed with no failed test (log $log)"
  fi
  total=$((total + passed))
done
LC_ALL=C sort -o "$OUT/failed.txt" "$OUT/failed.txt"
if [ -s "$OUT/failed.txt" ] && [ "${RECORD:-0}" = 1 ]; then
  echo "  failing (recorded for the runs against this base): $(tr '\n' ' ' < "$OUT/failed.txt")"
elif [ -s "$OUT/failed.txt" ]; then
  if [ -n "$BASE_RUN" ] && [ -f "$BASE_RUN/failed.txt" ]; then
    new=$(LC_ALL=C comm -23 "$OUT/failed.txt" "$BASE_RUN/failed.txt")
  else
    new=$(cat "$OUT/failed.txt")
  fi
  if [ -n "$new" ]; then
    echo "$new" | head -20
    fail "tests failed that the base run passed"
  fi
  echo "  failing, as in the base run: $(tr '\n' ' ' < "$OUT/failed.txt")"
fi
echo "gate PASSED: cfg boundary, bot map keys, non-test clippy, features, test clippy, $total unit tests"
