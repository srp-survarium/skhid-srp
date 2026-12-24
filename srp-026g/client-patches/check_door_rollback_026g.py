#!/usr/bin/env python3
"""A door under forced rollbacks: the world after every one is the straight run's. The game's own physics,
walkers, bullets, grenade and battery in Unicorn (2.1.4).

    python check_door_rollback_026g.py <original survarium.exe> [--runs N] [--first SEED] [--stock]

The door is the one `check_door_body_026g.py` found to hold: its leaf goes in with the map and stays, and a move
is one operation, `World.switch`. It is told to open and to shut by turns, every 2 s (`door_scene_026g.py`).

- Two scripted men march to and fro through the doorway and push at the leaf while it is shut. Now and then one
  falls and comes back.
- Bullets fly at the doorway from both sides, fast ones and slow ones, so that some are in the air when the door
  moves: through the shut leaf (wood: pierced), into the wall beside it (concrete: stopped or turned), through
  the open doorway. The flight, the ray, the pierce, the ricochet with its dice are the exe's.
- A grenade is thrown at the leaf's place from either side, a moment before a move of the door, and lies its four
  seconds; a battery is let fall near the leaf and taken up again.

A run is patch 292's (`SKHID_FORCED_ROLLBACK`, `../docs/notes/side-state.md`): in every tick the game has heard
of the scene only up to a depth back. What lies after it is played without, then heard, and played again from
the world before it. An odd seed's depth is drawn anew each tick, 50 to 400 ms (the patch's `400`); an even
seed's is 400 ms throughout (its `400f`), so that a man can walk up to the leaf and through it in ticks that
are then played again with the door shut in them. So every tick is rolled back over several times: moves of
the door, shots, steps against the leaf and bullets in the air among them. Of the door's moves the game believes
half at once (its own player's press), and now and then one that comes to nothing (`beliefs`): so it plays on with
moves, both ways, that are then taken back. When a tick is played with all of it known, its world must be the
straight run's to the bit: the door, what the walkers', the bullets', the grenade's and the battery's own
`serialize` write, where the walkers' feet are. And at every move of the door a game comes in from its world and
is followed for two seconds.

The exe is built as patch_026g.py builds it (`--stock`: the original). Each run has its own seed: the
men's lines, turns, pace and falls, the shots, the throws, the depths, the beliefs, the heap's addresses.
"""
import argparse
import random
import sys
from collections import Counter
from pathlib import Path

import patch_026g as base
from bullet_rig_026g import Bullets
from door_scene_026g import (LEAF, TICK_MS, TICKS, TOUCHES, WOOD, Belief, Gone, LetFall, Marchers, Shot, Thrown,
                             Way, flat_gap, late, rolled_back, straight, what_happened)
from thing_rig_026g import Battery, Grenade

DEEPEST = 8                           # ticks: 400 ms, patch 292's deepest
DOOR_EVERY = 2000 // TICK_MS
FOLLOWED = 40                         # ticks: a game that comes in
SPEEDS = (15.0, 40.0, 90.0, 300.0, 700.0)           # m/s: the slow ones are in the air for several ticks


def door_commands():
    return {tick: "open" if turn % 2 == 0 else "shut" for turn, tick in enumerate(range(DOOR_EVERY, TICKS, DOOR_EVERY))}


def beliefs(rng, commands):
    """What the game believes the door is told until it hears: its own player's presses, which are half of
    them all, and now and then one that comes to nothing."""
    own = {tick: Belief(command) for tick, command in commands.items() if rng.random() < 0.5}
    return {tick: Belief(rng.choice(("open", "shut"))) for tick in range(TICKS) if rng.random() < 0.05} | own


def shots(rng):
    """Each tick's shots: from either side of the wall at the doorway and a little beside it."""
    out = {}
    for tick in range(TICKS):
        here = []
        for _ in range(rng.choice((0, 0, 0, 1, 1, 2))):
            side = rng.choice((-1.0, 1.0))
            start = (side * rng.uniform(1.0, 3.6), rng.uniform(1.2, 1.7), rng.uniform(-1.0, 1.0))
            to = (0.0, rng.uniform(0.3, 2.0), rng.uniform(-0.8, 0.8))
            way = tuple(b - a for a, b in zip(start, to))
            speed = rng.choice(SPEEDS) / sum(x * x for x in way) ** 0.5
            here.append(Shot(start, tuple(x * speed for x in way), rng.randrange(TICK_MS)))
        out[tick] = tuple(here)
    return out


THINGS = (Grenade, Battery)
FUSE = 4000 // TICK_MS
THROW_SPEED = 17.0                    # m/s, the frag grenade's


def thrown(rng, commands):
    """What becomes of the grenade and of the battery, by the tick."""
    def throw():
        side, across = rng.choice((-1.0, 1.0)), rng.uniform(-0.5, 0.5)
        if rng.random() < 0.5:                           # rolled to the leaf from close by
            return Thrown((side * rng.uniform(0.1, 0.4), 0.1, across), (-side * rng.uniform(0.5, 1.5), 0.0, 0.0))
        start, to = (side * rng.uniform(0.5, 3.6), rng.uniform(0.5, 1.7), rng.uniform(-1.0, 1.0)), (0.0, 1.2, across)
        way = tuple(b - a for a, b in zip(start, to))
        speed = rng.uniform(0.1, 1.0) * THROW_SPEED / sum(x * x for x in way) ** 0.5
        return Thrown(start, tuple(x * speed for x in way))

    def let_fall():
        side = rng.choice((-1.0, 1.0))
        start = (side * rng.uniform(0.2, 0.8), rng.uniform(0.8, 1.2), rng.uniform(-0.4, 0.4))
        return LetFall(start, carrier_lives=rng.random() < 0.5), rng.randrange(30, 90)

    grenade, battery = {}, {}
    for command in list(commands)[::3]:                  # one lies at most as long as two moves take
        tick = command - rng.randrange(1, 10)
        grenade |= {tick: throw(), tick + FUSE: Gone()}
    tick = rng.randrange(5, 30)
    while tick < TICKS:
        battery[tick], lies = let_fall()
        battery[tick + lies] = Gone()
        tick += lies + rng.randrange(5, 30)
    return {tick: (grenade.get(tick), battery.get(tick)) for tick in range(TICKS)}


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


def at_the_leaf(scene):
    """How the things met the door."""
    out = Counter()
    for before, after in zip(scene.worlds, scene.worlds[1:]):
        for kind, saved in zip(scene.things, after.things):
            touches = (saved is not None and len(saved) == kind.SAVED
                       and flat_gap(kind.place_of(saved), LEAF) < TOUCHES[kind])
            out[f"moves with a {kind.__name__.lower()} at the leaf"] += touches and before.door.shut != after.door.shut
    return out


def comes_in(exe, way, seed, scene):
    """The first tick at which a game that came in at a move of the door parts from the straight one, or None."""
    for tick in range(1, TICKS):
        if scene.worlds[tick - 1].door.shut != scene.worlds[tick].door.shut:
            parts, _ = late(exe, way, seed + tick, scene, tick, followed=FOLLOWED)
            if parts is not None:
                return parts
    return None


def run(exe, way, seed):
    """The first tick at which the run, or a game that came in, parts from the straight one, or None; and what
    the scene met."""
    rng = random.Random(seed)
    commands = door_commands()
    scene, first = straight(exe, way, seed % 4 < 2, Marchers(rng), commands, shots(rng), THINGS,
                            thrown(rng, commands))
    known_at = forced([DEEPEST if seed % 2 == 0 else rng.randint(1, DEEPEST) for _ in range(TICKS + DEEPEST)])
    tick, game = rolled_back(exe, way, seed, scene, known_at, beliefs(rng, commands))
    met = what_happened(scene) + in_the_air(scene) + at_the_leaf(scene) + game.taken_back
    assert tick is not None or way is not Way.SWITCHED or game.world.fixed_order() == first.world.fixed_order()
    return tick if tick is not None else comes_in(exe, way, seed, scene), met, played_again(known_at)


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
                 "bullets through the leaf seen in a world", "worlds with a turned bullet", "men who fell",
                 "openings taken back", "shuttings taken back", "moves with a grenade at the leaf",
                 "moves with a battery at the leaf"):
        assert met[what], f"no run met this: {what}"
    print(f"ok: {args.runs} runs of forced rollbacks, 50 to {DEEPEST * TICK_MS} ms deep, over a door that is told to "
          f"move every 2 s: every world is the straight run's")


if __name__ == "__main__":
    sys.exit(main())
