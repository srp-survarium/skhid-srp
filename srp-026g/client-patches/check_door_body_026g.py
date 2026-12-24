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

**A scene.** Three walkers of two teams in a room with a wall and a doorway (of boxes, or of one triangle
mesh, as a map's building is) walk, sprint, crouch and jump at the door and through it, stand pressed against
its leaf and meet in the doorway, while the door is told to open and to shut. It moves at the end of a tick
and never shuts on a body: it tries again every second. One scene is played by three games:

- straight: every order and every command in time;
- late: it comes in from a world of the straight game, with walkers it has never moved;
- behind: it hears of each tick up to 400 ms after it, plays on meanwhile without, then goes back to the last
  world it knew all of and plays the ticks after it again, as a live game does with every late input.

They agree when the last world each made of every tick is the straight game's to the bit: what the walkers'
own `serialize` writes, and where their feet are. The scenes of a door that is never told anything agree in
every way: what parts the others is the door's move.
"""
import argparse
import enum
import random
import sys
from collections import Counter
from dataclasses import dataclass, replace
from itertools import accumulate
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EDI

import patch_026g as base
from physics_rig_026g import BULLET, BULLET_MASK, Box, Process, Walker, World

STEP_END = 0x7C7D7                    # player_step's epilogue: EDI the controller (patch 118's site)
TICK_MS = 50
TICKS = 300                           # a scene's length
LATE_BY = (0, 0, 1, 2, 3, 5, 8)       # the ticks a thing is late in the game that is behind
SHUT_AGAIN = 20                       # a door that could not shut tries again after a second

LEAF = Box((0.0, 1.1, 0.0), (0.03, 1.1, 0.6))
FLOOR = Box((0.0, -0.5, 0.0), (6.0, 0.5, 5.0))
WALL = (Box((0.0, 1.5, -1.8), (0.1, 1.5, 1.2)), Box((0.0, 1.5, 1.8), (0.1, 1.5, 1.2)),       # beside the doorway
        Box((0.0, 2.6, 0.0), (0.1, 0.4, 0.6)))                                                # and over it
AROUND = (Box((0.0, 1.5, -3.1), (4.0, 1.5, 0.1)), Box((0.0, 1.5, 3.1), (4.0, 1.5, 0.1)),
          Box((-4.1, 1.5, 0.0), (0.1, 1.5, 3.2)), Box((4.1, 1.5, 0.0), (0.1, 1.5, 3.2)),
          Box((1.0, 0.45, 1.1), (0.45, 0.45, 0.45)))                                          # and a crate
STARTS = (((-1.5, 0.02, 0.1), 0), ((1.6, 0.02, -0.4), 1), ((-2.5, 0.02, -1.2), 0))            # feet, team
SPRINT_STEP = 0.264                   # a tick's way at 5.28 m/s
REACH = 0.38 + 0.04                   # from a walker's axis to what he touches: his radius and the margin


class Way(enum.Enum):
    IN_AND_OUT = enum.auto()
    SWITCHED = enum.auto()
    STEP_BACK = enum.auto()


@dataclass(frozen=True)
class Order:
    """What one walker is asked in one tick."""
    x: float = 0.0
    z: float = 0.0
    sprint: bool = False
    crouch: bool = False
    since_jump: int | None = None     # ticks since he took off, 0 in the tick itself

    @property
    def rises(self):
        """A jump's height in this tick: 0.44 m up in five ticks and down again, as its clip gives it."""
        return 0.0 if self.since_jump is None else 0.135 - 0.0245 * self.since_jump


@dataclass(frozen=True)
class Door:
    """The door in a world. `shuts_at`: the tick it next tries to shut, while it is open and to be shut."""
    shut: bool = True
    shuts_at: int | None = None

    def after(self, tick, command, doorway_free):
        """The door at the tick's end, `command` ("open", "shut" or none) told in it."""
        if command == "open":
            return Door(shut=False)
        due = tick if command == "shut" else self.shuts_at
        if self.shut or due is None:
            return self
        if due > tick:
            return self
        return Door(shut=True) if doorway_free else Door(shut=False, shuts_at=tick + SHUT_AGAIN)


@dataclass(frozen=True)
class Saved:
    """A world: the state after a tick."""
    door: Door
    walkers: tuple


def flat_gap(position, box):
    """How far a walker's axis is from a box, seen from above."""
    dx = max(abs(position[0] - box.middle[0]) - box.half[0], 0.0)
    dz = max(abs(position[2] - box.middle[2]) - box.half[2], 0.0)
    return (dx * dx + dz * dz) ** 0.5


class Game:
    """One player's game of a scene."""

    def __init__(self, exe, way, seed, meshes, leaf_at=0):
        """`leaf_at`: how many of the map's bodies go in before the leaf."""
        self.way, self.door = way, Door()
        self.process = Process(exe, seed)
        self.world = world = World(self.process)
        leaf = replace(LEAF, group=BULLET, mask=BULLET_MASK) if way is Way.STEP_BACK else LEAF
        bodies = [(world.mesh, (FLOOR, *WALL))] if meshes else [(world.box, box) for box in (FLOOR, *WALL)]
        bodies += [(world.box, box) for box in AROUND]
        for make, shape in bodies[:leaf_at]:
            make(shape)
        self.leaf = world.box(leaf)
        for make, shape in bodies[leaf_at:]:
            make(shape)
        for feet, team in STARTS:
            world.walker(feet, team)
        self.walkers = world.walkers
        if way is Way.STEP_BACK:
            self.process.emu.hook_add(UC_HOOK_CODE, self._step_end, begin=STEP_END, end=STEP_END)

    def _step_end(self, emu, address, size, _):
        """STEP_BACK: a step that ends in the shut leaf did not happen."""
        if self.door.shut:
            walker = next(w for w in self.walkers if w.at == emu.reg_read(UC_X86_REG_EDI))
            if flat_gap(walker.position, LEAF) < REACH:
                walker.step_back()

    def _set_door(self, door):
        if door.shut != self.door.shut:
            if self.way is Way.SWITCHED:
                self.leaf.answer(door.shut)
                for walker in self.walkers:
                    walker.forget_sweeps()
            elif door.shut:
                self.leaf.put_in()
            else:
                self.leaf.take_out()
        self.door = door

    def play(self, tick, orders, command=None):
        """One tick; the world after it."""
        for walker, order in zip(self.walkers, orders):
            if order.since_jump == 0:
                walker.jump()
            walker.walk(order.x, order.rises if walker.jumping else 0.0, order.z, order.sprint, order.crouch)
        self.world.tick(TICK_MS)
        free = all(flat_gap(walker.position, LEAF) >= REACH for walker in self.walkers)
        self._set_door(self.door.after(tick, command, free))
        return self.save()

    def save(self):
        return Saved(self.door, tuple(walker.saved() for walker in self.walkers))

    def load(self, saved):
        self._set_door(saved.door)
        for walker, state in zip(self.walkers, saved.walkers):
            walker.load(state)


class Players:
    """What the three walkers want: made up beside the straight game, then the same for every game."""

    GAITS = ((3.74, False, False), (5.28, True, False), (1.4, False, True))      # m/s, sprint, crouch

    def __init__(self, rng):
        self.rng = rng
        self.doing = [(Order(), 0)] * len(STARTS)  # the order, and the ticks it is still held
        self.jumped = [None] * len(STARTS)

    def _next(self, position):
        """From anywhere to the front of the door, from there straight at it and on; and often enough away,
        or two enemies would hold each other in the doorway for good."""
        rng = self.rng
        x, _, z = position
        side = 1.0 if x > 0 else -1.0
        if abs(x) > 0.6 and rng.random() < 0.1:
            return Order(crouch=rng.random() < 0.3), rng.randrange(5, 25)
        if rng.random() < 0.35:
            to, held = (side * rng.uniform(1.0, 3.5), rng.uniform(-2.5, 2.5)), rng.randrange(5, 30)
        elif abs(z) < 0.5 and abs(x) < 1.1:
            to, held = (-side * 3.0, z + rng.choice((0.0, rng.uniform(-2.0, 2.0)))), rng.randrange(10, 35)
        else:
            to, held = (side * 0.8, rng.uniform(-0.4, 0.4)), None
        dx, dz = to[0] - x, to[1] - z
        far = (dx * dx + dz * dz) ** 0.5 or 1.0
        speed, sprint, crouch = rng.choices(self.GAITS, (6, 3, 1))[0]
        step = speed * TICK_MS / 1000
        return Order(dx / far * step, dz / far * step, sprint, crouch), held or max(1, round(far / step))

    def orders(self, tick, walkers):
        out = []
        for i, walker in enumerate(walkers):
            order, held = self.doing[i] if self.doing[i][1] else self._next(walker.position)
            self.doing[i] = order, held - 1
            if not walker.jumping:
                self.jumped[i] = tick if self.rng.random() < 0.02 else None
            out.append(order if self.jumped[i] is None else replace(order, since_jump=tick - self.jumped[i]))
        return tuple(out)


@dataclass(frozen=True)
class Scene:
    """What was asked in each tick, what the door was told, and the straight game's worlds."""
    meshes: bool
    orders: tuple
    commands: dict
    worlds: tuple


def door_commands(rng):
    """A door told to open and to shut by turns, half a second to three seconds apart."""
    told, tick = {}, rng.randrange(5, 30)
    while tick < TICKS:
        told[tick] = "shut" if len(told) % 2 else "open"
        tick += rng.randrange(10, 60)
    return told


def straight(exe, way, seed, moves):
    """The scene as the game plays it that hears everything in time; and that game."""
    rng = random.Random(seed)
    meshes = seed % 2 == 0
    told = door_commands(rng) if moves else {}
    game, players = Game(exe, way, 0, meshes), Players(rng)
    orders, worlds = [], []
    for tick in range(TICKS):
        orders.append(players.orders(tick, game.walkers))
        worlds.append(game.play(tick, orders[tick], told.get(tick)))
    return Scene(meshes, tuple(orders), told, tuple(worlds)), game


def late(exe, way, seed, scene):
    """The first tick at which a game that came in from a world of the straight game parts from it (or
    None), and that game."""
    game = Game(exe, way, seed, scene.meshes)
    entry = random.Random(seed).randrange(10, TICKS // 2)
    game.load(scene.worlds[entry])
    for tick in range(entry + 1, TICKS):
        if game.play(tick, scene.orders[tick], scene.commands.get(tick)) != scene.worlds[tick]:
            return tick, game
    return None, game


def behind(exe, way, seed, scene):
    """The first tick of which a game that hears everything late, and plays it again, keeps another world
    (or None), and that game."""
    rng = random.Random(seed)
    game = Game(exe, way, seed, scene.meshes)
    heard_at = list(accumulate((tick + rng.choice(LATE_BY) for tick in range(TICKS)), max))
    worlds = {-1: game.save()}
    known = -1                                     # every tick up to this one has been heard
    for now in range(TICKS + max(LATE_BY)):
        again = known + 1
        while known + 1 < TICKS and heard_at[known + 1] <= now:
            known += 1
        if again <= known and again < now:
            game.load(worlds[again - 1])
        else:
            again = now
        for tick in range(again, min(now + 1, TICKS)):
            if tick <= known:
                worlds[tick] = game.play(tick, scene.orders[tick], scene.commands.get(tick))
                if worlds[tick] != scene.worlds[tick]:
                    return tick, game
            else:                                  # not heard yet: each goes on as he was last heard to
                held = scene.orders[known] if known >= 0 else (Order(),) * len(STARTS)
                worlds[tick] = game.play(tick, tuple(replace(order, since_jump=None) for order in held))
    return None, game


def what_happened(scene):
    """How often the scene met what it is made for."""
    out = Counter()
    for tick in range(1, TICKS):
        before, after = scene.worlds[tick - 1], scene.worlds[tick]
        out["moves of the door"] += before.door.shut != after.door.shut
        out["shuts put off"] += after.door.shuts_at == tick + SHUT_AGAIN
        for order, walker in zip(scene.orders[tick], after.walkers):
            near = before.door.shut and flat_gap(Walker.feet_of(walker), LEAF) < REACH + SPRINT_STEP
            out["steps at the shut leaf"] += bool(near and (order.x or order.z))
    return out


def kept_answers(exe):
    """A walker pushes at the shut leaf, and it opens: he stands against air. A game that comes in from the
    world of that very tick, and has no answers of his, lets him through."""
    push = (Order(x=0.187), Order(), Order())
    here = Game(exe, Way.IN_AND_OUT, 0, meshes=False)
    for tick in range(20):
        opened = here.play(tick, push, "open" if tick == 19 else None)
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
        return game.play(0, (Order(), TALL_STEP, Order()))

    early, last = 5, 9                             # after the wall and one side; after the whole map
    assert step(early, 1) == step(early, 2) and step(last, 1) == step(last, 2), "the same place gives two steps"
    assert step(early, 1) != step(last, 1), "the leaf's place did not change the step"
    print(f"ok: the leaf is hung at one of {len(places)} places by where the walkers stand, the map's own order "
          f"never changes, and its place alone changes a step")


def play_scenes(exe, way, scenes, moves):
    """How many games of these scenes parted from the straight one, by their kind."""
    parted, met = Counter(), Counter()
    for seed in range(1, scenes + 1):
        scene, first = straight(exe, way, seed, moves)
        met += what_happened(scene)
        for play in (late, behind):
            tick, game = play(exe, way, seed, scene)
            parted[play.__name__] += tick is not None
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
