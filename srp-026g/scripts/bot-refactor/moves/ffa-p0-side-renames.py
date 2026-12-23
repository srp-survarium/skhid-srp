#!/usr/bin/env python3
"""Frees the word "side" in the bots for the coming `Side` type (Free for All with bots, P0). Names only:

  the field `side` of `Bot` and `BotFacts` (the map side)  ->  `map_side`
  the type `know::units::Side` (ours or theirs)            ->  `UnitOwner`
  the type `death_log::Side` (who died, who killed)        ->  `Party`

Run from the repository root of any tip, in the dev shell: `python3 srp-026g/scripts/bot-refactor/moves/ffa-p0-side-renames.py`.
A branch still open when the renames land runs it on its own tip, commits that alone, then merges. After a merge or a rebase
that brought the new definitions it renames what the branch's own lines still call by the old names.

It renames the four definitions by their text, and then only what `cargo check` says no longer resolves, at the bytes the
compiler gives, until the server's build and the tests', with their features and without, have none left. A `side` of
another struct (`tactics::Access`, `Payer`, ..) is not an error, so it is never touched; `Bot { side, .. }` becomes
`Bot { map_side: side, .. }`. The compiler reads no comments, so those that say `Bot::side`, `BotFacts::side`, `bot.side` or
(in the types' own files) `Side::` are renamed by pattern, in comments alone.
No line is broken anew: the tree is not kept in rustfmt's form, so undoing the names gives the old files byte for byte.

`bots/tactics.rs`, `bots/tactics/` and `bots/hazards.rs` are never written: their text is part of the bot maps' keys.
Exit 0 when every build is clean, 1 when errors are left that are not these names', 2 when a definition or a place is not as
expected.
"""

import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

WORKSPACE = Path("srp-026g")
BOTS = Path("servers/match-server/src/v026g/bots")
FROZEN = re.compile(rf"^{BOTS.as_posix()}/(tactics\.rs|tactics/.*|hazards\.rs)$")
# CARGO: another cargo to run, such as a wrapper that takes a machine's compile lock for each call.
CHECK = [os.environ.get("CARGO", "cargo"), "check", "-p", "match-server", "--lib", "--bins", "--tests", "--keep-going", "--message-format=json"]
BUILDS = [["--features", "client-test,jump-test"], []]

FIELD, NEW_FIELD = "side", "map_side"
STRUCTS = {"Bot": BOTS / "mod.rs", "BotFacts": BOTS / "plays/mod.rs"}
TYPE = "Side"
# The type's new name, by the module it is in.
TYPES = {"units": ("UnitOwner", BOTS / "know/units.rs"), "death_log": ("Party", BOTS / "death_log.rs")}

NO_FIELD = re.compile(
    rf"^(?:no field `{FIELD}` on type `(?P<access>.+)`"
    rf"|attempted to take value of method `{FIELD}` on type `(?P<method>.+)`"
    rf"|struct `(?P<literal>.+)` has no field named `{FIELD}`"
    rf"|struct `(?P<pattern>.+)` does not have a field named `{FIELD}`)"
)
# An unresolved type, value, struct literal, import or path.
UNRESOLVED = {"E0412", "E0422", "E0425", "E0432", "E0433", "E0531", "E0532", "E0574"}


class Unexpected(Exception):
    """A place that is not as the script expects it."""


def struct_of(ty: str) -> str:
    """The struct's bare name: `&mut Bot`, `Box<Bot>` and `plays::BotFacts<'_>` are `Bot`, `Bot` and `BotFacts`."""
    ty = re.sub(r"^(?:&(?:'\w+ )?(?:mut )?)+", "", ty.strip())
    inner = re.match(r"^(?:\w+::)*(?:Box|Arc|Rc)<(.*)>$", ty)
    if inner:
        return struct_of(inner[1])
    return re.sub(r"<.*>$", "", ty).split("::")[-1]


def define(root: Path) -> None:
    """Renames the definitions, those a merge has not renamed yet."""
    for name, file in STRUCTS.items():
        rename_once(root / file, rf"(?ms)^((?:pub\S* )?struct {name}\b[^\n]*\{{\n(?:(?!^\}}).)*?^    (?:pub\S* )?){FIELD}(?=:)", NEW_FIELD)
    for new, file in TYPES.values():
        rename_once(root / file, rf"(?m)^((?:pub\S* )?(?:struct|enum) ){TYPE}(?= \{{)", new)


def rename_once(path: Path, definition: str, new: str) -> None:
    text = path.read_bytes().decode()
    text, n = re.subn(definition, rf"\g<1>{new}", text)
    if n == 1:
        path.write_bytes(text.encode())
    elif n > 1 or not re.search(definition.replace(f"){FIELD}(?=", f"){new}(?=").replace(f"){TYPE}(?=", f"){new}(?="), text):
        raise Unexpected(f"{path}: {n} definitions to rename to `{new}`")


def edit(message: dict, root: Path):
    """The rename an error asks for: (file, start, end, the new text), or None when it is not about these names."""
    span = next((s for s in message.get("spans", []) if s.get("is_primary")), None)
    if message.get("level") != "error" or span is None:
        return None
    file, start, end = span["file_name"], span["byte_start"], span["byte_end"]
    data = (root / file).read_bytes()
    text = data[start:end].decode()
    field = NO_FIELD.match(message["message"])
    if field and struct_of(next(g for g in field.groups() if g)) in STRUCTS:
        if text != FIELD:
            raise Unexpected(f"{file}:{span['line_start']}: `{text}` where the compiler says `{FIELD}`")
        shorthand = (field["literal"] or field["pattern"]) and not re.match(rb"\s*:(?!:)", data[end:])
        return file, start, end, f"{NEW_FIELD}: {FIELD}" if shorthand else NEW_FIELD
    if (message.get("code") or {}).get("code") in UNRESOLVED and re.search(rf"(?:^|::){TYPE}$", text):
        path = data[:end].decode()
        for module, (new, home) in TYPES.items():
            # In its own file; by its module; or by the import this script renamed the round before.
            if file == home.as_posix() or re.search(rf"\b{module}::{TYPE}$", path) or re.search(rf"\buse [^;]*\b{module}::[^;]*\b{new}\b", data.decode()):
                return file, end - len(TYPE), end, new
    return None


def resolve(root: Path, build: list) -> None:
    """Checks one build and renames what does not resolve, until it does."""
    name = " ".join(build) or "no features"
    while True:
        out = subprocess.run(CHECK + build, cwd=root, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        records = [json.loads(line) for line in out.stdout.splitlines() if line.startswith("{")]
        messages = [r["message"] for r in records if r.get("reason") == "compiler-message"]
        edits = defaultdict(dict)
        for file, start, end, new in filter(None, (edit(m, root) for m in messages)):
            if FROZEN.match(file):
                raise Unexpected(f"{file}: uses a renamed name, and its text is part of the bot maps' keys")
            edits[file][start] = (end, new)
        for file, at in sorted(edits.items()):
            data = (root / file).read_bytes()
            for start in sorted(at, reverse=True):
                end, new = at[start]
                data = data[:start] + new.encode() + data[end:]
            (root / file).write_bytes(data)
        print(f"{name}: {sum(map(len, edits.values()))} renamed in {len(edits)} files", flush=True)
        if edits:
            continue
        if out.returncode == 0:
            return
        for m in messages:
            if m.get("level") == "error":
                print(m.get("rendered") or m["message"], file=sys.stderr)
        print(f"{name}: errors that are not these names'", file=sys.stderr)
        raise SystemExit(1)


def comments(text: str, new_type: str = "") -> str:
    """The text with the names in its `//` comments renamed; code and strings as they were."""

    def comment(m: re.Match) -> str:
        said = re.sub(rf"\b(Bot::|BotFacts::|bot\.){FIELD}\b", rf"\1{NEW_FIELD}", m[0])
        return re.sub(rf"\b{TYPE}(?=::)", new_type, said) if new_type else said

    # A comment on a line of its own, or after code with no quote on the line (a `//` in a string is not one).
    return re.sub(r"(?m)(?:(?<=\s)|^)//.*$", lambda m: m[0] if '"' in text[text.rfind("\n", 0, m.start()) + 1 : m.start()] else comment(m), text)


def main() -> int:
    if not (WORKSPACE / BOTS).is_dir():
        raise Unexpected("run it from the repository root")
    define(WORKSPACE)
    for build in BUILDS:
        resolve(WORKSPACE, build)
    homes = {(WORKSPACE / file): new for new, file in TYPES.values()}
    for path in sorted((WORKSPACE / BOTS).rglob("*.rs")):
        if FROZEN.match(path.relative_to(WORKSPACE).as_posix()):
            continue
        old = path.read_bytes().decode()
        new = comments(old, homes.get(path, ""))
        if new != old:
            path.write_bytes(new.encode())
            print(f"comments: {path.as_posix()}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Unexpected as e:
        print(e, file=sys.stderr)
        sys.exit(2)
