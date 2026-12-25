#!/usr/bin/env python3
"""Patch 618 (mission_blasts): a mission's blast is seen and heard at its place (docs/notes/client_patch.md).

    python check_mission_blasts_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_sounds_026g.py with blasts at two points. What the game's
scene_renderer::play_particle_system (0x22660) and play_sound (0x25B940) are given is written down.

1. A blast that the match server sets off is the frag grenade's burst and bang, once, at its own point, and so again
   when it goes off again.
2. A game that comes in after it sees and hears nothing of it.
3. A mission without a blast asks for neither, and another match for none and shows none.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_mission_sounds_026g as sounds
import check_mission_squad_026g as squad
import patch_026g as base

PLAY_PARTICLE, REMOVE_PARTICLE = 0x22660, 0x229D0
BLAST = 0x07                                             # mission_rule::Value
BURST, BANG = "fx/explosions/grenade_exp", "weapons/f1"
CLASSES = {BURST: 61, BANG: 257}
SCENE_RENDERER = squad.SCRATCH + 0x3800                  # where the renderer keeps it (+200064h)
MISSION = *sounds.MISSION[:4], (25, struct.pack("<2H", 0, 1))


class Eyes(sounds.Ears):
    """A game that sees and hears."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.word(respawn.UI_GAME + 0x5360, SCENE_RENDERER - 0x200064)
        self.word(SCENE_RENDERER, SCENE_RENDERER + 0x40)
        self.emu.hook_add(UC_HOOK_CODE, self._burst, begin=PLAY_PARTICLE, end=PLAY_PARTICLE)
        self.emu.hook_add(UC_HOOK_CODE, lambda emu, *_: self.leave(emu, 12), begin=REMOVE_PARTICLE, end=REMOVE_PARTICLE)

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.text(self.read(request)).decode()
        if path in CLASSES:
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (CLASSES[path], 1)
            self.asked.append((path, self.read(self.read(sp + 4), 0x20)))
        self.leave(emu, 0)

    def _burst(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        particle, matrix = self.read(sp + 12), self.read(sp + 16)
        point = struct.unpack("<3f", emu.mem_read(matrix + 48, 12))
        self.heard.append((self.takes[particle], tuple(map(sounds.rule.near, point))))
        self.leave(emu, 28)


class Blasts(sounds.Match):
    game = Eyes


def goes_off(begun, row):
    """The frame in which a blast that goes off at `begun` is seen and heard."""
    time = -(-begun // sounds.rule.TICK_MS) * sounds.rule.TICK_MS
    return [(time, BURST, sounds.POINT[row]), (time, BANG, sounds.POINT[row])]


def a_blast(exe):
    match = Blasts(exe, *MISSION)
    assert match.plays(2_000) == [[]], "nothing until it goes off"
    for row in (1, 0, 1):
        begun = match.says(BLAST, row)
        (seen,) = match.plays(3_000)
        assert seen == goes_off(begun, row), seen
    print("ok: a blast is the burst and the bang at its own point, once each time it goes off")


def who_comes_after(exe):
    match = Blasts(exe, *MISSION)
    begun = match.says(BLAST, 0)
    first, = match.plays(2_000)
    match.comes_in()
    stayed, came = match.plays(2_000)
    assert first + stayed == goes_off(begun, 0) and came == [], (first, stayed, came)
    print("ok: a game that comes in after a blast sees nothing of it")


def who_sees_none(exe):
    for entries in (squad.MISSION, ()):
        match = Blasts(exe, *entries)
        match.says(BLAST, 0)
        assert match.plays(3_000) == [[]] and not match.games[0].takes, entries
    print("ok: a mission without a blast, and another match, ask for nothing and show nothing")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_blast(exe)
    who_comes_after(exe)
    who_sees_none(exe)


if __name__ == "__main__":
    main()
