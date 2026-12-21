#!/usr/bin/env python3
"""Makes the bots' tests set the view's score through `Standing`, and the score gap as an `Option` (Free for All with bots, S3).

`MatchView.points` and `MatchView.can_respawn` became `MatchView.standing: Standing`, and the score gap (`MatchSignals::score_gap`,
`ZoneErrand::Carry`'s, `team::assign_trapped`'s) an `Option<f32>`, by hand in the production code. This does the same to the test
code:

  s.view.points = X;           ->  s.view.standing.set_points(X);        (any `..view..` place: `view`, `s.view`, `view_t1`)
  s.view.can_respawn = X;      ->  s.view.standing.set_can_respawn(X);
  score_gap: 2.0, score_gap: gap  ->  score_gap: Some(2.0), score_gap: Some(gap)   (a struct's field set to a number or `gap`)
  s.sig.score_gap = -2.0;      ->  s.sig.score_gap = Some(-2.0);
  assign_trapped(a, t, 0.0,    ->  assign_trapped(a, t, Some(0.0),

A `MatchView` literal's `points: [..]`, an assertion on a gap, and an import are left for a hand: `cargo check` names each.

Run from the repository root of any tip: `python3 srp-026g/scripts/bot-refactor/moves/ffa-s3-standing-in-tests.py`. A branch
still open when this lands takes the merge with its own lines, runs it, and commits that alone. It prints each file it changed
with its count of edits. `bots/tactics.rs`, `bots/tactics/` and `bots/hazards.rs` are never written: their text is part of the
bot maps' keys.
"""

import re
import sys
from pathlib import Path

BOTS = Path("srp-026g/servers/match-server/src/v026g/bots")
FROZEN = re.compile(r"^(tactics\.rs|tactics/.*|hazards\.rs)$")
# A match view by its name: `view`, `s.view`, `self.view`, `view_t1`. Another struct's `points` (the bench's game, a research
# state) is not one.
VIEW = r"\b((?:\w+\.)*view\w*)"
NUMBER = r"-?\d+(?:\.\d+)?"

RULES = [
    (re.compile(VIEW + r"\.points = (.+);$", re.M), lambda m: f"{m[1]}.standing.set_points({m[2]});"),
    (re.compile(VIEW + r"\.can_respawn = (.+);$", re.M), lambda m: f"{m[1]}.standing.set_can_respawn({m[2]});"),
    (re.compile(r"\bscore_gap: (" + NUMBER + r"|gap)\b(?!\))"), lambda m: f"score_gap: Some({m[1]})"),
    (re.compile(r"\.score_gap = (" + NUMBER + r");"), lambda m: f".score_gap = Some({m[1]});"),
    (re.compile(r"\bassign_trapped\((\w+), ([\w_]+), (" + NUMBER + r"),"), lambda m: f"assign_trapped({m[1]}, {m[2]}, Some({m[3]}),"),
]


def rewrite(text: str) -> tuple[str, int]:
    """The text with every rule applied, and how many edits that made."""
    edits = 0
    for pattern, new in RULES:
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
