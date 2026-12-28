#!/usr/bin/env python3
"""Patch 607 (calm_clips): a mission's match loads the clips of a calm man with its world and numbers them
with its rules' (docs/notes/client_patch.md).

    python check_calm_clips_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own code makes a match's world: its cook from the count of what it
asks for to the query (0x2CC2FB..0x2CC8A5), and what it does with the answer, from its start to the
numbering of the clips (0x2CBC60..0x2CBFD7). Played for the game are the configs' reader, what the cook
binds its callback with, and how a rule, a player and a pair of clips are registered.

1. A mission asks for all that the original asks for, and after it for the lists of how a calm man stands
   and walks, of his motions and of how one falls and gets up, those three for every family of gun that has
   clips of its own; the arrays are full to their last place. So it does from a replay, with a rule and a player or with as many as there can be.
2. The lists' pairs are registered after the rules and before the players, all of them, once each. The
   match keeps the lists until another world is made, and lets them go then.
3. Any other match asks and registers as the original does, to the last register.
4. What is registered is what was asked for, though another match's options came in between.
5. A game that has not got one of the lists names its file. In a match that it has connected to it makes the world
   without them, for it leaves the match once that is loaded (patch 120); one that plays a recording
   stops before anything is registered.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL, UcError
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESP)

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

# translate_query past its frame's first values, and its query_resources; on_subresources_loaded (stdcall
# but for ECX the cook), and its call that numbers the registered clips
ASKS, ASKED = 0x2CC2FB, 0x2CC8A5
MAKES, MADE = 0x2CBC60, 0x2CBFD7
CONFIG = 0xF6B10                         # EAX a config's value, EDI a key: EAX the value there
BOUND, ERASED = 0x2CC9D0, 0x2CCD20       # the callback bound; its functor kept, ret 50h: AL 0, it needs no room
PLAYER_REGISTERS = 0x2CBF9B              # EDI a kit's player, the registry pushed: the call, another's in the build (late join)
PAIR_REGISTERS = 0x2EF130                # (registry, the first view's clip, the body's), ret 0Ch
LET_GO = 0xE0210                         # ECX a resource nobody holds
CONNECTS, CONNECTED = 0x21C07C, 0x21C086 # connect_to_match connects, EBX the network client

SCENE, PLAYER, CLIP_LIST = 0x40, 0x54, 0x7A
RULES = (93, 91, 90, 94)                 # a Team Deathmatch's, by their classes
# Of the rifles' clips, and of each pistol family's, in the order in which they are numbered.
LIST_PATHS = [f"gameplay/srp/{folder}{kind}.user_animations".encode()
              for folder in ("", "pistols/tt33/", "pistols/magnum/", "pistols/mauser/")
              for kind in ("calm_walk", "motions", "downed")]
SLOTS, DEATHS = 0x488 // 4, 2            # the clips of a list for each view, and its ways to die

PARTS = 0x36400000
OPTIONS, OPTIONS_PLACE, KIT, KIT_SIZE = PARTS, 0x45FC, 0x758, 0x704
RESULTS, RESULT, RESULT_SIZE = PARTS + 0x60000, 0x50, 0x2E0
RESOURCES, RESOURCE_SIZE, REFERENCES = PARTS + 0x80000, 0x200, 0xD0
LISTS = [PARTS + 0xC0000 + 0x1000 * at for at in range(len(LIST_PATHS))]      # by their paths
VALUES, QUERY, REGISTRY, COOK = (PARTS + 0xB0000 + 0x1000 * at for at in range(4))
RULE_TABLE, RULE_REGISTERS = PARTS + 0xB4000, PARTS + 0xB4100
NETWORK_CLIENT, NETWORK_CLIENT_SIZE = 0x37000000, 0x200000
FRAME = hide.STACK + 0xE000


class World(rule.Game):
    """A game that makes the world of a match with the options' `entries`, of places that have so many `kits` each."""

    def __init__(self, exe, *entries, kits=(1,)):
        super().__init__(exe, *entries)
        self.emu.mem_map(PARTS, 0x100000, UC_PROT_ALL)
        self.kits, self.registered, self.freed = kits, [], []
        self.emu.mem_write(OPTIONS + 0x577B5, bytes([len(kits)]))
        for place, count in enumerate(kits):
            self.emu.mem_write(OPTIONS + place * OPTIONS_PLACE + 0x57, bytes([count]))
        self._make_config()
        self.word(RULE_TABLE + 0x28, RULE_REGISTERS)
        for at in (CONFIG, BOUND, ERASED, RULE_REGISTERS, PLAYER_REGISTERS, PAIR_REGISTERS, LET_GO):
            self.emu.hook_add(UC_HOOK_CODE, self._played, begin=at, end=at)
        self.pairs = [pair for at, clip_list in enumerate(LISTS) for pair in self._make_list(clip_list, 0x10000 * at)]

    def _make_config(self):
        """The one value of each key that the cook reads; the rules an array of values, the map's name a string."""
        self.config = {key: VALUES + 0x20 * at for at, key in enumerate((b"mode", b"match_making_params", b"map_name", b"rules"))}
        names, rules = VALUES + 0x100, VALUES + 0x200
        self.emu.mem_write(names, b"level_01\0")
        self.word(self.config[b"map_name"], names)
        self.word(self.config[b"rules"], rules)
        self.emu.mem_write(self.config[b"rules"] + 0x16, struct.pack("<H", len(RULES)))
        for at, number in enumerate(RULES):
            self.word(rules + 0x18 * at, number)

    def _make_list(self, clip_list, clip):
        """A loaded list, every clip of it another, from the number `clip` on; the query holds it. Its pairs."""
        self.word(clip_list + REFERENCES, 1)
        first, body = (range(clip + at, clip + at + SLOTS) for at in (0x1000, 0x2000))
        dies, dies_body = (range(clip + at, clip + at + DEATHS) for at in (0x3000, 0x4000))
        deaths = clip_list + 0xA28
        for at, value in ((0x590, deaths), (0x594, DEATHS), (0xA20, deaths + 4 * DEATHS), (0xA24, DEATHS)):
            self.word(clip_list + at, value)
        for at, clips in ((0x108, first), (0x598, body), (0xA28, dies), (0xA28 + 4 * DEATHS, dies_body)):
            self.emu.mem_write(clip_list + at, struct.pack(f"<{len(clips)}I", *clips))
        return [*zip(first, body), *zip(dies, dies_body)]

    def _played(self, emu, address, *_):
        stack = [self.read(emu.reg_read(UC_X86_REG_ESP) + 4 * at) for at in range(4)]
        if address == CONFIG:
            emu.reg_write(UC_X86_REG_EAX, self.config[self.text(emu.reg_read(UC_X86_REG_EDI))])
            return self.leave(emu, 0)
        if address == BOUND:
            emu.reg_write(UC_X86_REG_EAX, VALUES + 0x800)
            return self.leave(emu, 0)
        if address == ERASED:
            emu.reg_write(UC_X86_REG_EAX, 0)
            return self.leave(emu, 0x50)
        if address == LET_GO:
            self.freed.append(emu.reg_read(UC_X86_REG_ECX))
            return self.leave(emu, 0)
        if address == PLAYER_REGISTERS:
            assert stack[0] == REGISTRY, hex(stack[0])
            self.registered.append(emu.reg_read(UC_X86_REG_EDI))
            emu.reg_write(UC_X86_REG_ESP, emu.reg_read(UC_X86_REG_ESP) + 4)
            return emu.reg_write(UC_X86_REG_EIP, PLAYER_REGISTERS + 5)
        assert stack[1] == REGISTRY, hex(stack[1])
        if address == RULE_REGISTERS:
            self.registered.append(emu.reg_read(UC_X86_REG_ECX))
            return self.leave(emu, 4)
        self.registered.append((self.read(stack[2]), self.read(stack[3])))
        return self.leave(emu, 12)

    def _run(self, start, stop, sp, registers):
        after, sp_after = self.run(start, (stop,), sp, {**hide.GAME, **registers})
        assert self.stopped == stop, hex(self.stopped or 0)
        return tuple(after.values()), sp_after

    def connects(self):
        self.emu.mem_map(NETWORK_CLIENT, NETWORK_CLIENT_SIZE, UC_PROT_ALL)
        self._run(CONNECTS, CONNECTED, FRAME, {UC_X86_REG_EBX: NETWORK_CLIENT})

    def asks(self):
        """What the world's query asks for: (path, class, whether something is given with it) each; and where the cook
        is left."""
        self.emu.mem_write(FRAME - 0x130, bytes(0x130))
        for at, value in ((-0x44, OPTIONS), (-0x2C, VALUES + 0x900), (-0x48, COOK), (-0x18, COOK + 0x100), (0x48, QUERY)):
            self.word(FRAME + at, value)
        after, sp = self._run(ASKS, ASKED, FRAME - 0x130, {UC_X86_REG_EBP: FRAME, UC_X86_REG_EBX: FRAME + 0x40,
                                                           UC_X86_REG_EAX: COOK + 0x100})
        requests, count, given = after[0], after[1], self.read(sp + 8)
        assert self.read(sp + 12) == QUERY
        for vector, size in ((-0x6C, 8), (-0x5C, 4)):
            first, end, room = struct.unpack("<3I", self.emu.mem_read(FRAME + vector, 12))
            assert end == room == first + size * count, "an array that is not full"
        asked = [struct.unpack("<2I", self.emu.mem_read(requests + 8 * at, 8)) for at in range(count)]
        return [(self.text(path), number, self.read(given + 4 * at) != 0) for at, (path, number) in enumerate(asked)], (after, sp)

    def makes(self, asked, missing=None):
        """The world's cook takes the answer to a query that asked so, with nothing for the path `missing`: what is
        registered, in order; and where the cook is left."""
        self.registered, self.freed = [], []
        self.emu.mem_write(RESULTS, bytes(0x20000))
        for at, value in ((0x20, QUERY), (0x38, len(asked))):
            self.word(RESULTS + at, value)
        self.parts = [RESOURCES + RESOURCE_SIZE * at for at in range(len(asked))]
        for at, (path, number, _) in enumerate(asked):
            if number == CLIP_LIST:
                self.parts[at] = 0 if path == missing else LISTS[LIST_PATHS.index(path)]
            else:
                self.word(self.parts[at], RULE_TABLE)
                self.word(self.parts[at] + REFERENCES, 100)
            self.word(RESULTS + RESULT + RESULT_SIZE * at + 0x84, number)
            self.word(RESULTS + RESULT + RESULT_SIZE * at + 0xDC, self.parts[at])
        sp = FRAME
        #        its results, -, the options, -, the registry, -, -, -, -, -, the config
        given = (RESULTS, 0, OPTIONS, 0, REGISTRY, 0, 0, 0, 0, 0, VALUES + 0x900)
        self.emu.mem_write(sp, struct.pack("<12I", respawn.RETURN, *given))
        after = self._run(MAKES, MADE, sp, {UC_X86_REG_ECX: COOK})
        return self.registered, after


ALL = (3,) * rule.PLACES
STARTS = (rule.Game.begin, rule.Game.begin_replay)
THE_LISTS = [(path, CLIP_LIST, False) for path in LIST_PATHS]


def a_mission_loads_the_lists(exe, original):
    for kits in ((1,), ALL):
        own, _ = World(original, kits=kits).asks()
        assert len(own) == 3 + len(RULES) + sum(kits) and own[0][1] == SCENE, own[:3]
        for start in STARTS:
            game = World(exe, kits=kits)
            start(game, *rule.MISSION)
            asked, _ = game.asks()
            assert asked == [*own, *THE_LISTS], asked[-3:]
            registered, _ = game.makes(asked)
            rules, players = game.parts[3:3 + len(RULES)], game.parts[3 + len(RULES):-len(LISTS)]
            assert registered == [*rules, *game.pairs, *players], len(registered)
            assert [game.read(kept + REFERENCES) for kept in LISTS] == [2] * len(LISTS) and not game.freed
    print(f"ok: a mission asks for the lists after the game's own {len(own)} requests, live and in a replay; their {len(game.pairs)} "
          f"pairs are registered after {len(rules)} rules and before {len(players)} players")
    return own


def another_match_is_the_originals(exe, original, own):
    game, stock = World(exe, *rule.MISSION, kits=ALL), World(original, kits=ALL)
    game.makes([*own, *THE_LISTS])
    for kept in LISTS:
        game.word(kept + REFERENCES, 1)                  # its query is over: the match alone holds the lists
    for start in STARTS:
        for entries in ((), ((8, b"\x01"),), rule.MISSION[:1]):
            for run in (game, stock):
                start(run, *entries)
            assert game.asks() == stock.asks()
            assert game.makes(own) == stock.makes(own)
    assert [game.read(kept + REFERENCES) for kept in LISTS] == [0] * len(LISTS)
    print("ok: any other match asks and registers as the original does, and the lists of the mission before it are let go")


def what_was_asked_for_counts(exe, own):
    game = World(exe, *rule.MISSION, kits=ALL)
    asked, _ = game.asks()
    game.begin()                                         # another match's options, before this one's world is there
    assert game.makes(asked)[0][len(RULES):-60] == game.pairs
    game.begin(*rule.MISSION)
    assert len(game.makes(own)[0]) == len(RULES) + 60 and game.freed == []
    assert [game.read(kept + REFERENCES) for kept in LISTS] == [1] * len(LISTS)
    print("ok: a world registers the lists that its own query asked for, whatever match's options came since")


def without_a_list(exe, own):
    for path in LIST_PATHS:
        says = f"calm clips: this game's files have not {path.decode()}, "
        game = World(exe, *rule.MISSION, kits=ALL)
        game.connects()
        registered, _ = game.makes([*own, *THE_LISTS], missing=path)
        assert registered == game.parts[3:-len(LISTS)], len(registered)
        assert len(game.said) == 1 and says in game.said[0], game.said
        print(f"ok: a game without that list makes a world without the lists and gives the match up: {game.said[0]}")

        game = World(exe, *rule.MISSION, kits=ALL)
        try:
            game.makes([*own, *THE_LISTS], missing=path)
        except UcError:
            pass
        assert game.stopped is None and len(game.registered) == len(RULES)
        assert len(game.said) == 2 and says in game.said[0], game.said
        assert "a patch panicked at " in game.said[1], game.said[1]
    print("ok: one that plays a recording stops")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    own = a_mission_loads_the_lists(exe, original)
    another_match_is_the_originals(exe, original, own)
    what_was_asked_for_counts(exe, own)
    without_a_list(exe, own)


if __name__ == "__main__":
    main()
