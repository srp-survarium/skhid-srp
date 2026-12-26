#!/usr/bin/env python3
"""The arena's free rest (client_patch.md section 0.3, patch_026g.ARENA_LIMIT).

    python check_arena_room_026g.py [original survarium.exe, not read]

The linker stops at the limit, which is then found only when the exe is made. This check links the arena as the build
does, says how much is free, and fails while less than ROOM is free: whoever adds code sees the next limit coming.
"""
import sys

import patch_026g as base

ROOM = 0x10000


def main():
    linked = base.arena()
    free = base.ARENA_LIMIT - linked.size
    print(f"the arena: {linked.size:#x} of {base.ARENA_LIMIT:#x}, {free} bytes ({free:#x}) free")
    if free < ROOM:
        sys.exit(f"less than {ROOM:#x} free: raise ARENA_LIMIT in patch_026g.py and write the reason there")


if __name__ == "__main__":
    main()
