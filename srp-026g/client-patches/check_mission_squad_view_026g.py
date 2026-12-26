#!/usr/bin/env python3
"""Patch 610 (mission_squad_view): what a player of a mission sees and does while his squad has fallen
(docs/notes/client_patch.md).

    python check_mission_squad_view_026g.py <original survarium.exe>

Requires Python `unicorn`. The two players of check_mission_squad_026g.py, seen from the game of either. The game's own
code runs around the patch's places: the icons' update (0x23B206), a frame's keys (0x241170) and the end of the
simulation's move (0x1F7C3C). Played for the game are the key's state, a player asked for by his place, a translated
word and the two changes of the camera, which are written down; so is what the movies are told.

1. The hud movie and the icons movie of a mate are told who lies and his seconds, each once; the hud movie too whom
   its player could help, with whose medkit, and how far the help has come. A prompt goes when he looks away.
2. The one who lies is told his own seconds and who helps him, and is seen from outside until he stands again.
3. He gives up once he has held the key for a second: from then on the key's bit is in his input. Nobody else's is.
4. When the fight is over he who lies has no seconds any more, and the key does nothing.
5. In the first frame of the next match the movies are told that all of it is over. Its opening view, which is
   from outside too, is left alone.
6. A match that was closed is forgotten: the next one's movies are told all of it anew, the unit of the seconds too,
   though they stand where the last match's stood.
7. In another match nothing is told, and neither the camera nor the input is touched.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import patch_026g as base

FALLEN, MATE = squad.FALLEN, squad.MATE
CLIENT_OF_A_MATCH, ACTIVE_PLAYER = 0x9FFB14, 0x27A9C0
# get_active_player of a recording's client (vtable 0x9FF344 +50h), asked by the frame's keep-apart (patch 647)
REPLAY_ACTIVE_PLAYER = 0x26D6A0
QUERY = 0xE5B60
# The end of the move also steps the ragdolls, which want a stack of the game's size.
FRAME_STACK, FRAME_STACK_SIZE = 0x3E100000, 0x100000
ACTION_PRESENT, TO_OUTSIDE, TO_PLAYER = 0x242460, 0x1F8190, 0x1F8200
KEYS, MOVED = (0x241170, 0x24117B), (0x1F7C3C, 0x1F7C41)
HANDLER, MASK, MODE, FIRST_PERSON, OUTSIDE = squad.SCRATCH + 0x1000, 0x33C, 0x358, 0, 3
KILL_ONESELF, SUICIDE = 0x1F, squad.GIVE_UP
TIME, NEWEST = respawn.CORE + 0x18FC0, respawn.CORE + 0x18FC4
FIGHT_ENDED = 0x14, 0x40
GFX_STRING = 6
WHOLE = 30_000                           # how long a fallen player has
CALLS = {f"root.mission_{call}": call for call in ("down", "help", "helping", "giving_up", "mate", "seconds_unit")}


class Screen(squad.Squad):
    """The game of the player at `own`."""

    def __init__(self, exe, own, *entries):
        super().__init__(exe, *entries)
        self.key_is_down, self.camera, self.told = False, [], {}
        for at, call in ((ACTION_PRESENT, self._key), (ACTIVE_PLAYER, self._player),
                         (REPLAY_ACTIVE_PLAYER, self._player), (TO_OUTSIDE, self._outside),
                         (TO_PLAYER, self._player_camera), (QUERY, self._query)):
            self.emu.hook_add(UC_HOOK_CODE, call, begin=at, end=at)
        self.emu.mem_map(FRAME_STACK, FRAME_STACK_SIZE, UC_PROT_ALL)
        self.emu.mem_write(respawn.STALE_OPTIONS + 0x577B5, b"\0")     # no roster for the others at the move's end
        self.word(respawn.CLIENT, CLIENT_OF_A_MATCH)
        self.word(respawn.CLIENT + 4, self.at(own, 0))
        self.word(HANDLER + 0x334, respawn.UI_WORLD)
        self.word(respawn.UI_WORLD + 0x4D58, HANDLER)

    def _key(self, emu, *_):
        _, action, state = struct.unpack("<3I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 12))
        down = action == KILL_ONESELF and self.key_is_down
        self.word(state, 1 if down else 0)
        emu.reg_write(UC_X86_REG_EAX, int(down))
        self.leave(emu, 12)

    def _player(self, emu, *_):
        out, place = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 8))
        player = self.at(place, 0) if place in (FALLEN, MATE) else 0
        if player:
            self.word(player + rule.REFERENCES, self.read(player + rule.REFERENCES) + 1)
        self.word(out, player)
        emu.reg_write(UC_X86_REG_EAX, out)
        self.leave(emu, 8)

    def _query(self, emu, *_):
        """Another patch asks for a resource of its own, which never comes."""
        self.leave(emu, 0)

    def _outside(self, emu, *_):
        assert emu.reg_read(UC_X86_REG_EDX) == respawn.UI_WORLD
        self.camera.append("outside")
        self.word(HANDLER + MODE, OUTSIDE)
        self.leave(emu, 0)

    def _player_camera(self, emu, *_):
        assert emu.reg_read(UC_X86_REG_EAX) == respawn.UI_WORLD
        self.camera.append("his own")
        self.word(HANDLER + MODE, FIRST_PERSON)
        self.leave(emu, 4)

    def shows(self, time):
        """A frame of the hud at the world's `time`: what each movie is told of the squad."""
        self.word(TIME, time)
        self.word(NEWEST, time)
        self.told = {hide.HUD_MOVIE: [], hide.ICONS_MOVIE: []}
        kept, _ = self.icons_fed()
        assert kept, "the game's own update does not go on"
        return tuple(self.told.values())

    def stub(self, emu, address, size, user):
        if address == hide.INVOKE:                       # (movie; name, result, values, count)
            name, _, values, count = struct.unpack("<4I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 16))
            name = self.text(name).decode()
            if name in CALLS:
                told = (self.value(values + 24 * at) for at in range(count))
                self.told[emu.reg_read(UC_X86_REG_ECX)].append((CALLS[name], *told))
        super().stub(emu, address, size, user)

    def value(self, at):
        """The number or the text that a movie is given in the value at `at`."""
        if self.read(at + 4) == GFX_STRING:
            return self.text(self.read(at + 8)).decode()
        return round(struct.unpack("<d", self.read(at + 8, 8))[0], 2)

    def goes_past(self, site, registers):
        start, past = site
        self.run(start, (past,), FRAME_STACK + FRAME_STACK_SIZE - 0x1000, {**hide.GAME, **registers})
        assert self.stopped == past, hex(self.stopped or 0)

    def input_after(self, ms, key):
        """The frame's keys `ms` after the last: the input's bits as the game goes on."""
        self.ticks += ms                                 # of the machine's clock, check_blackout_026g.py's
        self.key_is_down = key
        self.word(HANDLER + MASK, 0)
        self.goes_past(KEYS, {UC_X86_REG_ECX: HANDLER})
        return self.read(HANDLER + MASK)

    def looks_on(self):
        """The simulation has moved: what becomes of the camera."""
        self.camera = []
        self.goes_past(MOVED, {UC_X86_REG_EBX: respawn.UI_WORLD})
        return self.camera


class Match:
    """The match in the game of `own`, step by step."""

    def __init__(self, exe, own, entries=squad.MISSION):
        self.game = Screen(exe, own, *entries)
        self.game.medicine(MATE, squad.SCIENCE_MEDKIT, 3)
        self.time = 100_000
        self.step()
        self.shows()

    def step(self, ms=rule.TICK_MS):
        for _ in range(ms // rule.TICK_MS):
            self.time += rule.TICK_MS
            self.game.tick(self.time)

    def shows(self):
        return self.game.shows(self.time)

    def is_over(self):
        """The match server ends the fight."""
        self.game.lanes({5: [(self.time + rule.TICK_MS * (at + 1), value) for at, value in enumerate(FIGHT_ENDED)]})
        self.step(2 * rule.TICK_MS)

    def he_falls(self):
        self.game.killed(FALLEN, self.time)
        self.step()


def a_mates_screen(exe):
    match = Match(exe, MATE)
    match.he_falls()
    lies = ("mate", FALLEN, 30_000)
    assert match.shows() == ([("help", FALLEN, 2), lies], [lies]), "whom he sees fall"
    assert match.shows() == ([], []), "told once"
    match.game.looks(MATE, 1.0, -1.6, 0.0)
    assert match.shows() == ([("help", -1, 0)], [])
    match.game.looks(MATE, -1.0, -1.6, 0.0)
    match.game.medicine(FALLEN, squad.MEDIKIT, 1)
    assert match.shows() == ([("help", FALLEN, 1)], [])
    match.game.holds(MATE, squad.USE)
    match.step()
    match.step(2_500)
    seconds = ("mate", FALLEN, 28_000)
    assert match.shows() == ([("help", -1, 0), ("helping", FALLEN, 0.5), seconds], [seconds])
    match.step(2_500)
    up = ("mate", FALLEN, -1)
    assert match.shows() == ([("helping", -1, 0), up], [up])
    assert match.game.looks_on() == [], "his camera is his own"
    assert match.game.input_after(16, True) == match.game.input_after(2_000, True) == 0, "the key of one who stands"
    print("ok: a mate is told who lies and for how long, whom he could help with whose medkit and how far he has come, once each")


def his_own_screen(exe):
    match = Match(exe, FALLEN)
    assert match.game.looks_on() == []
    match.he_falls()
    assert match.shows() == ([("down", 30_000, WHOLE)], [])
    assert match.game.looks_on() == ["outside"] and match.game.looks_on() == []
    match.game.holds(MATE, squad.USE)
    match.step(rule.TICK_MS + 2_500)
    assert match.shows() == ([("down", 28_000, WHOLE), ("helping", MATE, 0.5)], [])
    match.step(2_500)
    assert match.shows() == ([("down", -1, WHOLE), ("helping", -1, 0)], [])
    assert match.game.looks_on() == [], "he still gets up"
    match.step(squad.RISE)
    assert match.game.looks_on() == ["his own"] and match.game.looks_on() == []
    print("ok: he who lies has his seconds and who helps him, and is seen from outside until he stands")


def the_key(exe):
    match = Match(exe, FALLEN)
    match.he_falls()
    match.shows()
    assert [match.game.input_after(500, key) for key in (True, True, False, True, True)] == [0] * 5
    match.shows()
    assert match.game.input_after(400, True) == 0
    assert match.shows()[0] == [("giving_up", 0.9)]
    assert match.game.input_after(100, True) == SUICIDE
    assert match.game.input_after(16, True) == SUICIDE, "until the simulation has it"
    assert match.game.input_after(16, False) == 0
    assert match.shows()[0] == [("giving_up", 0)]
    print("ok: he gives up once he has held the key for a second, and not by several short presses")


def after_the_fight(exe):
    match = Match(exe, FALLEN)
    match.he_falls()
    match.shows()
    match.is_over()
    assert match.shows() == ([("down", -2, WHOLE)], []), "he lies, and his time has no end"
    match.step(squad.DOWN)
    assert match.shows() == ([], [])
    assert match.game.input_after(16, True) == match.game.input_after(2_000, True) == 0
    assert match.game.looks_on() == ["outside"], "he still lies"

    match = Match(exe, MATE)
    match.he_falls()
    match.shows()
    match.is_over()
    told = ("mate", FALLEN, 0)
    assert match.shows() == ([told], [told])
    print("ok: once the fight is over he who lies has no seconds, and the key does nothing")


def the_next_match(exe):
    for entries in ((), squad.MISSION):
        match = Match(exe, MATE)
        match.he_falls()
        match.game.holds(MATE, squad.USE)
        match.step(1_000)
        match.shows()
        match.game.begin(*entries)
        nothing = ("mate", FALLEN, -1)
        assert match.shows() == ([("helping", -1, 0), nothing], [nothing]), entries
        assert match.shows() == ([], [])
    print("ok: what the movies were told of a match is taken back in the first frame of the next one")

    # He leaves as he lies, or as he gets up; the next match begins with its own view from outside.
    for gets_up in (False, True):
        for begin in (rule.Game.begin, rule.Game.begin_replay):
            for entries in ((), squad.MISSION):
                match = Match(exe, FALLEN)
                match.he_falls()
                assert match.game.looks_on() == ["outside"]
                if gets_up:
                    match.game.holds(MATE, squad.USE)
                    match.step(squad.HELP + 2 * rule.TICK_MS)
                    assert match.game.looks_on() == []
                begin(match.game, *entries)
                assert match.game.looks_on() == match.game.looks_on() == [], (gets_up, begin.__name__, entries)
                assert match.game.read(HANDLER + MODE) == OUTSIDE
    print("ok: the opening view of the next match is its own, whoever lay when the last one was left")


def a_closed_match(exe):
    match = Match(exe, MATE)
    match.he_falls()
    seen = match.shows()
    match.game.match_closes()
    match.game.begin(*squad.MISSION)
    told, (unit, *mates) = match.shows()
    assert (told, unit[0], mates) == ([], "seconds_unit", []), (told, unit, mates)
    match.he_falls()
    assert match.shows() == seen
    match.game.match_closes()
    match.game.begin()
    assert match.shows() == ([], [])
    print("ok: after a match's close the next one's movies are told all of it anew, wherever they stand")


def in_another_match(exe):
    match = Match(exe, FALLEN, entries=())
    match.he_falls()
    assert match.shows() == ([], []) and match.game.looks_on() == []
    assert match.game.input_after(16, True) == match.game.input_after(2_000, True) == 0
    print("ok: in another match nothing is told and nothing touched")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_mates_screen(exe)
    his_own_screen(exe)
    the_key(exe)
    after_the_fight(exe)
    the_next_match(exe)
    a_closed_match(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
