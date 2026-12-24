#!/usr/bin/env python3
"""A battery and a trap: bodies that the game itself puts into a running match and takes out, in every player's
game. The game's own physics and bullets in Unicorn (2.1.4).

    python check_laid_things_026g.py <original survarium.exe> [--stock]

A leaf that comes and goes parts the games (`check_door_body_026g.py`). Here is why these two do not, and that they
do not:

- `nobody_meets_it`: no walker's sweep asks for their groups (a battery 0A18h, a trap 808h; a sweep wants 2), and
  the map's own bodies keep their order in the tree whatever is hung there. So a man beside one, and a man who
  walks through it, make the same steps to the bit as without it; and it lies the same whether they walk or stand.
- `every_moment`. A battery is let fall beside a man who stands, lies, falls asleep, is taken, is let fall by a man
  who lives, is taken again in the air and let fall by one who died. A trap is laid, passed by bullets, disarmed by
  one (it leaves the physics in the bullet's own flight), gone, laid again and taken up. Games come in around each
  of these and all along; a game that hears of each 1 to 8 ticks late plays on without it, or with what it believed
  (its own player's doing, or something that never was), and plays it again. The world is the same to the bit: what
  the thing's own `serialize` writes, the walkers' and the bullets'.

The calls are the exe's (`thing_rig_026g.py`). The exe is built as patch_026g.py builds it (`--stock`: the original).
"""
import argparse
import random
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

import patch_026g as base
from door_scene_026g import (RUN_STEP, Belief, Gone, Laid, LetFall, Order, Script, Shot, Way, late, must_agree,
                             rolled_back, straight)
from physics_rig_026g import Walker
from thing_rig_026g import Battery, Trap

LENGTH = 130
STANDS = Script({})


@dataclass(frozen=True)
class Life:
    """What becomes of one thing in a scene."""
    kind: type
    events: dict                      # by the tick
    walks: Script                     # men who come to its line and walk through it
    false_beliefs: dict               # by the tick: what a game believes there that never was
    shots: dict

    def play(self, exe, meshes, script, there=True):
        thrown = {tick: (event,) for tick, event in self.events.items()} if there else {}
        return straight(exe, Way.SWITCHED, meshes, script, {}, self.shots, (self.kind,), thrown, LENGTH)[0]


# --- the battery ---

FALLS, TAKEN, FALLS_AGAIN, TAKEN_IN_THE_AIR, FALLS_LAST = 5, 75, 80, 84, 85
BATTERY = Life(
    Battery,
    {FALLS: LetFall((-1.15, 1.1, 0.1)),                              # 0.35 m beside the man who stands
     TAKEN: Gone(),
     FALLS_AGAIN: LetFall((-0.9, 1.0, -0.6), carrier_lives=True),
     TAKEN_IN_THE_AIR: Gone(),
     FALLS_LAST: LetFall((-0.9, 0.9, -0.6))},
    Script({2: ((15, Order(z=RUN_STEP)), (22, Order(x=RUN_STEP)), (32, Order(x=-RUN_STEP)), (42, Order()),
                (95, Order(x=RUN_STEP)))}),
    {30: Belief(things=(Gone(),)), 65: Belief(things=(Gone(),)), 100: Belief(things=(Gone(),)),
     77: Belief(things=(LetFall((-1.0, 1.0, 0.0)),))},
    {})
ASLEEP = 2                                                           # btCollisionObject's ISLAND_SLEEPING


def sleeps(world):
    """The state its body is saved with, the last but one of what it writes."""
    return struct.unpack_from("<I", world.things[0], Battery.SAVED - 5)[0] == ASLEEP


def battery_lived(scene):
    assert sleeps(scene.worlds[TAKEN - 1]) and not sleeps(scene.worlds[FALLS_AGAIN]), "it did not sleep, or did not wake"


# --- the trap ---

LAID, HIT, LAID_AGAIN, TAKEN_UP, LAID_LAST = 5, 40, 60, 88, 95
TRAP_AT = (-2.0, 0.1, 0.4)


def shot_at(target, start=(-3.5, 1.5, 1.9), speed=300.0):
    way = tuple(b - a for a, b in zip(start, target))
    return Shot(start, tuple(x * speed / sum(y * y for y in way) ** 0.5 for x in way), 10)


def shots_beside(rng):
    """One a tick into the floor before the trap, short of it by 0.4 to 1.4 m; after it was laid for the last time
    as far or into it."""
    out = {}
    for tick in range(LENGTH):
        short = rng.uniform(0.0 if tick > LAID_LAST else 0.3, 1.0)
        out[tick] = (shot_at((TRAP_AT[0] - short, 0.0, TRAP_AT[2] + short)),)       # towards the gun
    out[HIT] += (shot_at(TRAP_AT), shot_at(TRAP_AT, start=(-1.0, 1.4, 1.5)))      # the second finds it gone
    return out


TRAP = Life(
    Trap,
    {LAID: Laid(TRAP_AT), LAID_AGAIN: Laid(TRAP_AT), TAKEN_UP: Gone(), LAID_LAST: Laid(TRAP_AT)},
    Script({2: ((6, Order(z=RUN_STEP)), (15, Order(x=RUN_STEP)), (22, Order(x=-RUN_STEP)), (30, Order()))}),
    {20: Belief(shots=(shot_at(TRAP_AT),)), 30: Belief(things=(Gone(),)), 56: Belief(things=(Laid((-1.9, 0.1, 0.3)),))},
    shots_beside(random.Random(1)))
ARMED, DISARMED = 1, 3                                               # the first byte it writes


def trap_lived(scene):
    states = [world.things[0][0] for world in scene.worlds]
    assert states[HIT - 1] == ARMED and states[HIT] == DISARMED, "the bullet did not disarm it, or another had"
    assert states[LAID_AGAIN - 1] == 0 and states[TAKEN_UP - 1] == ARMED, "it was not gone, or not laid again"
    assert states[TAKEN_UP] == 0 and DISARMED in states[LAID_LAST:], "it was not taken up, or no shot struck its last life"


# --- both ---

def nobody_meets_it(exe, life, scene):
    without = life.play(exe, scene.meshes, life.walks, there=False)
    beside_men = life.play(exe, scene.meshes, STANDS)
    through = 0
    for tick, world in enumerate(scene.worlds):
        assert world.walkers == without.worlds[tick].walkers, f"tick {tick}: a man's step is another with the thing there"
        assert world.things == beside_men.worlds[tick].things, f"tick {tick}: the men moved the thing"
        if world.things[0] and len(world.things[0]) > 1:
            (x, _, z), (at, _, line) = Walker.feet_of(world.walkers[2]), life.kind.place_of(world.things[0])
            through += abs(x - at) < 0.3 and abs(z - line) < 0.3
    assert through, "nobody walked through it"


def every_moment(exe, life, scene):
    games = 0
    moments = {tick: Belief(shots=life.shots.get(tick, ()), things=(event,)) for tick, event in life.events.items()}
    if life.kind is Trap:
        moments[HIT] = Belief(shots=life.shots[HIT])
    around = {tick + after for tick in moments for after in (-1, 0, 1, 2)}
    for entry in sorted(around | set(range(min(moments), LENGTH - 10, 9))):
        must_agree(f"{life.kind.__name__}, came in at {entry}", late(exe, Way.SWITCHED, entry, scene, entry))
        games += 1
    for tick, beliefs in ([(tick, ({}, {tick: belief})) for tick, belief in moments.items()]
                          + [(tick, ({tick: belief},)) for tick, belief in life.false_beliefs.items()]):
        for depth in (1, 4, 8):
            known_at = [tick - 1 if tick <= now < tick + depth else now for now in range(LENGTH)]
            for believed in beliefs:
                must_agree(f"{life.kind.__name__}, {tick} heard {depth} late",
                           rolled_back(exe, Way.SWITCHED, tick, scene, known_at, believed))
                games += 1
    return games


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("--stock", action="store_true")
    args = parser.parse_args()
    exe = args.original.read_bytes()
    if not args.stock:
        exe, _ = base.build(exe, "section", Path(base.default_bin("section")).read_bytes(), None,
                            Path(base.late_join_bin()).read_bytes())
    exe = bytes(exe)
    for life, lived in ((BATTERY, battery_lived), (TRAP, trap_lived)):
        games = 0
        for meshes in (False, True):
            scene = life.play(exe, meshes, life.walks)
            lived(scene)
            nobody_meets_it(exe, life, scene)
            games += every_moment(exe, life, scene)
        print(f"ok: a {life.kind.__name__.lower()}: no man's step changes for it and none moves it; {games} games that "
              f"came in or were set back around each moment of it have the same world", flush=True)


if __name__ == "__main__":
    sys.exit(main())
