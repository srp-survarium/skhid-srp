#!/usr/bin/env python3
"""Patch 613 (mission_harm): nobody in a mission is hurt once its fight is over, and those whom the server keeps from
harm are not hurt at all (docs/notes/client_patch.md).

    python check_mission_harm_026g.py <original survarium.exe>

Requires Python `unicorn`. The two players of check_mission_squad_026g.py, in a game that stayed and in one that has
just loaded the world. The game's own functions run from where a harm begins to where the hit is taken or refused:
a bullet's (0x2D9A60), the slot that takes every other hit (0x2D9AE0) and the landing after a fall (0x2D8220).

1. In the exe all harm goes one way: the function that takes health has one caller, and that is the hit's (0x2D9B90); the hit has
   two, the bullet's and the slot's.
2. Until the end of the fight comes whole, a bullet, a blow, a trap, a blast, poison, radiation, fire, a shock, a deep
   fall and the key that kills one's own player are taken; from that step on none of them, by nobody. So it is after a
   verdict.
3. A shot does not change that: it ends a protection that a spawn has given, and this is none.
4. A body that the server keeps from harm takes none of it, and everybody else does, until the server keeps none.
5. In another match all of them are taken, whatever a list holds.
"""
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_ECX

import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import patch_026g as base

HIT, TAKES_HEALTH, HEALTH_ASKED = 0x2D9B90, 0x2E5080, 0x2D9CA4
BULLET, ANY_OTHER, LANDING = 0x2D9A60, 0x2D9AE0, 0x2D8220
TAKEN = 0x2D9BBC                         # the game's code past the patch's place
RECEIVER, RECEIVER_TABLE = 0x118, squad.SCRATCH + 0x200
# The bullet's: the player's skeleton with the names of his bones.
SKELETON, BONES, BONE_NAME, BONE = 0x498, 0x120, 0x4C, squad.SCRATCH + 0x300
FATAL_SPEED, HARMFUL_SPEED = 0x30C, 0x310
KINDS = {"the suicide key": 0, "a blow": 1, "a trap": 2, "a blast": 3, "poison": 4, "radiation": 5, "fire": 6, "a shock": 7}
# The values of the commands, on a lane of their own.
LANE, FIGHT_ENDED, LOST = 5, (0x14, 0x40), (0x10, 0x42)
GUARD = 0x28
HURT = 1.0


class Target(squad.Squad):
    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.word(RECEIVER_TABLE + 0x20, ANY_OTHER)
        self.word(BONE + BONES, BONE + 0x200)
        self.word(BONE + 0x200 + BONE_NAME, BONE + 0x400)
        self.emu.mem_write(BONE + 0x400, b"head\0")
        for place in (squad.FALLEN, squad.MATE):
            self.word(self.at(place, RECEIVER), RECEIVER_TABLE)
            self.word(self.at(place, SKELETON), BONE)
            self.word(self.at(place, 0x900 + squad.UNTIL), squad.NEVER)
            self.emu.mem_write(self.at(place, FATAL_SPEED), struct.pack("<3f", 20.0, 10.0, 1.0))

    def takes(self, function, this, *arguments):
        """Whether the game goes on with the hit that begins at `function`; otherwise it is back at its caller."""
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack(f"<{1 + len(arguments)}I", squad.respawn.RETURN, *arguments))
        self.run(function, (TAKEN, squad.respawn.RETURN), sp, {**hide.GAME, UC_X86_REG_ECX: this})
        assert self.stopped in (TAKEN, squad.respawn.RETURN), hex(self.stopped or 0)
        return self.stopped == TAKEN

    def harms(self, place, time):
        """What of all that harms is taken by the player at `place`."""
        this, by = self.at(place, RECEIVER), self.at(squad.MATE, 0x110)
        hurt, = struct.unpack("<I", struct.pack("<f", HURT))
        taken = {what: self.takes(ANY_OTHER, this, time, by, BONE + 0x200, kind, hurt, 0, 0, 0) for what, kind in KINDS.items()}
        taken["a bullet"] = self.takes(BULLET, this, time, by, 0, 0, hurt, 0, 0, BONE + 0x500, 0, 0)
        for what, speed in {"a fall": 15.0, "a deadly fall": 25.0}.items():
            speed, = struct.unpack("<I", struct.pack("<f", speed))
            taken[what] = self.takes(LANDING, self.at(place, 0), speed)
        return taken


class Both(squad.Both):
    def __init__(self, exe, entries=squad.MISSION):
        super().__init__(exe, entries)
        self.stays, self.comes_in = self.games = Target(exe, *entries), Target(exe, *entries)

    def hurts(self):
        """Whether everything hurts everybody; it is all or nothing."""
        said = {taken for place in (squad.FALLEN, squad.MATE)
                for taken in self.do(lambda game: game.harms(place, self.time)).values()}
        assert len(said) == 1, self.do(lambda game: game.harms(squad.FALLEN, self.time))
        return said.pop()

    def is_told(self, *values):
        """The match server's values, one in each of the steps to come."""
        listed = [(self.time + rule.TICK_MS * (at + 1), value) for at, value in enumerate(values)]
        self.do(lambda game: game.lanes({LANE: listed}))


def one_way(exe):
    """By every direct call in the game's code."""
    code = exe[base.TEXT_FILE:base.TEXT_FILE + base.TEXT_VSIZE]

    def callers(function):
        calls = (at for at in range(len(code) - 5) if code[at] == 0xE8)
        return [base.TEXT_VA + at for at in calls
                if base.TEXT_VA + at + 5 + struct.unpack_from("<i", code, at + 1)[0] == function]
    assert callers(TAKES_HEALTH) == [HEALTH_ASKED], list(map(hex, callers(TAKES_HEALTH)))
    assert callers(HIT) == [0x2D9AC6, 0x2D9B7E], list(map(hex, callers(HIT)))
    print("ok: one function takes health, and one asks it to: the hit's")


def the_end(exe):
    for name, command in {"the end of the fight": FIGHT_ENDED, "a lost mission": LOST}.items():
        both = Both(exe)
        both.step()
        assert both.hurts()
        both.is_told(*command)
        both.step()
        assert both.hurts(), "half a command ends no fight"
        both.step()
        assert not both.hurts(), name
        both.for_ms(20_000)
        assert not both.hurts(), name
    print(f"ok: until the fight is over a player takes {', '.join([*KINDS, 'a bullet', 'a fall', 'a deadly fall'])}; from that "
          "step on nobody takes any of it, and so after a verdict")


def after_a_shot(exe):
    both = Both(exe)
    both.is_told(*FIGHT_ENDED)
    both.step(2)
    for until in (squad.NEVER, 0, both.time + 1000):
        both.do(lambda game: game.word(game.at(squad.FALLEN, 0x900 + squad.UNTIL), until))
        assert not both.hurts(), until
    print("ok: it is the same with a protection that a shot has ended, one that is over and one that runs")


def guard(*places):
    """The command that keeps the bodies at these places from harm: a bit a place, six bits a value."""
    bits = sum(1 << place for place in places)
    return (GUARD, *(0x40 + (bits >> shift & 0x3F) for shift in range(0, 24, 6)))


def kept_from_harm(exe):
    both = Both(exe)

    def says(values):
        both.is_told(*values)
        both.step(len(values))

    says(guard(squad.FALLEN))
    for game in both.games:
        assert not any(game.harms(squad.FALLEN, both.time).values()), "the one kept from harm takes something"
        assert all(game.harms(squad.MATE, both.time).values()), "another one is kept from harm too"
    says(guard())
    assert both.hurts()
    print("ok: a body that the server keeps from harm takes none of it, and another one all of it, until none is kept")


def in_another_match(exe):
    both = Both(exe, entries=())
    both.is_told(*FIGHT_ENDED)
    both.step(3)
    assert both.hurts()
    print("ok: in another match all of it is taken")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    one_way(original)
    the_end(exe)
    after_a_shot(exe)
    kept_from_harm(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
