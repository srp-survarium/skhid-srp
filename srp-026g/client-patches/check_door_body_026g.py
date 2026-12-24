#!/usr/bin/env python3
"""Does a door stop a walker the same way in every game? The game's own physics in Unicorn (2.1.4).

    python check_door_body_026g.py <original survarium.exe> [--scenes N] [--stock]

A door is a static body of the game's physics that is there while the door is shut. Nothing in a match does
that today: a map's bodies go in once and stay. Every player's game runs the match by itself, so what counts
is not whether a door stops a walker but whether it stops him at the same place in all of them. The exe is
built as patch_026g.py builds it (`--stock`: the original). The physics, the sweeps, the enemies' reset and a
walker's save and load are the exe's (`physics_rig_026g.py`).

Three ways to make the door:

- IN_AND_OUT: the body is put in and taken out. **The games part**, for two reasons, each shown by itself:
  - `kept_answers`: a walker's sweeps keep their last 256 answers by where they start and end (nine caches a
    controller, `check_sweep_cache_026g.py`), and nothing empties them, a load neither. A walker pressed
    against a leaf that opens goes on standing against air; in a game that came in since, he walks through;
  - `the_leafs_place`: of two hits at one distance a sweep keeps the first it is offered, in the order of the
    broadphase's tree. The map's bodies stand in one order in every game, whatever moves among them. But where
    a leaf is hung when it goes in depends on where the players stand at that moment, and its place alone
    changes a step: here of a man who touches the leaf and the beam over it at once.
- SWITCHED: the leaf goes in with the map and stays, so the order never changes; a move of the door switches
  the groups it answers to and throws every walker's kept answers away. **The games agree.**
- STEP_BACK: walkers never meet the body (it is the bullets' alone); a step that would end in the shut leaf is
  taken back (patch 118's site `controller.step_end`). **The games agree**; but such a walker does not slide
  along the leaf, stops up to a whole step before it, and hangs in the air when he jumps at it.

**A scene** (`door_scene_026g.py`). Three walkers of two teams walk, sprint, crouch and jump at the door and
through it, stand pressed against its leaf and meet in the doorway, while the door is told to open and to
shut. It is played by a game that hears everything in time, by one that comes in late from a world of the
first, and by one that hears of each tick up to 400 ms after it and plays it again. The scenes of a door that
is never told anything agree in every way: what parts the others is the door's move.
"""
import argparse
import random
import sys
from bisect import bisect_right
from collections import Counter
from dataclasses import replace
from itertools import accumulate
from pathlib import Path

import patch_026g as base
from door_scene_026g import TICKS, Asked, Game, Order, Players, Way, late, rolled_back, straight, what_happened
from physics_rig_026g import Walker

LATE_BY = (0, 0, 1, 2, 3, 5, 8)       # the ticks a tick is heard late in the game that is behind


def kept_answers(exe):
    """A walker pushes at the shut leaf, and it opens: he stands against air. A game that comes in from the
    world of that very tick, and has no answers of his, lets him through."""
    push = Asked((Order(x=0.187), Order(), Order()))
    here = Game(exe, Way.IN_AND_OUT, 0, meshes=False)
    for tick in range(20):
        opened = here.play(tick, replace(push, command="open") if tick == 19 else push)
    there = Game(exe, Way.IN_AND_OUT, 1, meshes=False)
    there.load(opened)
    for tick in range(20, 26):
        stands, walks = here.play(tick, push), there.play(tick, push)
    before, after = Walker.feet_of(opened.walkers[0])[0], Walker.feet_of(stands.walkers[0])[0]
    assert -0.5 < before == after, "he did not stand against the leaf's place"
    assert Walker.feet_of(walks.walkers[0])[0] > 0.5, "he did not walk through the open door"
    print("ok: with the body alone, a walker pressed against a leaf that opens stands against air in the game "
          "he was in, and walks through in one that came in since")


# The man of `the_leafs_place`, as a world carries him: he comes off the crate towards the leaf, his feet at
# half his height, so his head is at the beam over the door.
TALL_FEET = (0.42423588037490845, 0.587490439414978, 0.3234734833240509)
TALL = bytes.fromhex("7235d93e1666be3f519ea5be00000000ff00000000000000000000000000ea26b1be3433133fb7f33dbf00000000"
                     "000080bf00000000000000000000000000000000ff")
TALL_STEP = Order(x=-0.18189758691768454, z=-0.04338511119639317)


def the_leafs_place(exe):
    """Where the leaf is hung in the broadphase's tree, and what its place alone does to a step."""
    rng = random.Random(1)
    game = Game(exe, Way.IN_AND_OUT, 0, meshes=False)
    leaf = game.world.bodies.index(game.leaf)
    places, others = set(), set()
    for _ in range(100):
        game.leaf.take_out()
        for walker in game.walkers:
            walker.stand_at((rng.uniform(-3.5, 3.5), 0.0, rng.uniform(-2.8, 2.8)))
        game.leaf.put_in()
        order = game.world.fixed_order()
        places.add(order)
        others.add(tuple(body for body in order if body != leaf))
    assert len(places) > 1 and len(others) == 1, "the leaf's place did not depend on where the walkers stand"

    def step(leaf_at, seed):
        game = Game(exe, Way.SWITCHED, seed, meshes=False, leaf_at=leaf_at)
        start = game.save()
        tall = Walker.saved_at(TALL, TALL_FEET)
        game.load(replace(start, walkers=(start.walkers[0], tall, start.walkers[2])))
        return game.play(0, Asked((Order(), TALL_STEP, Order())))

    early, last = 5, 9                             # after the wall and one side; after the whole map
    assert step(early, 1) == step(early, 2) and step(last, 1) == step(last, 2), "the same place gives two steps"
    assert step(early, 1) != step(last, 1), "the leaf's place did not change the step"
    print(f"ok: the leaf is hung at one of {len(places)} places by where the walkers stand, the map's own order "
          f"never changes, and its place alone changes a step")


def door_commands(rng):
    """A door told to open and to shut by turns, half a second to three seconds apart."""
    told, tick = {}, rng.randrange(5, 30)
    while tick < TICKS:
        told[tick] = "shut" if len(told) % 2 else "open"
        tick += rng.randrange(10, 60)
    return told


def heard_late(rng):
    """For each tick a game plays, the last tick it has heard by then: each is late by one of `LATE_BY`, and
    none is taken before the one before it."""
    at = list(accumulate((tick + rng.choice(LATE_BY) for tick in range(TICKS)), max))
    return [bisect_right(at, now) - 1 for now in range(TICKS + max(LATE_BY))]


def play_scenes(exe, way, scenes, moves):
    """How many games of these scenes parted from the straight one, by their kind."""
    parted, met = Counter(), Counter()
    for seed in range(1, scenes + 1):
        rng = random.Random(seed)
        scene, first = straight(exe, way, seed % 2 == 0, Players(random.Random(seed)), door_commands(rng) if moves else {})
        met += what_happened(scene)
        entry = random.Random(seed).randrange(10, TICKS // 2)
        for kind, (tick, game) in (("late", late(exe, way, seed, scene, entry)),
                                   ("behind", rolled_back(exe, way, seed, scene, heard_late(rng)))):
            parted[kind] += tick is not None
            if way is Way.SWITCHED:
                assert game.world.fixed_order() == first.world.fixed_order(), "the bodies' order changed"
    print(f"   {'a door that moves' if moves else 'a door left shut'}, {way.name}: of {scenes} scenes parted "
          f"{parted['late']} late, {parted['behind']} behind ({', '.join(f'{n} {what}' for what, n in met.items())})",
          flush=True)
    if moves:
        assert met["moves of the door"] > scenes and met["steps at the shut leaf"], "the scenes miss the door"
    return parted.total()


def check_scenes(exe, scenes):
    assert not play_scenes(exe, Way.IN_AND_OUT, scenes, moves=False), "the games part without a door's move"
    assert play_scenes(exe, Way.IN_AND_OUT, scenes, moves=True), "no scene meets the kept answers"
    for way in (Way.SWITCHED, Way.STEP_BACK):
        assert not play_scenes(exe, way, scenes, moves=True), f"{way.name}: the games part"
    print("ok: the games part with the body put in and taken out alone; they agree with a leaf that stays and is "
          "switched, and with the step taken back")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("--scenes", type=int, default=8)
    parser.add_argument("--stock", action="store_true")
    args = parser.parse_args()
    exe = args.original.read_bytes()
    if not args.stock:
        exe, _ = base.build(exe, "section", Path(base.default_bin("section")).read_bytes(), None,
                            Path(base.late_join_bin()).read_bytes())
    exe = bytes(exe)
    kept_answers(exe)
    the_leafs_place(exe)
    check_scenes(exe, args.scenes)


if __name__ == "__main__":
    sys.exit(main())
