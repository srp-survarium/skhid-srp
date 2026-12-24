#!/usr/bin/env python3
"""Patch 600 (mission_rule): a mission's rule is part of its world, and the match server's commands
change it in every game alike (docs/notes/client_patch.md).

    python check_mission_rule_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own functions run whole over a made-up core of 20 places with
their lists of profile inputs: the options' read, the respawn rule's tick (0x316820), its serialize
and its deserialize.

1. The crate's kept run of commands (crates/mission-rule/runs/commands.txt), its values in the lists
   from the start: after each tick the world holds the rule the crate says. So it does in a game that
   comes in from the world of any tick before, and nobody but one place is in the match.
2. What else a list holds, kit choices and other patches' values of the same tick, changes nothing;
   a match of fewer places has fewer lists, and what lies past them is not read.
3. A match is a mission by its options' tables alone, in a live match and in a replay. Any other
   saves, loads and ticks as the original does.
4. The game's check of a world (patch 87) takes a mission's world with the rule, and refuses one
   without it, with a rule that does not read, with a life whose rows are in no table of the match,
   or with a rule in another match.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EDX,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_world_check_026g as worlds
import patch_026g as base
from check_blackout_026g import empty_options, srpx

KEPT_RUN = Path(__file__).resolve().parent.parent / "crates/mission-rule/runs/commands.txt"
# A mission's entries (crates/mission-rule/src/tables.rs): the mark, as many points as a table can have, 36 to a full
# entry, and as many characters.
MARK, KITS = (14, b"\x01"), (16, bytes(64))
POINTS = [(15, bytes(7 * count)) for count in [36] * 28 + [16]]
MISSION = [MARK, *POINTS, KITS]
TICK_MS, PLACES = 50, 20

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
KEPT_REGISTERS = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


class Game(respawn.Run):
    """A game of a match with the options' `entries`, of which one place alone is in."""

    def __init__(self, exe, *entries):
        super().__init__(exe)
        self.emu.mem_map(NODES, NODES_SIZE, UC_PROT_ALL)
        self._make_kernel()
        self.rule([((0, 0, 0), 30)])
        self.word(respawn.RULE + 0x134, respawn.CORE)
        self.word(PLACES_END, PLACES_FIRST + PLACES * PLACE_SIZE)
        self.word(IN_THE_MATCH, 1)
        self.word(respawn.player(0) + REFERENCES, 1)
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


def read_run():
    """The values by the lane, and the rule after each tick: the run tells it after those that bring a value."""
    lanes, told = {}, {}
    for line in KEPT_RUN.read_text().splitlines():
        if line.startswith("#"):
            continue
        time, what, *rest = line.split(" ")
        if what == "value":
            lanes.setdefault(int(rest[0]), []).append((int(time), int(rest[1], 16)))
        else:
            assert what == "world", line
            told[int(time)] = bytes.fromhex(rest[0])
    first = told[min(told)]
    rule = first[:1] + bytes(len(first) - 1)             # a match begins with the version, and nothing yet
    rules = {0: rule}
    for time in range(TICK_MS, max(told) + 2 * TICK_MS, TICK_MS):
        rule = rules[time] = told.get(time, rule)
    return lanes, rules


LANES, RULES = read_run()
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
              "lane 0: another verdict than the one that stands"]
    assert said == [f"srp: mission rule: {fault}" for fault in faults], said
    print("ok: what the server never sends is told in the log, once each")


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
    others = {"no entry": (), "a private room's": ((8, b"\x01"),), "another mark": ((14, b"\x00"), *POINTS, KITS),
              "the mark alone": (MARK,), "no characters": (MARK, *POINTS), "no points": (MARK, KITS),
              "a kit nobody has": (MARK, *POINTS, (16, b"\x03"))}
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
    print("ok: a mission by its options' tables alone, live and in a replay, each with a rule of its own; any other match "
          "saves and loads the original's bytes")


class WorldCheck(worlds.Run):
    """The game's two loads of a world, in a match with the options' `entries`."""

    def __init__(self, exe, *entries):
        super().__init__(exe)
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
    def world(rule):
        """A Team Deathmatch's, with `rule` between the respawn rule and the mode's own bytes."""
        sections = worlds.sections()
        after = 12 + 5 * PLACES + 2                      # the tickets and masks, the kills, the flags
        rules = sections[4]
        sections[4] = rules[:-after] + rule + rules[-after:]
        return worlds.state(worlds.body([(0, worlds.player(), None)], sections))

    rules = sorted(set(RULES.values()))
    mission, plain = WorldCheck(exe, *MISSION), WorldCheck(exe)
    one_row = WorldCheck(exe, MARK, (15, bytes(7)), (16, bytes(1)))
    assert one_row.takes(world(EMPTY))
    assert all(mission.takes(world(rule)) for rule in (EMPTY, *rules))
    assert plain.takes(world(b""))
    another_version = bytes([EMPTY[0] + 1]) + EMPTY[1:]
    for name, check, rule in (("a mission's without it", mission, b""), ("one of another version", mission, another_version),
                              ("one that is cut", mission, EMPTY[:-1]), ("one in another match", plain, EMPTY),
                              ("one with a life of no row", one_row, RULES[max(RULES)])):
        assert not check.takes(world(rule)), name
    print(f"ok: the game takes a mission's world with its rule ({len(rules) + 1} of them), and refuses one without it, of "
          f"another version, cut, in another match, or with a life whose rows the match's tables do not have")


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


if __name__ == "__main__":
    main()
