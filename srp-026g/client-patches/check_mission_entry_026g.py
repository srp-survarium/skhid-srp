#!/usr/bin/env python3
"""Patch 600 (mission_rule) at a place's entry: no body comes into a mission's match without a whole life,
and a game that gets late what was missing goes back and lets it in (docs/notes/client_patch.md).

    python check_mission_entry_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own world core plays whole matches: it takes the server's messages
(enter_match 0x2D1470, leave_match 0x2D18A0, change_input<profile_input> 0x1FB730), moves on
(move 0x2D2E40), goes back when a message comes late, and saves each tick and loads it again. Played for
the game are the pools of its nodes, all that a world holds besides its places and the respawn rule, and
the players: of each the world has whether he lives, since when, where and in which kit, and one that is
in the match with nobody there cannot be loaded.

1. The crate's kept runs of lives and of entries (crates/mission-rule/runs): after each tick the world
   holds the rule the crate says, and whoever is to come comes, where and in the kit his command named.
   Whoever stays out is not in the core's mask, not in what the game keeps of it and not in the world.
2. Every value of every life, late by one tick after the entry, by three and by as much as a game can go
   back, alone or lost and sent again: then each world kept is byte for byte that of a game that lost
   nothing. So it is if the place was let in once more meanwhile.
3. A value that never comes, or later than a game can go back: the place stays out, the log says so, and
   the match goes on. A new command and a new entry bring the body in.
4. A place let in twice before either is played comes once: a player too, and a body whose next life waits
   already. A place whose life is gone from the world that the game goes back to stays out, though it was
   in before, and its leave is then nobody's.
5. Within a tick the entries come first, then the commands, then the deaths: a life that is whole in the
   tick of the entry is too late for it, one commanded then is the next, and a death ends a calm that is
   commanded in its tick.
6. A body whose kit its place did not bring stays out. In any other match everybody comes in, and each
   world is that of the original.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base
from check_mission_rule_026g import KILL, NEVER, ON_EVENT, PLACES, PLACES_FIRST, PLACE_SIZE, TICK_MS

CORE = respawn.CORE
ENTER_MATCH, LEAVE_MATCH = 0x2D1470, 0x2D18A0            # EAX the time; stdcall (core, place)
CHANGE_INPUT = 0x1FB730                                  # EAX the core; stdcall (value, time, place, from the server, 0, 0, out)
MOVE = 0x2D2E40                                          # EAX the time; stdcall (core)
SERIALIZE = 0x2D2570                                     # stdcall (core, state)
STATE_MADE = 0x324510                                    # ESI a state
STATE_MADE_END = 0x3246C0                                # there a patch gives it more room, from the game's allocator

# The core's: who is in the match, the events, the kept states and masks, its times.
IN_THE_MATCH, STATES, KEPT_MASKS = rule.IN_THE_MATCH, CORE + 0x2FB8, CORE + 0x12280
SERVERS_LISTS, SERVERS_LIST_SIZE = CORE + 0x10330, 0x190
TICK_LISTS, HORIZON, PRESENT, GOES_BACK_TO, OWN_PLACE = (CORE + at for at in (0x18840, 0x18FB4, 0x18FBC, 0x18FC8, 0x18FDC))
NO_LIST = TICK_LISTS + 0xFF * 0x10                       # where the original takes a place that is in no list out of one
SOMEONES = b"\x11" * 0x10                                # and what stands there is not the lists'
MOST_BACK = 950                                          # a value later than this has no state before it

# A kept state: the places' kits and players, the rules' bytes, its neighbours, its time.
STATE_SIZE, STATES_KEPT = 0xC1000, 21
STATE_PLACE, PLACE_KITS, PLACE_PLAYER = 0x9054, 0x1004, 0x2050
STATE_RULES, OLDER, NEWER, TIME = 0xB7EE4, 0xC0BA8, 0xC0BAC, 0xC0BB0
# A kept state's room for the rules: the original's own is 0x800 bytes, less than a mission's rule. In the game it grows
# on the heap (world_sections_026g.asm); here each state gets a room of its own.
RULES_ROOMS, RULES_ROOM = 0x52000000, 0x1000

MADE, MADE_SIZE = 0x50000000, 0x1800000                  # the states, then the nodes
NODES = MADE + (STATES_KEPT + 1) * STATE_SIZE
STUBS = rule.STUBS + 0x40
SAVE, LOAD, PLAYER_TICK, SELECT, IS_OVER = (STUBS + 0x10 * at for at in range(5))
WORLD_THING, WORLD_TABLE, RULE_NODE, PLAYERS_POINT = (rule.STUBS + at for at in (0x400, 0x480, 0x500, 0x540))
RETURNS = {arguments: rule.STUBS + 0x600 + 4 * arguments for arguments in range(4)}
# Pools: who takes a node, and its size.
POOLS = {0x2D3D70: 0x1C0, 0x2D4350: 0x10, 0x1FCB00: 0x20, 0x1FCB60: 0x28}
TAKES_STATE = 0x2D3F90
# What a world holds besides: the hits, the blackboard, the effects. What the move measures of itself, and the log's filter.
STANDS_IN = {0x321B90: "c20400", 0x321C50: "c20400", 0x323D60: "c3", 0x323DC0: "c3", 0x2DDAD0: "c20800", 0x2DDDF0: "c20c00",
             0x14610: "8bc6c3", 0x18120: "c3", 0x1B810: "c3", 0x111860: "31c0c3"}
SETTLED = {0x1F1D60C: 1, 0xA2B394C: 1, 0xA2B3948: 0, 0xADE4AC: NEVER, 0xADE4B0: 0, 0xA2B3954: 1, 0xA2B3950: 0}

FIRST = TICK_MS                                          # the core's clock at a match's start, where a run has 0
FEET_OF_A_PLAYER = (12.0, 3.0, -7.0)
SOON = 300                                               # so long before its tick a message comes in time


# The rule's state (crates/mission-rule/src/wire.rs): a byte, then what is of each place, which begins with his life.
HEAD, OF_A_PLACE, LIFE = 1, 8, 3


def life_at(place):
    return HEAD + OF_A_PLACE * place


def life_in(world, place):
    """What the rule's state in `world` (one of Match.worlds) says of the life of `place`."""
    state = world[1][-len(rule.EMPTY):]
    return state[life_at(place):life_at(place) + LIFE]


class Match(rule.Game):
    """A match with the options' `entries`, played by the game's core. `deaths`: (time, place) of who dies, the match's own
    hits: whoever lives then dies then, each time it is played. All times are a run's."""

    def __init__(self, exe, *entries, deaths=()):
        super().__init__(exe, *entries)
        self.deaths, self.men, self.saved, self.came = set(deaths), {}, {}, []
        self.emu.mem_map(MADE, MADE_SIZE, UC_PROT_ALL)
        self.next_node = NODES
        self._make_world()
        self._make_first_state()

    def _make_world(self):
        for at, value in SETTLED.items():
            self.word(at, value)
        for at, code in STANDS_IN.items():
            self.emu.mem_write(at, bytes.fromhex(code))
        for arguments, at in RETURNS.items():
            self.emu.mem_write(at, b"\xc2" + bytes([4 * arguments, 0]))
        self.emu.mem_write(IS_OVER, bytes.fromhex("30c0c20400"))
        for at in (*POOLS, TAKES_STATE):
            self.emu.hook_add(UC_HOOK_CODE, self._pool, begin=at, end=at)
        for at in (SAVE, LOAD, PLAYER_TICK, SELECT):
            self.emu.hook_add(UC_HOOK_CODE, self._stands_in, begin=at, end=at)
        for slot, function in ((0x20, respawn.ENTERED), (0x24, rule.LEFT), (0x3C, respawn.SERIALIZE),
                               (0x40, respawn.DESERIALIZE), (0x48, IS_OVER), (0x54, SELECT)):
            self.word(rule.RULE_TABLE + slot, function)
        self.word(rule.PLAYER_TABLE + 0x38, SAVE)
        self.word(rule.PLAYER_TABLE + 0x3C, LOAD)
        # The physics, and the two things that hold the effects: each saves itself and loads itself.
        for slot, arguments in ((0x08, 2), (0x0C, 3), (0x1C, 2), (0x20, 2), (0x40, 1), (0x44, 2)):
            self.word(WORLD_TABLE + slot, RETURNS[arguments])
        for at, value in ((WORLD_THING, WORLD_TABLE), (WORLD_THING + 4, WORLD_THING), (CORE + 0x18FA4, WORLD_THING),
                          (CORE + 0x18FA8, 0), (CORE + 0x18914, 0), (CORE + 0x19030, WORLD_THING),
                          (CORE + 0x19034, WORLD_THING), (CORE + 0x19020, WORLD_THING + 4)):
            self.word(at, value)
        self.word(respawn.RULE_LIST, respawn.RULE)
        self.emu.mem_write(PLAYERS_POINT, struct.pack("<2I7f", 0, 0, *FEET_OF_A_PLAYER, 0, 0, 0, 0))
        self._make_tick_lists()
        self.word(SERVERS_LISTS, SERVERS_LISTS + 0xC)
        self.emu.mem_write(SERVERS_LISTS + 0xC, bytes(PLACES * SERVERS_LIST_SIZE))

    def _make_tick_lists(self):
        """The respawn rule's tick is in the first list from the start, a place's as long as it is in the match."""
        self.emu.mem_write(TICK_LISTS, bytes(7 * 0x10))
        self.emu.mem_write(RULE_NODE, struct.pack("<6I", respawn.RULE, rule.TICK, 0, 0, 0, 0))
        self.emu.mem_write(TICK_LISTS, struct.pack("<3I", 1, RULE_NODE, RULE_NODE))
        for place in range(PLACES):
            entry = PLACES_FIRST + place * PLACE_SIZE
            self.emu.mem_write(entry + 0xC, bytes(4))
            self.emu.mem_write(entry + 0x10, struct.pack("<7I", entry, PLAYER_TICK, 0, 0, 100 + place, 0xFF, CORE))
            self.emu.mem_write(entry + 0x2C, bytes([place]))

    def _make_first_state(self):
        self.word(IN_THE_MATCH, 0)
        self.emu.mem_write(NO_LIST, SOMEONES)
        self.emu.mem_write(CORE + 4, bytes(8))
        self.word(HORIZON, 500)
        self.emu.mem_write(PRESENT, struct.pack("<4I", TICK_MS, FIRST, FIRST, NEVER))
        self.emu.mem_write(GOES_BACK_TO + 0xC, bytes(4))                             # no world was loaded yet
        self.emu.mem_write(OWN_PLACE, bytes([PLACES, 0, 0, 0, 0]))                   # the game of nobody in the match
        self.emu.mem_write(STATE_MADE_END, bytes.fromhex("899ec80b0c00"))            # the original's: its own room will do
        self.free = [MADE + at * STATE_SIZE for at in range(STATES_KEPT)]
        self.emu.mem_map(RULES_ROOMS, STATES_KEPT * RULES_ROOM)
        for at, state in enumerate(self.free):
            self.call(STATE_MADE, UC_X86_REG_ESI, state, (), 0)
            self.word(state + STATE_RULES, RULES_ROOMS + at * RULES_ROOM)          # where its data is
            self.word(state + STATE_RULES + 4, RULES_ROOM)                         # and how much it holds
        mask = self.node(0x10)
        self.word(mask + 0xC, FIRST)
        self.emu.mem_write(KEPT_MASKS, struct.pack("<3I", 1, mask, mask))
        first = self.free.pop(0)
        self.call(SERIALIZE, UC_X86_REG_EAX, 0, (CORE, first), 8)
        self.emu.mem_write(STATES, struct.pack("<3I", 1, first, first))

    def call(self, function, register, value, arguments, pops):
        sp = hide.STACK + 0xE000
        self.emu.mem_write(sp, struct.pack(f"<{1 + len(arguments)}I", respawn.RETURN, *arguments))
        after, sp_after = self.run(function, (respawn.RETURN,), sp, {**hide.GAME, register: value})
        assert self.stopped == respawn.RETURN and sp_after == sp + 4 + pops, f"{function:#x} stopped at {self.stopped or 0:#x}"
        return after[UC_X86_REG_EAX]

    def node(self, size):
        at, self.next_node = self.next_node, self.next_node + size
        assert self.next_node <= MADE + MADE_SIZE
        self.emu.mem_write(at, bytes(size))
        return at

    def _pool(self, emu, address, *_):
        if address == TAKES_STATE:
            made = self.free.pop(0) if self.free else self._oldest_state()
        else:
            made = self.node(POOLS[address])
            if address == 0x1FCB60:
                emu.mem_write(made + 0x25, b"\x01")
        emu.reg_write(UC_X86_REG_EAX, made)
        self.leave(emu, 0)

    def _oldest_state(self):
        count, oldest = struct.unpack("<2I", self.emu.mem_read(STATES, 8))
        newer = self.read(oldest + NEWER)
        self.word(newer + OLDER, 0)
        self.emu.mem_write(STATES, struct.pack("<2I", count - 1, newer))
        return oldest

    def write(self, emu, address, *_):
        """What a state is written with is the game's own; the base's writer is kept for a rule alone."""
        if self.read(emu.reg_read(UC_X86_REG_ESP) + 4) == respawn.WRITER:
            super().write(emu, address)

    def _player_calls(self, emu, address, *_):
        this, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        if address in (rule.SHOW_KIT, rule.DAMAGE_MODEL):
            return super()._player_calls(emu, address)
        place, kit = emu.mem_read(this + 0x114, 2)
        if address == rule.INITIALIZE:                       # (time, feet, yaw, pitch)
            time, feet = struct.unpack("<2I", emu.mem_read(sp + 4, 8))
            yaw, = struct.unpack("<f", emu.mem_read(sp + 12, 4))
            feet = struct.unpack("<3f", emu.mem_read(feet, 12))
            began = ("in", place, kit, time - FIRST, tuple(map(rule.near, feet)), rule.near(yaw))
            self.came.append(began)
            self.men[place] = (*began, "alive")
            emu.mem_write(this + 0x33C, b"\x01")
            return self.leave(emu, 16)
        emu.mem_write(this + 0x33F, bytes([address == rule.INSERT]))
        if address == rule.REMOVE:
            self.men.pop(place, None)
        return self.leave(emu, 4)

    def _stands_in(self, emu, address, *_):
        this, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        if address == SELECT:                                # (team, the due, the living, ms, time, the points chosen)
            due, chosen = self.read(sp + 8), self.read(sp + 24)
            first, end = struct.unpack("<2I", emu.mem_read(due, 8))
            for _ in range(first, end, 4):
                self.word(self.read(chosen + 4), PLAYERS_POINT)
                self.word(chosen + 4, self.read(chosen + 4) + 4)
            return self.leave(emu, 24)
        if address == PLAYER_TICK:                           # (ms, time, on the grid) of a place
            place, time = (this - PLACES_FIRST) // PLACE_SIZE, self.read(sp + 8)
            if (time - FIRST, place) not in self.deaths or self.men[place][-1] != "alive":
                return self.leave(emu, 12)
            self.men[place] = (*self.men[place][:-1], "dead")
            emu.mem_write(self.player(place, self.men[place][2]) + 0x33C, b"\x00")
            emu.mem_write(rule.EVENT_DATA, bytes([0, place]))        # he goes on as the respawn rule's handler of the kill
            emu.mem_write(sp + 4, struct.pack("<3I", KILL, rule.EVENT_DATA, time))
            emu.reg_write(UC_X86_REG_ECX, respawn.RULE)
            return emu.reg_write(UC_X86_REG_EIP, ON_EVENT)
        place, = emu.mem_read(this + 0x114, 1)
        if address == SAVE:                                  # (writer, two more of the state's, its player)
            self.saved[self.read(sp + 16)] = self.men.get(place)
            return self.leave(emu, 16)
        man = self.saved[self.read(sp + 12)]                 # (reader, its rest, the state's player, four more)
        assert man, f"place {place} is in the match, and nobody is there"
        self.men[place] = man
        emu.mem_write(this + 0x33C, bytes([man[-1] == "alive"]))
        return self.leave(emu, 28)

    # The server's messages, each taken as the game's handler does.

    def let_in(self, place, time):
        return self.call(ENTER_MATCH, UC_X86_REG_EAX, FIRST + time, (CORE, place), 8)

    def take_out(self, place, time):
        return self.call(LEAVE_MATCH, UC_X86_REG_EAX, FIRST + time, (CORE, place), 8)

    def value(self, lane, byte, time):
        out = self.node(4)
        return self.call(CHANGE_INPUT, UC_X86_REG_EAX, CORE, (byte, FIRST + time, lane, 1, 0, 0, out), 28)

    def move(self, time):
        self.word(rule.CLOCK, self.read(rule.CLOCK) + 5000)  # so far apart that the log holds no line back
        self.call(MOVE, UC_X86_REG_EAX, FIRST + time, (CORE,), 4)

    # What the game has.

    def worlds(self):
        """The states kept, by their times: who is in the match, his kits and himself, and the respawn rule's bytes with the
        mission's after them."""
        worlds, state = {}, self.read(STATES + 4)
        while state:
            time = self.read(state + TIME) - FIRST
            present = self.kept_mask(time)
            places = {}
            for place in range(PLACES):
                if present >> place & 1:
                    own = state + place * STATE_PLACE
                    kits = bytes(self.emu.mem_read(self.read(own + PLACE_KITS), self.read(own + PLACE_KITS + 8)))
                    places[place] = kits, self.saved[own + PLACE_PLAYER]
            first, _, size = struct.unpack("<3I", self.emu.mem_read(state + STATE_RULES, 12))
            worlds[time] = places, bytes(self.emu.mem_read(first, size))
            state = self.read(state + NEWER)
        return worlds

    def kept_mask(self, time):
        """Who the game believes was in the match then."""
        kept = self.read(KEPT_MASKS + 8)
        while self.read(kept + 0xC) > FIRST + time:
            kept = self.read(kept + 4)
        return self.read(kept + 8)

    def present(self):
        """The places in the match; each is once in the list of those that tick."""
        mask, ticks, node = self.read(IN_THE_MATCH), [], self.read(TICK_LISTS + 4)
        while node:
            if node != RULE_NODE:
                ticks.append((node - 0x10 - PLACES_FIRST) // PLACE_SIZE)
            node = self.read(node + 0xC)
        places = [place for place in range(PLACES) if mask >> place & 1]
        assert sorted(ticks) == places == sorted(self.men), (ticks, places, self.men)
        assert self.emu.mem_read(NO_LIST, len(SOMEONES)) == SOMEONES, "a place was taken out of no list"
        return places


def messages(run):
    """What the server sends of a run, as (when it comes, what, its tick): a value in good time, an entry and a leave just
    before their ticks, for a game takes them only when it has played the place's last one."""
    sent = []
    for time, events in run.items():
        for what, *rest in events:
            if what == "value":
                sent.append([max(time - SOON, TICK_MS), ("value", int(rest[0]), int(rest[1], 16)), time])
            elif what in ("enters", "leaves"):
                sent.append([time, (what, int(rest[0])), time])
    return sent


def deaths(run):
    return {(time, int(event[1])) for time, events in run.items() for event in events if event[0] == "dies"}


def play(game, sent, until, each_tick=lambda time: None):
    """The game takes what has come and moves on, tick by tick."""
    for now in range(TICK_MS, until + TICK_MS, TICK_MS):
        for comes, (what, place, *value), time in sent:
            if comes == now:
                if what == "value":
                    game.value(place, *value, time)
                else:
                    (game.let_in if what == "enters" else game.take_out)(place, time)
        game.move(now)
        each_tick(now)


RUNS = {name: rule.read_run(name) for name in ("lives.txt", "entries.txt")}
TABLES = rule.mission(3, 3)
PLAYER = None
# By the tick, who comes: each body with the rows its command named, a player where the game puts him.
COMES = {
    "lives.txt": {500: {1: (0, 0), 2: (1, 1)}, 1100: {2: (2, 2)}, 1300: {1: (1, 0)}, 1900: {1: (0, 1)}, 2700: {1: (0, 1)}},
    "entries.txt": {400: {1: (0, 0)}, 1500: {1: (1, 1)}, 1950: {1: (2, 2)}, 2000: {0: PLAYER}, 2250: {0: PLAYER}, 2550: {1: (1, 2)}},
}
# The entries of the runs for which nobody comes: with no life, a part of one, one it has had, at a point and as a character
# that are not there.
NOBODY_COMES = {"lives.txt": (), "entries.txt": (100, 300, 750, 1000, 1250)}


def life(place, time, rows):
    if rows is PLAYER:
        return "in", place, 0, time, FEET_OF_A_PLAYER, 0
    return rule.life(place, time, *rows)


def begun(comes):
    return [life(place, time, rows) for time, places in comes.items() for place, rows in places.items()]


def told(place):
    return f"srp: mission rule: place {place}: let in without a whole life, so it stays out"


def the_kept_runs(exe):
    for name, run in RUNS.items():
        rules, game = rule.rules_of(run), Match(exe, *TABLES, deaths=deaths(run))

        def the_world_is_the_crates(time):
            rules_then = game.worlds()[time][1]
            assert rules_then.endswith(rules[time]), f"{name} at {time} ms"
            present = game.present()
            assert present == [place for place in range(PLACES) if game.kept_mask(time) >> place & 1]
            assert time not in NOBODY_COMES[name] or not present, f"{name} at {time} ms: {present}"

        play(game, messages(run), max(run), the_world_is_the_crates)
        assert game.came == begun(COMES[name]), (name, game.came)
        assert set(game.said) == ({told(1)} if NOBODY_COMES[name] else set()), (name, game.said)
        print(f"ok: {name}: {len(game.came)} lives begin as they were commanded and {len(NOBODY_COMES[name])} entries bring "
              f"nobody; after each of {max(run) // TICK_MS} ticks the world holds the crate's rule")


def late_values(exe):
    run, until = RUNS["lives.txt"], 3650
    in_time = Match(exe, *TABLES, deaths=deaths(run))
    play(in_time, messages(run), until)
    worlds, played = in_time.worlds(), 0
    assert len(worlds) == STATES_KEPT and in_time.present() == [1, 2]
    # The last life of place 1, whose worlds are all kept at the end, and the first of place 2, after which much more happens
    # and which is over at 1050 ms: the server takes no place out whose entry a game could still change.
    lives = {1: (0, (2450, 2500, 2550, 2600), 2700, until), 2: (0, (50, 100, 150, 200), 500, 1050)}
    for place, (lane, values, entry, leaves) in lives.items():
        for time in values:
            for comes, again in ((entry + TICK_MS, 0), (entry + 3 * TICK_MS, 0), (min(time + MOST_BACK, leaves - TICK_MS), 0),
                                 (entry + 3 * TICK_MS, 2 * TICK_MS), (entry + 4 * TICK_MS, -1)):
                sent = messages(run)
                late, = [message for message in sent if message[1][:2] == ("value", lane) and message[2] == time]
                late[0] = comes
                if again > 0:                                # the first copy lost, the next two come
                    sent.append([comes + again, *late[1:]])
                if again < 0:                                # the server has let him in once more by then
                    sent.append([entry + 2 * TICK_MS, ("enters", place), entry + 3 * TICK_MS])
                game = Match(exe, *TABLES, deaths=deaths(run))
                out = []
                play(game, sent, until,
                     lambda now: out.append(now) if entry <= now < leaves and place not in game.present() else None)
                assert out == list(range(entry, comes, TICK_MS)), (time, comes, out)
                assert game.worlds() == worlds, f"the value of {time} ms on lane {lane}, come at {comes} ms"
                assert told(place) in game.said, game.said
                played += 1
    print(f"ok: {played} matches in which a value of a life comes after the entry, up to {MOST_BACK} ms late, once, lost and sent "
          f"again, or with a second entry meanwhile: the place is out till then, and each world kept is as if nothing were lost")


def values_that_never_come(exe):
    run, entry = {time: events for time, events in RUNS["lives.txt"].items() if time <= 500}, 500
    whole = Match(exe, *TABLES)
    play(whole, messages(run), 2500)
    assert whole.present() == [1, 2]
    without_2 = [message for message in messages(run) if message[1] != ("enters", 2)]
    for time in (50, 100, 150, 200):
        for comes in (None, time + MOST_BACK + 2 * TICK_MS):
            sent = messages(run)
            late, = [message for message in sent if message[1][:2] == ("value", 0) and message[2] == time]
            sent.remove(late)
            if comes:
                sent.append([comes, *late[1:]])
            new_life = [[1500, ("value", 5, byte), 1600 + TICK_MS * at] for at, byte in enumerate((0x08, 0x62, 0x40, 0x48))]
            sent += [*new_life, [1850, ("enters", 2), 1850]]
            game, out = Match(exe, *TABLES), []
            play(game, sent, 2500, lambda now: out.append(now) if entry <= now and 2 not in game.present() else None)
            assert out == list(range(entry, 1850, TICK_MS)), (time, comes, out)
            assert game.came == [life(1, 500, (0, 0)), life(2, 1850, (1, 1))], game.came
            assert told(2) in game.said, game.said
    game = Match(exe, *TABLES)
    play(game, without_2, 2500)
    assert game.present() == [1] and not game.said
    print("ok: a value that never comes, or later than a game can go back, costs its body the entry and nothing else; a new "
          "command and a new entry bring it in")


def twice_and_undone(exe):
    run = {time: events for time, events in RUNS["lives.txt"].items() if time <= 500}
    for second in (550, 800):
        game = Match(exe, *TABLES)
        play(game, [*messages(run), [350, ("enters", 1), 500], [400, ("enters", 1), second]], 1200)
        assert game.present() == [1, 2] and game.came == [life(1, 500, (0, 0)), life(2, 500, (1, 1))], game.came
    game = Match(exe, *TABLES)
    play(game, [[350, ("enters", 0), 500], [400, ("enters", 0), 800]], 1200)
    assert game.present() == [0] and game.came == [life(0, 500, PLAYER)], game.came
    game = Match(exe, *TABLES)
    next_life = [[400, ("value", 5, byte), 550 + TICK_MS * at] for at, byte in enumerate((0x08, 0x42, 0x41, 0x40))]
    play(game, [*messages(run), *next_life, [400, ("enters", 2), 800]], 1200)
    assert game.present() == [1, 2] and game.came == [life(1, 500, (0, 0)), life(2, 500, (1, 1))], game.came
    a_life = 1                                               # and not begun: it waits for his next entry
    assert life_in(game.worlds()[1200], 2) == bytes([a_life, 2, 0])
    print("ok: a place that is let in twice before either is played comes once: a body, a player, a body whose next life waits")

    # The game goes back to a world of 300 ms in which place 2 has no life, and all after it is played anew.
    game = Match(exe, *TABLES)
    play(game, messages(run), 700)
    assert game.present() == [1, 2]
    state = game.read(STATES + 4)
    while game.read(state + TIME) < FIRST + 300:
        state = game.read(state + NEWER)
    first, _, size = struct.unpack("<3I", game.emu.mem_read(state + STATE_RULES, 12))
    of_place_2 = first + size - len(rule.EMPTY) + life_at(2)
    assert game.emu.mem_read(of_place_2, 1) == b"\x01"
    game.emu.mem_write(of_place_2, bytes(LIFE))
    game.value(6, 0x13, 350)                                 # a value that brings the game back to that world
    game.take_out(2, 750)
    for now in (750, 800):
        game.move(now)
    assert game.present() == [1] and all(game.kept_mask(time) == 0b10 for time in range(500, 850, TICK_MS))
    game.value(6, 0x61, 700)                                 # and back once more, to a world after the entry and before the leave
    game.move(850)
    assert game.present() == [1] and told(2) in game.said, (game.present(), game.said)
    print("ok: a place whose life is gone from the world gone back to stays out though it was in, and its leave is nobody's")


def the_order_within_a_tick(exe):
    run = {time: events for time, events in RUNS["lives.txt"].items() if time <= 250}
    game = Match(exe, *TABLES)
    # The life of place 1 is whole at 250 ms, that of place 2 at 200 ms; at 300 ms place 2 gets another.
    another = [[100, ("value", 4, byte), 150 + TICK_MS * at] for at, byte in enumerate((0x08, 0x42, 0x41, 0x40))]
    calm = [[700, ("value", 6, 0x13), 750], [700, ("value", 6, 0x62), 800]]
    entries = [[250, ("enters", 1), 250], [300, ("enters", 2), 300]]
    game.deaths = {(800, 2)}
    play(game, [*messages(run), *another, *calm, *entries], 900)
    assert game.came == [life(2, 300, (1, 1))] and game.present() == [2] and game.said == [told(1)], (game.came, game.said)
    of_place_2 = lambda time: life_in(game.worlds()[time], 2)
    a_life, held = 1, 2                                      # and neither calm nor begun: the next one, at point 2, waits
    assert of_place_2(300) == bytes([a_life, 2, 0]) and of_place_2(800) == bytes([a_life | held, 2, 0]), of_place_2(800).hex()
    print("ok: a life that is whole in the tick of the entry is too late for it, one commanded then is the next, and a death "
          "ends the calm that was commanded in its tick")


def other_kits_and_other_matches(exe, original):
    run = {time: events for time, events in RUNS["lives.txt"].items() if time <= 500}
    game = Match(exe, *TABLES)
    game.word(PLACES_FIRST + 2 * PLACE_SIZE + 4 * rule.kit_of(1), 0)
    play(game, messages(run), 700)
    assert game.present() == [1] and game.said == [told(2)], game.said
    print("ok: a body whose kit its place did not bring stays out")

    worlds = []
    for data in (exe, original):
        for entries in ((), TABLES[1:]):
            game = Match(data, *entries, deaths=deaths(RUNS["lives.txt"]))
            sent = messages(RUNS["lives.txt"])
            sent = [message for message in sent if message[1][0] != "value" or message[2] > 1000]
            play(game, sent, 1800)
            assert {place for _, place, *_ in game.came} == {1, 2} and not game.said
            worlds.append((game.came, game.worlds()))
    assert all(world == worlds[0] for world in worlds[1:])
    print("ok: in any other match whoever is let in comes, and each world is that of the original")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    the_kept_runs(exe)
    late_values(exe)
    values_that_never_come(exe)
    twice_and_undone(exe)
    the_order_within_a_tick(exe)
    other_kits_and_other_matches(exe, original)


if __name__ == "__main__":
    main()
