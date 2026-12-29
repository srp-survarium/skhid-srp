#!/usr/bin/env python3
"""Makes the bots' tests reach a side's state through `SideStates` (Free for All with bots, S2a).

`Bots.teams: [TeamState; 2]` became `Bots.sides: SideStates`, the commander's clock fields of a team became `SideState::clock`, and
`TeamTunings` became `CrewTunings`, by hand in the production code. This does the same to the test code:

  bots.teams[0], bots.teams[1]             ->  bots.sides.of(Side::FIRST), bots.sides.of(Side::SECOND)
  bots.teams[usize::from(t)]               ->  bots.sides.of(Side::of_byte(t))
  &mut bots.teams[..], bots.teams[..].x =  ->  bots.sides.of_mut(..)
  .next_commander, .last_commander         ->  .clock.next, .clock.last  (and .commander_deferred -> .clock.deferred)
  TeamTunings, .give_team1(                ->  CrewTunings, .give_second(
  bots.tunings.of(s), bots.tunings.match_wide()  ->  bots.sides.tuning_of(s), bots.sides.match_wide()
  tunings.of(s), a CrewTunings's           ->  tunings.of_side(s)

Only a `Bots` named `bots` or `mixed` is read so (the tallies keep `teams` of their own), and `self.teams` never: production
code has no test lines that say it. An index that is a number of its own
(`bots.teams[team]`, `bots.teams.get(team)`), a call that changes the state through a method, and the imports of `Side` are
left for a hand: `cargo check` names each.

Run from the repository root of any tip: `python3 srp-026g/scripts/bot-refactor/moves/ffa-s2a-side-states-in-tests.py`. A branch
still open when this lands takes the merge with its own lines, runs it, and commits that alone. It prints each file it changed
with its count of edits. `bots/tactics.rs`, `bots/tactics/` and `bots/hazards.rs` are never written: their text is part of the
bot maps' keys.
"""

import re
import sys
from pathlib import Path

BOTS = Path("srp-026g/servers/match-server/src/v026g/bots")
FROZEN = re.compile(r"^(tactics\.rs|tactics/.*|hazards\.rs)$")
# The names the tests give a match's `Bots`: another struct may have a `teams` of its own (the tallies' counts).
OWNER = r"\b(bots|mixed)"
INDEX = {"0": "Side::FIRST", "1": "Side::SECOND"}

RULES = [
    (re.compile(OWNER + r"\.teams\[([01])\]"), lambda m: f"{m[1]}.sides.of({INDEX[m[2]]})"),
    (re.compile(OWNER + r"\.teams\[usize::from\(([^()\[\]]+)\)\]"), lambda m: f"{m[1]}.sides.of(Side::of_byte({m[2]}))"),
    (re.compile(r"\.next_commander\b"), lambda m: ".clock.next"),
    (re.compile(r"\.last_commander\b"), lambda m: ".clock.last"),
    (re.compile(r"\.commander_deferred\b"), lambda m: ".clock.deferred"),
    (re.compile(r"\bTeamTunings\b"), lambda m: "CrewTunings"),
    (re.compile(r"\.give_team1\("), lambda m: ".give_second("),
    (re.compile(r"\.tunings\.of\("), lambda m: ".sides.tuning_of("),
    (re.compile(r"\.tunings\.match_wide\(\)"), lambda m: ".sides.match_wide()"),
    (re.compile(r"(?<![\w.])tunings\.of\((?=Side\b)"), lambda m: "tunings.of_side("),
]
# A state taken to change: the whole of it behind `&mut`, or the field of one assigned to (`=`, not `==`).
MUT_REF = re.compile(r"&mut (\w+\.sides\.)of(\((?:[^()]|\([^()]*\))*\));")
ASSIGNED = re.compile(r"^(\s*\w+\.sides\.)of(\((?:[^()]|\([^()]*\))*\)(?:\.\w+)+\s*[-+]?=(?!=))", re.M)


def rewrite(text: str) -> tuple[str, int]:
    """The text with every rule applied, and how many edits that made."""
    edits = 0
    for pattern, new in RULES:
        text, n = pattern.subn(new, text)
        edits += n
    for pattern, new in [(MUT_REF, r"\1of_mut\2;"), (ASSIGNED, r"\1of_mut\2")]:
        text, n = pattern.subn(new, text)
        edits += n
    return text, edits


def main() -> int:
    if not BOTS.is_dir():
        print(f"run from the repository root: no {BOTS}", file=sys.stderr)
        return 2
    total = 0
    for path in sorted(BOTS.rglob("*.rs")):
        if FROZEN.match(path.relative_to(BOTS).as_posix()):
            continue
        old = path.read_bytes().decode("utf-8")
        new, edits = rewrite(old)
        if edits:
            path.write_bytes(new.encode("utf-8"))
            print(f"{path}: {edits}")
            total += edits
    print(f"{total} edits")
    return 0


if __name__ == "__main__":
    sys.exit(main())
