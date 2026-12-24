#!/usr/bin/env python3
"""Patch 609 (mission_squad): a player of a mission who is hit dead falls instead of dying, a mate helps him
up with a medkit, and one whom nobody helps dies (docs/notes/client_patch.md).

    python check_mission_squad_026g.py <original survarium.exe>

Requires Python `unicorn`. Two players of a mission, made up, and the game's own functions around them as
check_mission_rule_026g.py has them: the respawn rule's tick, save, load and what it hears of a kill run
whole; of the player's tick (0x2DAA60) and his input (0x2D86E0) it is seen whether the game goes on with
them, of a hit (0x2D9CB1) that it does. Played for the game are a ray through the map and a body's health
made whole. Each step is played twice: by a game that stayed, and by one that has just loaded the world. That
one is given the players' memory whole; in the game a load reckons a player's eye anew (0x2DB8CC), which is not run here.

1. One who is hit dead has no tick, no input and no time of a next life while he lies. A mate who looks at him
   with the use key held for 5 s spends one medkit, the fallen player's own first; 1.9 s later he is whole,
   can be hurt again a second after that, and has his ticks.
2. The help begins anew after a moment in which the mate let go, looked away, went too far, had a wall
   before him or was hit; poison does not break it.
3. After 30 s, and at once if he presses the key that kills one's own player, he gets the tick in which the
   game kills him, and then the time of his next life.
4. He dies as ever if he is the only one, if nobody has a medkit, or if he killed himself.
5. One who leaves as he lies comes back on his feet.
6. In another match nothing of this happens.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

STEP, NEVER = rule.TICK_MS, rule.NEVER
DOWN, HELP, RISE, SPARED = 30_000, 5_000, 1_900, 1_000
# The players: the ones who are no bodies by the match's tables.
FALLEN, MATE = 0, 3
BODIES = ((1 << rule.PLACES) - 1 & ~(1 << FALLEN | 1 << MATE)).to_bytes(3, "little")
MISSION = ((14, rule.LAYOUT + BODIES), *rule.MISSION[1:])

TIME_STATE, IN_PROCESS = respawn.CORE + 0x18FE4, 3
PLAYER_TICK, SET_INPUT, HIT = (0x2DAA60, 0x2DAA65), (0x2D86E0, 0x2D86E6), (0x2D9CB1, 0x2D9CB7)
RAY_TEST, HEALTH_MADE_WHOLE = 0x75E20, 0x2E5290
# Of a player: what the patch reads and writes.
CORE_OF, DAMAGE_MODEL, TIME, ACTIONS, ALIVE, MARK, INSERTED = 0x120, 0x2E0, 0x324, 0x330, 0x33C, 0x33D, 0x33F
PHYSICS, FEET, LOOK, EYE, UNTIL = 0x350, 0x43C, 0x46C, 0x47C, 0x32C
USE, GIVE_UP = 1 << 21, 1 << 24
# His pocket, a medicine in it and its line in the dictionary, all in his own page.
SLOTS, SLOT, SLOT_COUNT, MEDICINE, ENTRY = 0x800 + 0x10C, 12, 23, 0xB00, 0xD40
MEDICINE_TABLE, MEDIKIT, SCIENCE_MEDKIT, BANDAGE = 0xA1C79C, 67, 391, 66
BULLET, POISON = 0, 4
SCRATCH = respawn.DATA + 0x57100


class Squad(rule.Game):
    """A game with the two players side by side; the mate looks at the other's boots."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.wall, self.whole = False, []
        self.emu.hook_add(UC_HOOK_CODE, self._ray, begin=RAY_TEST, end=RAY_TEST)
        self.emu.hook_add(UC_HOOK_CODE, self._health, begin=HEALTH_MADE_WHOLE, end=HEALTH_MADE_WHOLE)
        self.word(TIME_STATE, IN_PROCESS)
        self.word(rule.IN_THE_MATCH, 1 << FALLEN | 1 << MATE)
        for place in (FALLEN, MATE):
            for at, value in ((CORE_OF, respawn.CORE), (DAMAGE_MODEL, self.at(place, 0x900)), (PHYSICS, SCRATCH),
                              (0x800 + 0x168, self.at(place, SLOTS + 4 * SLOT_COUNT))):
                self.word(self.at(place, at), value)
            self.byte(place, ALIVE, 1)
            self.byte(place, INSERTED, 1)
        self.place(MATE, FEET, 1.0, 0.0, 0.0)
        self.place(MATE, EYE, 1.0, 1.6, 0.0)
        self.looks(MATE, -1.0, -1.6, 0.0)

    def at(self, place, offset):
        return self.player(place, 0) + offset

    def byte(self, place, offset, value):
        self.emu.mem_write(self.at(place, offset), bytes([value]))

    def place(self, place, offset, *position):
        self.emu.mem_write(self.at(place, offset), struct.pack("<3f", *position))

    def looks(self, place, *towards):
        length = sum(n * n for n in towards) ** 0.5
        self.place(place, LOOK, *(n / length for n in towards))

    def holds(self, place, actions):
        self.word(self.at(place, ACTIONS), actions)

    def medicine(self, place, kind, count):
        item, entry = self.at(place, MEDICINE), self.at(place, ENTRY)
        for at, value in ((self.at(place, SLOTS + 4 * SLOT), item), (item, MEDICINE_TABLE), (item + 0x25C, entry), (entry, kind)):
            self.word(at, value)
        self.emu.mem_write(item + 0x260, struct.pack("<H", count))
        self.emu.mem_write(entry + 0x22A, b"\x01")

    def left(self, place):
        return struct.unpack("<H", self.emu.mem_read(self.at(place, MEDICINE + 0x260), 2))[0]

    def _ray(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.emu.mem_write(self.read(sp + 4), bytes(40))
        self.word(self.read(sp + 4) + 28, 123 if self.wall else 0)
        self.leave(emu, 32)

    def _health(self, emu, *_):
        self.whole.append(emu.reg_read(UC_X86_REG_EDI))
        self.leave(emu, 4)

    def killed(self, place, time):
        """The step of a deadly hit: the mark, and the game's word of the kill."""
        self.byte(place, MARK, 1)
        self.hears(rule.KILL, place, time)
        assert self.next_life(place) == time + rule.RESPAWN_MS

    def goes_on(self, site, sp, registers):
        """Whether the game goes on past the site's own bytes; otherwise it is back at its caller."""
        start, past = site
        self.run(start, (past, respawn.RETURN), sp, {**hide.GAME, **registers})
        assert self.stopped in (past, respawn.RETURN), hex(self.stopped or 0)
        return self.stopped == past

    def gets_a_tick(self, place, time):
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<2I", respawn.RETURN, time))
        return self.goes_on(PLAYER_TICK, sp, {UC_X86_REG_ECX: self.at(place, 0)})

    def takes_input(self, place, time, actions=0):
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<3I", respawn.RETURN, time, SCRATCH + 0x20))
        self.emu.mem_write(SCRATCH + 0x20, struct.pack("<2I", 0, actions))
        return self.goes_on(SET_INPUT, sp, {UC_X86_REG_ECX: self.at(place, 0)})

    def is_hit(self, place, kind, time):
        hit = SCRATCH + 0x40
        for at, value in ((0x1C, kind), (0x3C, time), (0x40, 0)):
            self.word(hit + at, value)
        assert self.goes_on(HIT, hide.STACK + 0x8000, {UC_X86_REG_EBX: self.at(place, 0), UC_X86_REG_ESI: hit,
                                                       UC_X86_REG_EBP: hide.STACK + 0x9000})

    def marked(self, place):
        return self.emu.mem_read(self.at(place, MARK), 1) == b"\x01"


PAGES = rule.PLAYERS, rule.PLACES * rule.KITS * rule.PLAYER_SIZE


class Both:
    """A game that stayed and one that comes in before each step, both told the same."""

    def __init__(self, exe, entries=MISSION, medkits=((FALLEN, MEDIKIT, 2), (MATE, SCIENCE_MEDKIT, 3))):
        self.entries = entries
        self.stays, self.comes_in = self.games = Squad(exe, *entries), Squad(exe, *entries)
        for game in self.games:
            for medkit in medkits:
                game.medicine(*medkit)
        self.time = 100_000

    def do(self, act):
        """What `act` says of either game, which must be one thing."""
        said, again = (act(game) for game in self.games)
        assert said == again, f"at {self.time} ms: {said} in the game that stayed, {again} in the one that came in"
        return said

    def step(self, times=1):
        for _ in range(times):
            self.time += STEP
            self.comes_in.begin(*self.entries)
            self.comes_in.load(self.stays.serialize())
            self.comes_in.emu.mem_write(PAGES[0], bytes(self.stays.emu.mem_read(*PAGES)))
            for game in self.games:
                game.tick(self.time)
            self.do(lambda game: (game.serialize(), bytes(game.emu.mem_read(*PAGES)), game.whole))

    def for_ms(self, ms):
        self.step(ms // STEP)

    def killed(self, place=FALLEN):
        """He is hit dead at this step, and the next one is played. Nothing happens to him in between."""
        def hit(game):
            game.killed(place, self.time)
            return game.gets_a_tick(place, self.time)
        passed_over = not self.do(hit)
        self.step()
        return passed_over

    def lies(self, place=FALLEN):
        ticks, marked, next_life = self.do(lambda game: (game.gets_a_tick(place, self.time), game.marked(place), game.next_life(place)))
        assert ticks or marked, "a body that is held keeps its mark"
        return not ticks and next_life == NEVER

    def dies(self, place=FALLEN):
        """The game goes on to kill him, and his next life has its time from now on."""
        ticks, marked, next_life = self.do(lambda game: (game.gets_a_tick(place, self.time), game.marked(place), game.next_life(place)))
        return ticks and marked and next_life == self.time + rule.RESPAWN_MS

    def left(self):
        return self.do(lambda game: (game.left(FALLEN), game.left(MATE)))

    def helps(self, held=True):
        self.do(lambda game: game.holds(MATE, USE if held else 0))


def a_help(exe):
    both = Both(exe)
    assert both.killed(), "the game kills him before the rule has decided"
    assert both.lies() and not both.do(lambda game: game.takes_input(FALLEN, both.time))
    assert both.do(lambda game: game.gets_a_tick(MATE, both.time) and game.takes_input(MATE, both.time))
    both.do(lambda game: game.gets_a_tick(FALLEN, both.time))
    assert both.do(lambda game: game.read(game.at(FALLEN, TIME))) == both.time, "his clock stands still"
    both.helps()
    both.for_ms(HELP)
    assert both.lies() and both.left() == (2, 3), "too early"
    both.step()
    assert both.left() == (1, 3) and both.do(lambda game: game.emu.mem_read(game.at(FALLEN, 0x800 + 0x184), 1)) == b"\x01"
    both.helps(False)
    both.for_ms(RISE - STEP)
    assert both.lies() and not both.stays.whole
    both.step()
    model = both.stays.at(FALLEN, 0x900)
    ticks, marked, until = both.do(lambda game: (game.gets_a_tick(FALLEN, both.time), game.marked(FALLEN), game.read(model + UNTIL)))
    assert (ticks, marked, until, both.stays.whole) == (True, False, both.time + SPARED, [model])
    assert both.do(lambda game: game.takes_input(FALLEN, both.time) and game.next_life(FALLEN)) == NEVER

    both = Both(exe, medkits=((MATE, SCIENCE_MEDKIT, 1),))
    both.killed()
    both.helps()
    both.for_ms(HELP + STEP)
    assert both.left() == (0, 0)
    print("ok: a player who is hit dead lies with no tick, no input and no time of a next life; 5 s of help take one "
          "medkit, his own first, else the mate's, and 1.9 s later he is whole, spared for 1 s, and goes on")


def what_breaks_a_help(exe):
    def far(game, off=True):
        game.place(MATE, FEET, 1.9 if off else 1.0, 0.0, 0.0)

    def away(game, off=True):
        game.looks(MATE, 1.0 if off else -1.0, -1.6, 0.0)

    def wall(game, off=True):
        game.wall = off

    def lets_go(game, off=True):
        game.holds(MATE, 0 if off else USE)

    def shot(game, off=True):
        if off:
            game.is_hit(MATE, BULLET, 0)

    def poisoned(game, off=True):
        if off:
            game.is_hit(MATE, POISON, 0)

    def he_is_shot(game, off=True):
        if off:
            game.is_hit(FALLEN, BULLET, 0)

    broken = {}
    for what in (far, away, wall, lets_go, shot, poisoned, he_is_shot):
        both = Both(exe)
        both.killed()
        both.helps()
        both.for_ms(HELP)
        both.do(what)
        both.step()
        both.do(lambda game: what(game, False))
        broken[what.__name__] = both.left() == (2, 3)
        if broken[what.__name__]:
            both.for_ms(HELP)
            assert both.left() == (2, 3) and both.lies(), what.__name__
            both.step(2)
            assert both.left() == (1, 3), what.__name__
    assert broken == {"far": True, "away": True, "wall": True, "lets_go": True, "shot": True, "poisoned": False,
                      "he_is_shot": False}, broken
    print("ok: a help begins anew after the mate let go, looked away, went too far, had a wall before him or was hit, "
          "and goes on through poison")


def who_dies(exe):
    both = Both(exe)
    both.killed()
    both.for_ms(DOWN - STEP)
    assert both.lies()
    both.step()
    assert both.dies(), "30 s"

    both = Both(exe)
    both.killed()
    both.do(lambda game: game.takes_input(FALLEN, both.time, GIVE_UP))
    assert both.lies()
    both.step()
    assert both.dies(), "gives up"

    both = Both(exe)
    assert both.do(lambda game: game.takes_input(FALLEN, both.time, GIVE_UP)), "a standing player's input is taken"
    both.killed()
    assert both.dies(), "killed himself"

    for name, medkits in {"nobody has a medkit": (), "a bandage": ((MATE, BANDAGE, 5),), "none left": ((MATE, MEDIKIT, 0),)}.items():
        both = Both(exe, medkits=medkits)
        both.killed()
        assert both.dies(), name

    both = Both(exe)
    both.do(lambda game: game.byte(MATE, ALIVE, 0))
    both.killed()
    assert both.dies(), "nobody else stands"
    print("ok: he dies after 30 s, as he gives up, by his own hand, with no medkit in the squad and with nobody else "
          "standing, and has the time of his next life from then on")


def who_leaves(exe):
    both = Both(exe)
    both.killed()
    both.helps()
    both.for_ms(HELP // 2)
    both.do(lambda game: game.leaves(FALLEN, both.time))
    both.step()
    assert both.left() == (2, 3)

    def comes_back(game):
        """His entry, and the new body that the game's spawn makes: this match has no point of the map's for it."""
        game.enters(FALLEN, both.time)
        for at, value in ((ALIVE, 1), (INSERTED, 1), (MARK, 0)):
            game.byte(FALLEN, at, value)
        game.word(rule.TIMES + 4 * FALLEN, NEVER)
    both.do(comes_back)
    both.for_ms(HELP + RISE)
    assert both.do(lambda game: game.gets_a_tick(FALLEN, both.time) and game.takes_input(FALLEN, both.time))
    assert both.left() == (2, 3) and both.do(lambda game: game.next_life(FALLEN)) == NEVER
    assert both.killed() and both.lies(), "he can fall again"
    print("ok: one who leaves the match as he lies comes back on his feet, and nobody's medkit is taken")


def in_another_match(exe):
    both = Both(exe, entries=())
    both.helps()
    assert not both.killed(), "his tick is passed over"
    next_life = both.do(lambda game: game.next_life(FALLEN))
    assert next_life == both.time - STEP + rule.RESPAWN_MS
    assert both.do(lambda game: game.gets_a_tick(FALLEN, both.time) and game.takes_input(FALLEN, both.time, GIVE_UP))
    both.for_ms(HELP + RISE)
    assert both.left() == (2, 3)
    print("ok: in another match he dies as ever")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_help(exe)
    what_breaks_a_help(exe)
    who_dies(exe)
    who_leaves(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
