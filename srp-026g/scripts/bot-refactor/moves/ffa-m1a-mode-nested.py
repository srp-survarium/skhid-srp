#!/usr/bin/env python3
"""Nests the bots' `Mode` by the match's shape (Free for All with bots, M1a): `Mode::Batteries` is `Mode::Teams(TeamMode::Batteries)`.

By its text alone, in `v026g/`:

  Mode::Batteries                  ->  Mode::Teams(TeamMode::Batteries)        (the four modes, in code and in docs)
  super::view::Mode::Batteries     ->  super::view::Mode::Teams(crate::v026g::bots::objective::TeamMode::Batteries)

`TeamMode` is imported from `objective` in each scope that names one: beside the scope's own import of `Mode`, else after its
`use super::*;`. In `objective.rs` the enum is parted in two, and `Debug` prints the inner name, as the decision notes have it
(they are hashed into the decision digest). Another `Mode` (the grid memo's, the camper test's) has none of the four names.

Run from the repository root of any tip: `python3 srp-026g/scripts/bot-refactor/moves/ffa-m1a-mode-nested.py`. It changes nothing in a
tree that is nested already but what names a mode the old way, so a branch still open when this lands takes the merge with its own
lines, runs it, and commits that alone. It prints each file it changed with its count of edits. `bots/tactics.rs`, `bots/tactics/` and
`bots/hazards.rs` are never written: their text is part of the bot maps' keys.
"""

import re
import sys
from pathlib import Path

SOURCES = Path("srp-026g/servers/match-server/src/v026g")
FROZEN = re.compile(r"^bots/(tactics\.rs|tactics/.*|hazards\.rs)$")
MODES = r"(Batteries|TimedBatteries|TeamDeathmatch|Research)\b"

TEAM_MODE = "crate::v026g::bots::objective::TeamMode"
PATHED = re.compile(r"((?:\b\w+::)*\b(?:view|objective)::)Mode::" + MODES)
BARE = re.compile(r"(?<![\w:])Mode::" + MODES)
IMPORT = re.compile(r"^( *)use ((?:\w+::)+)(?:view|objective)::(?:Mode|\{([^{}]*\bMode\b[^{}]*)\});\n", re.M)
GLOB = re.compile(r"^( *)use super::\*;\n", re.M)

OLD_ENUM = """/// The modes the bots play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
"""
NEW_ENUM = """/// The modes the bots play, by the match's shape.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Two teams.
    Teams(TeamMode),
}

/// The inner mode's name alone: the notes that print a mode are hashed into the decision digest.
impl fmt::Debug for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Teams(mode) => fmt::Debug::fmt(mode, f),
        }
    }
}

/// The modes of two teams the bots play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TeamMode {
"""


def scope_end(text: str, start: int, indent: str) -> int:
    """The end of the block a line at `start` with `indent` is in: the next line that closes an outer block (the file's end at
    the top level)."""
    if not indent:
        return len(text)
    closing = re.compile(r"^ {0," + str(len(indent) - 1) + r"}\}", re.M).search(text, start)
    return closing.start() if closing else len(text)


def scopes(text: str, imports: re.Pattern) -> list[tuple[int, int, re.Match]]:
    """Each match of `imports` with the part of the text it is good for, the inner ones first."""
    found = [(m.start(), scope_end(text, m.start(), m[1]), m) for m in imports.finditer(text)]
    return sorted(found, key=lambda scope: scope[1] - scope[0])


def with_team_mode(m: re.Match) -> str:
    """The import `m` of `Mode`, with `TeamMode` beside it from `objective`."""
    indent, path, names = m[1], m[2], m[3]
    of_objective = "objective::" in m[0]
    others = [name.strip() for name in (names or "Mode").split(",") if name.strip()]
    if "TeamMode" in others:
        return m[0]
    if of_objective:
        return f"{indent}use {path}objective::{{{', '.join(sorted([*others, 'TeamMode']))}}};\n"
    others.remove("Mode")
    first = f"{indent}use {path}objective::{{Mode, TeamMode}};\n"
    if not others:
        return first
    listed = others[0] if len(others) == 1 and others[0] != "self" else "{" + ", ".join(others) + "}"
    return f"{first}{indent}use {path}view::{listed};\n"


def add_imports(text: str, uses: list[int]) -> str:
    """`TeamMode` imported in the scope of each use (its place in `text`)."""
    named, globbed = scopes(text, IMPORT), scopes(text, GLOB)
    test_mod = text.find("#[cfg(test)]\nmod tests {")
    change = {}
    for use in uses:
        own = [m for start, end, m in named if start < use < end]
        # The server's own import, at the top of a file with a test module, stays: only the tests name a mode.
        own = [m for m in own if m[1] or test_mod < 0]
        if own:
            change[own[0].start()] = (own[0].end(), with_team_mode(own[0]))
            continue
        above = [m for start, end, m in globbed if start < use < end]
        if above:
            m = above[0]
            line = f"{m[1]}use {TEAM_MODE};\n"
            if line not in text[m.start():scope_end(text, m.start(), m[1])]:
                change[m.start()] = (m.end(), m[0] + line)
    for start in sorted(change, reverse=True):
        end, new = change[start]
        text = text[:start] + new + text[end:]
    return text


def nested_enum(text: str) -> str:
    """`objective.rs` with the enum parted in two, and its own `impl`'s `Self::Batteries` nested."""
    if OLD_ENUM not in text:
        return text
    text = text.replace(OLD_ENUM, NEW_ENUM)
    start = text.index("\nimpl Mode {\n")
    end = text.index("\n}\n", start)
    body = re.sub(r"\bSelf::" + MODES, r"Self::Teams(TeamMode::\1)", text[start:end])
    return text[:start] + body + text[end:]


def rewrite(text: str, objective: bool = False) -> tuple[str, int]:
    """The text with every rule applied, and how many modes that nested."""
    text, pathed = PATHED.subn(lambda m: f"{m[1]}Mode::Teams({TEAM_MODE}::{m[2]})", text)
    text, bare = BARE.subn(r"Mode::Teams(TeamMode::\1)", text)
    if objective:
        return nested_enum(text), pathed + bare
    if bare:
        code = [m.start() for m in re.finditer(r"(?<![\w:])Mode::Teams\(TeamMode::", text)
                if not text[text.rfind("\n", 0, m.start()) + 1:m.start()].lstrip().startswith("//")]
        text = add_imports(text, code)
    return text, pathed + bare


def main() -> int:
    if not SOURCES.is_dir():
        print(f"run from the repository root: no {SOURCES}", file=sys.stderr)
        return 2
    total = 0
    for path in sorted(SOURCES.rglob("*.rs")):
        name = path.relative_to(SOURCES).as_posix()
        if FROZEN.match(name):
            continue
        old = path.read_bytes().decode("utf-8")
        new, edits = rewrite(old, objective=name == "bots/objective.rs")
        if new != old:
            path.write_bytes(new.encode("utf-8"))
            print(f"{path}: {edits}")
            total += edits
    print(f"{total} edits")
    return 0


if __name__ == "__main__":
    sys.exit(main())
