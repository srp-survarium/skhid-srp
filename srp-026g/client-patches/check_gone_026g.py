#!/usr/bin/env python3
"""The native code that is gone (gone_026g.py): nothing gets to it, neither the game nor what we put into it.

    python check_gone_026g.py <original survarium.exe> [--patched <built exe>]

- the list (gone_026g.tsv) is what gone_026g.py finds in the original now;
- in the built exe each byte of it is int3, but for our own jumps at the starts of functions that Rust answers;
- nothing we wrote, a changed byte of the game's code or a section of ours, calls, jumps to or names a function that is
  gone, but for those jumps' places;
- and each hook goes on in code that is there, or where Rust answers."""
import argparse
import re
import struct
import sys
from pathlib import Path

import gone_026g as gone
import hooks_026g as hooks
import patch_026g as patch

#: our sections of data: an address there is a word of its own
DATA = {".srpd", ".srpxd"}
#: in code, but for the constants after each block's: what stands before a number an instruction takes: push, mov to a register
#: (but the stack's, which nothing loads with a function: BCh was the low byte of a state's own address, 0xA9300BC, in
#: `mov dword [it], 0`, and the three bytes after it with that nought's first the number of a function that is gone), mov to memory
TAKES = re.compile(rb"(?s).*(?:[\xb8-\xbb\xbd-\xbf\x68]|\xc7[\x00-\x07]|\xc7[\x40-\x47].|\xc7\x05.{4}|\xc7[\x80-\x87].{4})\Z")


def constants():
    """Where in the arena's code blocks their constants are: words of their own too. (world_sections' are distances in the
    saved world's room and sizes: one may happen to be the number of a function.)"""
    linked = patch.arena()
    return [(linked.symbols[start], block.va + block.size) for name, block in linked.blocks.items()
            if (start := patch.linker.rodata_symbol(name)) in linked.symbols]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    reach, listed, bad = gone.Reach(original), gone.listed(), []
    found = {(low, high) for low, high, *_ in reach.gone()}
    bad += [f"{low:#x} to {high:#x}: {'not listed' if (low, high) in found else 'listed, and not gone'}: "
            "gone_026g.py --write" for low, high in sorted(found ^ set(listed))]

    hooked = [h for h in hooks.hooks(exe=hooks.original_reader(original)) if h.get("site")]
    ours = {va for h in hooked if h.get("replaces") for va in range(h["site"], h["site"] + len(h["original"]))}
    was, now = gone.Image(original), gone.Image(built)
    left = [va for low, high in listed for va, byte in enumerate(now.read(low, high - low), low)
            if byte != 0xCC and va not in ours]
    bad += [f"{va:#x}: a byte of the game's is left" for va in left[:5]]

    inside = lambda va: any(low <= va < high for low, high in listed)
    answered = {h["site"] for h in hooked if h.get("replaces")}
    entries = {f for f in reach.functions if inside(f) and f not in answered}
    looked, own = 0, constants()
    distances = patch.arena().blocks["world_sections.code"]
    for name, (start, raw, size) in now.sections.items():
        code = built[raw:raw + size]
        if name in was.sections:
            before = original[raw:raw + size]
            places = [at for at in range(size - 3) if code[at:at + 4] != before[at:at + 4]] if name == ".text" else []
        else:
            places = range(size - 3)
        looked += len(places)
        for at in places:
            word, = struct.unpack_from("<I", code, at)
            data = name in DATA or any(low <= start + at < high for low, high in own)
            if word in entries and not inside(start + at) and not 0 <= start + at - distances.va < distances.size \
                    and ((start + at) % 4 == 0 if data else TAKES.match(code[max(at - 6, 0):at])):
                bad.append(f"{start + at:#x} ({name}) names {word:#x}, which is gone")
            if not data and at and re.match(rb"[\xe8\xe9]", code[at - 1:at]) and (start + at + 4 + word) % 2**32 in entries:
                bad.append(f"{start + at - 1:#x} ({name}) goes to {(start + at + 4 + word) % 2**32:#x}, which is gone")
    for h in hooked:
        # who is called back in the place of a function of the game's goes on nowhere
        there = [] if h.get("replaces") or h["kind"] == "callback" else [h["site"] + len(h["original"])]
        onward = [va for _, va in h.get("exits") or ()] + there
        bad += [f"{h['site_name']} goes on at {va:#x}, which is gone" for va in onward if inside(va) and va not in answered]

    for line in bad:
        print(f"  {line}")
    size = sum(high - low for low, high in listed)
    print(f"{size} bytes of {len(entries)} functions; {looked} places of ours looked at; "
          f"{len([h for h in hooked if h.get('replaces')])} hooks in the place of the game's code")
    print("FAIL" if bad else "ok: nothing gets to the code that is gone")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
