#!/usr/bin/env python3
"""Renames the accesses of fields that moved into a sub-state: `bot.route` to `bot.routing.route`, by what the compiler says.

The fields of `Bot`, `Motor`, `Reflex` and `TeamKnowledge` moved into sub-states (`field-maps/<struct>.tsv`, one
`field<TAB>sub-state` a line). Code written before that still names the old places. `cargo check` reports each as "no field
`f` on type `T`" (E0609), or as a method's value taken (E0615) where the struct also has a method `f`, with the exact place
of `f`. This script puts `sub.` before each such `f` and changes nothing else. Names, strings and other structs' fields of
the same name are safe: the compiler says which is which.

  split_fields.py --struct Bot --map field-maps/bot.tsv --root srp-026g [--apply] check.json...

  check.json  the output of `cargo check -p match-server --tests --message-format=json` (one file a feature set)
  --root      the cargo workspace the compiler's paths are relative to
  --apply     write the files; without it, only say what would change

The compiler does not see every access at once, so check and apply until nothing is left (README.md, "A branch from before the
sub-states"). Struct literals and patterns that name a moved field (E0560, E0063, E0026, E0027) are printed as HAND lines: they
are yours to edit.

A map line may give a path: `fire<TAB>aim.burst` makes `x.fire` into `x.aim.burst.fire`.
Exit 0 when no mapped access is left, 1 when there were some (run the check again), 2 on a usage or place error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ACCESS = {"E0609", "E0615"}
HAND = {"E0560", "E0063", "E0026", "E0027"}
_ACCESS = re.compile(r"(?:no field|attempted to take value of method) `(\w+)` on type `(.+)`$")


def load_map(path: str) -> dict[str, str]:
    mapping = {}
    for n, line in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split("\t")
        if len(parts) != 2 or not parts[0].isidentifier() or parts[0] in mapping:
            print(f"{path}:{n}: want one `field<TAB>sub` a field, got {line!r}", file=sys.stderr)
            raise SystemExit(2)
        mapping[parts[0]] = parts[1]
    return mapping


def messages(path: str):
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.startswith("{"):
            continue
        record = json.loads(line)
        if record.get("reason") == "compiler-message":
            yield record["message"]


def is_struct(ty: str, struct: str) -> bool:
    """Is the type of the message the struct (behind a reference, a box or a path)?"""
    ty = re.sub(r"^&(mut )?", "", ty.strip())
    ty = re.sub(r"^(?:\w+::)*(Box|Arc|Rc)<(.*)>$", r"\2", ty)
    return ty.split("::")[-1] == struct


def run(struct: str, mapping: dict[str, str], root: Path, checks: list[str], apply: bool) -> int:
    edits: dict[str, dict[int, tuple[int, str, str]]] = defaultdict(dict)  # file -> start -> (end, field, place)
    hand = set()
    for check in checks:
        for m in messages(check):
            code = (m.get("code") or {}).get("code")
            span = next((s for s in m.get("spans", []) if s.get("is_primary")), None)
            if span is None:
                continue
            place = f"{span['file_name']}:{span['line_start']}:{span['column_start']}"
            if code in ACCESS:
                got = _ACCESS.match(m["message"])
                if got and got[1] in mapping and is_struct(got[2], struct):
                    edits[span["file_name"]][span["byte_start"]] = (span["byte_end"], got[1], place)
            elif code in HAND and re.search(rf"\b{struct}\b", m["message"]):
                hand.add(f"{place}: {code} {m['message']}")
    total = wrong = 0
    for name, at in sorted(edits.items()):
        path = root / name
        data = path.read_bytes()
        off = [place for start, (end, field, place) in at.items() if data[start:end] != field.encode()]
        if off:
            print(f"PLACE {off[0]}: not the field there; is the check of these very files? {name} is left alone", file=sys.stderr)
            wrong += 1
            continue
        for start in sorted(at, reverse=True):
            data = data[:start] + f"{mapping[at[start][1]]}.".encode() + data[start:]
        total += len(at)
        print(f"{'renamed' if apply else 'would rename'} {len(at)} in {name}")
        if apply:
            path.write_bytes(data)
    for line in sorted(hand):
        print(f"HAND {line}")
    print(f"split_fields {struct}: {total} renamed{'' if apply else ' (dry run)'}, {len(hand)} for your hand, {wrong} files left alone")
    return 2 if wrong else 1 if total else 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--struct", required=True)
    ap.add_argument("--map", required=True)
    ap.add_argument("--root", required=True)
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("check_json", nargs="+")
    a = ap.parse_args(argv)
    return run(a.struct, load_map(a.map), Path(a.root), a.check_json, a.apply)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
