#!/usr/bin/env python3
"""Makes the bots' tests say a `Side` where they said a team byte (Free for All with bots, S1).

The production code had its `team: u8` made a `side: Side` by hand (`Bot`, `PlaceView`, `Cloud` and the like), and a container's a
`Team`. This does the same to the test code (the test files, and the `#[cfg(test)]` modules inside production files), and only there:

  a.team, of such a struct         ->  a.side
  usize::from(a.team & 1) ..       ->  two_teams::index(a.side)
  the team where text is written   ->  a.side.byte()
  a literal 0 or 1 for a side      ->  Side::FIRST, Side::SECOND (for a container's team: Team::First, Team::Second)
  a byte `t`, or a list `ts`       ->  Side::of_byte(t), Side::of_bytes(&ts)

Run from the repository root of any tip, in the dev shell: `python3 srp-026g/scripts/bot-refactor/moves/ffa-s1-sides-in-tests.py`.
A branch still open when this lands takes the merge with its own lines, runs it, and commits that alone.

It changes only what `cargo check` refuses, at the bytes the compiler gives, round after round until neither the tests' build
nor the one with the client's features asks for anything more. An error in production code, or one no rule here is for (two
values of unlike meaning, a test helper that should take a side itself), is left and printed: that is for a hand.
`bots/tactics.rs`, `bots/tactics/` and `bots/hazards.rs` are never written: their text is part of the bot maps' keys.
Exit 0 when every build is clean, 1 when errors are left, 2 when a place is not as expected.
"""

import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import cfg_boundary  # noqa: E402

WORKSPACE = Path("srp-026g")
BOTS = Path("servers/match-server/src/v026g/bots")
FROZEN = re.compile(rf"^{BOTS.as_posix()}/(tactics\.rs|tactics/.*|hazards\.rs)$")
# CARGO: another cargo to run, such as a wrapper that takes a machine's compile lock for each call.
CHECK = [os.environ.get("CARGO", "cargo"), "check", "-p", "match-server", "--lib", "--bins", "--tests", "--keep-going", "--message-format=json"]
BUILDS = [["--features", "client-test,jump-test"], []]

FIELD, NEW_FIELD = "team", "side"
SIDE = "crate::v026g::bots::side"
# What a rule writes, and where a file imports it from.
NAMES = {"Side": f"{SIDE}::Side", "Team": f"{SIDE}::Team", "two_teams": f"{SIDE}::two_teams"}

NO_FIELD = re.compile(
    rf"^(?:no field `{FIELD}` on type `(?P<access>.+)`"
    rf"|attempted to take value of method `{FIELD}` on type `(?P<method>.+)`"
    rf"|(?:struct|variant) `(?P<literal>.+)` has no field named `{FIELD}`"
    rf"|(?:struct|variant) `(?P<pattern>.+)` does not have a field named `{FIELD}`)"
)
MISMATCH = re.compile(r"^expected `(?P<want>[^`]+)`, found `?(?P<found>[^`]+)`?")
LITERALS = {"Side": {"0": "Side::FIRST", "1": "Side::SECOND"}, "Team": {"0": "Team::First", "1": "Team::Second"}}
BYTES = {"u8", "integer", "&u8"}
# The macros whose arguments are written out.
WRITES = {"format", "print", "println", "eprint", "eprintln", "write", "writeln", "json", "panic"}
OPEN, CLOSE = b"([{", b")]}"
TEXTS = re.compile(rb"""r(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|//[^\n]*""", re.S)


class Unexpected(Exception):
    """A place that is not as the script expects it."""


def chain_start(data: bytes, end: int) -> int:
    """Where the operand that ends at `end` begins: `self.bodies[at(x)].me` of `== self.bodies[at(x)].me`, a leading `*` or `&` with it."""
    at = end
    while at:
        c = data[at - 1 : at]
        if c in (b")", b"]"):
            depth = 0
            while at:
                at -= 1
                depth += (data[at] in CLOSE) - (data[at] in OPEN)
                if not depth:
                    break
        elif re.match(rb"[\w.?:]", c):
            at -= 1
        elif c.isspace() and data[at:at + 1] == b"." and re.search(rb"[\w)\]?]\s+$", data[:at]):
            at = len(data[:at].rstrip())  # a chain broken before its dot
        else:
            break
    while data[at - 1 : at] in (b"*", b"&") and not re.search(rb"[\w)\]]\s*$", data[: at - 1]):
        at -= 1
    return at


def written(data: bytes, start: int, end: int) -> bool:
    """Whether the operand at `start..end` is itself an argument, or a value in one, of a macro that writes it out."""
    if not re.match(rb"\s*[,)\]}]", data[end:]) or not re.search(rb"[,(\[:=]\s*$", data[:start]):
        return False
    data = TEXTS.sub(lambda text: b" " * len(text[0]), data[:start])
    depth, at = 0, start
    while at:
        at -= 1
        if data[at] in CLOSE:
            depth += 1
        elif data[at] in OPEN:
            if depth:
                depth -= 1
                continue
            head = re.search(rb"(\w+)(!?)\s*$", data[:at])
            if head and head[2]:
                return head[1].decode() in WRITES
            if head and data[at : at + 1] != b"{":
                return False  # another call's argument
        elif data[at : at + 1] == b";":
            return False
    return False


def access(data: bytes, start: int, end: int) -> tuple:
    """The edit of `x.team` at `start..end` (the name alone): the index idioms, what is written out, or the name."""
    owner = chain_start(data, start)
    x = data[owner:start].decode() + NEW_FIELD
    before, after = data[:owner], data[end:]
    for head, tail in [
        (rb"usize::from\($", rb"\s*&\s*1\)"),
        (rb"usize::from\($", rb"\.min\(1\)\)"),
        (rb"usize::from\($", rb"\)\.min\(1\)"),
        (rb"usize::from\($", rb"\)"),
        (rb"\($", rb"\s*&\s*1\) as usize\b"),
        (rb"$", rb" as usize\b"),
    ]:
        h, t = re.search(head, before), re.match(tail, after)
        if h and t:
            return h.start(), end + t.end(), f"two_teams::index({x})"
    return start, end, f"{NEW_FIELD}.byte()" if written(data, owner, end) else NEW_FIELD


def value(data: bytes, start: int, end: int, want: str, found: str) -> tuple | None:
    """The edit of a value of another type than `want`, or None."""
    text = data[start:end].decode()
    if want in LITERALS and found in BYTES:
        literal = re.fullmatch(r"([01])(?:_?u8)?", text)
        if literal:
            # The compiler stops at a list's first.
            ones = next((m for m in re.finditer(rb"\[[01](?:, [01])+\]", data[: end + 200]) if m.start() < start < m.end()), None)
            if ones:
                return ones.start(), ones.end(), re.sub(r"[01]", lambda one: LITERALS[want][one[0]], ones[0].decode())
            return start, end, LITERALS[want][literal[1]]
        if want == "Side":
            byte = text.removesuffix(" & 1") if found != "&u8" else f"*{text}"
            return start, end, f"Side::of_byte({byte})"
    if want == "&[Side]" and re.fullmatch(r"&(?:\[(?:u8|\{integer\})(?:; [^\]]+)?\]|(?:\w+::)*Vec<u8>)", found):
        return start, end, f"&Side::of_bytes({text})"
    if want in ("u8", "usize") and found in ("Side", "&Side"):
        if want == "u8" and re.fullmatch(r"[\w.\[\]():?]+", text):
            return start, end, f"{text}.byte()"
    return None


def edit(message: dict, data_of) -> tuple | None:
    """What an error asks for: (file, start, end, the new text), or None when no rule is for it."""
    span = next((s for s in message.get("spans", []) if s.get("is_primary")), None)
    if message.get("level") != "error" or span is None:
        return None
    file, start, end = span["file_name"], span["byte_start"], span["byte_end"]
    data, code = data_of(file), (message.get("code") or {}).get("code")
    text = data[start:end].decode()
    field = NO_FIELD.match(message["message"])
    if field:
        if text != FIELD:
            raise Unexpected(f"{file}:{span['line_start']}: `{text}` where the compiler says `{FIELD}`")
        if field["literal"] or field["pattern"]:
            literal = re.match(rb"\s*:\s*([01])(?=\s*[,}])", data[end:])
            if literal:
                return file, start, end + literal.end(), f"{NEW_FIELD}: {LITERALS['Side'][literal[1].decode()]}"
            return file, start, end, NEW_FIELD if re.match(rb"\s*:(?!:)", data[end:]) else f"{NEW_FIELD}: {FIELD}"
        return file, *access(data, start, end)
    mismatch = MISMATCH.match(span.get("label") or "")
    if code == "E0308" and mismatch:
        found = value(data, start, end, mismatch["want"], mismatch["found"])
        return found and (file, *found)
    if code == "E0277" and re.match(r"can't compare `(?:u8|\{integer\})` with `(?:\w+::)*Side`", message["message"]) and text in ("==", "!="):
        # The other way round: the byte is on the left of the operator.
        till = len(data[:start].rstrip())
        since = chain_start(data, till)
        found = value(data, since, till, "Side", "u8")
        return found and (file, *found)
    if code in ("E0425", "E0433", "E0412") and text in NAMES:
        found = imported(data, message, text)
        return found and (file, *found)
    return None


def imported(data: bytes, message: dict, name: str) -> tuple | None:
    """The import of `name` for the module that the compiler says lacks it: after its `super::` ones, by name among its `crate::` ones."""
    spans = [s for c in message.get("children", []) for s in c.get("spans", [])]
    # The compiler names four types of that name at most, ours often not among them; its place is right for each.
    at = next((s["byte_start"] for s in spans if (s.get("suggested_replacement") or "").lstrip().startswith("use ")), None)
    if at is None:
        return None
    indent = re.search(rb"[ \t]*$", data[:at])[0].decode()
    line = at - len(indent.encode())
    uses = [(line + m.start(1), m[1].decode()) for m in own_uses(data[line:], indent)]
    for where, text in uses:
        same = re.fullmatch(rf"{indent}use {SIDE}::(?:(\w+)|\{{([^}}]*)\}});\n", text)
        if same:
            names = sorted({name, *re.findall(r"\w+", same[1] or same[2])}, key=lambda n: (n[0].islower(), n))
            return where, where + len(text.encode()), f"{indent}use {SIDE}::{{{', '.join(names)}}};\n"
    new = f"{indent}use {NAMES[name]};\n"
    after = [where + len(text.encode()) for where, text in uses if path_of(text).startswith(("super::", "self::")) or path_of(text) < path_of(new) and path_of(text).startswith("crate::")]
    where = max(after, default=uses[-1][0] + len(uses[-1][1].encode()) if uses else line)
    return where, where, new if uses else new + "\n"


def own_uses(data: bytes, indent: str):
    """A module's `use` statements at the start of `data`, blank lines and gated ones between them passed over."""
    at, one = 0, re.compile(rb"(?:\s*\n|%s#\[cfg[^\n]*\n%s[^\n]*\n)*(%s(?:pub(?:\([a-z ]+\))? )?use [^;]*;\n)" % ((indent.encode(),) * 3))
    while m := one.match(data, at):
        yield m
        at = m.end()


def path_of(use: str) -> str:
    return re.sub(r"^\s*(?:pub\S* )?use ", "", use)


class Tests:
    """Which lines are test code: a rule never writes another."""

    def __init__(self):
        self.lines = {}

    def has(self, path: Path, line: int) -> bool:
        if path not in self.lines:
            tree = cfg_boundary.Tree("WORKTREE", ".")
            self.lines[path] = {n: ctx for _, ctx, n in tree.lines(path.as_posix())}
        return self.lines[path].get(line, "TM") in ("TM", "T")


def resolve(build: list) -> bool:
    """Checks one build and edits what it refuses, until no rule is for what is left. True when that is nothing."""
    name = " ".join(build) or "no features"
    while True:
        out = subprocess.run(CHECK + build, cwd=WORKSPACE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        records = [json.loads(line) for line in out.stdout.splitlines() if line.startswith("{")]
        errors = [r["message"] for r in records if r.get("reason") == "compiler-message" and r["message"].get("level") == "error"]
        if out.returncode and not errors:
            raise Unexpected(f"{name}: cargo check failed, and not for the code")
        texts, tests, edits, left = {}, Tests(), defaultdict(dict), []
        for m in errors:
            got = edit(m, lambda file: texts.setdefault(file, (WORKSPACE / file).read_bytes()))
            span = next((s for s in m.get("spans", []) if s.get("is_primary")), None)
            if got is None or not tests.has(WORKSPACE / got[0], span["line_start"]):
                left.append(m)
                continue
            file, start, end, new = got
            if FROZEN.match(file):
                raise Unexpected(f"{file}: says a team where a side is due, and its text is part of the bot maps' keys")
            edits[file][start, end] = new
        for file, at in sorted(edits.items()):
            data, below = texts[file], len(texts[file]) + 1
            for (start, end), new in sorted(at.items(), reverse=True):
                if end <= below:  # one inside another waits for the next round
                    data, below = data[:start] + new.encode() + data[end:], start
            (WORKSPACE / file).write_bytes(data)
        print(f"{name}: {sum(map(len, edits.values()))} edits in {len(edits)} files", flush=True)
        if not edits:
            for m in left:
                print(m.get("rendered") or m["message"], file=sys.stderr)
            print(f"{name}: {len(left)} errors left", flush=True)
            return out.returncode == 0


def main() -> int:
    if not (WORKSPACE / BOTS).is_dir():
        raise Unexpected("run it from the repository root")
    return 0 if all([resolve(build) for build in BUILDS]) else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Unexpected as e:
        print(e, file=sys.stderr)
        sys.exit(2)
