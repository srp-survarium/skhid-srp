#!/usr/bin/env python3
"""Patch 446's wait of a match's level for its bake (rust/patches/src/baked_ao.rs, vostok/dispatch.rs `Level`)
against the game's own dispatch (resources_manager::dispatch_callbacks 0x102370, check_dispatch_pace_026g.py's
harness, its lists and stubs).

game_world::load's start (0x1F8CA0) with a map named and the Ambient occlusion setting on asks the map's two files
and the movers' shapes; no answer comes here. Then, for the level's query (its callback word 0x9FC054 | 1) first, last,
in the middle and alone in the finished queries:

- each dispatch ends every other query once, in the original's order, and leaves the level's alone in the list (its
  links, last and count, the lock left as often as entered, the saved registers); a query that comes later ends too;
- with the setting turned off the next dispatch ends it, as does one at the engine's end while the bake is awaited;
- a level with no map asked for, and the original, end it at once.

    python check_level_wait_026g.py <original survarium.exe> [--patched <built exe>]
"""
import argparse
import struct
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP, UC_X86_REG_ESP

import patch_026g as patch
from check_dispatch_pace_026g import (ENDS, FINISHED, FRAME_RETURN, GAME, HEAP, STACK, STUBS, Game, queries)

LOAD, LOAD_AFTER = 0x1F8CA0, 0x1F8CA9            # game_world::load, past the hook's span
QUERY_RESOURCES, BIND_CALLBACK = 0x0E5B60, 0x0176D0
LEVEL_LOADED = 0x9FC054 | 1
RENDER_OPTIONS, OCCLUSION_QUALITY = 0x2260498, 0xEC
MAP_NAME = 0x55E0                                # the game's buffer_string
FINALIZING = 0x102370                            # the manager's dispatch, whose argument is not 0 at the end
OPTIONS, NAME = HEAP + 0x20000, HEAP + 0x21000


class Loading(Game):
    def __init__(self, data):
        super().__init__(data)
        self.asked = []
        self.word(RENDER_OPTIONS, OPTIONS)
        self.occlusion(3)
        self.emu.mem_write(NAME, b"level_07/day_4\0")
        self.word(GAME + MAP_NAME, NAME)
        for at in (QUERY_RESOURCES, BIND_CALLBACK):
            self.emu.hook_add(UC_HOOK_CODE, self.query, begin=at, end=at)

    def occlusion(self, quality):
        self.word(OPTIONS + OCCLUSION_QUALITY, quality)

    def query(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == QUERY_RESOURCES:
            self.asked.append(self.text(self.read(emu.reg_read(UC_X86_REG_EAX))))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + {QUERY_RESOURCES: 0, BIND_CALLBACK: 8}[address])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def load(self):
        sp = STACK - 0x2000
        self.word(sp, STUBS + 0xF000)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(LOAD, LOAD_AFTER, count=2_000_000)

    def finish(self):
        """The manager's dispatch as the engine's last ones call it."""
        before, sp = len(self.calls), STACK - 0x1000
        self.word(sp, FRAME_RETURN)
        self.word(sp + 4, 1)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(FINALIZING, FRAME_RETURN, count=2_000_000)
        return self.calls[before:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        built, _ = patch.build(original, "section", Path(patch.default_bin("section")).read_bytes(), None,
                               Path(patch.late_join_bin()).read_bytes())
    built = bytes(built)

    for count, level in ((1, 0), (5, 0), (5, 2), (5, 4)):
        ends = queries(ENDS, count, 0x100)
        others = [("end", q) for q in ends if q != ends[level]]

        def game(data, load):
            run = Loading(data)
            if load:
                run.load()
            for q in ends:
                run.word(q, LEVEL_LOADED if q == ends[level] else 0x9FC054 + 8 | 1)
                run.push(FINISHED, q, 10)
            return run

        for data, load in ((original, False), (built, False)):
            assert game(data, load).dispatch(FRAME_RETURN) == [("end", q) for q in ends], "ended at once, in order"

        run = game(built, True)
        assert run.asked == [f"resources/baked_ao/{name}" for name in
                             ("level_07/day_4.aogrid", "level_07/day_4.aosurf", "movers.shapes")], run.asked
        assert run.dispatch(FRAME_RETURN) == others
        assert run.listed(FINISHED) == [ends[level]]
        late = ENDS + 0x9000
        run.word(late, 0x9FC054 + 8 | 1)
        run.push(FINISHED, late, 10)
        assert run.dispatch(FRAME_RETURN) == [("end", late)]
        for _ in range(3):
            assert run.dispatch(FRAME_RETURN) == [] and run.listed(FINISHED) == [ends[level]]
        run.occlusion(0)
        assert run.dispatch(FRAME_RETURN) == [("end", ends[level])] and run.listed(FINISHED) == []
        assert any("the level waited for its bake" in line for line in run.lines), run.lines

        run = game(built, True)
        assert run.finish() == [("end", q) for q in ends], "the engine's end waits for nothing"
        print(f"the level's query at {level} of {count}: put off alone while its bake is awaited, ended once after")
    print("patch 446: a match's level waits for its bake")


if __name__ == "__main__":
    main()
