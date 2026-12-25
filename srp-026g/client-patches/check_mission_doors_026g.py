#!/usr/bin/env python3
"""Run patch 622 (a mission's doors, mission_doors.rs over vostok/map_parts.rs) in the default build: the respawn
rule's tick over a made-up core (check_mission_rule_026g.py's harness) whose physics world holds the bodies of a
door's leaf in its five poses, its frame and a battery, and whose players have controllers with kept sweeps.

    python check_mission_doors_026g.py <original survarium.exe>

Requires Python `unicorn`. What each case checks is printed. That switching a body by these three parts keeps every
game's walkers and bullets alike is the door trial's to show (docs/notes/door_body.md); this one shows that the patch
does the three parts, to these bodies, when it should.
"""
import math
import os
import struct
import sys
from pathlib import Path

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # the arena below needs a span hook's bytes
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_ESP

import patch_026g as base
import check_mission_rule_026g as mission

respawn = mission.respawn
PHYSICS, PHYSICS_SIZE = 0x37000000, 0x10000
WORLD, COLLISION, BROADPHASE, DISPATCHER = (PHYSICS + 0x100 * at for at in range(4))
OBJECT_LIST, BODY_LIST, OBJECTS, PROXIES = PHYSICS + 0x800, PHYSICS + 0xA00, PHYSICS + 0x1000, PHYSICS + 0x8000
OBJECT_SIZE, PROXY_SIZE = 0x200, 0x40
CORE_PHYSICS = respawn.CORE + 0x18FA4
SET_BOX, UPDATE_BOX = 0x94C00, 0x750F0
# A controller's holder for each kit of each place, and its controller: the nine caches begin at these offsets.
HOLDERS, CONTROLLERS, CONTROLLER_SIZE = 0x38000000, 0x39000000, 0x2C800
CACHES = (0x210, 0x5290, 0xB3B0, 0x11440, 0x144A0, 0x17500, 0x1C570, 0x215F0, 0x26670)
PLAYERS_ALL = mission.PLACES * mission.KITS
KEPT = struct.pack("<2I", 7, 9)          # a cache with an answer in it
STATIC = 1
DOOR_OPEN, DOOR_SHUT = 0, 1 << 4         # the command's data for door 0: its row, then the word
THE_DOORS = 26                           # the options' entry of the doors' table (mission_rule::tables)
OPEN_SECOND = 6 << 4                      # open by the second leaf alone
WALKERS, BULLETS = (2, 4), (8, 16)       # group and mask of a level's two bodies
BATTERY = (0xA18, 0x418)


def steps(x, y, z):
    return struct.pack("<3hB", round(x / 0.02), round(y / 0.02), round(z / 0.02), 0)


# One door, shut at the start. Its leaf has its hinge at the map's middle, is 1.12 m wide and 2.3 m high, shut along x,
# open along z. The door of two leaves has a second one like it that shuts towards it from 2.24 m away.
LEFT = steps(0, 0, 0) + steps(0.56, 0, 0) + steps(0, 0, 0.56) + bytes((115, 0))
RIGHT = steps(2.24, 0, 0) + steps(1.68, 0, 0) + steps(2.24, 0, 0.56) + bytes((115, 0))
DOUBLE = 2                                # in a door's first byte: it has two leaves
SINGLE_DOOR = bytes((0,)) + LEFT + bytes(len(RIGHT))
DOUBLE_DOOR = bytes((DOUBLE,)) + LEFT + RIGHT
POSES, STEP_MS = 5, 250              # mission_rule's Door::POSES and Door::STEP_MS
SHUT, OPEN = 0, POSES - 1


def box(middle, size):
    return middle, tuple(size_ + 0.04 for size_ in size)      # as the broadphase holds it, a little larger


def leaf(pose, second=False):
    """The box round a leaf in a pose: a quarter turn from along x to along z, in even parts; the second leaf's is the
    first's seen in a mirror about the door's middle."""
    angle = math.pi / 2 * pose / (POSES - 1)
    along_x, along_z = math.cos(angle), math.sin(angle)
    size = (1.12 * along_x + 0.07 * along_z, 2.3, 1.12 * along_z + 0.07 * along_x)
    middle_x = 0.56 * along_x
    return box((2.24 - middle_x if second else middle_x, 1.15, 0.56 * along_z), size)


def man(degrees, second=False):
    """The feet of a man a metre from a leaf's hinge, so far round from the shut leaf."""
    x = math.cos(math.radians(degrees))
    return 2.24 - x if second else x, 0.0, math.sin(math.radians(degrees))


FRAME = box((0.56, 1.22, 0.0), (1.36, 2.44, 0.2))


def bodies(seconds):
    """name: its box, its groups and mask as the map puts it in, whether it is static. A leaf's body is named by its
    kind, its pose and its leaf."""
    leaves = {f"{kind} {pose} {int(second)}": (leaf(pose, second), groups, True) for second in seconds
              for pose in range(POSES) for kind, groups in (("walker", WALKERS), ("bullet", BULLETS))}
    return {**leaves, "frame": (FRAME, BULLETS, True), "battery": (leaf(SHUT), BATTERY, False)}


# what a match's tables have of doors, with the leaves whose bodies the map holds then
NO_DOOR, ONE_LEAF, TWO_LEAVES = (None, (False,)), (SINGLE_DOOR, (False,)), (DOUBLE_DOOR, (False, True))


def standing(groups, pose):
    """What the bodies answer while the door stands in `pose`: its leaves' own, and of the other poses none."""
    return {name: as_put if name in ("frame", "battery") or name.split()[1] == str(pose) else (0, 0)
            for name, as_put in groups.items()}


def standing_by_leaf(groups, poses):
    """[`standing`] where the first leaf and the second each stand in a pose of their own."""
    return {name: as_put if name in ("frame", "battery") or name.split()[1] == str(poses[int(name.split()[2])])
            else (0, 0) for name, as_put in groups.items()}


def tables(door):
    entries = list(mission.mission(1, 1))
    return [*entries, (THE_DOORS, door)] if door else entries


class Game(mission.Game):
    def __init__(self, exe, doors=ONE_LEAF):
        door, seconds = doors
        self.bodies = bodies(seconds)
        self.as_put = {name: groups for name, (_, groups, _) in self.bodies.items()}
        super().__init__(exe, *tables(door))
        for region, size in ((PHYSICS, PHYSICS_SIZE), (HOLDERS, 0x1000), (CONTROLLERS, PLAYERS_ALL * CONTROLLER_SIZE)):
            self.emu.mem_map(region, size, UC_PROT_ALL)
        self.word(respawn.CORE + 0x18458, mission.PLACES_FIRST)
        self.calls = []
        for at, name, popped in ((SET_BOX, "far", 16), (UPDATE_BOX, "back", 4)):
            self.emu.hook_add(UC_HOOK_CODE, self._engine, user_data=(name, popped), begin=at, end=at)
        self._make_world()
        self._make_controllers()
        for place in range(mission.PLACES):
            self.word(mission.TIMES + 4 * place, mission.NEVER)
        self.time = 0

    def _engine(self, emu, address, size, what):
        name, popped = what
        this, first = emu.reg_read(UC_X86_REG_ECX), self.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        self.calls.append((name, this, first))
        self.leave(emu, popped)

    def _make_world(self):
        self.word(CORE_PHYSICS, WORLD)
        for at, value in ((WORLD + 0x2C, DISPATCHER), (WORLD + 0x30, BROADPHASE), (WORLD + 0x3C, COLLISION),
                          (COLLISION + 8, len(self.bodies)), (COLLISION + 0x10, OBJECT_LIST)):
            self.word(at, value)
        self.objects = {}
        moving = []
        for number, (name, ((middle, size), (group, mask), static)) in enumerate(self.bodies.items()):
            body, proxy = OBJECTS + number * OBJECT_SIZE, PROXIES + number * PROXY_SIZE
            self.objects[name] = body, proxy
            self.word(OBJECT_LIST + 4 * number, body)
            self.word(body + 0xC8, proxy)
            self.word(body + 0xD8, STATIC if static else 0)
            low = [m - s / 2 for m, s in zip(middle, size)]
            high = [m + s / 2 for m, s in zip(middle, size)]
            self.emu.mem_write(proxy + 4, struct.pack("<HH", group, mask))
            # Bullet's frame: z turned over
            self.emu.mem_write(proxy + 0x10, struct.pack("<4f", low[0], low[1], -high[2], 0))
            self.emu.mem_write(proxy + 0x20, struct.pack("<4f", high[0], high[1], -low[2], 0))
            moving += [] if static else [body]
        self.word(COLLISION + 0xD0, len(moving))
        self.word(COLLISION + 0xD8, BODY_LIST)
        for at, body in enumerate(moving):
            self.word(BODY_LIST + 4 * at, body)

    def _make_controllers(self):
        self.controllers = []
        for slot in range(PLAYERS_ALL):
            place, kit = divmod(slot, mission.KITS)
            holder, controller = HOLDERS + 4 * slot, CONTROLLERS + slot * CONTROLLER_SIZE
            self.word(holder, controller)
            self.word(self.player(place, kit) + 0x494, holder)
            self.controllers.append(controller)

    def groups(self):
        return {name: struct.unpack("<HH", self.emu.mem_read(proxy + 4, 4)) for name, (_, proxy) in self.objects.items()}

    def keep_answers(self):
        for controller in self.controllers:
            for cache in CACHES:
                self.emu.mem_write(controller + cache, KEPT)

    def answers(self):
        """What the caches of all controllers hold."""
        return {bytes(self.emu.mem_read(controller + cache, 8)) for controller in self.controllers for cache in CACHES}

    def stands(self, place, feet, alive=True):
        self.word(mission.IN_THE_MATCH, self.read(mission.IN_THE_MATCH) | 1 << place)
        kit, = self.emu.mem_read(mission.PLACES_FIRST + place * mission.PLACE_SIZE + 0xC, 1)
        player = self.player(place, kit)
        self.emu.mem_write(player + 0x43C, struct.pack("<3f", *feet))
        self.emu.mem_write(player + 0x33C, bytes([alive]))
        self.emu.mem_write(player + 0x33F, b"\x01")

    def turns(self, said=None, ticks=80):
        """The poses that the leaf takes in these ticks, each with its time: every tick one pose answers, and a new one
        with the three parts of a switch."""
        taken, stood = [], self.pose()
        for _ in range(ticks):
            self.step(said)
            said = None
            now = self.pose()
            if now == stood:
                self.left_alone(standing(self.as_put, now))
            else:
                self.switched(standing(self.as_put, now))
                taken.append((now, self.time))
                stood = now
        return taken

    def pose(self):
        """The one pose whose bodies answer."""
        live = {int(name.split()[1]) for name, groups in self.groups().items()
                if name not in ("frame", "battery") and groups != (0, 0)}
        assert len(live) == 1, self.groups()
        return live.pop()

    def step(self, said=None):
        """One tick, in which the server's command about the door may end; then what the patch did."""
        if said is not None:
            values = mission.command(0x06, said, 2)
            for value in values:
                self.time += mission.TICK_MS
                self.lanes({0: [(self.time, value)]})
                self.keep_answers()
                self.calls.clear()
                self.tick(self.time)
            return
        self.time += mission.TICK_MS
        self.lanes({})
        self.keep_answers()
        self.calls.clear()
        self.tick(self.time)

    def switched(self, groups):
        """The bodies answer as `groups` says, and the other two parts of a switch were done."""
        assert self.groups() == groups, self.groups()
        assert self.answers() == {bytes(8)}, self.answers()
        battery, proxy = self.objects["battery"]
        assert self.calls == [("far", BROADPHASE, proxy), ("back", WORLD, battery)], self.calls

    def left_alone(self, groups):
        assert self.groups() == groups, self.groups()
        assert self.answers() == {KEPT} and not self.calls, (self.answers(), self.calls)


def main(exe):
    game = Game(exe)
    game.step()
    game.switched(standing(game.as_put, SHUT))
    assert not game.said, game.said
    game.step()
    game.left_alone(standing(game.as_put, SHUT))
    print("ok: at the first tick a shut door's other poses stop answering, its frame and the battery as before; "
          "nothing is touched again while the leaf stands")

    opening = game.turns(DOOR_OPEN)
    assert [pose for pose, _ in opening] == [1, 2, 3, 4], opening
    gaps = [later - earlier for (_, earlier), (_, later) in zip(opening, opening[1:])]
    assert all(STEP_MS <= gap < STEP_MS + mission.TICK_MS for gap in gaps), gaps
    print(f"ok: told to open, the leaf takes a pose every {STEP_MS} ms with the three parts of a switch, one pose "
          "answering at every tick")

    game.stands(1, man(30))
    assert [pose for pose, _ in game.turns(DOOR_SHUT)] == [3]
    world = game.serialize()                              # the shutting waits in it
    game.stands(1, man(30), alive=False)
    assert [pose for pose, _ in game.turns()] == [2, 1, 0]
    print("ok: a living man in a middle slice holds a shutting leaf at the pose before it, and it shuts when he has "
          "fallen")

    game.load(world)
    game.stands(1, man(30), alive=True)
    game.step()
    game.switched(standing(game.as_put, 3))
    game.stands(1, (3.0, 0.0, 3.0))
    assert [pose for pose, _ in game.turns()] == [2, 1, 0]
    print("ok: a world of before the leaf shut, loaded, has it where it was, with the three parts; then it goes on")

    game.stands(1, man(55))
    assert [pose for pose, _ in game.turns(DOOR_OPEN)] == [1]
    game.stands(1, (3.0, 0.0, 3.0))
    assert [pose for pose, _ in game.turns()] == [2, 3, 4]
    print("ok: a man in a middle slice holds an opening leaf at the pose before it, and it goes on when he has left")

    double = Game(exe, TWO_LEAVES)
    double.step()
    double.switched(standing(double.as_put, SHUT))
    double.stands(1, man(55, second=True))
    assert [pose for pose, _ in double.turns(DOOR_OPEN)] == [1]
    double.stands(1, (3.0, 0.0, 3.0))
    assert [pose for pose, _ in double.turns()] == [2, 3, 4]
    print("ok: the two leaves of a double door switch together, and a man in the way of either holds both")

    one = Game(exe, TWO_LEAVES)
    one.step()
    one.stands(1, (0.56, 0.0, 0.36))                      # before the first leaf, which is to stay shut
    one.step(OPEN_SECOND)
    for _ in range(2 * POSES * STEP_MS // mission.TICK_MS):
        one.step()
    assert one.groups() == standing_by_leaf(one.as_put, (SHUT, OPEN)), one.groups()
    print("ok: told to open by its second leaf alone, a double door's first leaf stays shut before a man")

    plain = Game(exe, NO_DOOR)
    plain.step()
    plain.left_alone(plain.as_put)
    print("ok: a mission without doors touches no body")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    main(bytes(built))
