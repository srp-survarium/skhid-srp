#!/usr/bin/env python3
"""Patch 619 (mission_scenery): the things of a mission's table are in the world as its rule says
(docs/notes/client_patch.md).

    python check_mission_scenery_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_squad_view_026g.py with rows at two points. The rule's tick and the
end of the simulation's move (0x1F7C3C) and of the match's scene (0x1F9520) run as the game's own code; a model that is
asked for (0xE5B60) is there when the case says so, and what the renderer is given is written down.

1. Each row's model is asked for once, and when it is there it stands at the row's point, turned as the point looks. A
   row that begins in its second state shows nothing.
2. A row that the match server turns is taken out of the scene, and turned back it is put in again. A frame in which
   nothing changed draws nothing.
3. A game that comes in shows what the others show, and a world from before a thing was taken puts it back.
4. A match's scene that is left keeps nothing of ours, and another match asks for no model and draws none.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import check_mission_squad_view_026g as view
import patch_026g as base

INVOKER, DEACTIVATE = 0x3AAA20, (0x1F9520, 0x1F9525)
ADD_MODEL, REMOVE_MODEL, UPDATE_MODEL = 0x21CD0, 0x21F40, 0x22280
CLEANUPS = {ADD_MODEL: 16, REMOVE_MODEL: 8, UPDATE_MODEL: 16}
MODEL_CLASS, MODELS = 15, "props/mission/"
TURN, DATA = 0x26, 0x40                 # the command and its number: the row, and 32 for turned (mission_rule::Value)
LANE = 5
CLIENT_GAME, RENDERER_FIELD, SCENE_RENDERER_FIELD = 0x9C, 0x5360, 0x200064
RESULTS, FUNCTION = squad.SCRATCH + 0x3000, squad.SCRATCH + 0x3400
OURS, OURS_SIZE = 0x37000000, 0x300000     # the game, its renderers and the models
PAPERS, PASS, KEY, STARTS_SECOND = 1, 2, 3, 0x80
# Each row's point and kind (mission_rule::tables). The last is there only once the server turns it.
ROWS = ((0, PAPERS), (1, PASS), (1, KEY), (0, KEY | STARTS_SECOND))
NAMES = ("papers", "pass", "key", "key")
MISSION = squad.MISSION[0], *rule.mission(2, 1)[1:], (24, b"".join(struct.pack("<HB", *row) for row in ROWS))


def place_of(point):
    """Where a row at this point of check_mission_rule_026g.py's stands, and how its model is turned."""
    x, y, z, yaw = struct.unpack("<3hB", rule.point(point))
    sin, cos = math.sin(yaw * math.tau / 256), math.cos(yaw * math.tau / 256)
    return tuple(map(rule.near, (0.02 * x, 0.02 * y, 0.02 * z))), tuple(map(rule.near, (cos, sin, -sin, cos)))


class Eyes(view.Screen):
    """A game whose renderer is written down."""

    def __init__(self, exe, *entries):
        super().__init__(exe, squad.MATE, *entries)
        self.asked, self.drawn, self.models, self.waiting = [], [], {}, []
        self.emu.mem_map(OURS, OURS_SIZE)
        game, scene_renderer, renderer = OURS, OURS + 0x8000, OURS + 0x40000
        self.word(respawn.UI_WORLD + CLIENT_GAME, game)
        self.word(game + RENDERER_FIELD, renderer)
        self.word(renderer + SCENE_RENDERER_FIELD, scene_renderer)
        for address in CLEANUPS:
            self.emu.hook_add(UC_HOOK_CODE, self._present, begin=address, end=address)

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.text(self.read(request)).decode()
        if path.startswith(MODELS):
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (MODEL_CLASS, 1)
            name = path.removeprefix(MODELS)
            self.asked.append(name)
            self.waiting.append((name, self.read(self.read(sp + 4), 0x20)))
        self.leave(emu, 0)

    def _present(self, emu, address, *_):
        reference = emu.reg_read(UC_X86_REG_EAX)
        instance = self.read(reference)
        name, model = self.models[instance]
        if address == REMOVE_MODEL:
            self.drawn.append(("out", name, model))
        else:
            matrix = self.read(self.read_stack(3), 64)
            values = struct.unpack("<16f", matrix)
            at = tuple(map(rule.near, values[12:15]))
            turned = tuple(map(rule.near, (values[0], values[2], values[8], values[10])))
            self.drawn.append(("in", name, model, at, turned))
        emu.mem_write(instance + 0x10D, bytes([address != REMOVE_MODEL]))
        self.leave(emu, CLEANUPS[address])

    def read_stack(self, number):
        return self.read_word(self.emu.reg_read(UC_X86_REG_ESP) + 4 * number)

    def read_word(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def arrive(self):
        """The queries' callbacks, by the game's own invoker of them."""
        waiting, self.waiting = self.waiting, []
        for name, function in waiting:
            number = len(self.models)
            model = OURS + 0x20000 + 0x400 * number
            instance = model + 0x200
            self.models[instance] = (name, number)
            self.word(model + 0x108, instance)
            self.word(RESULTS + 0x38, 1)
            self.word(RESULTS + 0x12C, model)
            self.emu.mem_write(FUNCTION, function)
            sp = squad.hide.STACK + 0x8000
            self.emu.mem_write(sp, struct.pack("<3I", respawn.RETURN, FUNCTION + 8, RESULTS))
            self.run(INVOKER, (respawn.RETURN,), sp, squad.hide.GAME)
            assert self.stopped == respawn.RETURN, hex(self.stopped or 0)

    def frame(self):
        """A frame after the simulation's move: what the renderer is given in it."""
        self.drawn = []
        self.goes_past(view.MOVED, {UC_X86_REG_EBX: respawn.UI_WORLD})
        return self.drawn

    def leaves(self):
        self.drawn = []
        self.goes_past(DEACTIVATE, {UC_X86_REG_ECX: respawn.UI_WORLD})
        return self.drawn


class Match:
    def __init__(self, exe, *entries):
        self.time, self.values = 100_000, []
        self.game = Eyes(exe, *entries)
        self.plays(100)

    def plays(self, ms):
        for _ in range(ms // rule.TICK_MS):
            self.time += rule.TICK_MS
            self.game.tick(self.time)

    def turns(self, row, turned):
        """A command of the match server's, played."""
        self.values += [(self.time + 50, TURN), (self.time + 100, DATA | row | turned << 5)]
        self.game.lanes({LANE: self.values})
        self.plays(200)


def stands(number, row):
    return ("in", NAMES[row], number, *place_of(ROWS[row][0]))


def lies_and_is_taken(exe):
    match = Match(exe, *MISSION)
    game = match.game
    assert game.frame() == [] and game.asked == list(NAMES[:3]), game.asked
    game.arrive()
    assert game.frame() == [stands(row, row) for row in range(3)], game.drawn
    assert game.frame() == [] and game.asked == list(NAMES[:3]), "nothing has changed"
    print("ok: each row's model is asked for once and stands at its point, turned as the point looks")

    before = game.serialize()
    match.turns(1, True)
    assert game.frame() == [("out", "pass", 1)], game.drawn
    assert game.frame() == []
    taken = game.serialize()
    match.turns(3, True)
    assert game.frame() == [] and game.asked[-1] == "key", "its own instance, asked for when first seen"
    game.arrive()
    assert game.frame() == [stands(3, 3)], game.drawn
    match.turns(1, False)
    assert game.frame() == [stands(1, 1)], game.drawn
    print("ok: a turned row leaves the scene and comes back turned back, and one that begins unseen comes in")

    game.load(taken)
    assert sorted(game.frame()) == [("out", "key", 3), ("out", "pass", 1)], game.drawn
    game.load(before)
    assert game.frame() == [stands(1, 1)], game.drawn
    print("ok: a world from before a thing was taken puts it back")

    late = Eyes(exe, *MISSION)
    late.load(taken)
    late.frame()
    late.arrive()
    assert late.frame() == [stands(0, 0), ("in", "key", 1, *place_of(1))], late.drawn
    print("ok: a game that comes in shows what the others show")

    assert sorted(game.leaves()) == [("out", "key", 2), ("out", "papers", 0), ("out", "pass", 1)], game.drawn
    assert game.leaves() == []
    print("ok: the match's scene that is left keeps nothing of ours")


def other_matches(exe):
    for entries in (squad.MISSION, ()):
        match = Match(exe, *entries)
        assert match.game.frame() == [] and match.game.leaves() == [] and not match.game.asked, entries
    print("ok: a mission without such things, and another match, ask for no model and draw none")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    lies_and_is_taken(exe)
    other_matches(exe)


if __name__ == "__main__":
    main()
