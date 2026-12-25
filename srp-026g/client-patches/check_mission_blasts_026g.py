#!/usr/bin/env python3
"""Patch 618 (mission_blasts): a mission's blast is seen and heard at its place, and a blast that hurts goes through
the game's own splash (docs/notes/client_patch.md).

    python check_mission_blasts_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_sounds_026g.py with blasts at two points. What the game's
scene_renderer::play_particle_system (0x22660) and play_sound (0x25B940) are given is written down. For the hurting
blasts the game's splash (0x339630) runs on made-up players, whose bones are found by made-up queries of the hit
manager, and its trace for what lies between (0x3393F0) is answered by a wall across the map.

1. A blast that the match server sets off is the frag grenade's burst and bang, once, at its own point, and so again
   when it goes off again.
2. A game that comes in after it sees and hears nothing of it.
3. A mission without a blast asks for neither, and another match for none and shows none.
4. A blast that hurts strikes the players in its range, less with the distance, none past it and none behind the wall,
   once, in the step in which it goes off; a harmless one strikes nobody.
5. The game's own hit of a player (0x2D9A60) takes such a hit: it names no killer, no weapon and no item.
6. The things of the mission that it reaches take its points (patch 620), and nothing else in the world differs from
   what a harmless blast leaves.
7. A game that comes in before the step, and one that goes back to before it, strike the same; one that comes in after
   it strikes nobody.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_ECX, UC_X86_REG_ESP, UC_X86_REG_XMM0

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_mission_sounds_026g as sounds
import check_mission_squad_026g as squad
import patch_026g as base

PLAY_PARTICLE, REMOVE_PARTICLE = 0x22660, 0x229D0
BLAST = 0x07                                             # mission_rule::Value
BURST, BANG = "fx/explosions/grenade_exp", "weapons/f1"
CLASSES = {BURST: 61, BANG: 257}
SCENE_RENDERER = squad.SCRATCH + 0x3800                  # where the renderer keeps it (+200064h)
# A harmless blast at each of the two points: a row is its point, its range in decimetres and its damage in points.
MISSION = *sounds.MISSION[:4], (25, struct.pack("<6H", 0, 0, 0, 1, 0, 0))

# The hurting mission: a blast of 10 m and 200 points at CENTRE (row 0), a harmless one there (row 1), and four relay
# sets (mission_rule::SceneryKind 4): two in reach, one behind the wall, one past the range.
SPLASH, TRACE, BONES_AS_THEY_ARE, FREE = 0x339630, 0x3393F0, 0x2DA5B0, 0xEB5B0
BULLET_HIT, HIT_IMPL, PART_NAME = 0x2D9A60, 0x2D9B90, 0x12780
PHYSICS_ALLOCATOR = 0x1F1D384
HIT_MANAGER = respawn.CORE + 0x18F58
CENTRE, WALL = (10.0, 0.0, 20.0), 14.0
RANGE, DAMAGE, MAN_POINTS = 10.0, 200, 100
EXPLOSIVE, NOBODY = 3, 0xFF
RELAYS = ((12.0, 0.0, 20.0), (7.0, 0.0, 20.0), (16.0, 0.0, 20.0), (10.0, 0.0, 31.0))
# The points that the first two take: from the near side of their boxes, 0.4 m before their points.
RELAY_POINTS = [168, 148]
# The players, east (+) or west of the centre; the one 6 m east stands behind the wall.
OFFSETS = (0.5, -3.0, -9.5, 6.0, -10.5)
STRUCK = (0, 1, 2)
BODY_PARTS = [6, 0, 1, 7, 11, 12]
MADE, MADE_SIZE = 0x53000000, 0x100000


def metres(point):
    return struct.pack("<3hB", *(round(axis / 0.02) for axis in point), 0)


def hurting(*blasts):
    points = (15, b"".join(map(metres, (CENTRE, *RELAYS))))
    rows = (25, b"".join(struct.pack("<3H", *blast) for blast in blasts))
    relays = (24, b"".join(struct.pack("<HB", row, 4) for row in range(1, 1 + len(RELAYS))))
    return (squad.MISSION[0], points, *rule.mission(2, 1)[2:], rows, relays)


HURTS = hurting((0, round(RANGE * 10), DAMAGE), (0, 0, 0))
HARMS_NOBODY = hurting((0, 0, 0), (0, 0, 0))


class Eyes(sounds.Ears):
    """A game that sees and hears."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.word(respawn.UI_GAME + 0x5360, SCENE_RENDERER - 0x200064)
        self.word(SCENE_RENDERER, SCENE_RENDERER + 0x40)
        self.emu.hook_add(UC_HOOK_CODE, self._burst, begin=PLAY_PARTICLE, end=PLAY_PARTICLE)
        self.emu.hook_add(UC_HOOK_CODE, lambda emu, *_: self.leave(emu, 12), begin=REMOVE_PARTICLE, end=REMOVE_PARTICLE)

    def _query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = self.text(self.read(request)).decode()
        if path in CLASSES:
            assert (self.read(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (CLASSES[path], 1)
            self.asked.append((path, self.read(self.read(sp + 4), 0x20)))
        self.leave(emu, 0)

    def _burst(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        particle, matrix = self.read(sp + 12), self.read(sp + 16)
        point = struct.unpack("<3f", emu.mem_read(matrix + 48, 12))
        self.heard.append((self.takes[particle], tuple(map(sounds.rule.near, point))))
        self.leave(emu, 28)


class Target(Eyes):
    """A game whose splash finds made-up players around the centre; `hits`: what each was struck with."""

    def __init__(self, exe, *entries):
        super().__init__(exe, *entries)
        self.emu.mem_map(MADE, MADE_SIZE, UC_PROT_ALL)
        self.made, self.hits, self.objects = MADE, [], []
        collision, self.freer, manager = self.block(0x40), self.block(0x10), self.block(0x100)
        self.word(collision, self.table({19: (lambda emu: 0, 0x18), 24: (self._sphere, 0x14)}))
        self.word(self.freer, self.table({6: (lambda emu: 0, 0x10)}))
        self.word(manager + 0x98, collision)
        self.word(HIT_MANAGER, manager)
        self.word(PHYSICS_ALLOCATOR, self.freer)
        for at, call, cleanup in ((TRACE, self._trace, 16), (BONES_AS_THEY_ARE, lambda emu: 0, 4),
                                  (FREE, lambda emu: 0, 16)):
            self.answers(at, call, cleanup)
        self.players = [self._stands(number, (CENTRE[0] + offset, 0.0, CENTRE[2])) for number, offset in enumerate(OFFSETS)]

    def block(self, size):
        at = self.made
        self.made += (size + 15) & ~15
        assert self.made <= MADE + MADE_SIZE
        return at

    def answers(self, at, call, cleanup):
        def hook(emu, *_):
            emu.reg_write(UC_X86_REG_EAX, call(emu) or 0)
            self.leave(emu, cleanup)
        self.emu.hook_add(UC_HOOK_CODE, hook, begin=at, end=at)

    def table(self, slots):
        table = self.block(4 * (1 + max(slots)))
        for slot, (call, cleanup) in slots.items():
            at = self.block(16)
            self.answers(at, call, cleanup)
            self.word(table + 4 * slot, at)
        return table

    def argument(self, number):
        return self.read(self.emu.reg_read(UC_X86_REG_ESP) + 4 + 4 * number)

    def floats(self, at, *values):
        self.emu.mem_write(at, struct.pack(f"<{len(values)}f", *values))

    def _stands(self, number, position):
        """A player as the splash knows one: what the query finds, its transform, its hit targets' bones and the
        receiver of a hit."""
        player, profile, thing, owner = self.block(0xF500), self.block(0x4600), self.block(0x40), self.block(0x10)
        matrix = self.block(0x40)
        self.floats(matrix, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *position, 1)
        self.word(thing, self.table({7: (lambda emu: self._copy(matrix, self.argument(0)), 4)}))
        self.word(thing + 0xC, owner)
        self.word(owner, self.table({0: (lambda emu: player + 0x118, 0), 2: (lambda emu: player, 0)}))
        self.word(player + 0xD0, 2)
        self.word(player + 0x6B8, profile)
        self.emu.mem_write(player + 0x114, bytes([8 + number, 0]))
        self.emu.mem_write(player + 0x33C, b"\x01")
        for index in range(0x40):                                  # the modifiers' lists: sorted, empty
            self.emu.mem_write(profile + 0xF4 + 0x110 + 0x14 * index + 0x10, b"\x01")
        self.word(player + 0x118, self.table({
            9: (lambda emu: self.hits.append((number, tuple(self.argument(i) for i in range(10)))), 0x28),
            10: (lambda emu: matrix, 0)}))
        model, hit_model, skeleton, bones = self.block(0x200), self.block(0x40), self.block(0x40), self.block(0x50 * 19)
        for bone in range(19):
            self.floats(bones + 0x50 * bone, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 1, 0, 1)
        for at, value in ((player + 0x498, model), (model + 0x12C, hit_model), (hit_model + 0x34, skeleton),
                          (skeleton + 0x18, bones)):
            self.word(at, value)
        self.objects.append(thing)
        return player

    def _copy(self, source, to):
        self.emu.mem_write(to, bytes(self.emu.mem_read(source, 0x40)))
        return to

    def _sphere(self, emu):
        result, found = self.argument(4), self.block(4 * len(self.objects))
        for number, thing in enumerate(self.objects):
            self.word(found + 4 * number, thing)
        for at, value in ((0, found), (4, found + 4 * len(self.objects)), (8, self.freer)):
            self.word(result + at, value)

    def _trace(self, emu):
        """What is left of the strength along the ray from the centre: none past the wall."""
        _, centre, strength, _ = (self.argument(i) for i in range(4))
        ray = struct.unpack("<3f", emu.mem_read(emu.reg_read(UC_X86_REG_EAX), 12))
        start = struct.unpack("<3f", emu.mem_read(centre, 12))
        left = 0 if start[0] + ray[0] > WALL else strength
        emu.reg_write(UC_X86_REG_XMM0, left)

    def struck(self):
        """What has been struck since it was asked last: (player, time, hit target, kind, damage) each, checked to be
        nobody's."""
        out = []
        for number, (time, attacker, bone, kind, damage, pierce, inflictor, _, _, item) in self.hits:
            assert self.emu.mem_read(attacker + 4, 1)[0] == NOBODY and item == 0 and pierce, (attacker, item)
            assert self.read(inflictor + 4) == 0xFFFFFFFF, "a hit of no id"
            out.append((number, time, bone, kind, struct.unpack("<f", struct.pack("<I", damage))[0]))
        self.hits = []
        return out

    def hit_of(self, number, hit):
        """The hit that the game's own base_player::hit makes of what the splash gave player `number`."""
        player, made = self.players[number], []
        records, record_owner, part = self.block(0x200), self.block(0x200), self.block(0x80)
        self.word(player + 0x118 + 0x380, record_owner)
        self.word(record_owner + 0x120, records - hit[2] * 0x6C)
        self.word(records + 0x4C, part)
        self.answers(HIT_IMPL, lambda emu: made.append(bytes(emu.mem_read(self.argument(1), 0x48))), 8)
        self.answers(PART_NAME, lambda emu: 0, 8)
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<11I", respawn.RETURN, *hit))
        self.run(BULLET_HIT, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: player + 0x118,
                                                     UC_X86_REG_EBP: sp + 0x800})
        assert self.stopped == respawn.RETURN and len(made) == 1, hex(self.stopped or 0)
        return made[0]


class Blasts(sounds.Match):
    game = Eyes


class Hurting(sounds.Match):
    game = Target


def goes_off(begun, row):
    """The frame in which a blast that goes off at `begun` is seen and heard."""
    time = -(-begun // sounds.rule.TICK_MS) * sounds.rule.TICK_MS
    return [(time, BURST, sounds.POINT[row]), (time, BANG, sounds.POINT[row])]


def a_blast(exe):
    match = Blasts(exe, *MISSION)
    assert match.plays(2_000) == [[]], "nothing until it goes off"
    for row in (1, 0, 1):
        begun = match.says(BLAST, row)
        (seen,) = match.plays(3_000)
        assert seen == goes_off(begun, row), seen
    print("ok: a blast is the burst and the bang at its own point, once each time it goes off")


def who_comes_after(exe):
    match = Blasts(exe, *MISSION)
    begun = match.says(BLAST, 0)
    first, = match.plays(2_000)
    match.comes_in()
    stayed, came = match.plays(2_000)
    assert first + stayed == goes_off(begun, 0) and came == [], (first, stayed, came)
    print("ok: a game that comes in after a blast sees nothing of it")


def who_sees_none(exe):
    for entries in (squad.MISSION, ()):
        match = Blasts(exe, *entries)
        match.says(BLAST, 0)
        assert match.plays(3_000) == [[]] and not match.games[0].takes, entries
    print("ok: a mission without a blast, and another match, ask for nothing and show nothing")


def expected(begun):
    """What the blast that goes off at `begun` strikes."""
    time = goes_off(begun, 0)[0][0]
    return [(number, time, bone, EXPLOSIVE, DAMAGE / MAN_POINTS * (RANGE - math.hypot(OFFSETS[number], 0.1)) / RANGE)
            for number in STRUCK for bone in BODY_PARTS]


def same(struck, wanted):
    return len(struck) == len(wanted) and all(a[:4] == b[:4] and abs(a[4] - b[4]) < 1e-4 for a, b in zip(struck, wanted))


def a_hurting_blast(exe):
    match = Hurting(exe, *HURTS)
    match.plays(2_000)
    game = match.games[0]
    assert game.struck() == []
    for _ in range(2):
        begun = match.says(BLAST, 0)
        match.plays(1_000)
        struck = game.struck()
        assert same(struck, expected(begun)), (struck, expected(begun))
    match.says(BLAST, 1)
    match.plays(1_000)
    assert game.struck() == []
    print("ok: a blast that hurts strikes those in its range, less with the distance, none past it nor behind a wall; "
          "a harmless one strikes nobody")


def nobodys_hit(exe):
    match = Hurting(exe, *HURTS)
    match.plays(2_000)
    game = match.games[0]
    match.says(BLAST, 0)
    match.plays(100)
    number, args = game.hits[0]
    given = game.hit_of(number, args)
    kind, = struct.unpack_from("<I", given, 0x1C)
    time, source = struct.unpack_from("<2I", given, 0x3C)
    assert (kind, time, source, given[0x44]) == (EXPLOSIVE, args[0], 0, NOBODY), (kind, time, source, given[0x44])
    print("ok: the game's own hit of a player takes it, with no killer and no weapon")


def things_take_points(exe):
    worlds = []
    for entries in (HARMS_NOBODY, HURTS):
        match = Hurting(exe, *entries)
        match.plays(2_000)
        match.says(BLAST, 0)
        match.plays(1_000)
        worlds.append(match.games[0].serialize())
    plain, hurt = worlds
    assert len(plain) == len(hurt)
    differ = [(at, hurt[at]) for at in range(len(plain)) if plain[at] != hurt[at]]
    assert [value for _, value in differ] == RELAY_POINTS and (differ[1][0] - differ[0][0]) % 2 == 0, differ
    print("ok: the things that it reaches take its points; behind the wall and past the range they take none")


def the_same_in_every_game(exe):
    match = Hurting(exe, *HURTS)
    match.plays(2_000)
    game = match.games[0]
    before, then = game.serialize(), match.time
    begun = match.says(BLAST, 0)
    match.comes_in()
    match.plays(1_000)
    came = match.games[1]
    struck, after = game.struck(), game.serialize()
    assert same(struck, expected(begun)) and came.struck() == struck and came.serialize() == after, struck
    game.load(before)
    match.time = then
    match.plays(1_000)
    assert game.struck() == struck and game.serialize() == after
    match.comes_in()
    match.plays(1_000)
    assert match.games[-1].struck() == [] == game.struck() and match.games[-1].serialize() == game.serialize()
    print("ok: a game that comes in before the step, and one that goes back, strike the same; one that comes in after "
          "strikes nobody")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    a_blast(exe)
    who_comes_after(exe)
    who_sees_none(exe)
    a_hurting_blast(exe)
    nobodys_hit(exe)
    things_take_points(exe)
    the_same_in_every_game(exe)


if __name__ == "__main__":
    main()
