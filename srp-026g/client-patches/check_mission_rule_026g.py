#!/usr/bin/env python3
"""Patch 600 (mission_rule): a mission's rule is part of its world, the match server's commands change
it in every game alike, and it says where each life of a body begins and who stays dead
(docs/notes/client_patch.md).

    python check_mission_rule_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own functions run whole over a made-up core of 20 places with
their lists of profile inputs: the options' read, the respawn rule's tick (0x316820) and spawn
(0x316DA0), what it hears of an entry (0x316BC0), of a leave (0x316BE0) and of a kill (0x316AA0), its serialize
and its deserialize. Played for the game are a player's initialize, insert and remove, and what the kill's
handler asks: whether his team may respawn, and the time his gear makes of the map's.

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
5. The crate's kept run of lives (crates/mission-rule/runs/lives.txt), in a game that stayed and in one
   that has just come in: after each tick the world holds the rule the crate says. Each life begins at
   the point and in the kit of the rows its command named, with no protection, whatever kit the place
   chose; so does one from the last rows of full tables. A body that died has no time to live again
   until its place enters, a player has the one the game gave him.
6. The game's own rule has the players' lives, and all in another match.

7. A checkpoint and a restart, in a match whose tables lay the players' rows: each player's life begins at his row;
   a checkpoint begins anew the life of the dead and of the lying alone, at the new rows; a restart begins every
   player's, whatever he does, ends the grenades and traps of every place's every kit, in the match or not, and leaves
   the rule of a match's beginning but for its count and the players' row. A game that has just come in plays it to the
   same world.

Who is let into the match at all is check_mission_entry_026g.py's.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP,
                               UC_X86_REG_XMM0)

import check_blackout_026g as blackout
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
LEFT = 0x316BE0                          # thiscall (place, time), ret 8
ON_EVENT, KILL = 0x316AA0, 1             # thiscall (event, its data, time), ret 0Ch; a kill's data: killer, victim
MAY_RESPAWN, TIME_WITH_GEAR = 0x317700, 0x2D5AE0
EVENT_DATA = respawn.DATA + 0x57000
RESPAWN_MS = 5000                        # the map's time to respawn
STUBS = PLAYERS + PLACES * KITS * PLAYER_SIZE
RULE_TABLE, PLAYER_TABLE, MODEL_TABLE = STUBS + 0x100, STUBS + 0x200, STUBS + 0x300
INITIALIZE, INSERT, DAMAGE_MODEL, SHOW_KIT = (STUBS + 0x10 * at for at in range(4))
TIMES = respawn.RULE + 0x138             # when each place's next life begins
NEVER = 0xFFFFFFFF
BACK_SAFE_MS = 3000                        # how long a player who comes back cannot be hurt
UNPROTECTED = (NEVER, 0)                 # a damage model as made: until when, and the fade
KEPT_REGISTERS = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


def near(number):
    return round(number, 3)


def point(row):
    """A point's bytes: x, y and z in steps of 2 cm, and which way it looks in 256ths of a turn."""
    return struct.pack("<3hB", 100 + row, 10 - row, 32767 - 7 * row, 251 * row % 256)


def kit_of(character):
    return character % KITS


# The places whose lives the server gives out, a bit each: all but place 0, which is a player's.
BODIES = ((1 << PLACES) - 2).to_bytes(3, "little")
SOUNDS, BELL = 24, 1                     # the most a mission has; what each is (mission_rule::SoundKind)
LAYOUT = b"\x36"                          # of the rule's state (mission_rule::Layout::NOW)
# The end of the rule's bytes, as they lie (mission_rule::wire):
WORN = PLACES                            # the character each place wears, a byte
SPOKEN = 8 * 6                           # the recorded lines of the men
JOBS = PLACES * 5                        # what each place was told last of the work of its hands
STOWED = 3                               # whose gun is put away
MUSIC = 6                                # what was said of the music
KEPT = PLACES * 4 * 3                    # where the men whom a scene brought stood
EASES = 8 * 20                           # the ways of eased men
DIRECTED = 3 * 4                         # what a scene has its actors do
LIGHT = 9                                # the sky's light: what it is turned to, from what, over how long, since when
NIGHT = 1 + 3 + 3                        # the squad's night vision; who has his goggles down; who wears a bag


# The motions of the kept runs (mission_rule::runs::motions): one played once, one held with its ways in and out.
# Each row ends with the two times of a free hand, which theirs on the weapon have not, and the thing in his hand: none.
MOTIONS = (bytes((0, 0, 0xFF)) + struct.pack("<H", 1500) + bytes((0xFF, 0, 0)) + bytes(5)
           + struct.pack("<3BHBH", 4, 2, 1, 1000, 3, 800) + bytes(5))


def mission(points, characters, foes=(), spares=0, sounds=0, motions=b"", names=()):
    """The options' entries of a mission whose tables have so many rows, all the traps it can have and `sounds` bells,
    each at its first point (mission_rule::tables), and these `motions`' rows. The characters in `foes` are of side 1, the rest of the players' side; a bit of
    `spares` a side that the traps let pass."""
    full = 36
    points = [(15, b"".join(map(point, range(first, min(first + full, points))))) for first in range(0, points, full)]
    # Each character goes by the name of its row, one past the last name by the last.
    sides = b"".join(bytes((kit_of(character) | (character in foes) << 2, min(character, max(len(names), 1) - 1)))
                     for character in range(characters))
    return (14, LAYOUT + BODIES), *points, (22, sides), *((23, name) for name in names), \
        (17, struct.pack("<HB", 0, spares) * TRAPS), \
        *([(18, struct.pack("<HB", 0, BELL) * sounds)] if sounds else []), *([(19, motions)] if motions else [])


MISSION = mission(1, 1, motions=MOTIONS)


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
                               (PLAYER_TABLE + 0x24, REMOVE),
                               (MODEL_TABLE + 8, DAMAGE_MODEL), (respawn.RULE, RULE_TABLE)):
            self.word(slot, function)
        for at in (INITIALIZE, INSERT, DAMAGE_MODEL, SHOW_KIT, REMOVE):
            self.emu.hook_add(UC_HOOK_CODE, self._player_calls, begin=at, end=at)
        for at in (MAY_RESPAWN, TIME_WITH_GEAR):
            self.emu.hook_add(UC_HOOK_CODE, self._asked_of_a_kill, begin=at, end=at)
        self.word(respawn.RULE + 0x114, RESPAWN_MS)
        self.emu.mem_write(respawn.RULE + 0x118, struct.pack("<f", 1.0))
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

    def _asked_of_a_kill(self, emu, address, *_):
        first = self.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        if address == MAY_RESPAWN:                       # (where the answer goes)
            emu.mem_write(first, b"\x01")
            return self.leave(emu, 4)
        emu.reg_write(UC_X86_REG_XMM0, first)            # (the map's time, a factor): his gear changes nothing
        return self.leave(emu, 8)

    def enters(self, place, time):
        self.word(IN_THE_MATCH, self.read(IN_THE_MATCH) | 1 << place)
        self.enter(place, time)

    def leaves(self, place, time):
        self.word(IN_THE_MATCH, self.read(IN_THE_MATCH) & ~(1 << place))
        sp = hide.STACK + 0x9000 - 12
        self.emu.mem_write(sp, struct.pack("<3I", respawn.RETURN, place, time))
        _, sp_after = self.run(LEFT, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: respawn.RULE})
        assert self.stopped == respawn.RETURN and sp_after == sp + 12, hex(self.stopped or 0)

    def dies(self, place, time):
        """The player at place 0 kills him, or himself."""
        kit, = self.emu.mem_read(PLACES_FIRST + place * PLACE_SIZE + 0xC, 1)
        self.emu.mem_write(self.player(place, kit) + 0x33C, b"\x00")
        self.hears(KILL, place, time)

    def hears(self, event, place, time):
        """The respawn rule's handler of an event that names place 0 and `place`."""
        self.emu.mem_write(EVENT_DATA, bytes([0, place]))
        sp = hide.STACK + 0x9000 - 16
        self.emu.mem_write(sp, struct.pack("<4I", respawn.RETURN, event, EVENT_DATA, time))
        after, sp_after = self.run(ON_EVENT, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: respawn.RULE})
        assert self.stopped == respawn.RETURN and sp_after == sp + 16, hex(self.stopped or 0)
        assert all(after[register] == hide.GAME[register] for register in KEPT_REGISTERS)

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
    rule = bytes(len(told[min(told)]))                   # a match begins with nothing yet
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
              "lane 0: another verdict than the one that stands, or a restart of an ended mission",
              "lane 0: a code with data that are no command",
              "lane 2: calm or a motion for a place that has had no life", "lane 2: a motion for a man who is not calm",
              "lane 2: a motion that the match has not", "lane 4: calm or a motion for a place that has had no life"]
    assert said == [f"srp: mission rule: {fault}" for fault in faults], said
    print("ok: what the server never sends is told in the log, once each")

    without_traps = [entry for entry in MISSION if entry[0] != 17]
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
    bodies, points, characters, traps, _ = MISSION
    past = (bodies[0], LAYOUT + (1 << PLACES).to_bytes(3, "little"))
    another = (bodies[0], bytes([LAYOUT[0] + 1]) + BODIES)
    others = {"no entry": (), "a private room's": ((8, b"\x01"),), "a body at place 20": (past, points, characters),
              "bodies cut short": ((bodies[0], bodies[1][:-1]), points, characters),
              "another layout": (another, points, characters), "no tables": (bodies,),
              "no points": (bodies, characters), "no characters": (bodies, points), "no bodies": (points, characters),
              "a point cut short": (bodies, (points[0], points[1][:-1]), characters),
              "a kit that nobody has": (bodies, points, (characters[0], bytes([KITS, 0]))),
              "a trap at no point": (bodies, points, characters, (traps[0], struct.pack("<HB", 1, 0)))}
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
    game = Game(exe, bodies)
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
        # The read copies the mission's tables: 205,288 instructions with full tables (26 December 2026), half
        # as much again for the bound.
        self.emu.emu_start(worlds.OPTIONS_READ, worlds.OPTIONS_READ_PAST, count=308_000)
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

    no_thing = b"\x00\x01\x00"                      # class 482's bytes while the carried thing does not lie

    def world(rule, thing=no_thing):
        """A world with `rule` as its mode's, after the respawn rule, and after it class 482's `thing`."""
        of_rule = [*sections[:4], before + rule + thing + end, *sections[5:]]
        return worlds.state(worlds.body([(0, worlds.player(), None)], of_rule))

    rules = sorted(set(RULES.values()))
    in_a_mission, of_one_row = (WorldCheck(exe, worlds.MISSION_MODE, *mission(*rows, sounds=SOUNDS, motions=MOTIONS)) for rows in ((1024, 64), (1, 1)))
    without_sounds = WorldCheck(exe, worlds.MISSION_MODE, *mission(1024, 64))
    plain = WorldCheck(exe, TEAM_DEATHMATCH_MODE)
    assert all(in_a_mission.takes(world(rule)) for rule in (EMPTY, *rules))
    # the kept run begins a sound
    taken = [without_sounds.takes(world(rule)) for rule in rules]
    assert any(taken) and not all(taken), taken
    assert of_one_row.takes(world(EMPTY)) and plain.takes(world(tdm, b""))
    assert not in_a_mission.takes(world(EMPTY, b"")), "one without the carried thing's bytes"
    no_state = b"\xff" + EMPTY[1:]
    for name, check, rule in (("a mission's without it", in_a_mission, b""), ("a mission's as Team Deathmatch's", in_a_mission, tdm),
                              ("one with the tickets after it", in_a_mission, EMPTY + tdm),
                              ("one that is no state", in_a_mission, no_state), ("one that is cut", in_a_mission, EMPTY[:-1]),
                              ("one with a life of no row", of_one_row, RULES[max(RULES)]),
                              ("one in Team Deathmatch", plain, EMPTY), ("one before the tickets", plain, EMPTY + tdm)):
        assert not check.takes(world(rule, no_thing if check is not plain else b"")), name
    print(f"ok: the game takes a mission's world with its rule ({len(rules) + 1} of them), and refuses one without it, that "
          f"is no state, cut, with the tickets, in Team Deathmatch, or with a life or a sound that is in no table of the match")


def life(place, time, row, character):
    """What the place's player goes through as his life begins from these rows."""
    *steps, heading = struct.unpack("<3hb", point(row))
    return "in", place, kit_of(character), time, tuple(near(0.02 * step) for step in steps), near(heading * math.tau / 256)


# The match's statistics: the core's pointer to their handler, the 20 places' records in it, a record.
SPAWN_SIZE = 0x300                          # the bytes of the game's spawn of one place, from its entry
CORE_STATISTICS, STATISTICS, RECORDS_AT, COUNTED_RECORD = 0x18FA8, 0x36600000, 8, 0x1F8


def the_counts_stay(game, time):
    """Ticks `game` at `time` with statistics that have counted for every place, and nothing of any record is touched.
    Patch 165's tables beside them hold the same kills, deaths, shots and hits and forget nothing at an entry, so a
    record that lost a count would make every world after it one that no game may load (srp-validate)."""
    if not any(begin <= STATISTICS < end for begin, end, _ in game.emu.mem_regions()):
        game.emu.mem_map(STATISTICS, 0x4000, UC_PROT_ALL)
    counted = bytes([1]) * (PLACES * COUNTED_RECORD)
    game.emu.mem_write(STATISTICS + RECORDS_AT, counted)

    def but_not_for_the_spawn(emu, *_):
        # The game's spawn calls the handler, which this stand-in is not: to it there is none.
        of_the_spawn = SPAWN <= emu.reg_read(UC_X86_REG_EIP) < SPAWN + SPAWN_SIZE
        game.word(respawn.CORE + CORE_STATISTICS, 0 if of_the_spawn else STATISTICS)

    at = respawn.CORE + CORE_STATISTICS
    hook = game.emu.hook_add(UC_HOOK_MEM_READ, but_not_for_the_spawn, begin=at, end=at)
    game.tick(time)
    game.emu.hook_del(hook)
    game.word(at, 0)
    assert game.emu.mem_read(STATISTICS + RECORDS_AT, len(counted)) == counted, f"the counts at {time} ms"


def each_life_begins_as_commanded(exe):
    run = read_run("lives.txt")
    rules, start = rules_of(run), mission(3, 3)
    # By the tick, for each place that enters in it: the rows that the last command for the place named.
    begins = {500: {1: (0, 0), 2: (1, 1)}, 1100: {2: (2, 2)}, 1300: {1: (1, 0)}, 1900: {1: (0, 1)}, 2700: {1: (0, 1)}}
    stays, comes_in = games = [Game(exe, *start) for _ in range(2)]
    for game in games:
        game.lanes({**lanes_of(run), 1: [(450, 2)]})     # place 1 chooses a kit, which is not its character's
    worn, back = {}, dict.fromkeys(range(PLACES), NEVER)
    for time in range(TICK_MS, max(run) + TICK_MS, TICK_MS):
        comes_in.begin(*start)                           # it knows nothing but the world it loads
        comes_in.load(stays.serialize())
        happens = {what: [int(place) for event, place, *_ in run.get(time, ()) if event == what]
                   for what in ("enters", "leaves", "dies")}
        assert happens["enters"] == list(begins.get(time, ()))
        expected = [("out", place, worn[place]) for place in happens["leaves"]]     # it lay dead in the world till now
        for place, (row, character) in begins.get(time, {}).items():
            expected.append(life(place, time, row, character))
            worn[place] = kit_of(character)
        for game in games:
            for place in happens["leaves"]:
                game.leaves(place, time)
            for place in happens["enters"]:
                game.enters(place, time)
            the_counts_stay(game, time)
            assert game.lives == expected, (time, game.lives)
            game.lives.clear()
            assert all(game.protection(place, worn[place]) == UNPROTECTED for place in happens["enters"])
            assert all(game.next_life(place) == back[place] for place in range(PLACES)), f"at {time} ms"
            game.hears(KILL + 1, 2, time)                # another event of the match is nobody's death
            for place in happens["dies"]:
                game.dies(place, time)
                assert game.next_life(place) == time + RESPAWN_MS
            assert game.serialize().endswith(rules[time]), f"at {time} ms"      # after the times of those who wait
        if 0 in happens["dies"]:
            back[0] = time + RESPAWN_MS                  # the player's, which no one takes from him
    assert back[0] != NEVER and len(set(rules.values())) > 20
    print(f"ok: {sum(map(len, begins.values()))} lives of two places begin at their points, in their characters' kits, "
          f"unprotected, the counts kept; a body that died stays dead until it enters, a player has his time; after each tick the world "
          f"holds the crate's rule, in a game that stayed and in one that has just come in")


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

    for data in (exe, original):
        game, time = after_the_commands(data, *full[1:])
        assert begun_by_the_rule(game, time, NAMED) == [] and not game.said
    print("ok: in another match every life is the game's own")


# The players of the restart's match and its tables: three players' places, a row of points each from the row that
# the rule names, and a body at place 3.
SQUAD = 3
STACKS = 0x36500000
GRENADE_SET_TABLE, TRAP_SET_TABLE, GRENADE_SET_CLEAR, TRAP_SET_CLEAR = 0xA0B56C, 0xA044D4, 0x309E70, 0x306820
PLAYERS_FROM, RESTART = 0x20, 0x21
# In the rule's bytes (mission_rule::Layout): each lane's count, the stances, and the restarts with the players' row.
LANES_AT, LANE, STANCES_AT, STANCE, RESTARTS_AT, DOWN = 456, 7, 596, 10, 1168, 1
WORN_AT = 1535                                       # the character each place wears, a byte: none, or its row and one


def command(code, bits, count):
    return [code, *(0x40 | bits >> 6 * n & 0x3F for n in range(count))]


def squads_match():
    bodies = ((1 << PLACES) - (1 << SQUAD)).to_bytes(3, "little")
    head, *rows = mission(12, 1)
    return (14, LAYOUT + bodies), *rows, (21, bytes([SQUAD]))


class Squad(Game):
    """The restart's match, with a grenade stack and a trap stack in a kit of a place that is out of it."""

    def __init__(self, exe):
        super().__init__(exe, *squads_match())
        self.cleared = []
        self.emu.mem_map(STACKS, 0x1000, UC_PROT_ALL)
        for at, (slot, table, clear) in enumerate(((4, GRENADE_SET_TABLE, GRENADE_SET_CLEAR),
                                                   (5, TRAP_SET_TABLE, TRAP_SET_CLEAR))):
            stack = STACKS + 0x400 * at
            self.word(stack, table)
            inventory = self.player(PLACES - 1, KITS - 1) + 0x800
            self.word(inventory + 0x10C + 4 * slot, stack)
            self.emu.hook_add(UC_HOOK_CODE, self._clear, begin=clear, end=clear)

    def _clear(self, emu, address, *_):
        self.cleared.append((address, emu.reg_read(UC_X86_REG_ECX)))
        return self.leave(emu, 0)

    def rule_bytes(self):
        return self.serialize()[-len(EMPTY):]

    def lies(self, place, time):
        """Its world, with the player of `place` fallen since `time`."""
        world = bytearray(self.serialize())
        at = len(world) - len(EMPTY) + STANCES_AT + STANCE * place
        world[at:at + 5] = struct.pack("<BI", DOWN, time)
        self.load(bytes(world))


def a_checkpoint_and_a_restart(exe):
    lane = 5
    checkpoint, restart = command(PLAYERS_FROM, 4, 2), command(RESTART, 1 | 8 << 8, 3)
    man = command(0x08, 3 | 3 << 5, 3)
    values = [*zip(range(100, 300, TICK_MS), man),
              *zip(range(1000, 1150, TICK_MS), checkpoint), *zip(range(2000, 2200, TICK_MS), restart)]
    game = Squad(exe)
    game.lanes({lane: values})

    def played(time):
        game.lives.clear()
        game.tick(time)
        return game.lives

    game.word(TIMES, TICK_MS)
    for place in range(1, SQUAD):
        game.enters(place, TICK_MS)
    assert played(TICK_MS) == [life(place, TICK_MS, place, 0) for place in range(SQUAD)], game.lives
    for time in range(2 * TICK_MS, 350, TICK_MS):
        if time == 300:
            game.enters(SQUAD, time)
        assert played(time) == ([life(SQUAD, time, 3, 0)] if time == 300 else []), (time, game.lives)
    game.dies(1, 350)
    game.lies(2, 350)
    for time in range(1000, 1100, TICK_MS):
        assert played(time) == []
    rows = {1: 5, 2: 6}
    expected = [step for place, row in rows.items() for step in (("out", place, 0), life(place, 1100, row, 0))]
    assert played(1100) == expected, game.lives
    assert game.rule_bytes()[STANCES_AT + STANCE * 2] == 0 and not game.cleared

    game.dies(0, 1500)
    for time in range(2000, 2150, TICK_MS):
        assert played(time) == []
    before = game.serialize()
    game.lives.clear()
    game.leaves(SQUAD, 2150)
    game.tick(2150)
    expected = [("out", SQUAD, 0)]
    expected += [step for place in range(SQUAD) for step in (("out", place, 0), life(place, 2150, 8 + place, 0))]
    assert game.lives == expected, game.lives
    assert game.cleared == [(GRENADE_SET_CLEAR, STACKS), (TRAP_SET_CLEAR, STACKS + 0x400)], game.cleared
    assert all(game.protection(place, 0)[0] == 2150 + BACK_SAFE_MS for place in range(SQUAD)), "who came back"
    assert all(game.next_life(place) == NEVER for place in range(SQUAD + 1))
    anew = bytearray(len(EMPTY))
    anew[LANES_AT + LANE * lane] = 2 + 1                 # the body's life, the checkpoint and the restart
    anew[RESTARTS_AT:RESTARTS_AT + 3] = struct.pack("<BH", 1, 8)
    anew[WORN_AT + SQUAD] = 1                            # the body's man stays in it
    assert game.rule_bytes() == bytes(anew), game.rule_bytes().hex()

    comes_in = Squad(exe)
    comes_in.lanes({lane: values})
    comes_in.load(before)
    comes_in.leaves(SQUAD, 2150)
    comes_in.tick(2150)
    assert comes_in.serialize() == game.serialize()
    returns_keep_the_counts(exe, lane, man)
    print("ok: a player's life begins at his row; a checkpoint raises the dead and the lying at its rows and leaves who "
          "stands; a restart begins every player's life, clears the grenades and traps of a place that is out, and leaves "
          "the rule of a match's beginning, the same in a game that has just come in")


def returns_keep_the_counts(exe, lane, man):
    """Two returns one after another, with three players. Before the first, the body has had a man and two players have
    fallen; after each the body's place gets its next man, and before them it gets one with no return at all (a relief).
    Every tick leaves every place's counts as they were: the players' own, and the body's, against whose record the
    others' kills and deaths are added up."""
    returns = [command(RESTART, nth | 8 << 8, 3) for nth in (1, 2)]
    values = [*zip(range(100, 300, TICK_MS), man),
              *zip(range(1000, 1200, TICK_MS), returns[0]), *zip(range(1300, 1500, TICK_MS), man),
              *zip(range(2000, 2200, TICK_MS), returns[1]), *zip(range(2300, 2500, TICK_MS), man)]
    game = Squad(exe)
    game.lanes({lane: values})
    game.word(TIMES, TICK_MS)
    for place in range(1, SQUAD):
        game.enters(place, TICK_MS)
    begun = []
    for time in range(TICK_MS, 2600, TICK_MS):
        if time in (300, 800, 1500, 2500):
            game.enters(SQUAD, time)
        if time in (600, 1150, 2150):
            game.leaves(SQUAD, time)
        if time == 500:
            game.dies(1, time)
            game.dies(2, time)
        game.lives.clear()
        the_counts_stay(game, time)
        begun += [(step[1], step[3]) for step in game.lives if step[0] == "in" and step[1] == SQUAD]
    assert [time for _, time in begun] == [300, 800, 1500, 2500], begun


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
    # The players' side is let pass: place 0 is a player's. Place 2 is a body that lives as a foe by the run's commands.
    game, _ = after_the_commands(exe, *mission(1024, 64, foes={1}, spares=1))
    scene = OneTrap(game)
    for spared_at, foe_at in ((near, far), (far, near)):
        spared, _ = scene.body(0, spared_at)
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
        one, first = scene.body(0, one_at)
        other, second = scene.body(2, other_at)
        assert scene.tick(scene.lay(), one, other) == (FIRED, [first if one_at < other_at else second])
    print("ok: a trap leaves out whom it lets pass before it takes the nearest, so he shields nobody, with his foe "
          "nearer or farther and the sensor's memory empty or not")


# A body's side and name go to its place's record in the game's options and to its players, which the engine world's
# global leads to: its game, whose network client has the options, and whose world's match holds the core.
ENGINE_WORLD = 0x1F1D310
ENGINE = 0x3A000000
SHOWN_PLAYERS, SHOWN_SIZE = 0x3B000000, 0x10000          # a player as far as its name's copy, +F4E4h
OPTIONS_RECORD, RECORD_NAME, RECORD_TEAM = 0x45FC, 8, 0x45EC
PLAYERS_TEAM = 0                                # mission_rule::Side::PLAYERS
NAME_ROOM = 64
CONTROLLERS, SIDES = 0x3C000000, 0x2C781                 # a controller's side byte
NAMES_OF = (b"Guard", b"Carrier", b"Ambusher")


class Shown(Game):
    """A game in which a mission's rule can show a place: each kit's player with a character controller and a name's
    copy."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.emu.mem_map(ENGINE, 0x1000, UC_PROT_ALL)
        self.emu.mem_map(CONTROLLERS, 0x10000, UC_PROT_ALL)
        for at, value in ((ENGINE_WORLD, ENGINE), (ENGINE + 0x2D0, respawn.UI_GAME),
                          (respawn.UI_GAME + 0x18 + 0x4D4C, respawn.CORE - 0x1F8),
                          (respawn.CLIENT + 0x1F1C48, blackout.OPTIONS - 0xC)):
            self.word(at, value)
        for number in range(PLACES * KITS):
            wrapper = CONTROLLERS + 8 * number
            self.word(self.player(*divmod(number, KITS)) + 0x494, wrapper)
            self.word(wrapper, CONTROLLERS + 0x1000 + number - SIDES)
        # The frame's keep-apart (patch 647) asks the client who plays at a place, its virtual +0x50 (`ret 8`):
        # nobody, so that it shows and hides no one here; check_mission_near_026g.py is its check.
        nobody = respawn.CLIENT_TABLE + 0x100
        self.emu.mem_write(nobody, bytes.fromhex("8b442404 c70000000000 c20800"))
        self.word(respawn.CLIENT_TABLE + 0x50, nobody)

    def _make_players(self):
        self.emu.mem_map(SHOWN_PLAYERS, PLACES * KITS * SHOWN_SIZE, UC_PROT_ALL)
        super()._make_players()

    @staticmethod
    def player(place, kit):
        return SHOWN_PLAYERS + (place * KITS + kit) * SHOWN_SIZE

    def shown(self, place):
        """The team and the name by the place's record, and what each of its players keeps of them."""
        record = blackout.OPTIONS + place * OPTIONS_RECORD
        of_record = self.read(record + RECORD_TEAM), self.text(record + RECORD_NAME)
        of_players = [(self.emu.mem_read(CONTROLLERS + 0x1000 + place * KITS + kit, 1)[0],
                       self.text(self.player(place, kit) + 0xF4E4)) for kit in range(KITS)]
        return of_record, of_players

    def men_told(self):
        """A frame's update: what the movies were told of the bodies' men (the place, the side as seen from the players',
        the name). The player icons' and the hud's lists are told alike."""
        kept, invoked = self.icons_fed()
        assert kept
        told = {}
        for movie, method, values in invoked:
            if method == "root.mission_man":
                told.setdefault(movie, []).append(tuple(values))
        if not told:
            return []
        icons, lists = told.values()                    # a live match has no replay's players bar
        assert icons == lists, (icons, lists)
        return icons


def lives(game, run, start, last):
    """Plays the kept lives' entries, leaves and ticks from `start` to `last`: every tick, since the commands come in
    between the entries. Gives each tick's time and who entered at it."""
    for time in range(start, last + TICK_MS, TICK_MS):
        happens = {what: [int(place) for event, place, *_ in run.get(time, ()) if event == what]
                   for what in ("enters", "leaves")}
        for place in happens["leaves"]:
            game.leaves(place, time)
        for place in happens["enters"]:
            game.enters(place, time)
        game.tick(time)
        yield time, happens["enters"]


def lives_until(game, run, start, last):
    for _ in lives(game, run, start, last):
        pass


def a_body_is_shown_as_the_man_it_wears(exe):
    run = read_run("lives.txt")
    start = mission(3, 3, foes={1, 2}, names=NAMES_OF)
    game = Shown(exe, *start)
    bodies = range(1, blackout.PLACE_COUNT)         # the options have no more places
    profiles = {place: game.shown(place)[0] for place in range(PLACES)}
    before = game.serialize()
    def seen(team):
        return 1 if team == PLAYERS_TEAM else 2

    assert game.men_told() == [(place, seen(profiles[place][0]), profiles[place][1].decode()) for place in bodies], \
        "a new movie"
    assert game.men_told() == [], "told once"

    worn = {}
    game.lanes(lanes_of(run))
    for time, enters in lives(game, run, TICK_MS, 1100):
        if time not in (500, 1100):
            continue
        worn.update({1: 0, 2: 1} if time == 500 else {2: 2})
        for place, character in worn.items():
            team, name = int(character > 0), NAMES_OF[character]
            assert game.shown(place) == ((team, name), [(team, name)] * KITS), (place, game.shown(place))
        assert game.men_told() == [(place, seen(int(worn[place] > 0)), NAMES_OF[worn[place]].decode())
                                   for place in (enters if time == 500 else [2])]
    assert all(game.shown(place)[0] == profiles[place] for place in (0, 3)), "nobody else's"

    dead = game.shown(1)
    game.leaves(1, 1150)                                  # the body is free: what comes late of him still names him
    assert game.shown(1) == dead and game.men_told() == [], "until another enters it"

    comes_in = Shown(exe, *start)
    comes_in.load(game.serialize())
    assert [comes_in.shown(place) for place in worn] == [game.shown(place) for place in worn]
    comes_in.load(before)                                # a world from before anybody entered
    assert all(comes_in.shown(place)[0] == profiles[place] for place in worn)

    for place, (team, name) in profiles.items():          # the next match of the same process: its own options
        record = blackout.OPTIONS + place * OPTIONS_RECORD
        game.word(record + RECORD_TEAM, team)
        game.emu.mem_write(record + RECORD_NAME, name.ljust(NAME_ROOM, b"\0"))
    game.begin(*start)
    # the fake game closes no match, so the movie is the same one: those who had a man are told their profile again
    assert game.men_told() == [(place, seen(profiles[place][0]), profiles[place][1].decode()) for place in sorted(worn)]
    print("ok: a body is shown by the side and name of the man it wears, in its record, its players' controllers and "
          "names, and over its head; a loaded world shows its own")


# The kill feed: generate_killed_event from after its event's allocation to its queueing, and on_player_killed whole.
EVENT_FROM, EVENT_QUEUE, LINE = 0x2DA3AD, 0x2DA3DA, 0x237C70
SET_TEXT, CREATE_OBJECT = 0x2AF7B0, 0x511700    # GFx: a string value, an object (its calls the harness answers)
LINE_OBJECTS = 0x3D000000
EVENT, UI, UI_HOLDER, MOVIE_HOLDER, LOCAL, VIEW_TABLE, SET_MEMBER, TEXTS, UI_WORLD, UI_CLIENT, UI_GAME_OF = (
    LINE_OBJECTS + 0x1000 * n for n in range(11))       # the last one is read at +53ACh


class Feed(Shown):
    """A game whose kill feed writes its lines: the movie takes the description's members down."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.emu.mem_map(LINE_OBJECTS, 0x20000, UC_PROT_ALL)
        for at, value in ((UI + 8, UI_HOLDER), (UI_HOLDER + 0x108, MOVIE_HOLDER), (MOVIE_HOLDER + 4, MOVIE_HOLDER),
                          (UI + 0x18, UI_WORLD), (UI + 0x1C, blackout.OPTIONS), (UI_WORLD + 0x9C, UI_GAME_OF),
                          (UI_GAME_OF + 0x53AC, UI_CLIENT), (UI_CLIENT + 4, LOCAL), (LOCAL + 0xD0, 1),
                          (VIEW_TABLE + 0x14, SET_MEMBER)):
            self.word(at, value)
        for at in (SET_TEXT, CREATE_OBJECT, SET_MEMBER):
            self.emu.hook_add(UC_HOOK_CODE, self._movie_calls, begin=at, end=at)

    def _movie_calls(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == CREATE_OBJECT:
            emu.mem_write(self.read(sp + 4), struct.pack("<3I", VIEW_TABLE + 0x100, 8, 0))
            self.word(VIEW_TABLE + 0x100, VIEW_TABLE)
            return self.leave(emu, 16)
        if address == SET_TEXT:
            value, text = emu.reg_read(UC_X86_REG_ESI), self.text(emu.reg_read(UC_X86_REG_EDI)).decode()
            at = TEXTS + 0x100 * len(self.texts)
            self.texts.append(text)
            emu.mem_write(at, text.encode() + b"\0")
            emu.mem_write(value, struct.pack("<3I", 0, 6, at))
            return self.leave(emu, 0)
        name, value = self.text(self.read(sp + 8)).decode(), self.read(sp + 12)
        data = self.read(value + 8)
        self.members[name] = self.text(data).decode() if self.read(value + 4) == 6 else data
        emu.reg_write(UC_X86_REG_EAX, 1)
        return self.leave(emu, 16)

    def dies_of(self, victim, killer, life):
        """The kill event of `victim`'s death by `killer` (0xFF: none), as generate_killed_event writes it."""
        node = EVENT + 0x40 * life
        self.emu.mem_write(node, bytes(0x40))
        player = self.player(victim, 0)
        self.word(player + 0x328, life)
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, bytes(0x80))
        self.word(sp + 0x48, killer)
        registers = {**hide.GAME, UC_X86_REG_EAX: node, UC_X86_REG_ESI: player, UC_X86_REG_EBP: 0,
                     UC_X86_REG_EBX: 0}
        self.run(EVENT_FROM, (EVENT_QUEUE,), sp, registers)
        assert self.stopped == EVENT_QUEUE, hex(self.stopped or 0)
        return node

    def line(self, node, victim, killer, viewer):
        """What the movie is told of that death's line, the local player at `viewer`."""
        record = blackout.OPTIONS + viewer * OPTIONS_RECORD
        self.emu.mem_write(LOCAL + 0x114, bytes([viewer]))
        self.word(LOCAL + 0x6B8, record)
        self.texts, self.members = [], {}
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<6I", respawn.RETURN, UI, victim, killer, 0, 0))
        _, sp_after = self.run(LINE, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_EDI: node})
        assert self.stopped == respawn.RETURN and sp_after == sp + 24, hex(self.stopped or 0)
        return tuple(self.members[name] for name in ("who_name", "who_team", "victim_name", "victim_team"))


def a_late_line_names_the_men_of_the_death(exe):
    run = read_run("lives.txt")
    start = mission(3, 3, foes={1, 2}, names=NAMES_OF)
    game = Feed(exe, *start)
    player = game.shown(0)[0][1].decode()
    game.lanes(lanes_of(run))
    lives_until(game, run, TICK_MS, 500)          # place 1 wears the guard, a friend; place 2 the carrier, an enemy
    guard, carrier, ambusher = (name.decode() for name in NAMES_OF)
    friend_fell, enemy_fell = game.dies_of(1, 2, 1), game.dies_of(2, 1, 2)
    alone, by_the_player = game.dies_of(2, 0xFF, 3), game.dies_of(2, 0, 4)
    # another event of such a death, told at once; the feed shows a death once (patch 281), so it is not told again
    on_time = game.line(game.dies_of(1, 2, 6), 1, 2, viewer=0)
    assert on_time == (carrier, 1, guard, 0), on_time

    lives_until(game, run, 500 + TICK_MS, 1100)   # place 2 is the ambusher's now
    worn = [game.shown(place) for place in (1, 2)]
    assert worn[1][0][1] == NAMES_OF[2], worn
    for node, victim, killer, told in (
            (friend_fell, 1, 2, (carrier, 1, guard, 0)),
            (enemy_fell, 2, 1, (guard, 0, carrier, 1)),
            (alone, 2, 0xFF, (carrier, 1, carrier, 1)),
            (by_the_player, 2, 0, (player, 2, carrier, 1)),
            (game.dies_of(2, 1, 5), 2, 1, (guard, 0, ambusher, 1))):
        assert game.line(node, victim, killer, viewer=0) == told, (game.members, told)
        assert [game.shown(place) for place in (1, 2)] == worn, "who is worn now is put back"
    print("ok: a kill's line, however late, names and colours the men whom the bodies wore at its death")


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
    a_checkpoint_and_a_restart(exe)
    whom_a_trap_catches(exe)
    a_body_is_shown_as_the_man_it_wears(exe)
    a_late_line_names_the_men_of_the_death(exe)


if __name__ == "__main__":
    main()
