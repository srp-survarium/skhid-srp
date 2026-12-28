#!/usr/bin/env python3
"""Patch 622 (mission_doors/leaves.rs): the leaves of a mission's doors are seen where its rule has them
(docs/notes/door_body.md).

    python check_mission_door_leaves_026g.py <original survarium.exe>

Requires Python `unicorn`. The game of check_mission_scenery_026g.py with one door: the rule's tick and the frame after
the simulation's move run as the game's own code, and what the renderer is given is written down.

1. The leaf's model is asked for once, and stands shut at its door; a frame in which nothing moved draws nothing.
2. Told to open, it turns about the hinge a little at every tick, never back, to a quarter turn.
3. A game that comes in draws it where the others do, and a match's scene that is left keeps nothing of ours.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP

import check_mission_doors_026g as doors
import check_mission_rule_026g as rule
import check_mission_scenery_026g as scenery
import check_mission_squad_026g as squad
import patch_026g as base

MODEL = "props/courier_door/leaf"
HINGE, HALF = (40.0, 0.0, 60.0), 0.56          # far from every player: hinge, and from it to the leaf's middle
DOOR_OPEN = 0                                  # the command's data for door 0: its row, then the word


def steps(x, y, z):
    return struct.pack("<3hB", round(x / 0.02), round(y / 0.02), round(z / 0.02), 0)


def beside(along_x, along_z):
    return HINGE[0] + along_x, HINGE[1], HINGE[2] + along_z


# shut along x, open along z, 2.2 m high, shut at the start
def swing(hinge_x, middle_x, model):
    """A leaf 2.2 m high that shuts along x from its hinge to its middle and opens along z."""
    hinge = hinge_x, HINGE[1], HINGE[2]
    opened = hinge_x, HINGE[1], HINGE[2] + abs(middle_x - hinge_x)
    return steps(*hinge) + steps(middle_x, HINGE[1], HINGE[2]) + steps(*opened) + bytes((110, model))


PALE, OLD_LEFT, OLD_RIGHT = range(3)         # mission_rule's LeafModel
OLD_MODELS = "props/church_door/left", "props/church_door/right"
FIRST = swing(HINGE[0], HINGE[0] + HALF, PALE)
DOOR = bytes((0,)) + FIRST + bytes(len(FIRST))
DOUBLE_DOOR = (bytes((2,)) + swing(HINGE[0], HINGE[0] + HALF, OLD_LEFT)
               + swing(HINGE[0] + 4 * HALF, HINGE[0] + 3 * HALF, OLD_RIGHT))
MISSION = squad.MISSION[0], *rule.mission(2, 1)[1:], (doors.THE_DOORS, DOOR)
DOUBLE_MISSION = *MISSION[:-1], (doors.THE_DOORS, DOUBLE_DOOR)


class Eyes(scenery.Eyes):
    """scenery's, with the leaf's model for the one that is kept."""

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.text(self.read(request)).decode()
        if path in (MODEL, *OLD_MODELS):
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (scenery.MODEL_CLASS, 1)
            self.asked.append(path)
            self.waiting.append((path, self.read(self.read(sp + 4), 0x20)))
        self.leave(emu, 0)


class Match(scenery.Match):
    def __init__(self, exe, *entries):
        self.time, self.values = 100_000, []
        self.game = Eyes(exe, *entries)
        self.plays(100)

    def opens(self):
        values = rule.command(0x06, DOOR_OPEN, 2)
        self.values += [(self.time + rule.TICK_MS * (1 + at), value) for at, value in enumerate(values)]
        self.game.lanes({scenery.LANE: self.values})


def heading(drawn):
    """How far round the hinge the drawn leaf stands, degrees from shut; the leaf is where its matrix says."""
    ((kind, name, number, at, (_, _, along_x, along_z)),) = drawn
    assert (kind, name, number) == ("in", MODEL, 0), drawn
    assert math.dist(at, beside(HALF * along_x, HALF * along_z)) < 0.03, (at, along_x, along_z)
    return math.degrees(math.atan2(along_z, along_x))


def turns(exe):
    match = Match(exe, *MISSION)
    game = match.game
    assert game.frame() == [] and game.asked == [MODEL], game.asked
    game.arrive()
    assert abs(heading(game.frame())) < 0.5
    assert game.frame() == [] and game.asked == [MODEL]
    print("ok: the leaf's model is asked for once and stands shut at its door; nothing moved draws nothing")

    match.opens()
    seen = [0.0]
    for _ in range(40):
        match.plays(rule.TICK_MS)
        drawn = game.frame()
        if drawn:
            seen.append(heading(drawn))
        if len(seen) == 8:
            midway = game.serialize()
            there = seen[-1]
    assert all(0 < later - earlier < 8 for earlier, later in zip(seen, seen[1:])), seen
    assert abs(seen[-1] - 90) < 0.5 and len(seen) >= 18, seen
    print(f"ok: told to open, the leaf turns about the hinge at every tick to a quarter turn, {len(seen) - 1} steps")

    late = Eyes(exe, *MISSION)
    late.load(midway)
    late.tick(match.time + rule.TICK_MS)
    late.frame()
    late.arrive()
    assert heading(late.frame()) >= there - 0.5
    print("ok: a game that comes in draws the leaf")

    assert game.leaves() == [("out", MODEL, 0)], game.drawn
    assert game.leaves() == []
    print("ok: the match's scene that is left keeps nothing of ours")

    double = Match(exe, *DOUBLE_MISSION).game
    assert double.frame() == [] and sorted(double.asked) == sorted(OLD_MODELS), double.asked
    double.arrive()
    drawn = double.frame()
    assert sorted(name for _, name, *_ in drawn) == sorted(OLD_MODELS), drawn
    print("ok: a double door asks for each leaf's own model and draws both")

    plain = Match(exe, *squad.MISSION)
    assert plain.game.frame() == [] and plain.game.leaves() == [] and not plain.game.asked
    print("ok: a mission without doors asks for no model and draws none")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    turns(bytes(built))


if __name__ == "__main__":
    main()
