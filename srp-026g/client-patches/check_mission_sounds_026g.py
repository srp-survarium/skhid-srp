#!/usr/bin/env python3
"""Patch 614 (mission_sounds): a mission's bell, or another of its sounds, is heard from its place (docs/notes/client_patch.md).

    python check_mission_sounds_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_squad_view_026g.py with bells at two points. The rule's tick and the
end of the simulation's move (0x1F7C3C) run as the game's own code; a take's files that are looked for, and a take that is asked for
(0xE5B60), are there at once, and what the game's play_sound (0x25B940) is given is written down, as is a voice of a sound
that goes on: a proxy of emit_point_sound (0x65670), placed (0x5B200) and played (0x5ABA0), its quiet (+3Ah) and its end
(0x5B390).

1. A bell that the match server begins is heard eight times, 750 ms apart, from its own point: the seven strikes and
   the stroke that rings out. The other bell is silent until it is begun.
2. A game that comes in hears the strokes from the next one on, and nobody hears one twice; so too in the
   second mission of a game, whose takes are there already and whose last match had a bell that was begun later.
3. A game whose world is sent anew in the middle of a stroke, its clock at 50 ms for a frame, hears no stroke twice. A
   recording that is wound back plays them again.
4. A bell that is ended falls silent, and one begun anew rings from its first stroke.
5. A cut cable is heard once from its point: the blade, then the crackle of the game's own current.
6. A mission without a sound plays none (its takes are asked for, for its men's own noises), and another match asks
   for none.
7. A game whose data lacks a take's files never asks for that take as a sound (the sound's cook faults on a missing file) and
   hears the others.
8. The game answers a query within the call for what it has in memory, so the patches' callbacks run inside their own
   queries: the bells are heard as ever, and a line of text with a recording (patch 625, the panel's link, patch 601) is
   looked for and asked for, and one without is not. A patch that asked while it held a lock of its own would take it
   again and close the game.
9. A fire that crackles is heard every 5.5 s from the takes of pack mission-camp-sounds, never the same twice in a
   row, each take in a voice of its own, the one before it kept beside it.
10. A fire that is ended is silent within 0.35 s: its voices are quieted step by step and let go.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_free_for_all_026g as respawn
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import check_mission_squad_view_026g as view
import patch_026g as base

INVOKER, PLAY_SOUND = 0x3AAA20, 0x25B940
CLIENT_OF_A_RECORDING = 0x9FF344
EMIT_POINT, SET_POSITION, PLAY_VOICE, FREE_VOICE = 0x65670, 0x5B200, 0x5ABA0, 0x5B390
VOICE_POPS = {EMIT_POINT: 8, SET_POSITION: 4, PLAY_VOICE: 12, FREE_VOICE: 0}
SOUND_SCENE_FIELD, GAME_FIELD, SOUND_WORLD_FIELD, LOGIC_USER_FIELD = 0x94, 0x9C, 0x5350, 0xB0
PROXY_REFERENCES, PROXY_QUIET, PROXY_SIZE, SILENT = 0x28, 0x3A, 0x100, 0xFFFF
SINGLE_SOUND, RAW_DATA, TAKES = 256, 3, "props/alarm_bell_srp/"
FOLDER, ENDS = "resources/sounds/single/", (".high.ogg", ".high.rms")
ORDER = ("strike_0", "strike_1", "strike_2", "strike_3", "strike_0", "strike_1", "strike_2", "ring_out")
STROKES, EVERY = len(ORDER), 750
CUT = ("material/melee_hit/metal_thin_hit/melee_metal_thin_01", "devices/electric_device_charger/random_work_01")
CUT_EVERY = 300
CAMP, FIRE_TAKES, FIRE_EVERY = "props/mission_camp_srp/", 3, 5_500
BEGIN, END, NUMBER = 0x16, 0x17, 0x40   # a sound's commands and its number (mission_rule::Value)
LANE = 5
SOUNDS, RESULTS, FUNCTION = squad.SCRATCH + 0x2000, squad.SCRATCH + 0x3000, squad.SCRATCH + 0x3800
# A query answered within the call: its results, its function and the code that calls them, a slot a query.
AT_ONCE, SLOT, SLOTS = 0x3D000000, 0x1000, 0x100
# The dispatch of a match message and its end, and the panel's lines (check_mission_panel_026g.py).
DISPATCH, TAKEN, PANEL_LINES = 0x27A31F, 0x27A72C, 0xF6
MESSAGE = AT_ONCE + SLOT * SLOTS
# The game world's sound scene, the game's sound world and its logic user, and the proxies, one after another.
SOUNDING, PROXIES, MOST_PROXIES = AT_ONCE + 0x200000, AT_ONCE + 0x210000, 0x100
# A line of text's recording, in the folder of an English game.
TEXTS, LINE = "vo/srp_test/", "vo/srp_test/hawk/en/this_way_1a2b"
# Two bells, each at a point of its own (check_mission_rule_026g.py's point).
POINT = [tuple(rule.near(0.02 * step) for step in struct.unpack("<3hb", rule.point(row))[:3]) for row in range(2)]
CABLE_CUT, FIRE = 2, 5                                  # mission_rule::SoundKind
SOUND_ROWS = ((0, rule.BELL), (1, rule.BELL), (0, CABLE_CUT), (1, FIRE))   # the point and the kind of each
MISSION = squad.MISSION[0], *rule.mission(len(POINT), 1)[1:], (18, b"".join(struct.pack("<HB", *row) for row in SOUND_ROWS))


class Ears(view.Screen):
    """A game that hears."""

    lacks = frozenset()                                 # the takes whose files its data does not have
    at_once = False                                     # whether it answers a query within the call

    def __init__(self, exe, *entries):
        super().__init__(exe, squad.MATE, *entries)
        self.asked, self.heard, self.takes = [], [], {}
        self.looked, self.sounds_asked = [], []
        self.answered = 0
        self.emu.mem_map(AT_ONCE, SLOT * SLOTS + 0x1000, UC_PROT_ALL)
        self.emu.hook_add(UC_HOOK_CODE, self._play, begin=PLAY_SOUND, end=PLAY_SOUND)
        self.emu.mem_map(SOUNDING, PROXIES - SOUNDING + PROXY_SIZE * MOST_PROXIES, UC_PROT_ALL)
        game = self.read(respawn.UI_WORLD + GAME_FIELD)
        self.word(respawn.UI_WORLD + SOUND_SCENE_FIELD, SOUNDING + 0x1000)
        self.word(game + SOUND_WORLD_FIELD, SOUNDING)
        self.word(SOUNDING + LOGIC_USER_FIELD, SOUNDING + 0x2000)
        self.voices = []                                # each proxy's take and place, in the order made
        self.let_go = set()
        for address in VOICE_POPS:
            self.emu.hook_add(UC_HOOK_CODE, self._voice, begin=address, end=address)

    def path(self, at):
        """A path, whole: a file's is longer than the names that text() reads."""
        return bytes(self.emu.mem_read(self.read(at), 128)).split(b"\0")[0].decode()

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.path(request)
        take = path.removeprefix(FOLDER).removesuffix(ENDS[0])
        if path.startswith(FOLDER) and (take.startswith((TAKES, CAMP, TEXTS)) or take in CUT):
            # the look: both files, as plain bytes, in one query
            assert emu.reg_read(UC_X86_REG_ECX) == len(ENDS)
            assert [self.path(request + 8 * at) for at in range(2)] == [FOLDER + take + end for end in ENDS]
            assert [self.read(request + 8 * at + 4) for at in range(2)] == [RAW_DATA] * 2
            function = self.read(self.read(sp + 4), 0x20)
            if self.at_once:
                return self.answers(emu, lambda *to: self.found(take not in self.lacks, function, *to))
            self.looked.append((take, function))
        elif path.startswith((TAKES, CAMP, TEXTS)) or path in CUT:
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (SINGLE_SOUND, 1)
            name, function = path.removeprefix(TAKES), self.read(self.read(sp + 4), 0x20)
            self.sounds_asked.append(name)
            if self.at_once:
                return self.answers(emu, lambda *to: self.arrives(name, function, *to))
            self.asked.append((name, function))
        self.leave(emu, 0)

    def answers(self, emu, callback):
        """The query calls its callback before it returns: code that calls the game's invoker and returns to the asker."""
        assert self.answered < SLOTS
        slot = AT_ONCE + SLOT * self.answered
        self.answered += 1
        results, function, code = slot, slot + 0x800, slot + 0x900
        callback(results, function)
        emu.mem_write(code, bytes.fromhex("6089e5") + b"\x68" + struct.pack("<I", results) + b"\x68"
                      + struct.pack("<I", function + 8) + b"\xb8" + struct.pack("<I", INVOKER)
                      + bytes.fromhex("ffd089ec61c3"))
        emu.reg_write(UC_X86_REG_EAX, 0)
        emu.reg_write(UC_X86_REG_EIP, code)

    def _play(self, emu, *_):
        assert emu.reg_read(UC_X86_REG_ECX) == respawn.UI_WORLD
        sound, at = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 8))
        point = struct.unpack("<3f", emu.mem_read(at, 12))
        self.heard.append((self.takes[self.read(sound)], tuple(map(rule.near, point))))
        self.leave(emu, 8)

    def _voice(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        argument = lambda number: self.read(sp + 4 * number)
        if address == EMIT_POINT:
            assert len(self.voices) < MOST_PROXIES
            proxy = PROXIES + PROXY_SIZE * len(self.voices)
            self.word(proxy + PROXY_REFERENCES, 1)      # the one reference, the voice's
            self.voices.append([self.takes[emu.reg_read(UC_X86_REG_ECX)], None])
            self.word(argument(1), proxy)
            emu.reg_write(UC_X86_REG_EAX, argument(1))
        else:
            number = (emu.reg_read(UC_X86_REG_ECX) - PROXIES) // PROXY_SIZE
            if address == SET_POSITION:
                self.voices[number][1] = tuple(map(rule.near, struct.unpack("<3f", emu.mem_read(argument(1), 12))))
            elif address == PLAY_VOICE:
                assert argument(1) == 0, "once: the next stroke is the game's own"
                self.heard.append(tuple(self.voices[number]))
            else:
                assert number not in self.let_go, "let go once"
                self.let_go.add(number)
        self.leave(emu, VOICE_POPS[address])

    def sounding(self):
        """The voices that are held, each with how much of it is not heard."""
        return {number: struct.unpack("<H", self.emu.mem_read(PROXIES + PROXY_SIZE * number + PROXY_QUIET, 2))[0]
                for number in range(len(self.voices)) if number not in self.let_go}

    def is_told(self, line):
        """A line of the match server's for the panel arrives."""
        payload = bytes([PANEL_LINES, 2]) + line.encode() + b"\0"
        self.emu.mem_write(MESSAGE + 0x100, payload)
        for offset, value in ((0, MESSAGE + 0x100), (4, MESSAGE + 0x101), (8, len(payload))):
            self.word(MESSAGE + offset, value)
        sp = squad.hide.STACK + 0x8000
        self.run(DISPATCH, (TAKEN,), sp, {**squad.hide.GAME, UC_X86_REG_EAX: PANEL_LINES, UC_X86_REG_ECX: PANEL_LINES,
                                          UC_X86_REG_EBX: MESSAGE, UC_X86_REG_ESI: respawn.CLIENT,
                                          UC_X86_REG_EDI: 0, UC_X86_REG_EBP: sp + 0x100})
        assert self.stopped == TAKEN, hex(self.stopped or 0)

    def frame(self, time):
        """A frame at the world's newest `time`; what it looks for and asks for comes back at once. What is heard in it."""
        self.word(view.NEWEST, time)
        self.asked, self.heard, self.looked = [], [], []
        self.goes_past(view.MOVED, {UC_X86_REG_EBX: respawn.UI_WORLD})
        for take, function in self.looked:
            self.found(take not in self.lacks, function)
        for take, function in self.asked:
            self.arrives(take, function)
        return [(time, *what) for what in self.heard]

    def arrives(self, take, function, results=RESULTS, at=None):
        """The query's callback, by the game's own invoker of it; `at` for one that the query calls itself."""
        sound = SOUNDS + 0x100 * (len(self.takes) + 1)
        self.takes[sound] = take
        self.word(sound + 0xD0, 1)
        for offset, value in ((0x38, 1), (0x12C, sound)):
            self.word(results + offset, value)
        self.calls_back(function, results, at)

    def found(self, there, function, results=RESULTS, at=None):
        """The look's callback: both files' results, 0 for one that is not there."""
        for offset, value in ((0x38, 2), (0x128, int(there)), (0x408, int(there))):
            self.word(results + offset, value)
        self.calls_back(function, results, at)

    def calls_back(self, function, results, at):
        if at is not None:                              # the query's own code calls it
            self.emu.mem_write(at, function)
            return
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
        assert match.plays(3_000) == [[]] and bool(match.games[0].takes) == bool(entries), entries
    print("ok: a mission without a sound plays none, and another match asks for no take either")


def a_fire(exe):
    match = Match(exe, *MISSION)
    begun = match.says(BEGIN, 3)
    (heard,) = match.plays(4 * FIRE_EVERY)
    takes = [take for _, take, _ in heard]
    assert [time for time, _, _ in heard] == [math.ceil((begun + FIRE_EVERY * n) / rule.TICK_MS) * rule.TICK_MS
                                              for n in range(4)], heard
    assert all(point == POINT[1] for _, _, point in heard), heard
    assert set(takes) <= {f"{CAMP}fire_crackle_{n}" for n in range(1, FIRE_TAKES + 1)}, takes
    assert all(one != next_one for one, next_one in zip(takes, takes[1:])), takes
    game = match.games[0]
    assert game.sounding() == {2: 0, 3: 0}, game.sounding()
    print("ok: a fire crackles on from its point, never the same take twice in a row, the last two takes' voices held")

    ended = match.says(END, 3)
    quiets = []
    while match.time < ended + 500:
        assert match.plays(rule.TICK_MS) == [[]]
        quiets.append(game.sounding())
    fading = [held for held in quiets if held and held != {2: 0, 3: 0}]
    levels = [held[3] for held in fading]
    assert all(held[2] == held[3] for held in fading) and levels == sorted(set(levels)), quiets
    assert len(levels) >= 4 and 0 < levels[0] and levels[-1] < SILENT, levels
    assert quiets[-1] == {} and len(fading) * rule.TICK_MS <= 300, quiets
    assert match.plays(2 * FIRE_EVERY) == [[]]
    print("ok: a fire that is ended is quieted step by step and its voices are let go within 0.35 s")


class Short(Ears):
    """A game without the bell's second take and one of the fire's: it looks for every take as the match begins."""

    lacks = frozenset({TAKES + ORDER[1], CAMP + "fire_crackle_1"})


class ShortOfATake(Match):
    game = Short


def a_missing_take(exe):
    match = ShortOfATake(exe, *MISSION)
    game = match.games[0]
    begun = match.says(BEGIN, 0)
    (heard,) = match.plays(10_000)
    assert heard == [stroke for stroke in strokes(begun, 0) if stroke[1] != ORDER[1]], heard
    assert ORDER[1] not in game.sounds_asked and ORDER[0] in game.sounds_asked, game.sounds_asked
    assert not game.lacks & set(game.sounds_asked) and CAMP + "fire_crackle_2" in game.sounds_asked, game.sounds_asked
    print("ok: a take whose files the data lacks is never asked for as a sound, and the others are heard")


class AtOnce(Ears):
    """A game that has in memory what it is asked for."""

    at_once = True
    lacks = frozenset({LINE + "_missing"})


class AnswersAtOnce(Match):
    game = AtOnce


def answers_within_the_call(exe):
    match = AnswersAtOnce(exe, *MISSION)
    game = match.games[0]
    begun = match.says(BEGIN, 0)
    (heard,) = match.plays(10_000)
    assert heard == strokes(begun, 0), heard
    for line in (LINE + "_missing", LINE, LINE):
        game.is_told("V -|" + line.removeprefix(TEXTS).replace("/en/", "/"))
        match.plays(500)
    assert [name for name in game.sounds_asked if name.startswith(TEXTS)] == [LINE, LINE], game.sounds_asked
    print("ok: a game that answers within the call hears the bells, and is asked for the recording of a line that has one")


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
    a_missing_take(exe)
    answers_within_the_call(exe)
    a_fire(exe)


if __name__ == "__main__":
    main()
