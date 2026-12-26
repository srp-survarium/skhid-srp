#!/usr/bin/env python3
"""Patch 632 (goggles): in a replay's free view nobody is looked through, so no goggles' picture is drawn
(docs/notes/night_vision.md).

    python check_watched_goggles_026g.py <original survarium.exe>

The patch draws the goggles of the man at the network client's local player, and nothing without one. That the free
view leaves the replay's client without one is the game's own doing, read here in the original and in the built exe:
the player movie's `select_free_view` calls the client's slot 84h, which calls its slot 60h, whose base function
writes 0 over the local player (+4); following a player (slot 5Ch) detaches first and then writes him there.
"""
import struct
import sys
from pathlib import Path

import patch_026g as base

IMAGE = 0x10000
REPLAY_CLIENT_VTABLE = 0x9FF344
FOLLOW, DETACH, FREE_VIEW = 0x26D590, 0x26D630, 0x26E000
DETACH_OF_EVERY_CLIENT = 0x242CC0
FREE_VIEW_CALL = 0x233E8E               # in the movie's callbacks: its name, then the client's slot 84h
FREE_VIEW_NAME = 0xA0325C


def read(data, va, size):
    """`size` bytes of the image at `va`, from the file."""
    header = struct.unpack_from("<I", data, 0x3C)[0]
    count, optional = struct.unpack_from("<H", data, header + 6)[0], struct.unpack_from("<H", data, header + 20)[0]
    assert struct.unpack_from("<I", data, header + 24 + 28)[0] == IMAGE, "the image's base"
    for index in range(count):
        _, start, length, offset = struct.unpack_from("<IIII", data, header + 24 + optional + 40 * index + 8)
        if start <= va - IMAGE < start + length:
            return bytes(data[offset + va - IMAGE - start:][:size])
    raise AssertionError(f"0x{va:X} is in no section of the file")


def word(data, va):
    return struct.unpack("<I", read(data, va, 4))[0]


def called(data, va):
    """Where the `call rel32` at `va` goes."""
    assert read(data, va, 1) == b"\xE8", f"a call at 0x{va:X}"
    return va + 5 + struct.unpack("<i", read(data, va + 1, 4))[0]


def check(data, name):
    for slot, function in ((0x5C, FOLLOW), (0x60, DETACH), (0x84, FREE_VIEW)):
        assert word(data, REPLAY_CLIENT_VTABLE + slot) == function, f"{name}: the replay client's slot {slot:X}h"
    # mov ecx, "select_free_view"; then mov ecx,[eax+9Ch] / mov ecx,[ecx+53ACh] (the client) / call [[ecx]+84h]
    assert read(data, FREE_VIEW_CALL, 5) == b"\xB9" + struct.pack("<I", FREE_VIEW_NAME), f"{name}: the callback"
    assert read(data, FREE_VIEW_NAME, 17) == b"select_free_view\0", f"{name}: its name"
    assert read(data, 0x233EA7, 17) == bytes.fromhex("8B89AC5300008B11508B8284000000FFD0"), f"{name}: it calls 84h"
    # mov eax,[ecx] / mov edx,[eax+60h] / call edx / ret 4
    assert read(data, FREE_VIEW, 10) == bytes.fromhex("8B018B5060FFD2C20400"), f"{name}: the free view detaches"
    assert called(data, DETACH + 3) == DETACH_OF_EVERY_CLIENT, f"{name}: the replay's detach"
    # mov ebx,ecx (the client) ... mov dword [ebx+4],0
    assert read(data, DETACH_OF_EVERY_CLIENT + 1, 2) == b"\x8B\xD9", f"{name}: the client in EBX"
    assert read(data, 0x242D15, 7) == b"\xC7\x43\x04\0\0\0\0", f"{name}: the local player is cleared"
    print(f"{name}: in a replay's free view the client has no local player")


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    check(original, "original")
    check(built, "built")


if __name__ == "__main__":
    main()
