#!/usr/bin/env python3
"""Patch 413 (spawn_clearance): a respawn point of teams 0 and 1 is not given
while a body stands within a body's reach of it (1 m across, 2 m in height),
nor a second time at one select within that reach of a point given before.

    python check_spawn_clearance_026g.py <original survarium.exe>

Requires Python `unicorn`. Runs the whole select_respawn_points (0x3171D0,
ret 18h) of a team-0 or team-1 vector in the original exe and in the patched
one, on made-up points (each with its two zone checkers, their count 0, their
update a `ret 8`) and players (check_free_for_all_026g.py's harness: their
transforms through their vtables, their profiles' teams), with the game's
own clear test (0x2F4800), shuffle (0x3175C0), sort and push_back (0x3174C0):

- hand-made cases from the live data: London v0.42's point 14 (radius 0.349)
  with a mate 0.5 m off it, School's point 15 (radius 0.8) with a body 0.47 m
  across and 0.65 m up, Artifact Hunt's level_08 points 38 and 45 (one
  place) for two due players, level_06's nearest two points (1.15 m apart),
  every point taken;
- 300 seeded random selects: the patched exe gives what the original gives
  on the same group less the points with a body within reach (the same
  shuffle, the same draw: the rule's generator ends the same), then leaves a
  candidate within reach of one taken before it. Coordinates are multiples
  of 1/8 m, so every square and sum is exact in single precision.

The callee-saved registers and the stack as the game's ret 18h leaves them.
"""
import random
import struct
import sys
from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EBP, UC_X86_REG_EDI, UC_X86_REG_ESI
import patch_026g as base
import check_hide_ui_026g as hide
import check_free_for_all_026g as ffa

SELECT = ffa.SELECT
POINT_SIZE = ffa.POINT_SIZE
POINTS = ffa.POINTS
RULE = ffa.RULE
SEED = RULE + 0x1A0                            # the rule's generator (m_respawn_random)
CHECKERS = ffa.DATA + 0x60000                  # two a point, 40h each
CHECKER_TABLE = ffa.DATA + 0x5A00              # their vtable: +30h the update
CHECKER_UPDATE = ffa.DATA + 0x5B00             # ret 8 (thiscall: the select's two arguments)
ACROSS, HEIGHT = 1.0, 2.0


class Run(ffa.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_write(CHECKER_UPDATE, b"\xC2\x08\x00")
        self.word(CHECKER_TABLE + 0x30, CHECKER_UPDATE)

    def select_team(self, team, points, due, living, seed=0x11223344, time=0x2345):
        """points: (position, ally radius, enemy radius) of team `team`'s group, each with priority 1 and two zone
        checkers that count nobody; due: player indices (their count is what the select reads); living: player
        indices. The chosen points' indices, and the rule's generator after."""
        self.emu.mem_write(RULE, bytes(0x1000))
        self.emu.mem_write(RULE + 0x138, b"\xFF" * 80)
        self.word(SEED, seed)
        self.emu.mem_write(POINTS, bytes(128 * POINT_SIZE))
        for k, (position, ally, enemy) in enumerate(points):
            p = POINTS + POINT_SIZE * k
            self.emu.mem_write(p + 8, struct.pack("<3f", *position))
            self.word(p + 0x18, 1)
            self.emu.mem_write(p + 0x30, struct.pack("<2f", ally, enemy))
            for n in range(2):
                checker = CHECKERS + 0x40 * (2 * k + n)
                self.emu.mem_write(checker, bytes(0x40))
                self.word(checker, CHECKER_TABLE)
                self.word(p + 0x28 + 4 * n, checker)
        self.word(RULE + 0x188 + 4 * team, POINTS if points else 0)
        self.word(RULE + 0x194 + 4 * team, len(points))
        self.vector(ffa.DUE_V, ffa.DUE_A, [ffa.player(i) for i in due])
        self.vector(ffa.LIVING_V, ffa.LIVING_A, [ffa.player(i) for i in living])
        self.vector(ffa.CHOSEN_V, ffa.CHOSEN_A, [])
        sp = hide.STACK + 0x9000 - 0x1C
        self.emu.mem_write(sp, struct.pack("<7I", ffa.RETURN, team, ffa.DUE_V, ffa.LIVING_V, 0x12345, time, ffa.CHOSEN_V))
        after, sp_after = self.run(SELECT, (ffa.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: RULE})
        assert self.stopped == ffa.RETURN, hex(self.stopped or 0)
        assert sp_after == sp + 0x1C, hex(sp_after - sp)
        for reg in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP):
            assert after[reg] == hide.GAME[reg], reg
        begin, end = self.read(ffa.CHOSEN_V), self.read(ffa.CHOSEN_V + 4)
        return [(self.read(begin + 4 * i) - POINTS) // POINT_SIZE for i in range((end - begin) // 4)], self.read(SEED)


def within_reach(at, body):
    """The patch's rule, on coordinates exact in single precision."""
    dx, dy, dz = (b - a for a, b in zip(at, body))
    return dx * dx + dz * dz < ACROSS * ACROSS and abs(dy) < HEIGHT


def place(runs, bodies):
    """Players 0.. at `bodies` (position, team), in every run."""
    for r in runs:
        for i, (position, team) in enumerate(bodies):
            r.make_player(i, team, i, position)


def both(stock, patched, team, points, due, bodies, seed=0x11223344):
    place((stock, patched), bodies)
    living = list(range(len(bodies)))
    due = list(range(20, 20 + due))
    return stock.select_team(team, points, due, living, seed), patched.select_team(team, points, due, living, seed)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    stock, r = Run(original), Run(bytes(patched))

    # London v0.42 (v044a_level_09/day_4), team 1's point 14: its radius 0.349 lets a mate 0.5 m off it by.
    london = (59.753, 9.564, -42.234)
    (s, _), (p, _) = both(stock, r, 1, [(london, 0.349, 0.349)], 1, [((london[0] + 0.5, london[1], london[2]), 1)])
    assert s == [0] and p == [], (s, p)
    print('ok London v0.42: a mate 0.5 m off a point of radius 0.349 takes it (the game gave it)')

    # School (level_02/day_4), team 1's point 15, radius 0.8: a body 0.47 m across and 0.65 m up is outside the sphere.
    school = (26.829, 18.846, 15.449)
    above = (school[0] + 0.47, school[1] + 0.65, school[2])
    (s, _), (p, _) = both(stock, r, 1, [(school, 0.8, 1.2)], 1, [(above, 1)])
    assert s == [0] and p == [], (s, p)
    print('ok a body above the point\'s sphere and inside the new body\'s height takes it (the game gave it)')

    # An enemy too, and nobody: the point is given in both.
    (s, _), (p, _) = both(stock, r, 1, [(school, 0.8, 1.2)], 1, [((school[0] + 1.25, school[1], school[2]), 0)])
    assert s == p == [0], (s, p)
    (s, _), (p, _) = both(stock, r, 0, [(school, 0.8, 1.2)], 1, [])
    assert s == p == [0], (s, p)
    print('ok a body 1.25 m off, or none: the point is given as before')

    # Artifact Hunt (level_08/day_ah), team 1's points 38 and 45: one place, two due players.
    hunt = (82.410, 35.148, 44.349)
    (s, _), (p, _) = both(stock, r, 1, [(hunt, 0.8, 1.2), (hunt, 0.8, 1.2)], 2, [])
    assert sorted(s) == [0, 1] and len(p) == 1, (s, p)
    print('ok two points at one place, two due: the game gave both, now one (the other due waits a tick)')

    # level_06/day_4, team 1's points 3 and 9 (1.15 m apart): a body on one leaves the other; both given at once.
    near = [((108.058, 30.133, 138.163), 0.8, 1.2), ((109.046, 30.085, 138.753), 0.8, 1.2)]
    (s, _), (p, _) = both(stock, r, 1, near, 2, [])
    assert sorted(s) == sorted(p) == [0, 1], (s, p)
    print('ok neighbouring points 1.15 m apart: both given at one select, as before')

    # Every point taken: nobody placed (each due player waits a tick, the game's rule with no free point).
    line = [((4.0 * k, 0.0, 0.0), 0.0, 0.0) for k in range(6)]
    (s, _), (p, _) = both(stock, r, 0, line, 3, [((4.0 * k + 0.5, 0.0, 0.25), 0) for k in range(6)])
    assert len(s) == 3 and p == [], (s, p)
    print('ok every point with a body on it (radius 0, as the v0.11 points): none given, the due wait')

    rng = random.Random(413)
    grid = lambda lo, hi: rng.randint(int(lo * 8), int(hi * 8)) / 8
    for case in range(300):
        team = rng.randint(0, 1)
        points = [((grid(-6, 6), grid(-1, 1), grid(-6, 6)), rng.choice((0.0, 0.25, 0.5, 0.875)), rng.choice((0.0, 0.5, 1.25)))
                  for _ in range(rng.randint(1, 12))]
        if rng.random() < 0.3:
            points.append(points[rng.randrange(len(points))])
        bodies = [((grid(-6, 6), grid(-2, 2), grid(-6, 6)), rng.randint(0, 1)) for _ in range(rng.randint(0, 8))]
        due = rng.randint(1, 6)
        seed = rng.getrandbits(32)
        place((stock, r), bodies)
        living, dues = list(range(len(bodies))), list(range(20, 20 + due))
        kept = [k for k, (at, _, _) in enumerate(points) if not any(within_reach(at, b) for b, _ in bodies)]
        model, model_seed = stock.select_team(team, [points[k] for k in kept], dues, living, seed)
        # the original takes the first `due` of its candidates; the patch leaves one within reach of one taken
        taken = []
        for k in (kept[j] for j in model):
            if not any(within_reach(points[k][0], points[t][0]) for t in taken):
                taken.append(k)
        got, got_seed = r.select_team(team, points, dues, living, seed)
        assert got == taken and got_seed == model_seed, (case, got, taken, hex(got_seed), hex(model_seed))
    print('ok 300 random selects: the original\'s on the points no body is within reach of, the same draw, '
          'less a candidate within reach of one taken before it')


if __name__ == '__main__':
    main()
