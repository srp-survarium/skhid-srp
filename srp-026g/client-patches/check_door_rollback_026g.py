#!/usr/bin/env python3
"""A door under forced rollbacks: the world after every one is the straight run's. The game's own physics,
walkers and bullets in Unicorn (2.1.4).

    python check_door_rollback_026g.py <original survarium.exe> [--runs N] [--first SEED] [--stock]

The door is the one `check_door_body_026g.py` found to hold: its leaf goes in with the map and stays, a move
switches the groups it answers to and throws every walker's kept sweep answers away. It is told to open and
to shut by turns, every 2 s. Two scripted men march to and fro through the doorway and push at the leaf while it
is shut, and bullets fly at the doorway from both sides, fast ones and slow ones, so that some are in the air
when the door moves (`door_scene_026g.py`): through the shut leaf (wood: pierced), into the wall beside it
(concrete: stopped or turned), through the open doorway.
The flight, the ray, the pierce, the ricochet with its dice, and a world's bullets are the exe's.

A run is patch 292's (`SKHID_FORCED_ROLLBACK`, `../docs/notes/side-state.md`): in every tick the game has heard
of the scene only up to a depth back. What lies after it is played without, then heard, and played again from
the world before it. An odd seed's depth is drawn anew each tick, 50 to 400 ms (the patch's `400`); an even
seed's is 400 ms throughout (its `400f`), so that a man can walk up to the leaf and through it in ticks that
are then played again with the door shut in them. So every tick is rolled back over several times: moves of
the door, shots, steps against the leaf and bullets in the air among them. When a tick is
played with all of it known, its world must be the straight run's to the bit: the door, what the walkers'
and the bullets' own `serialize` write, where the walkers' feet are.

The exe is built as patch_026g.py builds it (`--stock`: the original). Each run has its own seed: the
men's lines, turns and pace, the shots, the depths, the heap's addresses.
"""
import argparse
import random
import sys
from collections import Counter
from pathlib import Path

import patch_026g as base
from bullet_rig_026g import Bullets
from door_scene_026g import TICK_MS, TICKS, WOOD, Marchers, Shot, Way, rolled_back, straight, what_happened

DEEPEST = 8                           # ticks: 400 ms, patch 292's deepest
DOOR_EVERY = 2000 // TICK_MS
SPEEDS = (15.0, 40.0, 90.0, 300.0, 700.0)           # m/s: the slow ones are in the air for several ticks


def door_commands():
    return {tick: "open" if turn % 2 == 0 else "shut" for turn, tick in enumerate(range(DOOR_EVERY, TICKS, DOOR_EVERY))}


def shots(rng):
    """Each tick's shots: from either side of the wall at the doorway and a little beside it."""
    out = []
    for _ in range(TICKS):
        here = []
        for _ in range(rng.choice((0, 0, 0, 1, 1, 2))):
            side = rng.choice((-1.0, 1.0))
            start = (side * rng.uniform(1.0, 3.6), rng.uniform(1.2, 1.7), rng.uniform(-1.0, 1.0))
            to = (0.0, rng.uniform(0.3, 2.0), rng.uniform(-0.8, 0.8))
            way = tuple(b - a for a, b in zip(start, to))
            speed = rng.choice(SPEEDS) / sum(x * x for x in way) ** 0.5
            here.append(Shot(start, tuple(x * speed for x in way), rng.randrange(TICK_MS)))
        out.append(tuple(here))
    return out


def forced(depths):
    """For each tick the game plays, the last tick it has heard by then: as far back as the tick's depth, and
    never less than before."""
    known, out = -1, []
    for now, depth in enumerate(depths):
        known = min(TICKS - 1, max(known, now - depth))
        out.append(known)
    return out


def played_again(known_at):
    """How often a tick is played, over the scene."""
    played, heard = 0, -1
    for now, known in enumerate(known_at):
        again = min(heard + 1, now) if known > heard else now
        heard = known
        played += max(0, min(now + 1, TICKS) - again)
    return played / TICKS


def in_the_air(scene):
    """How the bullets met the door."""
    out = Counter()
    pierced = set()
    for before, after in zip(scene.worlds, scene.worlds[1:]):
        flying = Bullets.records(before.bullets)
        if before.door.shut != after.door.shut:
            out["bullets in the air at a move"] += len(flying)
        pierced |= {bullet.id for bullet in flying if bullet.struck == WOOD and bullet.segment}
        out["worlds with a turned bullet"] += any(bullet.ricochets for bullet in flying)
    out["bullets through the leaf seen in a world"] = len(pierced)
    return out


def run(exe, way, seed):
    """The first tick at which the run parts from the straight one, or None; and what the scene met."""
    rng = random.Random(seed)
    scene, first = straight(exe, way, seed % 4 < 2, Marchers(rng), door_commands(), shots(rng))
    known_at = forced([DEEPEST if seed % 2 == 0 else rng.randint(1, DEEPEST) for _ in range(TICKS + DEEPEST)])
    tick, game = rolled_back(exe, way, seed, scene, known_at)
    met = what_happened(scene) + in_the_air(scene)
    assert tick is not None or way is not Way.SWITCHED or game.world.fixed_order() == first.world.fixed_order()
    return tick, met, played_again(known_at)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("--runs", type=int, default=2)
    parser.add_argument("--first", type=int, default=1)
    parser.add_argument("--way", type=Way.__getitem__, default=Way.SWITCHED, help="another way to make the door")
    parser.add_argument("--stock", action="store_true")
    args = parser.parse_args()
    exe = args.original.read_bytes()
    if not args.stock:
        exe, _ = base.build(exe, "section", Path(base.default_bin("section")).read_bytes(), None,
                            Path(base.late_join_bin()).read_bytes())
    parted, met = 0, Counter()
    for seed in range(args.first, args.first + args.runs):
        tick, here, played = run(bytes(exe), args.way, seed)
        parted += tick is not None
        met += here
        print(f"   seed {seed}: {'the same world in every tick' if tick is None else f'parts at tick {tick}'}; "
              f"a tick played {played:.1f} times; {', '.join(f'{n} {what}' for what, n in here.items())}", flush=True)
    assert not parted, f"{parted} of {args.runs} runs part from the straight one"
    for what in ("moves of the door", "men through the doorway", "steps at the shut leaf", "bullets in the air at a move",
                 "bullets through the leaf seen in a world", "worlds with a turned bullet"):
        assert met[what], f"no run met this: {what}"
    print(f"ok: {args.runs} runs of forced rollbacks, 50 to {DEEPEST * TICK_MS} ms deep, over a door that is told to "
          f"move every 2 s: every world is the straight run's")


if __name__ == "__main__":
    sys.exit(main())
