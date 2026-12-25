#!/usr/bin/env python3
"""Patch 614 (mission_sounds): a mission's bell, or another of its sounds, is heard from its place (docs/notes/client_patch.md).

    python check_mission_sounds_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_squad_view_026g.py with bells at two points. The rule's tick and the
end of the simulation's move (0x1F7C3C) run as the game's own code; a take that is asked for (0xE5B60) is there at once, and what
the game's play_sound (0x25B940) is given is written down.

1. A bell that the match server begins is heard eight times, 750 ms apart, from its own point: the seven strikes and
   the stroke that rings out. The other bell is silent until it is begun.
2. A game that comes in hears the strokes from the next one on, and nobody hears one twice; so too in the
   second mission of a game, whose takes are there already and whose last match had a bell that was begun later.
3. A game whose world is sent anew in the middle of a stroke, its clock at 50 ms for a frame, hears no stroke twice. A
   recording that is wound back plays them again.
4. A bell that is ended falls silent, and one begun anew rings from its first stroke.
5. A cut cable is heard once from its point: the blade, then the crackle of the game's own current.
6. A mission without a sound asks for no take, and another match for none and plays none.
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

INVOKER, PLAY_SOUND = 0x3AAA20, 0x25B940
CLIENT_OF_A_RECORDING = 0x9FF344
SINGLE_SOUND, TAKES = 256, "props/alarm_bell_srp/"
ORDER = ("strike_0", "strike_1", "strike_2", "strike_3", "strike_0", "strike_1", "strike_2", "ring_out")
STROKES, EVERY = len(ORDER), 750
CUT = ("material/melee_hit/metal_thin_hit/melee_metal_thin_01", "devices/electric_device_charger/random_work_01")
CUT_EVERY = 300
BEGIN, END, NUMBER = 0x16, 0x17, 0x40   # a sound's commands and its number (mission_rule::Value)
LANE = 5
SOUNDS, RESULTS, FUNCTION = squad.SCRATCH + 0x2000, squad.SCRATCH + 0x3000, squad.SCRATCH + 0x3400
# Two bells, each at a point of its own (check_mission_rule_026g.py's point).
POINT = [tuple(rule.near(0.02 * step) for step in struct.unpack("<3hb", rule.point(row))[:3]) for row in range(2)]
CABLE_CUT = 2                                           # mission_rule::SoundKind
SOUND_ROWS = ((0, rule.BELL), (1, rule.BELL), (0, CABLE_CUT))   # the point and the kind of each
MISSION = squad.MISSION[0], *rule.mission(len(POINT), 1)[1:], (18, b"".join(struct.pack("<HB", *row) for row in SOUND_ROWS))


class Ears(view.Screen):
    """A game that hears."""

    def __init__(self, exe, *entries):
        super().__init__(exe, squad.MATE, *entries)
        self.asked, self.heard, self.takes = [], [], {}
        self.emu.hook_add(UC_HOOK_CODE, self._play, begin=PLAY_SOUND, end=PLAY_SOUND)

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.text(self.read(request)).decode()
        if path.startswith(TAKES) or path in CUT:
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (SINGLE_SOUND, 1)
            self.asked.append((path.removeprefix(TAKES), self.read(self.read(sp + 4), 0x20)))
        self.leave(emu, 0)

    def _play(self, emu, *_):
        assert emu.reg_read(UC_X86_REG_ECX) == respawn.UI_WORLD
        sound, at = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 8))
        point = struct.unpack("<3f", emu.mem_read(at, 12))
        self.heard.append((self.takes[self.read(sound)], tuple(map(rule.near, point))))
        self.leave(emu, 8)

    def frame(self, time):
        """A frame at the world's newest `time`; a take that it asks for is there at once. What is heard in it."""
        self.word(view.NEWEST, time)
        self.asked, self.heard = [], []
        self.goes_past(view.MOVED, {UC_X86_REG_EBX: respawn.UI_WORLD})
        for take, function in self.asked:
            self.arrives(take, function)
        return [(time, *what) for what in self.heard]

    def arrives(self, take, function):
        """The query's callback, by the game's own invoker of it."""
        sound = SOUNDS + 0x100 * (len(self.takes) + 1)
        self.takes[sound] = take
        self.word(sound + 0xD0, 1)
        for at, value in ((0x38, 1), (0x12C, sound)):
            self.word(RESULTS + at, value)
        self.emu.mem_write(FUNCTION, function)
        sp = squad.hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<3I", respawn.RETURN, FUNCTION + 8, RESULTS))
        self.run(INVOKER, (respawn.RETURN,), sp, squad.hide.GAME)
        assert self.stopped == respawn.RETURN, hex(self.stopped or 0)


class Match:
    """The match in the games that are in it."""

    game = Ears

    def __init__(self, exe, *entries, games=1):
        self.exe, self.entries, self.time = exe, entries, 100_000
        self.games = [self.game(exe, *entries) for _ in range(games)]
        self.values = []
        self.plays(100)

    def says(self, command, sound):
        """A command of the match server's: its last value comes with the next step but one."""
        self.values += [(self.time + 50, command), (self.time + 100, NUMBER + sound)]
        for game in self.games:
            game.lanes({LANE: self.values})
        return self.time + 100

    def plays(self, ms):
        """Step by step, two frames each: what each game hears."""
        heard = [[] for _ in self.games]
        for _ in range(ms // rule.TICK_MS):
            self.time += rule.TICK_MS
            for game, of_it in zip(self.games, heard):
                game.tick(self.time)
                of_it += game.frame(self.time) + game.frame(self.time)
        return heard

    def comes_in(self, game=None):
        """Another game, from the world of the first: a new one, or `game` out of a match that it has left."""
        if game is None:
            game = self.game(self.exe, *self.entries)
        else:
            game.match_closes()
            game.begin(*self.entries)
        game.lanes({LANE: self.values})
        game.load(self.games[0].serialize())
        self.games.append(game)


def strokes(begun, sound, first=0, end=STROKES):
    return [(math.ceil((begun + EVERY * number) / rule.TICK_MS) * rule.TICK_MS, ORDER[number], POINT[sound])
            for number in range(first, end)]


def a_bell(exe):
    match = Match(exe, *MISSION)
    assert match.plays(2_000) == [[]], "silent until it is begun"
    begun = match.says(BEGIN, 1)
    (heard,) = match.plays(10_000)
    assert heard == strokes(begun, 1), heard
    begun = match.says(BEGIN, 0)
    (heard,) = match.plays(10_000)
    assert heard == strokes(begun, 0), heard
    print(f"ok: a bell is heard {STROKES} times, {EVERY} ms apart, from its own point, and rings out with the last stroke; so again as it is begun anew")


def who_comes_in(exe):
    match = Match(exe, *MISSION)
    begun = match.says(BEGIN, 0)
    first, = match.plays(1_200)
    match.comes_in()
    stayed, came = match.plays(9_000)
    assert first + stayed == strokes(begun, 0), (first, stayed)
    assert came == strokes(begun, 0, first=2) == stayed, (came, stayed)
    print("ok: a game that comes in while a stroke rings hears the next one, at the step in which the others do")


def a_second_mission(exe):
    last = Match(exe, *MISSION)
    last.plays(2_000)
    last.says(BEGIN, 0)
    assert last.plays(300)[0], "its first stroke"

    match = Match(exe, *MISSION)
    match.plays(1_800)
    begun = match.says(BEGIN, 0)
    match.plays(last.time + 100 - match.time)
    match.comes_in(last.games[0])
    stayed, came = match.plays(9_000)
    assert came == stayed == strokes(begun, 0, first=1), (came, stayed)
    print("ok: so does a game in its second mission, whatever it has heard in the first")


def a_world_sent_anew(exe):
    match = Match(exe, *MISSION)
    begun = match.says(BEGIN, 0)
    heard, = match.plays(950)
    assert heard == strokes(begun, 0, end=2) and match.time - heard[-1][0] < 150, heard
    game = match.games[0]
    world = game.serialize()
    assert game.frame(50) == []
    game.load(world)
    for time in (heard[0][0], heard[1][0], match.time):      # the world's own time may be long past
        assert game.frame(time) == [], time
    rest, = match.plays(9_000)
    assert heard + rest == strokes(begun, 0), rest
    print("ok: a game whose world is sent anew in the middle of a stroke hears no stroke twice")


def a_recording(exe):
    match = Match(exe, *MISSION)
    game = match.games[0]
    game.word(respawn.CLIENT, CLIENT_OF_A_RECORDING)
    begun = match.says(BEGIN, 0)
    world = game.serialize()
    heard, = match.plays(2_000)
    game.load(world)
    match.time -= 2_000
    again, = match.plays(2_000)
    assert heard == again == strokes(begun, 0, end=3), (heard, again)
    print("ok: a recording that is wound back plays the strokes again")


def the_end(exe):
    match = Match(exe, *MISSION)
    begun = match.says(BEGIN, 0)
    heard, = match.plays(2_000)
    match.says(END, 0)
    rest, = match.plays(5_000)
    assert heard + rest == strokes(begun, 0, end=3), (heard, rest)
    print("ok: a bell that is ended falls silent")


def a_cut_cable(exe):
    match = Match(exe, *MISSION)
    begun = match.says(BEGIN, 2)
    (heard,) = match.plays(5_000)
    first = math.ceil(begun / rule.TICK_MS) * rule.TICK_MS
    second = math.ceil((begun + CUT_EVERY) / rule.TICK_MS) * rule.TICK_MS
    assert heard == [(first, CUT[0], POINT[0]), (second, CUT[1], POINT[0])], heard
    print("ok: a cut cable is heard from its point, the blade and then the crackle")


def who_hears_none(exe):
    for entries in (squad.MISSION, ()):
        match = Match(exe, *entries)
        match.says(BEGIN, 0)
        assert match.plays(3_000) == [[]] and not match.games[0].takes, entries
    print("ok: a mission without a sound, and another match, ask for no take and play none")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_bell(exe)
    who_comes_in(exe)
    a_second_mission(exe)
    a_world_sent_anew(exe)
    a_recording(exe)
    the_end(exe)
    a_cut_cable(exe)
    who_hears_none(exe)


if __name__ == "__main__":
    main()
