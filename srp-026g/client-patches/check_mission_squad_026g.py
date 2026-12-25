#!/usr/bin/env python3
"""Patch 609 (mission_squad): a player of a mission who is hit dead falls instead of dying, a mate helps him
up with a medkit, and one whom nobody helps dies (docs/notes/client_patch.md).

    python check_mission_squad_026g.py <original survarium.exe>

Requires Python `unicorn`. Two players of a mission, made up, and the game's own functions around them as
check_mission_rule_026g.py has them: the respawn rule's tick, save and load run whole, and of a hit all that comes once it
has marked its victim (0x2D9ED3): what every rule hears of the kill, the statistics and the feed's event. Of the player's tick (0x2DAA60) and his input (0x2D86E0) it is seen whether the game goes on with
them, of a hit (0x2D9CB1) that it does. Played for the game are a ray through the map, a body's health
made whole and that nobody else is badly hurt as one dies. Each step is played twice: by a game that stayed, and by one that has just loaded the world. That
one is given the players' memory whole; in the game a load reckons a player's eye anew (0x2DB8CC), which is not run here.

1. One who is hit dead does not die, has no input, none of a living man's health and use and no time of a next
   life while he lies; his tick goes on, without keys and looking level. A mate who looks at him
   with the use key held for 5 s spends one medkit, the fallen player's own first; he is whole 3.6 s later if he
   got up alone, or 6.6 s later if the mate pulled him, turned then as that clip leaves him; he can be hurt again a
   second after that.
2. The help begins anew after a moment in which the mate let go, went too far or was hit; poison does not
   break it, nor a view turned away: the rule turns him. While the bar runs no input of his is taken that keeps
   the use key down, and while he pulls none; each step of his body is walked to where he kneels, and by the way of
   the pull. Without level ground where they would stand, the fallen player gets up alone.
3. After 30 s, and at once if he presses the key that kills one's own player, he gets the tick in which the
   game kills him, and then the time of his next life.
4. Nobody has died and nobody has killed until then, for the rules, the statistics and patch 165's tables; then all of them
   count what they would have counted at the hit, also if the killer has gone. Who is helped up never died. The kill
   feed has the hit's event alone, and one of its own for each fall of a life.
5. He dies as ever if he is the only one, if nobody has a medkit, or if he killed himself.
6. One who leaves as he lies comes back on his feet, and has not died.
7. While a mate could help him up, the use scan finds nothing for that mate and does not even look.
8. In another match nothing of this happens.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_use_scan_026g as use
import check_weapon_stats_026g as stats
import patch_026g as base

STEP, NEVER = rule.TICK_MS, rule.NEVER
# Getting up alone takes 3 567 ms and by a mate's hand 6 633 ms: up at the first step past that.
DOWN, HELP, RISE, PULLED, SPARED = 30_000, 5_000, 3_600, 6_650, 1_000
# The players: the ones who are no bodies by the match's tables.
FALLEN, MATE = 0, 3
# A body of the match's, who shoots.
FOE = 7
BODIES = ((1 << rule.PLACES) - 1 & ~(1 << FALLEN | 1 << MATE)).to_bytes(3, "little")
MISSION = ((14, rule.LAYOUT + BODIES), *rule.MISSION[1:])

TIME_STATE, IN_PROCESS = respawn.CORE + 0x18FE4, 3
SET_INPUT, HIT = (0x2D86E0, 0x2D86E6), (0x2D9CB1, 0x2D9CB7)
# set_physics_controller_walk_vector from where the step's target is made to the walk to it.
WALK = (0x2D90EC, 0x2D90F4)
# base_player::tick from its entry: the call of the death that is due (push edi before it), or past it.
PLAYER_TICK, DEATH_CALL, PAST_DEATH = 0x2DAA60, 0x2DAA8C, 0x2DAA8F
# Past his clips: into the health, use and stamina of a living man, or past them.
ALIVE_TEST, LIVES_ON, PAST_LIVING = 0x2DAAE0, 0x2DAAE9, 0x2DAB19
APPLY_ROTATION, PITCH, HELD_ITEM = 0x2D8AD0, 0x48C, 0x128
RAY_TEST, HEALTH_MADE_WHOLE = 0x75E20, 0x2E5290
# Of a player: what the patch reads and writes.
CORE_OF, DAMAGE_MODEL, TIME, ACTIONS, ALIVE, MARK, INSERTED = 0x120, 0x2E0, 0x324, 0x330, 0x33C, 0x33D, 0x33F
PHYSICS, FEET, LOOK, EYE, UNTIL = 0x350, 0x43C, 0x46C, 0x47C, 0x32C
FORWARD, USE, GIVE_UP = 1, 1 << 21, 1 << 24
# His simulated transform, whose third row is the way his body faces.
BODY_TRANSFORM = 0x40C
# His pocket, a medicine in it and its line in the dictionary, all in his own page.
SLOTS, SLOT, SLOT_COUNT, MEDICINE, ENTRY = 0x800 + 0x10C, 12, 23, 0xB00, 0xD40
MEDICINE_TABLE, MEDIKIT, SCIENCE_MEDKIT, BANDAGE = 0xA1C79C, 67, 391, 66
BULLET, POISON = 0, 4
SCRATCH = respawn.DATA + 0x57100
SCRATCH_TABLE = SCRATCH + 0x200
# A deadly hit from the test of its mark on, to the end of hit_impl.
KILLS, KILLS_END = 0x2D9ED3, 0x2D9F1A
BADLY_HURT = 0x2F59E0                             # EAX: a bit a place, for the statistics' event 8
KD_ON_EVENT, NOW = 0x3237E0, respawn.CORE + 0x18FC0
# The statistics and what a kill is told with: the options' teams, a gun, its bullet, the names of two bones.
WORLD, WORLD_SIZE = 0x52000000, 0x80000
HANDLER, SHARED, OPTIONS = WORLD, WORLD + 8, WORLD + 0x10000
KD_TABLE, TRANSFORM, WHERE, CATEGORY, SPINE, BULLET_DATA = (WORLD + 0x70000 + 0x100 * at for at in range(6))
GUN, GUN_ENTRY, BULLET_AT, EVENT_NODE = (WORLD + 0x71000 + 0x1000 * at for at in range(4))
BRAIN = 0xA1067C
GUN_ID, METRES = 217, 5
SAVES_TABLES, SAVED_TABLES = 0x2F5BD0, 0x2F5BD5


class Squad(rule.Game):
    """A game with the two players side by side; the mate looks at the other's boots."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.wall, self.ground, self.whole = False, 0.0, []
        self.emu.hook_add(UC_HOOK_CODE, self._ray, begin=RAY_TEST, end=RAY_TEST)
        self.emu.hook_add(UC_HOOK_CODE, self._health, begin=HEALTH_MADE_WHOLE, end=HEALTH_MADE_WHOLE)
        self.scanned, self.turned = False, []
        self.emu.hook_add(UC_HOOK_CODE, self._turn, begin=APPLY_ROTATION, end=APPLY_ROTATION)
        self.word(SCRATCH, SCRATCH_TABLE)
        self.word(SCRATCH_TABLE + 0x4C, SCRATCH_TABLE)
        self.emu.hook_add(UC_HOOK_CODE, self._scan, begin=SCRATCH_TABLE, end=SCRATCH_TABLE)
        self.word(TIME_STATE, IN_PROCESS)
        self.word(rule.IN_THE_MATCH, 1 << FALLEN | 1 << MATE | 1 << FOE)
        self._make_statistics()
        for place in (FALLEN, MATE):
            for at, value in ((CORE_OF, respawn.CORE), (DAMAGE_MODEL, self.at(place, 0x900)), (PHYSICS, SCRATCH),
                              (0x800 + 0x168, self.at(place, SLOTS + 4 * SLOT_COUNT))):
                self.word(self.at(place, at), value)
            self.byte(place, ALIVE, 1)
            self.byte(place, INSERTED, 1)
        for place in (FALLEN, MATE):
            self.faces(place, 0.0, 1.0)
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

    def faces(self, place, x, z):
        """The way his body faces: the third row of his transform."""
        self.place(place, BODY_TRANSFORM + 0x20, x, 0.0, z)

    def feet(self, place):
        return struct.unpack("<3f", self.emu.mem_read(self.at(place, FEET), 12))

    def walks(self, place, time, ms=STEP):
        """A step of his body, ending at `time`, that its clips take nowhere: where the game then walks him, x and z."""
        self.word(self.at(place, TIME), time)
        sp, arguments = hide.STACK + 0x7000, hide.STACK + 0x9000
        x, y, z = self.feet(place)
        self.emu.mem_write(sp + 0x70, struct.pack("<3f", x, y, z))
        self.word(arguments + 0xC, ms)
        self.run(WALK[0], (WALK[1],), sp, {**hide.GAME, UC_X86_REG_EBX: self.at(place, 0), UC_X86_REG_EBP: arguments})
        assert self.stopped == WALK[1], hex(self.stopped or 0)
        to_x, _, to_z = struct.unpack("<3f", self.emu.mem_read(sp + 0x70, 12))
        return round(to_x, 3), round(to_z, 3)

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
        """The map: level ground at the height `ground`, and with `wall` something in every ray's way."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        start, along = (struct.unpack("<3f", emu.mem_read(self.read(sp + at), 12)) for at in (8, 12))
        length, = struct.unpack("<f", emu.mem_read(sp + 16, 4))
        meets_ground = start[1] >= self.ground >= start[1] + along[1] * length and along[1] < 0
        self.emu.mem_write(self.read(sp + 4), bytes(40))
        self.word(self.read(sp + 4) + 28, 123 if self.wall or meets_ground else 0)
        self.leave(emu, 32)

    def _scan(self, emu, *_):
        """The use scan's ray, which finds nothing: (from, along, reach, out, group, mask)."""
        self.scanned = True
        self.emu.mem_write(self.read(emu.reg_read(UC_X86_REG_ESP) + 16), bytes(8))
        self.leave(emu, 24)

    def looks_for_a_thing(self, place):
        """Whether the game's use scan looks for something that the use key would take."""
        self.scanned = False
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<3I", respawn.RETURN, self.at(place, 0), 0))
        after, _ = self.run(use.SCAN, (respawn.RETURN,), sp, dict(hide.GAME))
        assert self.stopped == respawn.RETURN and after[UC_X86_REG_EAX] == 0
        return self.scanned

    def _turn(self, emu, *_):
        """apply_rotation: EDI the player, the stack the yaw and pitch to add."""
        by = struct.unpack("<2f", emu.mem_read(self.read(emu.reg_read(UC_X86_REG_ESP) + 4), 8))
        self.turned.append((emu.reg_read(UC_X86_REG_EDI), round(by[0], 3), by[1]))
        self.leave(emu, 4)

    def _health(self, emu, *_):
        self.whole.append(emu.reg_read(UC_X86_REG_EDI))
        self.leave(emu, 4)

    def _make_statistics(self):
        """The rule that counts kills beside the respawn rule, and the match's statistics; the foe is of the other team,
        5 m away from the fallen, with a gun."""
        self.emu.mem_map(WORLD, WORLD_SIZE, UC_PROT_ALL)
        self.word(rule.RULE_TABLE + 0x1C, rule.ON_EVENT)
        self.word(KD_TABLE + 0x1C, KD_ON_EVENT)
        self.word(respawn.KD_RULE, KD_TABLE)
        self.vector(respawn.CORE + 0x18824, respawn.RULE_LIST, (respawn.RULE, respawn.KD_RULE))
        self.run(stats.CONSTRUCT, (respawn.RETURN,), self._returns(), {**hide.GAME, UC_X86_REG_EDI: SHARED})
        for at, value in ((HANDLER, stats.HANDLER_VTABLE), (HANDLER + 0x3238, respawn.CORE), (SHARED + 0x31C8, OPTIONS),
                          (respawn.CORE + 0x18FA8, HANDLER), (stats.GRENADE_CATEGORY, CATEGORY),
                          (OPTIONS + stats.PLACE_SIZE * FOE + 0x45EC, 1), (respawn.profile(FOE) + 0x45EC, 1),
                          (TRANSFORM + 0x28, WHERE), (GUN + 0x25C, GUN_ENTRY), (GUN + 0x254, 7), (GUN_ENTRY, GUN_ID),
                          (BULLET_AT + 0xC, GUN), (BULLET_AT + 0x40, BULLET_DATA), (BULLET_AT + 0x84, 1)):
            self.word(at, value)
        self.emu.mem_write(SHARED + 0x31E0, bytes([rule.PLACES]))
        self.emu.mem_write(CATEGORY, bytes([9]))
        self.emu.mem_write(SPINE, b"spine\0")
        self.emu.mem_write(WHERE, bytes.fromhex("8d81f4020000c3"))      # lea eax,[ecx+2F4h] / ret: his transform
        for place in (FALLEN, MATE, FOE):
            self.word(self.at(place, 0x118), TRANSFORM)
            self.word(self.at(place, CORE_OF), respawn.CORE)
        self.place(FOE, FEET, METRES, 0.0, 0.0)
        self.feed, self.tables = [], None
        for at, does in ((stats.QUEUE_NODE, self._new_event), (stats.QUEUE_PUSH, self._event), (stats.APPEND, self._append),
                         (BADLY_HURT, self._nobody)):
            self.emu.hook_add(UC_HOOK_CODE, does, begin=at, end=at)

    def _returns(self):
        """A stack whose top is the way back, deep enough for the statistics' tables."""
        sp = hide.STACK + 0xE000
        self.word(sp, respawn.RETURN)
        return sp

    def _new_event(self, emu, *_):
        emu.mem_write(EVENT_NODE, bytes(0x40))
        emu.reg_write(UC_X86_REG_EAX, EVENT_NODE)
        self.leave(emu, 0)

    def _event(self, emu, *_):
        victim, killer = emu.mem_read(EVENT_NODE, 2)
        self.feed.append((victim, killer, self.read(EVENT_NODE + 8)))
        self.leave(emu, 0)

    def _nobody(self, emu, *_):
        emu.reg_write(UC_X86_REG_EAX, 0)
        self.leave(emu, 0)

    def _append(self, emu, *_):
        assert self.tables is not None
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.tables += emu.mem_read(self.read(sp + 8), emu.reg_read(UC_X86_REG_EDI))
        self.leave(emu, 8)

    def killed(self, place, time, by=FOE, headshot=True):
        """A hit has marked him, and the game goes on with it. `by`: himself, with no bullet, or the foe."""
        self.byte(place, MARK, 1)
        self.word(NOW, time - STEP)                      # the world's time is that of the step before
        hit, frame = SCRATCH + 0x80, hide.STACK + 0x9000
        shot = by == FOE
        for at, value in ((hit, BRAIN if headshot else SPINE), (hit + 0x3C, time), (hit + 0x40, GUN if shot else 0),
                          (hit + 0x44, by), (frame - 4, BULLET_AT if shot else 0), (frame + 0xC, hit)):
            self.word(at, value)
        sp = frame - 0x100
        _, after = self.run(KILLS, (KILLS_END,), sp, {**hide.GAME, UC_X86_REG_EBX: self.at(place, 0), UC_X86_REG_EDI: hit,
                                                      UC_X86_REG_EBP: frame})
        assert self.stopped == KILLS_END and after == sp, hex(self.stopped or 0)

    def counted(self):
        """What has been counted: the rule's kills and deaths, and the statistics' (the events 0, 15 and 2, suicides), of
        the foe and the fallen each; and patch 165's tables."""
        kd = [struct.unpack("<2H", self.emu.mem_read(respawn.KD_RULE + 0x110 + 8 * place, 4)) for place in (FOE, FALLEN)]
        events = [tuple(self.read(stats.RECORD * place + SHARED + 6 * event) & 0xFFFF for event in (0, 15, 2, 3))
                  for place in (FOE, FALLEN)]
        self.tables = bytearray()
        sp = hide.STACK + 0xE000
        self.run(SAVES_TABLES, (SAVED_TABLES,), sp, {**hide.GAME, UC_X86_REG_ESI: SHARED, UC_X86_REG_EDI: SCRATCH,
                                                     UC_X86_REG_EBP: sp + 8})
        (weapons, deaths), self.tables = stats.tables(bytes(self.tables)), None
        return kd, events, (weapons[FOE], weapons[FALLEN], deaths[FALLEN])

    def goes_on(self, site, sp, registers):
        """Whether the game goes on past the site's own bytes; otherwise it is back at its caller."""
        start, past = site
        self.run(start, (past, respawn.RETURN), sp, {**hide.GAME, **registers})
        assert self.stopped in (past, respawn.RETURN), hex(self.stopped or 0)
        return self.stopped == past

    def gets_a_tick(self, place, time):
        """Whether his tick is a living man's, or the one in which the game kills him: a marked player's that goes to
        his death. One whom the rule holds passes that by."""
        marked = self.marked(place)
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<2I", respawn.RETURN, time))
        self.run(PLAYER_TICK, (DEATH_CALL, PAST_DEATH), sp, {**hide.GAME, UC_X86_REG_ECX: self.at(place, 0)})
        assert self.stopped in (DEATH_CALL, PAST_DEATH), hex(self.stopped or 0)
        return self.stopped == (DEATH_CALL if marked else PAST_DEATH)

    def lives_on(self, place):
        """Whether the tick goes on to what a living man's health, use and stamina do."""
        self.run(ALIVE_TEST, (LIVES_ON, PAST_LIVING), hide.STACK + 0x8000, {**hide.GAME, UC_X86_REG_EBX: self.at(place, 0)})
        assert self.stopped in (LIVES_ON, PAST_LIVING), hex(self.stopped or 0)
        return self.stopped == LIVES_ON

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
                game.word(NOW, self.time - STEP)
                game.tick(self.time)
            self.do(lambda game: (game.serialize(), bytes(game.emu.mem_read(*PAGES)), game.whole))

    def for_ms(self, ms):
        self.step(ms // STEP)

    def killed(self, place=FALLEN, **how):
        """He is hit dead at this step, and the next one is played. Nothing happens to him in between."""
        def hit(game):
            game.killed(place, self.time, **how)
            return game.gets_a_tick(place, self.time)
        passed_over = not self.do(hit)
        self.step()
        return passed_over

    def lies(self, place=FALLEN):
        ticks, marked, next_life = self.do(lambda game: (game.gets_a_tick(place, self.time), game.marked(place), game.next_life(place)))
        assert ticks or marked, "a body that is held keeps its mark"
        return not ticks and next_life == NEVER

    def rises(self, place=FALLEN):
        """He is helped and not up yet: unmarked, a living man's tick, and no input of his is taken."""
        said = lambda game: (game.marked(place), game.lives_on(place), game.takes_input(place, self.time))
        return self.do(said) == (False, True, False)

    def dies(self, place=FALLEN):
        """The game goes on to kill him, and his next life has its time from now on."""
        ticks, marked, next_life = self.do(lambda game: (game.gets_a_tick(place, self.time), game.marked(place), game.next_life(place)))
        return ticks and marked and next_life == self.time - STEP + rule.RESPAWN_MS

    def counted(self):
        return self.do(Squad.counted)

    def left(self):
        return self.do(lambda game: (game.left(FALLEN), game.left(MATE)))

    def helps(self, held=True):
        self.do(lambda game: game.holds(MATE, USE if held else 0))


def a_help(exe):
    both = Both(exe)
    assert both.killed(), "the game kills him before the rule has decided"
    assert both.lies() and not both.do(lambda game: game.takes_input(FALLEN, both.time))
    assert both.do(lambda game: game.gets_a_tick(MATE, both.time) and game.takes_input(MATE, both.time))
    assert both.do(lambda game: game.lives_on(MATE) and not game.lives_on(FALLEN))
    both.do(lambda game: (game.holds(FALLEN, USE), game.emu.mem_write(game.at(FALLEN, PITCH), struct.pack("<f", 0.5))))
    both.do(lambda game: game.gets_a_tick(FALLEN, both.time))
    keys_and_pitch = lambda game: (game.read(game.at(FALLEN, ACTIONS)), game.read(game.at(FALLEN, PITCH)))
    assert both.do(keys_and_pitch) == (0, 0), "he goes on without keys, looking level"
    assert both.do(lambda game: game.read(game.at(FALLEN, TIME))) == both.time, "his clock stands still"
    both.helps()
    both.for_ms(HELP)
    assert both.lies() and both.left() == (2, 3) and not both.stays.whole, "too early"
    both.step()
    assert both.left() == (1, 3) and both.do(lambda game: game.emu.mem_read(game.at(FALLEN, 0x800 + 0x184), 1)) == b"\x01"
    model = both.stays.at(FALLEN, 0x900)
    assert both.rises() and both.stays.whole == [model], "made whole as the help is done"
    both.helps(False)
    both.for_ms(RISE - STEP)
    assert both.rises()
    both.step()
    ticks, marked, until = both.do(lambda game: (game.gets_a_tick(FALLEN, both.time), game.marked(FALLEN), game.read(model + UNTIL)))
    assert (ticks, marked, until, both.stays.whole) == (True, False, both.time + SPARED, [model])
    assert both.do(lambda game: game.lives_on(FALLEN))
    assert both.do(lambda game: game.takes_input(FALLEN, both.time) and game.next_life(FALLEN)) == NEVER

    # The mate at his belly, he having fallen facing along +z: pulled up, and turned as that clip leaves him.
    both = Both(exe)
    both.do(lambda game: (game.faces(FALLEN, 0.0, 1.0), game.place(MATE, FEET, -1.0, 0.0, 0.0),
                          game.place(MATE, EYE, -1.0, 1.6, 0.0), game.looks(MATE, 1.0, -1.6, 0.0)))
    both.killed()
    both.helps()
    both.for_ms(HELP + STEP)
    assert both.left() == (1, 3)
    both.helps(False)
    assert not both.do(lambda game: game.takes_input(MATE, both.time)), "he pulls, and no input of his is taken"
    both.for_ms(PULLED - STEP)
    assert both.rises() and not both.stays.turned
    both.do(lambda game: [game.word(game.at(place, HELD_ITEM), SCRATCH) for place in (FALLEN, MATE)])
    both.step()
    turns = [(both.stays.at(FALLEN, 0), 2.688, 0.0), (both.stays.at(MATE, 0), -2.374, 0.0)]
    assert both.stays.turned == turns, both.stays.turned
    assert both.do(lambda game: game.takes_input(MATE, both.time))
    assert both.do(lambda game: game.gets_a_tick(FALLEN, both.time))

    both = Both(exe, medkits=((MATE, SCIENCE_MEDKIT, 1),))
    both.killed()
    both.helps()
    both.for_ms(HELP + STEP)
    assert both.left() == (0, 0)
    print("ok: a player who is hit dead lies with no death, no input, no health or use of a living man and no time of a "
          "next life, without his keys and looking level; 5 s of help take one medkit, his own first, else the mate's; "
          "alone he is up 3.6 s later, pulled up 6.6 s later and turned, whole, spared for 1 s, and goes on")


def what_breaks_a_help(exe):
    def far(game, off=True):
        game.place(MATE, FEET, 1.9 if off else 1.0, 0.0, 0.0)

    def turned_away(game, off=True):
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
    for what in (far, turned_away, wall, lets_go, shot, poisoned, he_is_shot):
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
    assert broken == {"far": True, "turned_away": False, "wall": False, "lets_go": True, "shot": True,
                      "poisoned": False, "he_is_shot": False}, broken
    print("ok: a help begins anew after the mate let go, went too far or was hit, and goes on through poison and a "
          "view turned away")


def the_helper(exe):
    both = Both(exe)
    both.do(lambda game: (game.faces(FALLEN, 0.0, 1.0), game.place(MATE, FEET, -1.0, 0.0, 0.0),
                          game.place(MATE, EYE, -1.0, 1.6, 0.0), game.looks(MATE, 1.0, -1.6, 0.0),
                          game.word(game.at(MATE, HELD_ITEM), SCRATCH)))
    both.killed()
    assert both.do(lambda game: game.walks(MATE, both.time + STEP)) == (-1.0, 0.0), "he is nobody's helper yet"
    both.helps()
    both.do(lambda game: game.holds(MATE, USE | FORWARD))
    both.step()
    assert not both.do(lambda game: game.takes_input(MATE, both.time, USE))
    assert both.do(lambda game: game.takes_input(MATE, both.time, FORWARD)), "letting go is heard"
    assert both.do(lambda game: game.takes_input(MATE, both.time, USE | GIVE_UP))
    assert both.do(lambda game: game.lives_on(MATE))
    assert both.do(lambda game: game.read(game.at(MATE, ACTIONS))) == USE, "the keys he had are let go but the help's"
    # He kneels 0.05 to the fallen one's left and 0.89 ahead of him, a sixteenth of the way at the first step.
    assert both.do(lambda game: game.walks(MATE, both.time + STEP)) == (-0.941, 0.056)
    assert both.stays.turned and both.stays.turned[-1][0] == both.stays.at(MATE, 0)
    both.for_ms(HELP - STEP)
    assert both.do(lambda game: game.walks(MATE, both.time + STEP)) == (-0.05, 0.89), "he has arrived"
    both.do(lambda game: game.place(MATE, FEET, -0.05, 0.0, 0.89))
    both.step()
    assert both.left() == (1, 3)
    both.for_ms(1_000)
    assert both.do(lambda game: game.walks(MATE, both.time + STEP)) != (-0.05, 0.89), "and then by the way of the pull"
    assert both.do(lambda game: game.lives_on(MATE) and game.read(game.at(MATE, ACTIONS))) == 0

    # The ground where they would stand is a step higher than under him: he gets up alone.
    both = Both(exe)
    both.do(lambda game: (game.faces(FALLEN, 0.0, 1.0), game.place(MATE, FEET, -1.0, 0.0, 0.0),
                          game.place(MATE, EYE, -1.0, 1.6, 0.0), game.looks(MATE, 1.0, -1.6, 0.0)))
    both.killed()
    both.helps()
    both.do(lambda game: setattr(game, "ground", 0.3))
    both.for_ms(HELP + STEP)
    assert both.left() == (1, 3)
    both.helps(False)
    assert both.do(lambda game: game.takes_input(MATE, both.time)), "no pull"
    both.for_ms(RISE)
    assert both.do(lambda game: game.lives_on(FALLEN))
    print("ok: a helper's input is not taken while the use key stays down, nor while he pulls, his body is walked to "
          "where he kneels and on by the pull's way, and without level ground the other gets up alone")


def pulled_up(exe, medkits=((FALLEN, MEDIKIT, 2), (MATE, SCIENCE_MEDKIT, 3))):
    """The mate at his belly has just helped him up, and pulls him by the hand."""
    both = Both(exe, medkits=medkits)
    both.do(lambda game: (game.faces(FALLEN, 0.0, 1.0), game.place(MATE, FEET, -1.0, 0.0, 0.0),
                          game.place(MATE, EYE, -1.0, 1.6, 0.0), game.looks(MATE, 1.0, -1.6, 0.0)))
    both.killed()
    both.helps()
    both.for_ms(HELP + STEP)
    both.helps(False)
    assert both.rises()
    return both


def what_a_hit_does(exe):
    # As he lies he keeps the mark, and the game lets no hit reach a marked player (0x2D9BA9).
    both = Both(exe)
    both.killed()
    assert both.lies() and both.do(lambda game: game.marked(FALLEN))

    # While he is pulled up: a blow leaves him getting up, and breaks nothing.
    both = pulled_up(exe)
    both.do(lambda game: game.is_hit(FALLEN, BULLET, both.time))
    both.step()
    assert both.rises() and not both.do(lambda game: game.takes_input(MATE, both.time))

    # A deadly one fells him anew: put off again, nothing counted, and the helper is free.
    both = pulled_up(exe)
    assert both.killed(), "the game passes his death by"
    assert both.lies() and both.do(lambda game: game.marked(FALLEN) and not game.lives_on(FALLEN))
    assert both.do(lambda game: game.takes_input(MATE, both.time)) and both.counted() == NOTHING

    # With no medkit left in the squad he dies of it, and it is counted then.
    both = pulled_up(exe, medkits=((FALLEN, MEDIKIT, 1),))
    both.killed()
    assert both.dies() and both.counted() == A_DEATH, both.counted()
    print("ok: a hit reaches no one who lies; one who is pulled up it hurts, and a deadly one fells him anew, or kills "
          "him where no medkit is left")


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
    both.killed(by=FALLEN)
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


NOTHING = ([(0, 0)] * 2, [(0, 0, 0, 0)] * 2, ({}, {}, {}))
# One shot in the head, through something, 5 m away, of one with nothing in his hands.
A_DEATH = ([(1, 0), (0, 1)], [(1, 1, 0, 0), (0, 0, 1, 0)],
           ({GUN_ID: (1, 1, 1, 0, 0, 0, 0, 0, 10 * METRES, 10 * METRES, 0)}, {0: (0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0)},
            {FOE: (1, 1, 0, 0)}))


def what_is_counted(exe):
    another = Both(exe, entries=())
    another.killed()
    assert another.counted() == A_DEATH, another.counted()

    def gives_up(both):
        both.do(lambda game: game.takes_input(FALLEN, both.time, GIVE_UP))
        both.step()

    both = Both(exe)
    both.killed()
    both.step(10)
    assert both.counted() == NOTHING, "nobody has died yet"
    gives_up(both)
    assert both.dies() and both.counted() == A_DEATH, both.counted()
    both.step(2)
    assert both.counted() == A_DEATH, "once"

    both = Both(exe)
    both.killed()
    def goes(game):
        game.word(rule.IN_THE_MATCH, 1 << FALLEN | 1 << MATE)
        game.word(rule.PLACES_FIRST + FOE * rule.PLACE_SIZE, 0)
    both.do(goes)
    gives_up(both)
    kd, *rest = both.counted()
    assert kd == [(0, 0), (0, 1)] and tuple(rest) == A_DEATH[1:], (kd, rest)

    both = Both(exe)
    both.do(lambda game: game.takes_input(FALLEN, both.time, GIVE_UP))
    both.killed(by=FALLEN, headshot=False)
    kd, events, (foes, his, deaths) = both.counted()
    assert (kd, events, foes, deaths) == ([(0, 0), (0, 1)], [(0,) * 4, (0, 0, 1, 1)], {}, {stats.NOBODY: (1, 0, 0, 0)})
    assert list(his) == [0]

    both = Both(exe)
    for fall in range(2):
        both.killed()
        both.helps()
        both.for_ms(HELP + STEP)
        both.helps(False)
        both.for_ms(RISE)
        both.do(lambda game: game.byte(FALLEN, MARK, 0))
    assert both.left() == (0, 3) and both.counted() == NOTHING, "he was helped up both times"
    feed = both.do(lambda game: game.feed)
    assert [line[:2] for line in feed] == [(FALLEN, FOE)] * 2 and feed[0] != feed[1], feed
    print("ok: a death is counted as he dies of it, by the rules, the statistics and the tables of the weapons as another "
          "match counts it at the hit, also when the killer has gone, and never if he is helped up; the feed has each fall")


def whose_the_key_is(exe):
    both = Both(exe)
    looks = lambda: both.do(lambda game: game.looks_for_a_thing(MATE))
    assert looks(), "nobody has fallen"
    both.killed()
    assert not looks()
    both.do(lambda game: game.looks(MATE, 1.0, -1.6, 0.0))
    assert looks(), "past him"
    both.do(lambda game: game.looks(MATE, -1.0, -1.6, 0.0))
    both.helps()
    both.for_ms(HELP + STEP)
    assert looks(), "he gets up"
    print("ok: the use key is a fallen mate's before it takes anything, as long as he can be helped and is looked at")


def who_leaves(exe):
    both = Both(exe)
    both.killed()
    both.helps()
    both.for_ms(HELP // 2)
    both.do(lambda game: game.leaves(FALLEN, both.time))
    both.step()
    assert both.left() == (2, 3) and both.counted() == NOTHING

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
    assert next_life == both.time - 2 * STEP + rule.RESPAWN_MS, "from the time of the step before the hit's"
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
    the_helper(exe)
    what_a_hit_does(exe)
    who_dies(exe)
    what_is_counted(exe)
    whose_the_key_is(exe)
    who_leaves(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
