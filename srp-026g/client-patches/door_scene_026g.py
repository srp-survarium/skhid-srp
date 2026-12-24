"""A door in a room, three walkers and shots at it: one player's game of it, over the exe's own physics.

The room is a wall across the middle with a doorway (of boxes, or of one triangle mesh, as a map's building
is), walls around it and a crate beside the doorway. The physics, the walkers, the bullets and the things are the
exe's (`physics_rig_026g.py`, `bullet_rig_026g.py`, `thing_rig_026g.py`); the door is made in one of three ways
(`Way`), and its rule is here: it moves at the end of a tick, and never shuts on a man or on a battery
(`KEEPS_OPEN`): it tries again every second.

A scene is what was asked in each tick, made up beside the game that hears everything in time (`straight`),
with that game's worlds. Other games play it: one that comes in late from a world (`late`), one that hears
the ticks late, plays on meanwhile without them, then goes back to the last world it knew all of and plays the
ticks after it again (`rolled_back`), as a live game does with every late input. They agree when the last
world each made of every tick is the straight game's to the bit: what the walkers' and the bullets' own
`serialize` write, the same of a grenade and a battery, and where the walkers' feet are.
"""
import enum
import random
from collections import Counter
from dataclasses import dataclass, replace

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EDI

from bullet_rig_026g import Bullets, Material
from physics_rig_026g import BULLET, BULLET_MASK, Box, Process, Walker, World
from thing_rig_026g import Battery, Grenade

STEP_END = 0x7C7D7                    # player_step's epilogue: EDI the controller (patch 118's site)
TICK_MS = 50
TICKS = 300                           # a scene's length
SHUT_AGAIN = 20                       # a door that could not shut tries again after a second

WOOD, CONCRETE = 1, 2                 # the materials' numbers
MATERIALS = (Material(armor=0.1), Material(armor=0.7))
LEAF = Box((0.0, 1.1, 0.0), (0.03, 1.1, 0.6), material=WOOD)


def concrete(middle, half):
    return Box(middle, half, material=CONCRETE)


FLOOR = concrete((0.0, -0.5, 0.0), (6.0, 0.5, 5.0))
WALL = (concrete((0.0, 1.5, -1.8), (0.1, 1.5, 1.2)), concrete((0.0, 1.5, 1.8), (0.1, 1.5, 1.2)),  # beside the doorway
        concrete((0.0, 2.6, 0.0), (0.1, 0.4, 0.6)))                                               # and over it
AROUND = (concrete((0.0, 1.5, -3.1), (4.0, 1.5, 0.1)), concrete((0.0, 1.5, 3.1), (4.0, 1.5, 0.1)),
          concrete((-4.1, 1.5, 0.0), (0.1, 1.5, 3.2)), concrete((4.1, 1.5, 0.0), (0.1, 1.5, 3.2)),
          concrete((1.0, 0.45, 1.1), (0.45, 0.45, 0.45)))                                         # and a crate
STARTS = (((-1.5, 0.02, 0.1), 0), ((1.6, 0.02, -0.4), 1), ((-2.5, 0.02, -1.2), 0))            # feet, team
RUN_STEP, SPRINT_STEP = 0.187, 0.264  # a tick's way at 3.74 and at 5.28 m/s
REACH = 0.38 + 0.04                   # from a walker's axis to what he touches: his radius and the margin
# The things a leaf must not shut on, and how near their middle may be to it: it pushes a battery through the
# floor (half a length and half a width of its body, lying any way), a grenade only aside.
KEEPS_OPEN = {Battery: 0.31}
TOUCHES = {Grenade: 0.12, Battery: 0.36}   # so near to the leaf their boxes meet


class Way(enum.Enum):
    """How the door is made."""
    IN_AND_OUT = enum.auto()          # the leaf's body is put in and taken out
    SWITCHED = enum.auto()            # it stays in; its groups are switched, and the walkers' kept answers go
    STEP_BACK = enum.auto()           # walkers never meet it: a step that ends in the shut leaf is taken back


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
class Falls:
    """In place of an order: he dies, and is out of the world until he enters it again."""


@dataclass(frozen=True)
class Enters:
    """In place of an order: he comes back, with his feet there."""
    feet: tuple


@dataclass(frozen=True)
class Shot:
    """One bullet, shot `after` ms into its tick."""
    start: tuple
    velocity: tuple
    after: int


@dataclass(frozen=True)
class Thrown:
    """A grenade put into the world, flying."""
    start: tuple
    velocity: tuple


@dataclass(frozen=True)
class LetFall:
    """A battery put into the world, at the hands that held it: of a man who lives, or who has just died."""
    start: tuple
    carrier_lives: bool = False


@dataclass(frozen=True)
class Laid:
    """A trap put on the ground."""
    at: tuple


@dataclass(frozen=True)
class Gone:
    """A thing taken out of the world."""


@dataclass(frozen=True)
class Asked:
    """All that is asked in one tick: of the walkers, of the door ("open", "shut" or nothing), of the guns, and
    what becomes of each of the scene's things (`Thrown`, `LetFall`, `Laid`, `Gone` or nothing)."""
    orders: tuple = (Order(),) * len(STARTS)
    command: str | None = None
    shots: tuple = ()
    things: tuple = ()

    def guessed_on(self, belief):
        """What a game takes a later tick for while it has not heard of it: each walker goes on, and the rest is
        what it believes."""
        return Asked(tuple(replace(order, since_jump=None) if isinstance(order, Order) else Order()
                           for order in self.orders), belief.command, belief.shots, belief.things)


@dataclass(frozen=True)
class Belief:
    """What a game takes for true of a tick until it hears of it: its own player's press, which it knows at once,
    or one that comes to nothing."""
    command: str | None = None
    shots: tuple = ()
    things: tuple = ()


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
        if self.shut or due is None or due > tick:
            return self
        return Door(shut=True) if doorway_free else Door(shut=False, shuts_at=tick + SHUT_AGAIN)


@dataclass(frozen=True)
class Saved:
    """A world: the state after a tick."""
    door: Door
    walkers: tuple                    # of one who is out of the world: None
    bullets: bytes
    things: tuple


def flat_gap(position, box):
    """How far a walker's axis is from a box, seen from above."""
    dx = max(abs(position[0] - box.middle[0]) - box.half[0], 0.0)
    dz = max(abs(position[2] - box.middle[2]) - box.half[2], 0.0)
    return (dx * dx + dz * dz) ** 0.5


class Game:
    """One player's game of a scene."""

    def __init__(self, exe, way, seed, meshes, things=(), leaf_at=0):
        """`things`: the kinds of the things the scene has; `leaf_at`: how many of the map's bodies go in
        before the leaf."""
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
        self.bullets = Bullets(world, MATERIALS)
        self.things = [kind(world) for kind in things]
        self.taken_back = Counter()                      # moves of the door that a load undid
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
                self.world.switch(self.leaf, door.shut)
            elif door.shut:
                self.leaf.put_in()
            else:
                self.leaf.take_out()
        self.door = door

    def play(self, tick, asked):
        """One tick, in the order of the game's own lists; the world after it."""
        begins = tick * TICK_MS
        for walker, order in zip(self.walkers, asked.orders):
            self._ask(walker, order)
        for thing, event in zip(self.things, asked.things):
            match event:
                case Thrown(start, velocity):
                    thing.put(start, velocity)
                case LetFall(start, carrier_lives):
                    thing.put(start, carrier_lives)
                case Laid(at):
                    thing.put(at)
                case Gone():
                    thing.take()
        for shot in asked.shots:
            self.bullets.shoot(shot.start, shot.velocity, begins + shot.after)
        self.world.tick(TICK_MS)
        for thing in self.things:
            thing.after_steps()
        self.bullets.tick(begins + TICK_MS)
        for thing in self.things:
            thing.tick(TICK_MS, begins + TICK_MS)
        self._set_door(self.door.after(tick, asked.command, self._doorway_free()))
        return self.save()

    @staticmethod
    def _ask(walker, order):
        match order:
            case Falls():
                walker.leave()
            case Enters(feet):
                walker.enter(feet)
            case Order() if walker.inside:
                if order.since_jump == 0:
                    walker.jump()
                walker.walk(order.x, order.rises if walker.jumping else 0.0, order.z, order.sprint, order.crouch)

    def _doorway_free(self):
        men = all(flat_gap(walker.position, LEAF) >= REACH for walker in self.walkers if walker.inside)
        return men and all(flat_gap(thing.place_of(thing.saved()), LEAF) >= KEEPS_OPEN[type(thing)]
                           for thing in self.things if thing.inside and type(thing) in KEEPS_OPEN)

    def save(self):
        return Saved(self.door, tuple(walker.saved() for walker in self.walkers), self.bullets.saved(),
                     tuple(thing.saved() for thing in self.things))

    def load(self, saved):
        if self.door.shut != saved.door.shut:
            self.taken_back["shuttings taken back" if self.door.shut else "openings taken back"] += 1
        self._set_door(saved.door)
        for walker, state in zip(self.walkers, saved.walkers):
            walker.load(state)
        self.bullets.load(saved.bullets)
        for thing, state in zip(self.things, saved.things):
            thing.load(state)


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


class Marchers:
    """Two scripted men of one team who march to and fro through the doorway, each on his own line, and push at
    the leaf while it is shut. Now and then one falls, wherever he is, and comes back one to three seconds
    later. The third, their enemy, who would hold them up in the doorway, goes aside."""

    FALLS = 0.01                                   # how likely in a tick: about once in five seconds
    AWAY = (20, 60)                                # ticks

    @dataclass
    class March:
        line: float                                # its z
        turns_at: float                            # how far behind the door
        sprint: bool
        heading: float = 1.0
        back_at: int = 0                           # of a man who fell: the tick he comes back

        def order(self, position):
            x, _, z = position
            step = (5.28 if self.sprint else 3.74) * TICK_MS / 1000
            if x * self.heading > self.turns_at:
                self.heading = -self.heading
            aside = self.line - z
            if abs(aside) > 0.08 and abs(x) > 0.5:     # off his line, and not in the doorway: back to it first
                return Order(z=max(-step, min(step, aside)))
            return Order(x=self.heading * step, sprint=self.sprint)

    def __init__(self, rng):
        self.rng = rng
        self.marches = {i: self.March(rng.uniform(-0.18, 0.18), rng.uniform(1.5, 3.4), rng.random() < 0.3) for i in (0, 2)}

    def orders(self, tick, walkers):
        aside = Order(x=0.05, z=-0.12) if tick < 15 else Order()
        return tuple(self._of(self.marches[i], tick, walker) if i in self.marches else aside
                     for i, walker in enumerate(walkers))

    def _of(self, march, tick, walker):
        if not walker.inside:
            return Enters((-march.heading * march.turns_at, 0.02, march.line)) if tick >= march.back_at else Order()
        if self.rng.random() < self.FALLS:
            march.back_at = tick + self.rng.randrange(*self.AWAY)
            return Falls()
        return march.order(walker.position)


class Script:
    """Men who do what is written: `held` gives a man's orders and from which tick on each holds, `events` what
    befalls (man, tick) in place of one. Who is not named stands."""

    def __init__(self, held, events=None):
        self.held, self.events = held, events or {}

    def orders(self, tick, walkers):
        return tuple(self.events.get((man, tick)) or self._held(man, tick) for man in range(len(walkers)))

    def _held(self, man, tick):
        return next((order for since, order in reversed(self.held.get(man, ())) if since <= tick), Order())


@dataclass(frozen=True)
class Scene:
    """What was asked in each tick, and the straight game's worlds."""
    meshes: bool
    things: tuple                     # the kinds of its things
    asked: tuple
    worlds: tuple


def straight(exe, way, meshes, players, commands, shots=None, things=(), thrown=None, ticks=TICKS):
    """The scene as the game plays it that hears everything in time; and that game. `players` say what the
    walkers want; by the tick: `commands` what the door is told, `shots` what is shot, `thrown` what becomes of
    the `things` (their kinds)."""
    game = Game(exe, way, 0, meshes, things)
    asked, worlds = [], []
    for tick in range(ticks):
        orders = players.orders(tick, game.walkers)
        asked.append(Asked(orders, commands.get(tick), (shots or {}).get(tick, ()), (thrown or {}).get(tick, ())))
        worlds.append(game.play(tick, asked[tick]))
    return Scene(meshes, things, tuple(asked), tuple(worlds)), game


def late(exe, way, seed, scene, entry, followed=TICKS):
    """The first tick at which a game that came in from the straight game's world of the tick `entry` parts
    from it (or None) in the ticks it is `followed`, and that game."""
    game = Game(exe, way, seed, scene.meshes, scene.things)
    game.load(scene.worlds[entry])
    for tick in range(entry + 1, min(entry + 1 + followed, len(scene.asked))):
        if game.play(tick, scene.asked[tick]) != scene.worlds[tick]:
            return tick, game
    return None, game


def rolled_back(exe, way, seed, scene, known_at, believed=None):
    """The first tick of which a game that hears everything late, and plays it again, keeps another world
    (or None), and that game. `known_at`: for each tick it plays, the last tick it has heard by then.
    `believed`: its beliefs, by the tick."""
    game = Game(exe, way, seed, scene.meshes, scene.things)
    ticks, believed = len(scene.asked), believed or {}
    worlds = {-1: game.save()}
    heard = -1
    for now, known in enumerate(known_at):
        again = min(heard + 1, now) if known > heard else now
        heard = known
        if again < now:
            game.load(worlds[again - 1])
        for tick in range(again, min(now + 1, ticks)):
            if tick <= known:
                worlds[tick] = game.play(tick, scene.asked[tick])
                if worlds[tick] != scene.worlds[tick]:
                    return tick, game
            else:
                last = scene.asked[known] if known >= 0 else Asked()
                worlds[tick] = game.play(tick, last.guessed_on(believed.get(tick, Belief())))
    return None, game


def must_agree(what, answer):
    """`answer`: of `late` or of `rolled_back`."""
    tick, _ = answer
    assert tick is None, f"{what}: the games part at tick {tick}"


def what_happened(scene):
    """How often the scene met what it is made for."""
    out = Counter()
    for tick in range(1, len(scene.asked)):
        before, after = scene.worlds[tick - 1], scene.worlds[tick]
        out["moves of the door"] += before.door.shut != after.door.shut
        out["shuts put off"] += after.door.shuts_at == tick + SHUT_AGAIN
        for was, order, walker in zip(before.walkers, scene.asked[tick].orders, after.walkers):
            out["men who fell"] += isinstance(order, Falls)
            if was is None or walker is None:
                continue
            here = Walker.feet_of(walker)
            out["men through the doorway"] += (Walker.feet_of(was)[0] > 0.0) != (here[0] > 0.0)
            near = before.door.shut and flat_gap(here, LEAF) < REACH + SPRINT_STEP
            out["steps at the shut leaf"] += bool(near and (order.x or order.z))
    return out
