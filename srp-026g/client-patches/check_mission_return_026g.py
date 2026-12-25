#!/usr/bin/env python3
"""Patches 425 and 600 (departed, mission_rule): who takes a body's place in a mission that another man has left
(docs/notes/client_patch.md).

    python check_mission_return_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own world core plays whole matches as in check_mission_entry_026g.py, here with
the match's statistics, in whose part of a world the notes of the places that are out lie, and with items in the
places' profiles, which are the options' own. Played for the game: a life takes 10 of each of its place's items with it,
its removal puts 3 back; it begins with full pools of health, and a world has the items and the pools of the places that are in.

1. A new man finds what the place's profile had at the match's start, whatever the last one used, and is in his own kit
   from the start. The one who left comes back to what he left, in the kit he had. It is so before any rule hears of
   the entry, and whatever a game that was away has of the place. A new man is whole; the one who comes back is as hurt as he
   left, in 255ths of each pool, and as slow with an empty leg.
2. The open drop of the last man lies on through the new one's life.
3. A place that nobody has left is told to take its man back: he comes as a new man, and the log says so.
4. A command that comes after the entry, as late as a game can go back: each world kept, its notes too, is that of a game that
   had it in time.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_blackout_026g as blackout
import check_departed_026g as departed
import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_entry_026g as entry
import check_mission_rule_026g as rule
import check_weapon_stats_026g as stats
import patch_026g as base
from check_mission_entry_026g import CORE, MOST_BACK, STATES
from check_mission_rule_026g import PLACES, PLACES_FIRST, PLACE_SIZE, TICK_MS

OPTIONS_READ = 0x27B92D
PROFILE_SIZE, TEAM = 0x45FC, 0x45EC
ITEMS = 3
STATISTICS, STATISTICS_SIZE = 0x52000000, 0x10000
HANDLER, SHARED = STATISTICS, STATISTICS + 8
READER, RECORDS = STATISTICS + 0x8000, STATISTICS + 0x8100
MEN, MEN_SIZE, MAN_SIZE = 0x53000000, 0x100000, 0x2000     # each player's damage model, then his pools
POOL_SIZE, NAMES, THRESHOLD = 0x300, MEN + 0xF0000, MEN + 0xF1000
DAMAGE_MODEL, FIRST_POOL, OWNER = 0x2E0, 0x110, 0x3B0      # a player's; a damage model's
POOL = {"model": 0x7C, "name": 0x80, "maximum": 0x9C, "health": 0xA0, "slows": 0xD8, "thresholds": 0x28}
MAXIMA = {"body": 1.0, "head": 0.4, "right_leg": 0.5, "left_leg": 0.55, "right_hand": 0.5, "left_hand": 0.5, "pain": 1.0,
          "infection": 1.0}
HURT = {"body": 0.4, "left_leg": 0.0, "infection": 0.901}  # what the man at place 2 has of his first life
SLOW = -0.2                                                # and what an empty leg does to his pace
STATE_STATISTICS = 0xB76BC               # a kept state's: the first byte, the room, the size

NEW, AGAIN = 0x08, 0x18                  # the first value of a life's command (mission_rule::Code::Spawn)
TOOK, LEFT_OVER = 10, 3
DEATH = 9                                # the bytes of a place at the end of the rule (mission_rule::Blow, and one)
GUARDED = 3                              # the bytes after them: who is kept from harm
BLACKOUT = 7                             # then whose own picture is black, and since when
HOLDS = 12                               # then how the players are held and what they see
THING = 3                                # then: the carried thing (mission_rule::Thing)
RESTARTS = 3                             # then: the restarts and where the players begin
TURNED = 4                               # then: which rows of the scenery are turned
HITS = 4 * 5 * 2                         # then: the points of damage on 4 things, by 4 players and everyone else
FRIENDLY = 20 * 4 * 4                    # then: the 4 players' two sums on each of the 20 bodies
WORN = PLACES                            # then: the character each place wears, a byte
SPOKEN = 8 * 6                           # then: the recorded lines of the men
JOBS = PLACES * 5                        # then: what each place was told last of the work of its hands
STOWED = 3                               # then: whose gun is put away
MUSIC = 6                                # then what was said of the music
EASES = 8 * 20                           # after it: the ways of eased men


def profile(place):
    return blackout.OPTIONS + PROFILE_SIZE * place


def start_of(place):
    return [1000 * place + 100 + item for item in range(ITEMS)]


def single(number):
    return struct.unpack("<f", struct.pack("<f", number))[0]


WHOLE = {name: single(most) for name, most in MAXIMA.items()}
AS_HURT = {name: math.ceil(HURT[name] / most * 255) / 255 * most if name in HURT else most for name, most in MAXIMA.items()}


def after(amounts):
    """What is left of them when a life has gone."""
    return [amount - TOOK + LEFT_OVER for amount in amounts]


class Match(entry.Match):
    """`found`: what each place that entered had, as the rules heard of it: (place, time, the kit it is in, its items' amounts)."""

    def _make_players(self):
        super()._make_players()
        self.found, self.of_men = [], {}
        for place in range(PLACES):
            for kit in range(rule.KITS):
                self.word(self.player(place, kit) + 0x6B8, profile(place))
                self.word(self.player(place, kit) + 0x120, CORE)
        self._make_pools()
        self.emu.hook_add(UC_HOOK_CODE, self._options_read, begin=OPTIONS_READ, end=OPTIONS_READ)
        self.emu.hook_add(UC_HOOK_CODE, self._entered, begin=respawn.ENTERED, end=respawn.ENTERED)

    def _make_pools(self):
        self.emu.mem_map(MEN, MEN_SIZE, UC_PROT_ALL)
        names = {}
        for number, name in enumerate(MAXIMA):
            names[name] = NAMES + 0x20 * number
            self.emu.mem_write(names[name], name.encode() + b"\0")
        self.emu.mem_write(THRESHOLD, struct.pack("<I2f", 0, 0.2, SLOW))
        for place in range(PLACES):
            for kit in range(rule.KITS):
                player, model = self.player(place, kit), self.model(place, kit)
                self.word(player + DAMAGE_MODEL, model)
                self.word(model + OWNER, player)
                before = model + FIRST_POOL
                for name, most in MAXIMA.items():
                    pool = self.pool(place, kit, name)
                    self.word(before, pool)
                    self.word(pool + POOL["model"], model)
                    self.word(pool + POOL["name"], names[name])
                    self.emu.mem_write(pool + POOL["maximum"], struct.pack("<f", most))
                    before = pool
                self.word(self.pool(place, kit, "left_leg") + POOL["thresholds"], THRESHOLD)

    @staticmethod
    def model(place, kit):
        return MEN + MAN_SIZE * (rule.KITS * place + kit)

    def pool(self, place, kit, name):
        return self.model(place, kit) + 0x400 + POOL_SIZE * list(MAXIMA).index(name)

    def health(self, place, kit, put=None):
        """What each pool has, and how much the left leg slows him; `put`: such a pair."""
        at = [self.pool(place, kit, name) + POOL["health"] for name in MAXIMA]
        slows = self.pool(place, kit, "left_leg") + POOL["slows"]
        if put:
            for each, value in zip(at, put[0].values()):
                self.emu.mem_write(each, struct.pack("<f", value))
            self.emu.mem_write(slows, struct.pack("<f", put[1]))
        read = lambda where: struct.unpack("<f", self.emu.mem_read(where, 4))[0]
        return dict(zip(MAXIMA, map(read, at))), read(slows)

    def _options_read(self, *_):
        for place in range(PLACES):
            self.emu.mem_write(profile(place) + departed.ITEM_COUNT, bytes([ITEMS]))
            self.word(profile(place) + TEAM, 0)
            self.amounts(place, start_of(place))

    def _make_world(self):
        super()._make_world()
        self.emu.mem_map(STATISTICS, STATISTICS_SIZE, UC_PROT_ALL)
        self.call(stats.CONSTRUCT, UC_X86_REG_EDI, SHARED, (), 0)
        self.word(HANDLER, stats.HANDLER_VTABLE)
        self.word(HANDLER + 0x3238, CORE)
        self.word(SHARED + 0x31C8, blackout.OPTIONS)
        self.emu.mem_write(SHARED + 0x31E0, bytes([PLACES]))
        self.word(CORE + 0x18FA8, HANDLER)

    def amounts(self, place, put=None):
        at = [profile(place) + departed.ITEMS + departed.ITEM_SIZE * item + departed.AMOUNT for item in range(ITEMS)]
        for each, amount in zip(at, put or ()):
            self.word(each, amount)
        return [self.read(each) for each in at]

    def worn(self, place, kit=None):
        at = PLACES_FIRST + place * PLACE_SIZE + 0xC
        if kit is not None:
            self.emu.mem_write(at, bytes([kit]))
        return self.emu.mem_read(at, 1)[0]

    def _entered(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        place, time = self.read(sp + 4) & 0xFF, self.read(sp + 8)
        self.found.append((place, time - entry.FIRST, self.worn(place), self.amounts(place)))

    def _player_calls(self, emu, address, *_):
        this = emu.reg_read(UC_X86_REG_ECX)
        if address in (rule.INITIALIZE, rule.REMOVE):
            place, kit = emu.mem_read(this + 0x114, 2)
            if address == rule.INITIALIZE:
                time = self.read(emu.reg_read(UC_X86_REG_ESP) + 4) - entry.FIRST
                self.health(place, kit, (WHOLE | HURT if (place, time) == (2, 500) else WHOLE, 0.0))
            moved = -TOOK if address == rule.INITIALIZE else LEFT_OVER
            self.amounts(place, [amount + moved for amount in self.amounts(place)])
        return super()._player_calls(emu, address)

    def _stands_in(self, emu, address, *_):
        this, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        if address in (entry.SAVE, entry.LOAD):
            place, kit = emu.mem_read(this + 0x114, 2)
            if address == entry.SAVE:
                self.of_men[self.read(sp + 16)] = self.amounts(place), self.health(place, kit)
            else:
                amounts, health = self.of_men[self.read(sp + 12)]
                self.amounts(place, amounts)
                self.health(place, kit, health)
        return super()._stands_in(emu, address)

    def notes(self):
        """By the times of the kept states, what each has after the statistics: patch 165's empty tables, then the notes."""
        found, state = {}, self.read(STATES + 4)
        while state:
            first, _, size = struct.unpack("<3I", self.emu.mem_read(state + STATE_STATISTICS, 12))
            section = bytes(self.emu.mem_read(first, size))
            tables = bytes([1, PLACES, 0]) + bytes(PLACES)
            at = section.rindex(tables + tables + b"\x01") + 2 * len(tables)
            length, = struct.unpack_from("<H", section, at + 1)
            assert at + 3 + length == size, section[at:].hex()
            found[self.read(state + entry.TIME) - entry.FIRST] = section[at + 3:]
            state = self.read(state + entry.NEWER)
        return found

    def record(self, place, kit, data):
        """The place's weapon-pickup record, as a load of its player takes it."""
        self.emu.mem_write(RECORDS, data)
        self.emu.mem_write(READER, struct.pack("<3I", RECORDS, RECORDS, len(data)))
        registers = {**hide.GAME, UC_X86_REG_EBX: self.player(place, kit), UC_X86_REG_ESI: READER}
        self.run(departed.RECORD_LOAD, (departed.RECORD_LOAD_AFTER,), hide.STACK + 0xE000, registers)
        assert self.stopped == departed.RECORD_LOAD_AFTER and self.read(READER + 4) == RECORDS + len(data)


def command(who, place, point, character, time, comes=None):
    """The messages of a life's command, whose last value is of the tick `time`; the place's own lane."""
    bits = place | point << 5 | character << 15
    values = [who + (bits >> 18), *(0x40 | bits >> shift & 0x3F for shift in (0, 6, 12))]
    ticks = range(time - 3 * TICK_MS, time + TICK_MS, TICK_MS)
    return [[comes or max(tick - entry.SOON, TICK_MS), ("value", place, value), tick] for tick, value in zip(ticks, values)]


def comes_in(place, time):
    return [time, ("enters", place), time]


def goes(place, time):
    return [time, ("leaves", place), time]


def same_health(one, other):
    return all(abs(one[0][name] - other[0][name]) < 1e-6 for name in MAXIMA) and abs(one[1] - other[1]) < 1e-6


TABLES = rule.mission(3, 3)
DIES = 800
# Place 1's man dies and another takes the place; place 2's leaves alive and comes back, at a point and as a character of another
# kit.
FIRST = [*command(NEW, 1, 0, 0, 400), *command(NEW, 2, 1, 1, 400), comes_in(1, 500), comes_in(2, 500), goes(1, 1000), goes(2, 1000)]
SECOND = [*command(NEW, 1, 1, 2, 1300), *command(AGAIN, 2, 2, 2, 1300)]
COME = [comes_in(1, 1400), comes_in(2, 1400)]
DEATHS = {(DIES, 1)}


def expected():
    return [(1, 500, 0, start_of(1)), (2, 500, 1, start_of(2)), (1, 1400, 2, start_of(1)), (2, 1400, 1, after(start_of(2)))]


def a_new_man_and_the_same_one(exe):
    def another_game(game, now):
        """What a game that was not there has of the places that are out."""
        if now == 1200:
            for place in (1, 2):
                game.amounts(place, [7, 7, 7])
                game.worn(place, 0)

    for each_tick in (lambda *_: None, another_game):
        game = Match(exe, *TABLES, deaths=DEATHS)
        entry.play(game, [*FIRST, *SECOND, *COME], 1700, lambda now: each_tick(game, now))
        assert game.found == expected(), game.found
        lives = [entry.life(1, 500, (0, 0)), entry.life(2, 500, (1, 1)), entry.life(1, 1400, (1, 2)), entry.life(2, 1400, (2, 2))]
        assert game.came == lives and not game.said, (game.came, game.said)
        notes = game.notes()
        left = [departed.note(place, departed.NONE, after(start_of(place)), kit) for place, kit in ((1, 0), (2, 1))]
        # of each place, what a man who left it alive had left: before the rule's players' deaths and what holds them
        beyond = DEATH * PLACES + GUARDED + BLACKOUT + HOLDS + THING + RESTARTS + TURNED + HITS + FRIENDLY + WORN + SPOKEN + JOBS + STOWED + MUSIC + EASES    # what of the rule is after them
        of_places = game.worlds()[1350][1][-len(MAXIMA) * PLACES - beyond:-beyond]
        kept = [of_places[len(MAXIMA) * place:len(MAXIMA) * (place + 1)] for place in (1, 2)]
        assert kept == [bytes(len(MAXIMA)), bytes([102, 255, 255, 0, 255, 255, 255, 230])], kept
        assert game.health(1, 2) == (WHOLE, 0.0), game.health(1, 2)
        assert same_health(game.health(2, 2), (AS_HURT, SLOW)), game.health(2, 2)
        assert notes[1000] == notes[1350] == b"".join(left) and notes[1400] == notes[1700] == b"", notes[1350].hex()
    print("ok: a new man finds what the place had at the match's start, in his own kit; the one who left alive finds what he "
          "left, in the kit he had, as hurt and as slow as he went; a game that was away has the same")


def the_drop_lies_on(exe):
    game = Match(exe, *TABLES, deaths=DEATHS)
    # the gun of place 1's kit 0 beside its body
    on_its_body = bytes([8, 1]) + bytes(departed.RECORD - 3) + bytes([2])
    alone = bytes([on_its_body[0], 1 | 1 << 3]) + on_its_body[2:]
    seen = {}

    def each_tick(now):
        if now == DIES + TICK_MS:
            game.record(1, 0, on_its_body)
        seen.update(game.notes())

    entry.play(game, [*FIRST, *SECOND, *COME, goes(1, 1800)], 1900, each_tick)
    assert seen[1350].startswith(departed.note(1, alone, after(start_of(1)), 0)), seen[1350].hex()
    assert seen[1750] == b"" and seen[1800] == departed.note(1, alone, after(start_of(1)), 2), seen[1800].hex()
    print("ok: the last man's open drop is the place's through the new man's life")


def nobody_to_come_back(exe):
    game = Match(exe, *TABLES)
    entry.play(game, [*command(AGAIN, 1, 0, 1, 400), comes_in(1, 500)], 900)
    assert game.found == [(1, 500, 1, start_of(1))] and game.came == [entry.life(1, 500, (0, 1))], game.found
    said = "srp: departed: place 1 is told to come back, and nobody has left it: he comes as a new man"
    assert game.said == [said], game.said
    print("ok: a place that nobody has left takes the man who is told to come back as a new one, and the log says so")


def commands_that_come_late(exe):
    until, played = 2300, 0
    in_time = Match(exe, *TABLES, deaths=DEATHS)
    entry.play(in_time, [*FIRST, *SECOND, *COME], until)
    worlds, notes = in_time.worlds(), in_time.notes()
    for late in range(len(SECOND)):
        for by in (3 * TICK_MS, MOST_BACK - TICK_MS):
            sent = [list(message) for message in SECOND]
            sent[late][0] = sent[late][2] + by
            game = Match(exe, *TABLES, deaths=DEATHS)
            entry.play(game, [*FIRST, *sent, *COME], until)
            assert game.worlds() == worlds and game.notes() == notes, (late, by)
            found = {(place, time): rest for place, time, *rest in game.found}
            assert found == {(place, time): rest for place, time, *rest in expected()}, game.found
            assert all(game.amounts(place) == in_time.amounts(place) for place in (1, 2)), (late, by)
            assert all(game.health(place, 2) == in_time.health(place, 2) for place in (1, 2)), (late, by)
            played += 1
    print(f"ok: {played} matches in which a value of either command comes after the entry: each world kept, and what each man "
          "finds, is as if it had come in time")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_new_man_and_the_same_one(exe)
    the_drop_lies_on(exe)
    nobody_to_come_back(exe)
    commands_that_come_late(exe)


if __name__ == "__main__":
    main()
