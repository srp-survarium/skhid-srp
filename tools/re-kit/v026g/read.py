"""Reads the 0.26g exe with all the kit knows of it. Needs ndisasm (`tools/dev python3 tools/re-kit/v026g/read.py ...`):

    read.py code <address or name> [end]   a function's instructions: what is called, by name and convention, the constants
                                           and texts it reads, the methods of its tables, and where our hooks sit in it
    read.py callers <address> ...          who calls a function, jumps to it or has its address
    read.py list <pattern> [from to]       the functions whose names match: their size, our hooks inside, what is gone

The exe is $SURVARIUM_EXE, else the main checkout's private/function-map/inputs/026g/survarium.exe."""
import argparse
import bisect
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from lookup import DIRECTORY, table

REPOSITORY = DIRECTORY.parents[2]
PATCHES = REPOSITORY / "srp-026g/client-patches"
BASE = 0x10000


class Exe:
    def __init__(self):
        path = os.environ.get("SURVARIUM_EXE")
        if not path:
            common = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], cwd=DIRECTORY,
                                    capture_output=True, text=True, check=True).stdout.strip()
            path = Path(common).parent / "private/function-map/inputs/026g/survarium.exe"
        self.data = Path(path).read_bytes()
        pe = struct.unpack_from("<I", self.data, 0x3C)[0]
        count, optional = struct.unpack_from("<H12xH", self.data, pe + 6)
        self.sections = []
        for n in range(count):
            size, at, raw_size, raw = struct.unpack_from("<4I", self.data, pe + 24 + optional + n * 40 + 8)
            self.sections.append((BASE + at, raw, min(size, raw_size)))
        self.text = self.sections[0]

    def bytes(self, va, size):
        for start, raw, length in self.sections:
            if start <= va < start + length:
                return self.data[raw + va - start:raw + min(va - start + size, length)]
        return None

    def constant(self, va):
        """What a constant at an address may be: a text, or a number each way."""
        raw = self.bytes(va, 64)
        if not raw or len(raw) < 8:
            return "0 at first" if raw is None else ""
        text = raw.split(b"\0")[0]
        if len(text) > 2 and all(32 <= c < 127 for c in text):
            return repr(text.decode())
        word, number = struct.unpack_from("<I", raw)[0], struct.unpack_from("<f", raw)[0]
        double = struct.unpack_from("<d", raw)[0]
        out = [f"{number:.9g}"] if word == 0 or 1e-12 < abs(number) < 1e15 else []
        if 1e-12 < abs(double) < 1e15:
            out.append(f"f64 {double:.17g}")
        return " / ".join(out) or f"{word:#x}"


class Kit:
    def __init__(self):
        self.names, self.how = {}, {}
        for row in table("inferred.tsv") + table("functions.tsv"):
            if row["va"].startswith("0x"):
                self.names[int(row["va"], 16)] = row["name"] + (" (inferred)" if row["status"].startswith("inferred") else "")
        for row in table("abi_inputs.tsv"):
            self.how.setdefault(int(row["va"], 16), []).append(f"{row['location']}: {row['role']}")
        self.results = {int(row["va"], 16): (row["ret_cleanup"], row["result"]) for row in table("abi.tsv")}
        self.starts = sorted(self.names)
        self.hooks, self.gone = {}, []
        for line in (PATCHES / "sites_026g.tsv").read_text().splitlines()[1:]:
            site, va, kind, *_ = line.split("\t")
            if va.startswith("0x"):
                self.hooks.setdefault(int(va, 16), []).append(f"{site} ({kind})")
        for line in (PATCHES / "gone_026g.tsv").read_text().splitlines()[1:]:
            start, end, *_ = line.split("\t")
            self.gone.append((int(start, 16), int(end, 16)))

    def of(self, va):
        """The function an address is in, and how far."""
        n = bisect.bisect_right(self.starts, va) - 1
        return f"{self.names[self.starts[n]]} +{va - self.starts[n]:X}h" if n >= 0 else "?"

    def is_gone(self, va):
        return any(start <= va < end for start, end in self.gone)

    def find(self, text):
        try:
            return int(text, 16)
        except ValueError:
            found = [va for va, name in self.names.items() if text in name]
            exact = [va for va in found if re.search(rf"(^|::){re.escape(text)}( |$)", self.names[va])]
            if len(exact or found) != 1:
                sys.exit("\n".join([f"{len(found)} functions:"] + [f"  {va:08X} {self.names[va]}" for va in sorted(found)[:40]]))
            return (exact or found)[0]


def instructions(code, va):
    """(address, bytes, text)."""
    with tempfile.TemporaryDirectory(prefix="read-") as folder:
        path = Path(folder, "code")
        path.write_bytes(code)
        lines = subprocess.run(["ndisasm", "-u", "-o", hex(va), path], capture_output=True, text=True, check=True).stdout
    out = []
    for line in lines.splitlines():
        if line.lstrip().startswith("-"):
            out[-1][1] += line.split("-", 1)[1].strip()
        else:
            at, raw, text = line.split(None, 2)
            out.append([int(at, 16), raw, text])
    return out


def code(exe, kit, args):
    start = kit.find(args.where)
    end = int(args.end, 16) if args.end else None
    listing, last = [], start
    for at, raw, text in instructions(exe.bytes(start, (end or start + 0x4000) - start), start):
        if end is None and text == "int3" and at > last:
            break
        for target in re.findall(r"^j\w+ (?:near |short )?0x([0-9a-f]+)", text):    # as far as it jumps itself
            last = max(last, int(target, 16)) if int(target, 16) < start + 0x4000 else last
        listing.append((at, raw, text))
    print(f"{start:08X} {kit.names.get(start, '?')}, {listing[-1][0] + len(listing[-1][1]) // 2 - start} bytes"
          + (", GONE: the built exe has int3 here" if kit.is_gone(start) else ""))
    for line in kit.how.get(start, []):
        print(f"    {line}")
    if start in kit.results:
        print(f"    takes {kit.results[start][0] or '?'} bytes of arguments off; {kit.results[start][1]}")
    targets = {int(t, 16) for _, _, text in listing for t in re.findall(r"^(?:j|loop)\S* (?:near |short )?0x([0-9a-f]+)", text)}
    for at, _, text in listing:
        notes = [f"HOOK {hook}" for hook in kit.hooks.get(at, [])]
        for word in re.findall(r"0x([0-9a-f]{5,8})\b", text):
            va = int(word, 16)
            if text.startswith("call"):
                notes.append(kit.names.get(va, "no name"))
                notes += [line[:70] for line in kit.how.get(va, []) if not line.startswith("at ") and " at 0x" not in line[:20]][:6]
            elif text.startswith("j"):
                if not start <= va <= listing[-1][0]:
                    notes.append(f"to {kit.of(va)}")
            elif exe.text[0] <= va < exe.text[0] + exe.text[2]:
                notes.append(f"the function {kit.names.get(va, kit.of(va))}")
            elif exe.sections[1][0] <= va < exe.sections[-1][0] + 0x2000000:
                table_of = exe.bytes(va, 4)
                method = struct.unpack("<I", table_of)[0] if table_of and len(table_of) == 4 else 0
                notes.append(f"a table, first {kit.names.get(method, hex(method))}" if method in kit.names else exe.constant(va))
        mark = ">" if at in targets else " "
        print(f"{mark}{at:06X}  {text.replace('dword ', ''):44}{'; ' + ' | '.join(n for n in notes if n) if any(notes) else ''}".rstrip())


def callers(exe, kit, args):
    wanted = {int(va, 16): [] for va in args.functions}
    first, raw, size = exe.text
    for at in range(raw, raw + size - 5):
        if exe.data[at] in (0xE8, 0xE9):
            va = at - raw + first
            target = va + 5 + struct.unpack_from("<i", exe.data, at + 1)[0]
            if target in wanted:
                wanted[target].append((va, "calls it" if exe.data[at] == 0xE8 else "jumps to it"))
    for va, found in wanted.items():
        for start, raw, size in exe.sections:
            at = exe.data.find(struct.pack("<I", va), raw, raw + size)
            while at >= 0:
                found.append((at - raw + start, "has its address"))
                at = exe.data.find(struct.pack("<I", va), at + 1, raw + size)
        print(f"{va:08X} {kit.names.get(va, '?')}")
        for at, what in sorted(found):
            print(f"    {at:08X} {what}: {kit.of(at) if at < first + exe.text[2] else 'a table'}{' (gone)' if kit.is_gone(at) else ''}")


def functions(exe, kit, args):
    low, high = (int(v, 16) for v in args.range) if args.range else (0, 1 << 32)
    starts, total = kit.starts, 0
    for n, va in enumerate(starts):
        if re.search(args.pattern, kit.names[va]) and low <= va < high:
            size = (starts[n + 1] if n + 1 < len(starts) else va) - va
            hooks = [f"{h}@{at:X}" for at in sorted(kit.hooks) if va <= at < va + size for h in kit.hooks[at]]
            total += size
            print(f"{va:08X} {size:6} {'gone ' if kit.is_gone(va) else '     '}{kit.names[va]}  {'  '.join(hooks)}".rstrip())
    print(f"{total} bytes, up to the next name each")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    one = commands.add_parser("code")
    one.add_argument("where")
    one.add_argument("end", nargs="?")
    one.set_defaults(run=code)
    one = commands.add_parser("callers")
    one.add_argument("functions", nargs="+")
    one.set_defaults(run=callers)
    one = commands.add_parser("list")
    one.add_argument("pattern")
    one.add_argument("range", nargs="*")
    one.set_defaults(run=functions)
    args = parser.parse_args()
    args.run(Exe(), Kit(), args)


if __name__ == "__main__":
    main()
