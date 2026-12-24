#!/usr/bin/env python3
"""Patch 600 (mission_rule): a mission's rule is part of its world, the match server's commands change
it in every game alike, and each life of a body begins where it says (docs/notes/client_patch.md).

    python check_mission_rule_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own functions run whole over a made-up core of 20 places with
their lists of profile inputs: the options' read, the respawn rule's tick (0x316820) and spawn
(0x316DA0), its serialize and its deserialize. Of a player's own functions the initialize, the insert
and the remove are played for the game.

1. The crate's kept run of commands (crates/mission-rule/runs/commands.txt), its values in the lists
   from the start: after each tick the world holds the rule the crate says. So it does in a game that
   comes in from the world of any tick before, and nobody but one place is in the match.
2. What else a list holds, kit choices and other patches' values of the same tick, changes nothing;
   a match of fewer places has fewer lists, and what lies past them is not read.
3. A match is a mission by its options alone, in a live match and in a replay: by the run of its
   tables, whole. Any other saves, loads and ticks as the original does.
4. The game's check of a world (patch 87) takes a mission's world with the rule, and refuses one
   without it, with a rule that does not read, with Team Deathmatch's bytes after it, or with a rule
   in a match of Team Deathmatch.
5. The crate's kept run of lives (crates/mission-rule/runs/lives.txt): each begins at the point and in
   the kit of the rows its command named, with no protection, in a game that stayed and in one that
   has just come in, whatever kit the place chose. So does one from the last rows of full tables.
6. The game's own rule has the players' lives, those that name a row or a kit which is not there, and
   all in another match.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_world_check_026g as worlds
import patch_026g as base
from check_blackout_026g import empty_options, srpx

KEPT_RUNS = Path(__file__).resolve().parent.parent / "crates/mission-rule/runs"
TEAM_DEATHMATCH_MODE = 4
TICK_MS, PLACES, TRAPS = 50, 20, 24

TICK = 0x316820                          # thiscall (ms, time, on the grid), ret 0Ch
LISTS = respawn.CORE + 0x89D8            # the vector of lists: begin, end, the room's end, the lists
LIST_SIZE = 0x480
NODES, NODES_SIZE, NODE_SIZE = 0x36000000, 0x40000, 0x40
PLACES_END, PLACES_FIRST, PLACE_SIZE = respawn.CORE + 0x1845C, respawn.CORE + 0x18464, 0x30
IN_THE_MATCH = respawn.CORE + 0x18FD8    # a bit a place
REFERENCES = 0xD0                        # a player's: the tick takes one and gives it back
# What the patches' log takes of kernel32, by the import's slot: the code in its place.
KERNEL, CLOCK = 0x36100000, 0x36100800
WRITE_FILE = KERNEL + 0x10
KERNEL_CODE = {0x870048: (KERNEL, "b844000000c21c00"),         # CreateFileA: a handle
               0x870108: (WRITE_FILE, "b801000000c21400"),     # WriteFile, its line kept
               0x870040: (KERNEL + 0x20, "b801000000c20400"),  # CloseHandle
               0x8701B8: (KERNEL + 0x30, "b82a000000c3"),      # GetCurrentProcessId
               0x870090: (KERNEL + 0x40, "a1" + CLOCK.to_bytes(4, "little").hex() + "c3")}     # GetTickCount
# A player for each kit of a place, and the functions the respawn asks of him.
PLAYERS, PLAYER_SIZE, KITS = 0x36200000, 0x1000, 3
SELECT, SPAWN, REMOVE = 0x3171D0, 0x316DA0, 0x1F2870
STUBS = PLAYERS + PLACES * KITS * PLAYER_SIZE
RULE_TABLE, PLAYER_TABLE, MODEL_TABLE = STUBS + 0x100, STUBS + 0x200, STUBS + 0x300
INITIALIZE, INSERT, DAMAGE_MODEL, SHOW_KIT = (STUBS + 0x10 * at for at in range(4))
TIMES = respawn.RULE + 0x138             # when each place's next life begins
NEVER = 0xFFFFFFFF
UNPROTECTED = (NEVER, 0)                 # a damage model as made: until when, and the fade
KEPT_REGISTERS = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


def near(number):
    return round(number, 3)


def point(row):
    """A point's bytes: x, y and z in steps of 2 cm, and which way it looks in 256ths of a turn."""
    return struct.pack("<3hB", 100 + row, 10 - row, 32767 - 7 * row, 251 * row % 256)


def kit_of(character):
    return character % KITS


def mission(points, characters, foes=(), spares=0):
    """The options' entries of a mission whose tables have so many rows, and all the traps it can have, at its first
    point (mission_rule::tables). The characters in `foes` are of side 1, the rest of the players' side; a bit of
    `spares` a side that the traps let pass."""
    full = 36
    points = [(15, b"".join(map(point, range(first, min(first + full, points))))) for first in range(0, points, full)]
    sides = bytes(kit_of(character) | (character in foes) << 2 for character in range(characters))
    return (14, b"\x01"), *points, (16, sides), (17, struct.pack("<HB", 0, spares) * TRAPS)


MISSION = mission(1, 1)


class Game(respawn.Run):
    """A game of a match with the options' `entries`, of which one place alone is in.

    `lives`: what the places' players went through, in order: ("out", place, kit) and
    ("in", place, kit, time, feet, yaw)."""

    def __init__(self, exe, *entries):
        super().__init__(exe)
        self.emu.mem_map(NODES, NODES_SIZE, UC_PROT_ALL)
        self._make_kernel()
        self.rule([((0, 0, 0), 30)])
        self.word(respawn.RULE + 0x134, respawn.CORE)
        self.word(PLACES_END, PLACES_FIRST + PLACES * PLACE_SIZE)
        self.word(IN_THE_MATCH, 1)
        self._make_players()
        self.lanes({})
        self.begin(*entries)

    def _make_kernel(self):
        self.emu.mem_map(KERNEL, 0x1000, UC_PROT_ALL)
        for slot, (at, code) in KERNEL_CODE.items():
            self.word(slot, at)
            self.emu.mem_write(at, bytes.fromhex(code))
        self.said = []
        self.emu.hook_add(UC_HOOK_CODE, self._line, begin=WRITE_FILE, end=WRITE_FILE)

    def _line(self, emu, *_):
        text, length = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 8, 8))
        self.said.append(bytes(emu.mem_read(text, length)).decode().strip())

    def _make_players(self):
        self.emu.mem_map(PLAYERS, PLACES * KITS * PLAYER_SIZE + 0x1000, UC_PROT_ALL)
        self.lives = []
        for slot, function in ((RULE_TABLE + 0x54, SELECT), (RULE_TABLE + 0x5C, SPAWN), (RULE_TABLE + 0x60, SHOW_KIT),
                               (PLAYER_TABLE + 0x1C, INITIALIZE), (PLAYER_TABLE + 0x20, INSERT),
                               (MODEL_TABLE + 8, DAMAGE_MODEL), (respawn.RULE, RULE_TABLE)):
            self.word(slot, function)
        for at in (INITIALIZE, INSERT, DAMAGE_MODEL, SHOW_KIT, REMOVE):
            self.emu.hook_add(UC_HOOK_CODE, self._player_calls, begin=at, end=at)
        for place in range(PLACES):
            self.word(respawn.profile(place) + 0x45EC, 0)            # all of one team
            for kit in range(KITS):
                player = self.player(place, kit)
                self.word(PLACES_FIRST + place * PLACE_SIZE + 4 * kit, player)
                for at, value in ((0, PLAYER_TABLE), (REFERENCES, 1), (0x108, MODEL_TABLE), (0x10C, player + 0x800),
                                  (0x6B8, respawn.profile(place)), (0x700, player + 0x900)):
                    self.word(player + at, value)
                self.emu.mem_write(player + 0x114, bytes([place, kit]))
                # What an earlier life left there, which a game that has loaded a world does not know.
                self.emu.mem_write(player + 0x900 + 0x32C, struct.pack("<2I", 0x7FFFFFFF, 3))

    @staticmethod
    def player(place, kit):
        return PLAYERS + (place * KITS + kit) * PLAYER_SIZE

    def _player_calls(self, emu, address, *_):
        this, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        if address == SHOW_KIT:
            return self.leave(emu, 4)
        if address == DAMAGE_MODEL:
            emu.reg_write(UC_X86_REG_EAX, this - 0x108 + 0x700)
            return self.leave(emu, 0)
        place, kit = emu.mem_read(this + 0x114, 2)
        if address == INITIALIZE:                        # (time, feet, yaw, pitch)
            time, feet = struct.unpack("<2I", emu.mem_read(sp + 4, 8))
            yaw, pitch = struct.unpack("<2f", emu.mem_read(sp + 12, 8))
            assert pitch == 0
            feet = struct.unpack("<3f", emu.mem_read(feet, 12))
            self.lives.append(("in", place, kit, time, tuple(map(near, feet)), near(yaw)))
            emu.mem_write(this + 0x33C, b"\x01")
            return self.leave(emu, 16)
        assert emu.mem_read(sp + 4, 1) == b"\x01"
        emu.mem_write(this + 0x33F, bytes([address == INSERT]))
        if address == REMOVE:
            self.lives.append(("out", place, kit))
        return self.leave(emu, 4)

    def enters(self, place, time):
        self.word(IN_THE_MATCH, self.read(IN_THE_MATCH) | 1 << place)
        self.enter(place, time)

    def dies(self, place, back):
        """`back`: when the game lets him live again."""
        kit, = self.emu.mem_read(PLACES_FIRST + place * PLACE_SIZE + 0xC, 1)
        self.emu.mem_write(self.player(place, kit) + 0x33C, b"\x00")
        self.word(TIMES + 4 * place, back)

    def protection(self, place, kit):
        return struct.unpack("<2I", self.emu.mem_read(self.player(place, kit) + 0x900 + 0x32C, 8))

    def next_life(self, place):
        return self.read(TIMES + 4 * place)

    def begin(self, *entries):
        assert self.static_info(empty_options(srpx(*entries)))[0]

    def begin_replay(self, *entries):
        assert self.replay(empty_options(srpx(*entries)))[0]

    def lanes(self, inputs, places=PLACES):
        """The lists of a match of `places`; `inputs` of a place: (time, value), the oldest first."""
        first = LISTS + 0xC
        for at, value in enumerate((first, first + places * LIST_SIZE, first + PLACES * LIST_SIZE)):
            self.word(LISTS + 4 * at, value)
        self.emu.mem_write(first, bytes(PLACES * LIST_SIZE))
        node = NODES
        for place, listed in inputs.items():
            older = 0
            for time, value in listed:
                self.word(node, 0)
                self.word(node + 4, older)
                self.emu.mem_write(node + 8, bytes([value]))
                self.word(node + 0x20, time)
                if older:
                    self.word(older, node)
                older, node = node, node + NODE_SIZE
            self.word(first + place * LIST_SIZE + 8, older)
        assert node <= NODES + NODES_SIZE

    def tick(self, time):
        self.word(CLOCK, 100 * time)                     # so far apart that the log holds no line back
        sp = hide.STACK + 0x9000 - 16
        self.emu.mem_write(sp, struct.pack("<4I", respawn.RETURN, TICK_MS, time, 1))
        after, sp_after = self.run(TICK, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: respawn.RULE})
        assert self.stopped == respawn.RETURN and sp_after == sp + 16, hex(self.stopped or 0)
        assert all(after[register] == hide.GAME[register] for register in KEPT_REGISTERS)

    def load(self, world):
        assert self.deserialize(world) == len(world)


def read_run(name):
    """What comes in each tick of a run, as (what, of which place or lane, a value's byte); the last is ("world", bytes)."""
    ticks = {}
    for line in (KEPT_RUNS / name).read_text().splitlines():
        if not line.startswith("#"):
            time, *event = line.split(" ")
            ticks.setdefault(int(time), []).append(event)
    return ticks


def lanes_of(run):
    """The run's values, by the lane."""
    lanes = {}
    for time, events in run.items():
        for what, *rest in events:
            if what == "value":
                lanes.setdefault(int(rest[0]), []).append((time, int(rest[1], 16)))
    return lanes


def rules_of(run):
    """The rule after each tick from the match's start on."""
    told = {time: bytes.fromhex(events[-1][1]) for time, events in run.items()}
    first = told[min(told)]
    rule = first[:1] + bytes(len(first) - 1)             # a match begins with the version, and nothing yet
    rules = {0: rule}
    for time in range(TICK_MS, max(told) + 2 * TICK_MS, TICK_MS):
        rule = rules[time] = told.get(time, rule)
    return rules


COMMANDS = read_run("commands.txt")
LANES, RULES = lanes_of(COMMANDS), rules_of(COMMANDS)
EMPTY = RULES.pop(0)


def play(exe, plain):
    """The run in one game, and each of its ticks in another that has just loaded the world before it.
    `plain`: what the original saves of the respawn rule. What the games said in their logs."""
    stays, comes_in = Game(exe, *MISSION), Game(exe, *MISSION)
    for game in (stays, comes_in):
        game.lanes(LANES)
    for time, rule in RULES.items():
        comes_in.begin(*MISSION)                         # it knows nothing but the world it loads
        comes_in.load(stays.serialize())
        for game in (stays, comes_in):
            game.tick(time)
            assert game.serialize() == plain + rule, f"at {time} ms"
    assert stays.said == comes_in.said, (stays.said, comes_in.said)
    return stays.said


def the_kept_run(exe, plain):
    assert len(LANES) > 1, "commands on one lane alone"
    said = play(exe, plain)
    print(f"ok: {sum(map(len, LANES.values()))} values on lanes {sorted(LANES)}, all but place 0 out of the match: after "
          f"each tick the world holds the crate's rule, in a game that stayed and in one that has just come in")
    faults = ["lane 5: a command began before the one coming was whole", "lane 5: data with no command coming",
              "lane 0: another verdict than the one that stands", "lane 0: a code with data that are no command"]
    assert said == [f"srp: mission rule: {fault}" for fault in faults], said
    print("ok: what the server never sends is told in the log, once each")

    *without_traps, _ = MISSION
    game = Game(exe, *without_traps)
    game.lanes(LANES)
    for time in RULES:
        game.tick(time)
    assert "srp: mission rule: a command for trap 5, which the match has not" in game.said, game.said
    print("ok: so is a trap that the match has not")


def among_others():
    """The lists of all places with other values in each tick, before and after what a lane brings in it: kit
    choices, one no kit has, Dead Man's Switch, the shooting range's desk's."""
    others = (0, 1, 2, 3, 0x80, 0x81, 0xA5)
    crowded = {}
    for place in range(PLACES):
        listed = crowded[place] = []
        for number, time in enumerate(RULES, place):
            listed.append((time, others[number % 7]))
            listed += [(at, value) for at, value in LANES.get(place, ()) if at == time]
            listed.append((time, others[(number + 3) % 7]))
    return crowded


def what_else_a_list_holds(exe, plain):
    game = Game(exe, *MISSION)
    game.lanes(among_others())
    for time, rule in RULES.items():
        game.tick(time)
        assert game.serialize() == plain + rule, f"at {time} ms"

    few = 6
    of_few = {lane: values for lane, values in LANES.items() if lane < few}
    assert of_few and of_few != LANES
    short, whole = Game(exe, *MISSION), Game(exe, *MISSION)
    short.lanes(LANES, places=few)
    whole.lanes(of_few)
    for time in RULES:
        short.tick(time)
        whole.tick(time)
        assert short.serialize() == whole.serialize(), f"at {time} ms"
    print("ok: kit choices and other patches' values beside them change nothing; past a match's lists nothing is read")


def which_match_is_a_mission(exe, original, plain):
    stock = Game(original)
    mark, points, characters, traps = MISSION
    others = {"no entry": (), "a private room's": ((8, b"\x01"),), "another mark": ((14, b"\x00"), points, characters),
              "no tables": (mark,), "no points": (mark, characters), "no characters": (mark, points),
              "a point cut short": (mark, (points[0], points[1][:-1]), characters), "no mark": (points, characters),
              "a kit that nobody has": (mark, points, (characters[0], bytes([KITS]))),
              "a trap at no point": (mark, points, characters, (traps[0], struct.pack("<HB", 1, 0)))}
    for start in (Game.begin, Game.begin_replay):
        game = Game(exe)
        start(game, (4, b"\x2c\x01"), *MISSION)
        assert game.serialize() == plain + EMPTY
        for name, entries in others.items():
            start(game, *entries)
            for run in (game, stock):
                run.lanes(LANES)
                run.tick(TICK_MS)
            assert game.serialize() == stock.serialize() == plain, name
            game.load(plain)
    game = Game(exe, *MISSION)
    game.lanes(LANES)
    game.tick(TICK_MS)
    assert game.serialize() == plain + RULES[TICK_MS] != plain + EMPTY
    game.begin(*MISSION)
    assert game.serialize() == plain + EMPTY
    game = Game(exe, mark)
    assert game.said == ["srp: mission rule: the options' tables do not read, so the match is no mission"], game.said
    print("ok: a mission by its options alone, live and in a replay, each with a rule of its own; any other match saves "
          "and loads the original's bytes, and the log says if tables did not read")


class WorldCheck(worlds.Run):
    """The game's two loads of a world, in a match of `mode` with the options' `entries`."""

    def __init__(self, exe, mode, *entries):
        super().__init__(exe)
        self.match_context(mode)
        options, block, world = worlds.HOLDER + 0xC, srpx(*entries), worlds.GAME + 0x10000
        self.emu.mem_write(options + 0x577B5, bytes([PLACES]))
        self.emu.mem_write(worlds.WORLD, block)
        for at, value in enumerate((worlds.WORLD, worlds.WORLD, len(block))):
            self.word(worlds.FRAME - 0x2C + 4 * at, value)
        self.word(world, world + 0x8000)
        self.word(world + 0x14, world + 0x1000)
        for register, value in ((UC_X86_REG_ESI, options), (UC_X86_REG_EBP, worlds.FRAME), (UC_X86_REG_EDI, world),
                                (UC_X86_REG_ESP, worlds.FRAME - 0x100)):
            self.emu.reg_write(register, value)
        self.emu.emu_start(worlds.OPTIONS_READ, worlds.OPTIONS_READ_PAST, count=200_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == worlds.OPTIONS_READ_PAST

    def takes(self, world):
        answers = {getattr(self, path)(world)[0] == self.loaded and [call[0] for call in self.calls] == ["load"]
                   for path in ("raw", "unpacked")}
        assert len(answers) == 1, "the two loads do not agree"
        return answers.pop()


def the_world_check(exe):
    sections = worlds.sections()
    after = 5 * PLACES + 2                               # the kills, the flags
    before, tdm, end = sections[4][:-after - 12], sections[4][-after - 12:-after], sections[4][-after:]

    def world(rule):
        """A world with `rule` as its mode's, after the respawn rule."""
        of_rule = [*sections[:4], before + rule + end, *sections[5:]]
        return worlds.state(worlds.body([(0, worlds.player(), None)], of_rule))

    rules = sorted(set(RULES.values()))
    in_a_mission, of_one_row = (WorldCheck(exe, worlds.MISSION_MODE, *mission(*rows)) for rows in ((1024, 64), (1, 1)))
    plain = WorldCheck(exe, TEAM_DEATHMATCH_MODE)
    assert all(in_a_mission.takes(world(rule)) for rule in (EMPTY, *rules))
    assert of_one_row.takes(world(EMPTY)) and plain.takes(world(tdm))
    another_version = bytes([EMPTY[0] + 1]) + EMPTY[1:]
    for name, check, rule in (("a mission's without it", in_a_mission, b""), ("a mission's as Team Deathmatch's", in_a_mission, tdm),
                              ("one with the tickets after it", in_a_mission, EMPTY + tdm),
                              ("one of another version", in_a_mission, another_version), ("one that is cut", in_a_mission, EMPTY[:-1]),
                              ("one with a life of no row", of_one_row, RULES[max(RULES)]),
                              ("one in Team Deathmatch", plain, EMPTY), ("one before the tickets", plain, EMPTY + tdm)):
        assert not check.takes(world(rule)), name
    print(f"ok: the game takes a mission's world with its rule ({len(rules) + 1} of them), and refuses one without it, of "
          f"another version, cut, with the tickets, in Team Deathmatch, or with a life whose rows are in no table of the match")


def life(place, time, row, character):
    """What the place's player goes through as his life begins from these rows."""
    *steps, heading = struct.unpack("<3hb", point(row))
    return "in", place, kit_of(character), time, tuple(near(0.02 * step) for step in steps), near(heading * math.tau / 256)


def each_life_begins_as_commanded(exe):
    run = read_run("lives.txt")
    # By the tick, for each place that enters in it: the rows that the last command for the place named.
    begins = {500: {1: (0, 0), 2: (1, 1)}, 1100: {2: (2, 2)}, 1300: {1: (1, 0)}, 1900: {1: (0, 1)}}
    stays, comes_in = games = [Game(exe, *mission(3, 3)) for _ in range(2)]
    for game in games:
        game.lanes({**lanes_of(run), 1: [(450, 2)]})     # place 1 chooses a kit, which is not its character's
    worn = {}
    for time in range(TICK_MS, max(run) + TICK_MS, TICK_MS):
        comes_in.begin(*mission(3, 3))           # it knows nothing but the world it loads
        comes_in.load(stays.serialize())
        expected = []
        for place, (row, character) in begins.get(time, {}).items():
            if place in worn:                            # it lay dead in the world till now
                expected.append(("out", place, worn[place]))
            expected.append(life(place, time, row, character))
            worn[place] = kit_of(character)
        for game in games:
            entered = []
            for what, *rest in run.get(time, ()):
                if what == "enters":
                    game.enters(int(rest[0]), time)
                    entered.append(int(rest[0]))
                elif what == "dies":
                    place = int(rest[0])
                    game.dies(place, next((later for later in begins if later > time and place in begins[later]), NEVER))
            game.tick(time)
            assert entered == list(begins.get(time, ())) and game.lives == expected, (time, game.lives)
            game.lives.clear()
            for place in entered:
                assert game.next_life(place) == NEVER and game.protection(place, worn[place]) == UNPROTECTED
    print(f"ok: {sum(map(len, begins.values()))} lives of two places begin at their points, in their characters' kits, "
          f"unprotected, in a game that stayed and in one that has just come in")


# What the run of commands leaves: the rows that the last command for each place named.
NAMED = {2: (1, 1), 4: (77, 2), 7: (300, 40), 19: (1023, 63)}


def after_the_commands(exe, *entries, start=Game.begin):
    """A game in which that run is over, and the time of its next tick."""
    game = Game(exe)
    start(game, *entries)
    game.lanes(LANES)
    for time in RULES:
        game.tick(time)
    game.said.clear()
    return game, max(RULES) + TICK_MS


def begun_by_the_rule(game, time, places):
    """`places` enter at `time`, and the player at place 0 is due. Those whose lives begin as they were named; the others
    are the game's, which puts them off by 50 ms, for this match has no points of its own."""
    game.word(TIMES, time)
    for place in places:
        game.enters(place, time)
    game.tick(time)
    begun = [begins[1] for begins in game.lives]
    assert game.lives == [life(place, time, *NAMED[place]) for place in begun], game.lives
    put_off = [place for place in range(PLACES) if game.next_life(place) == time + 50]
    assert sorted(begun + put_off) == [0, *places], (begun, put_off)
    return begun


def whose_lives_the_rule_has(exe, original):
    full = mission(1024, 64)
    for start in (Game.begin, Game.begin_replay):
        game, time = after_the_commands(exe, *full, start=start)
        assert begun_by_the_rule(game, time, NAMED) == list(NAMED) and not game.said
    print("ok: full tables are read to their last rows, live and in a replay; a player's life is the game's own")

    game, whole = Game(exe, *full), 200                  # when the run's first command, of place 2, is whole
    game.lanes(LANES)
    for time in range(TICK_MS, whole, TICK_MS):
        game.tick(time)
    assert begun_by_the_rule(game, whole, (2,)) == [2]
    print("ok: a command counts for a life that begins in the tick of its last value")

    nothing = "a life of a point, a character or a kit that the match has not"
    game, time = after_the_commands(exe, *mission(3, 3))
    assert begun_by_the_rule(game, time, (2, 19)) == [2]
    assert game.said == [f"srp: mission rule: place 19: {nothing}"], game.said
    game, time = after_the_commands(exe, *full)
    game.word(PLACES_FIRST + 2 * PLACE_SIZE + 4 * kit_of(NAMED[2][1]), 0)
    assert begun_by_the_rule(game, time, (2, 19)) == [19]
    assert game.said == [f"srp: mission rule: place 2: {nothing}"], game.said
    print("ok: a life of a row or a kit that is not there begins as the game would have it, and the log says so")

    for data in (exe, original):
        game, time = after_the_commands(data, *full[1:])
        assert begun_by_the_rule(game, time, NAMED) == [] and not game.said
    print("ok: in another match every life is the game's own")


# A trap of nobody's and two men who meet it (the trap's own tick, contact loop and on_enter).
TRAP_TICK, DAMAGE, OVERLAPS, TOUCHING, NO_PROMPT, SENSOR_OUT = 0x304DB0, 0x304A40, 0x3579F0, 0x357C20, 0x2F83C0, 0x308170
TRAP_SENSOR_TABLE, ARMED, FIRED = 0xA045AC, 1, 2
SCENE, SCENE_SIZE = 0x36400000, 0x10000


class OneTrap:
    """An armed trap of nobody's, the first of a mission's 24, in `game`, and the men who touch it."""

    def __init__(self, game):
        self.game, self.emu, self.end = game, game.emu, SCENE
        self.emu.mem_map(SCENE, SCENE_SIZE, UC_PROT_ALL)
        self.contacts, self.hit = [], []
        for address, function in ((OVERLAPS, self._overlaps), (TOUCHING, self._touching), (DAMAGE, self._damage),
                                  (NO_PROMPT, self._no_prompt), (SENSOR_OUT, self._sensor_out)):
            self.emu.hook_add(UC_HOOK_CODE, function, begin=address, end=address)

    def room(self, size):
        at, self.end = self.end, self.end + (size + 15 & ~15)
        assert self.end <= SCENE + SCENE_SIZE
        self.emu.mem_write(at, bytes(size))
        return at

    def table(self, slots):
        """A vtable whose slots give these numbers back."""
        table = self.room(4 * (max(slots) + 1))
        for slot, value in slots.items():
            code = self.room(8)
            self.emu.mem_write(code, b"\xb8" + struct.pack("<I", value) + b"\xc3")      # mov eax,value / ret
            self.game.word(table + 4 * slot, code)
        return table

    def body(self, place, away):
        """The contact of the man of `place`, `away` metres from the trap."""
        player = self.game.player(place, 0)
        matrix = self.room(0x40)
        self.emu.mem_write(matrix + 0x30, struct.pack("<3f", away, 0.0, 0.0))
        self.game.word(player + 0x118, self.table({10: matrix}))
        holder, object_, user = self.room(16), self.room(32), self.room(4)
        self.game.word(holder, object_ + 4)
        self.game.word(holder + 4, 1)
        self.game.word(object_ + 0xC, user)
        self.game.word(user, self.table({0: user, 2: player}))
        return holder, user

    def lay(self):
        trap, one_set, inventory, slots = self.room(0x300), self.room(0x300), self.room(0x200), self.room(4 * TRAPS)
        self.game.word(slots, trap)
        for at, value in ((0x250, inventory), (0x268, slots), (0x26C, slots + 4 * TRAPS), (0x28C, 8000), (0x298, 8)):
            self.game.word(one_set + at, value)
        for at, value in ((0x194, one_set), (0x198, ARMED), (0x260, 0xFFFFFFFF)):
            self.game.word(trap + at, value)
        sensor = trap + 0x10
        inside, geometries, geometry, ghost, object_ = map(self.room, (8, 4, 32, 32, 0x120))
        for at, value in ((0, TRAP_SENSOR_TABLE), (8, inside), (12, inside), (16, inside + 8), (20, geometries),
                          (24, 1), (28, 1)):
            self.game.word(sensor + at, value)
        self.game.word(geometries, geometry)
        self.game.word(geometry + 0x18, ghost)
        self.game.word(ghost + 0x18, object_)
        self.game.word(object_ + 0x114, 2)                  # room for two contacts
        return trap

    def remembers(self, trap):
        """The contacts that its sensor does not ask about again."""
        first, last = (self.game.read(trap + 0x10 + at) for at in (8, 12))
        return [self.game.read(at) for at in range(first, last, 4)]

    def remember(self, trap, holder):
        inside = self.game.read(trap + 0x10 + 8)
        self.game.word(inside, holder)
        self.game.word(trap + 0x10 + 12, inside + 4)
        self.game.word(holder + 4, 2)

    def tick(self, trap, *bodies):
        self.contacts[:] = bodies
        self.hit.clear()
        sp = hide.STACK + 0x9000 - 16
        self.emu.mem_write(sp, struct.pack("<4I", respawn.RETURN, TICK_MS, 100_000, 1))
        self.game.run(TRAP_TICK, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: trap})
        assert self.game.stopped == respawn.RETURN, hex(self.game.stopped or 0)
        return self.game.read(trap + 0x198), list(self.hit)

    def _leave(self, pops, result=0):
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        self.emu.reg_write(UC_X86_REG_EAX, result)
        self.emu.reg_write(UC_X86_REG_EIP, self.game.read(sp))
        self.emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)

    def _argument(self, number):
        return self.game.read(self.emu.reg_read(UC_X86_REG_ESP) + 4 + 4 * number)

    def _overlaps(self, *_):
        found = self._argument(1)
        for holder in self.contacts:
            end = self.game.read(found + 4)
            self.game.word(end, holder)
            self.game.word(found + 4, end + 4)
            self.game.word(holder + 4, self.game.read(holder + 4) + 1)
        self._leave(8)

    def _touching(self, *_):
        holder = self._argument(0)
        self.game.word(holder + 4, self.game.read(holder + 4) - 1)
        self._leave(4, 1)

    def _damage(self, *_):
        self.hit.append(self._argument(3))
        self._leave(16)

    def _no_prompt(self, *_):
        self._leave(4)

    def _sensor_out(self, *_):
        self.emu.mem_write(self._argument(0) + 0x1C, b"\0")
        self._leave(4)


def whom_a_trap_catches(exe):
    """A man whom the trap lets pass shields nobody, whatever its sensor remembers, which no world has."""
    near, far = 0.1, 0.5
    # The players' side is let pass; place 2 lives as a foe by the run's commands, place 3 has no life yet.
    game, _ = after_the_commands(exe, *mission(1024, 64, foes={1}, spares=1))
    scene = OneTrap(game)
    for spared_at, foe_at in ((near, far), (far, near)):
        spared, _ = scene.body(3, spared_at)
        foe, caught = scene.body(2, foe_at)
        trap = scene.lay()
        assert scene.tick(trap, spared) == (ARMED, []) and scene.remembers(trap) == []
        assert scene.tick(trap, spared, foe) == (FIRED, [caught]), (spared_at, foe_at)
        trap = scene.lay()                                  # as after a load: the sensor remembers nobody
        assert scene.tick(trap, spared, foe) == (FIRED, [caught]), (spared_at, foe_at)
        trap = scene.lay()                                  # as in a game that has seen him stand there
        scene.remember(trap, spared)
        assert scene.tick(trap, spared, foe) == (FIRED, [caught]), (spared_at, foe_at)

    # One that lets nobody pass catches whoever is nearer: the two distances are seen.
    game, _ = after_the_commands(exe, *mission(1024, 64, foes={1}))
    scene = OneTrap(game)
    for one_at, other_at in ((near, far), (far, near)):
        one, first = scene.body(3, one_at)
        other, second = scene.body(2, other_at)
        assert scene.tick(scene.lay(), one, other) == (FIRED, [first if one_at < other_at else second])
    print("ok: a trap leaves out whom it lets pass before it takes the nearest, so he shields nobody, with his foe "
          "nearer or farther and the sensor's memory empty or not")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe, plain = bytes(built), Game(original).serialize()
    the_kept_run(exe, plain)
    what_else_a_list_holds(exe, plain)
    which_match_is_a_mission(exe, original, plain)
    the_world_check(exe)
    each_life_begins_as_commanded(exe)
    whose_lives_the_rule_has(exe, original)
    whom_a_trap_catches(exe)


if __name__ == "__main__":
    main()
