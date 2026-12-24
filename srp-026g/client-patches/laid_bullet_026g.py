"""A bullet and what its tick (0x32C180) asks of a match, laid out in the memory of a Unicorn: for the checks of what our
patches do on a bullet's way, which tick it whole.

    laid = Laid(emu, at)                    SIZE bytes from `at` are its own; the caller maps them
    laid.shot((0, 0, 0), (700, 0, 0))       the bullet is `laid.bullet` then
    laid.way = [laid.met(thing, point)]     what its looks meet, one after the other
    laid.tick(50, stack)

Its gun, round and materials are plain: it flies straight, keeps its damage on its way, and glances off nothing. What it
would have shown is nothing here; who was hit, and how, is in `hits`."""
import struct
from dataclasses import dataclass

from unicorn import UC_HOOK_CODE, UcError
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

TICK, BULLET_VTABLE, BOUNDS = 0x32C180, 0xA19160, 0x728F0
SIZE = 0x22000
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_EBP: 0x0E0E0E0E, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0D0D0D0D}
#: which the game's lists of marks are given up by
ATEXIT = 0x421D91
#: what shows something of a bullet, a decal, a sound, sparks and its trail: the bytes of arguments each takes off
DECAL, SOUND, SPARKS, TRAIL = 0x321FA0, 0x3222F0, 0x3223E0, 0x3225D0
SHOWS = {DECAL: 0x20, SOUND: 0xC, SPARKS: 0x14, TRAIL: 0x14}
#: the materials that are always there: a bullet's, and one without armour
ROUND, SOFT = 7, 1


@dataclass(frozen=True)
class Hit:
    """What somebody is told of a hit."""
    receiver: int
    time: int
    shooter: int
    damage: float
    pierce: float
    weapon_item: int
    #: the ray's own record: the point, how far along, the normal, the object, its part, whether of a child
    ray: tuple


class Laid:
    def __init__(self, emu, at, physics=None, handles=()):
        """`physics`: the caller's own physics world, whose ray test and bounds the bullet then asks. `handles`: which of
        `SHOWS` the caller answers itself."""
        self.emu, self.at = emu, at
        self.manager, self.own_physics, self.ammo, self.gun = at + 0x1000, at + 0x1100, at + 0x1200, at + 0x1400
        self.player, self.bullet, self.pair, self.engine = at + 0x2000, at + 0x2800, at + 0x2900, at + 0x2A00
        self.things, self.materials, self.table = at + 0x3000, at + 0x8000, at + 0x10000
        self.way, self.hits, self.asked, self.shots = [], [], [], 0
        world, thing, owner = at + 0x800, at + 0x880, at + 0x900
        for where, code in ((0x00, "c22000"),                       # ray test
                            (0x10, "0fb74110c20800"),               # a part's material: a thing's +10h
                            (0x20, "8b4104c3"), (0x30, "8b4108c3"), (0x40, "31c0c3"),   # an owner's receiver, player, battery
                            (0x50, "c22800")):                      # a receiver's hit
            emu.mem_write(at + where, bytes.fromhex(code))
        self.word(world + 0x48, at)
        self.word(world + 0x64, BOUNDS)
        self.word(thing + 0x10, at + 0x10)
        for slot, code in ((0, 0x20), (8, 0x30), (0x10, 0x40), (0x24, 0x50)):
            self.word(owner + slot, at + code)
        self.thing_vtable, self.owner_vtable = thing, owner
        self.word(self.own_physics, world)
        self.floats(self.own_physics + 0x48, *[-1e4] * 3, *[1e4] * 3)
        self.word(self.manager + 0x90, self.engine)
        self.word(self.manager + 0x94, self.table)
        self.word(self.manager + 0x98, physics or self.own_physics)
        self.round(self.ammo)
        self.weapon(self.gun)
        self.word(self.table + 0x10308, self.material(SOFT))
        self.short(self.table + 0x1030C, SOFT)
        self.material(ROUND)
        for hook, code in ((at, self._ray), (at + 0x50, self._hit)):
            emu.hook_add(UC_HOOK_CODE, code, begin=hook, end=hook)
        emu.mem_write(ATEXIT, b"\xC3")
        for function in SHOWS.keys() - set(handles):
            emu.mem_write(function, b"\xC2" + struct.pack("<H", SHOWS[function]))

    # -- memory
    def word(self, at, value=None):
        if value is None:
            return struct.unpack("<I", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def short(self, at, value):
        self.emu.mem_write(at, struct.pack("<H", value))

    def floats(self, at, *values):
        self.emu.mem_write(at, struct.pack(f"<{len(values)}f", *values))

    def vector(self, at, count=3):
        return struct.unpack(f"<{count}f", self.emu.mem_read(at, 4 * count))

    # -- the match
    def round(self, at, reach=5000.0, mass=0.01):
        """ammo_data: how far it flies, and a damage of the gun's own."""
        self.emu.mem_write(at, bytes(0x50))
        self.floats(at, reach)
        self.floats(at + 8, 1.0)
        self.floats(at + 0x14, mass)
        self.floats(at + 0x20, 1.0, 1000.0)
        self.short(at + 0x44, 1)
        self.short(at + 0x46, ROUND)

    def weapon(self, at, damage=1000.0, least=1.0):
        """A gun's damage, and what share of it is left at the least."""
        self.floats(at + 0x51C, damage, 1.0)
        self.floats(at + 0x534, least)

    def material(self, id, armour=0.0):
        at = self.materials + 0x80 * id
        self.emu.mem_write(at, bytes(0x80))
        self.word(at, self.at + 0x70)                              # its name: none
        self.floats(at + 0x4C, armour)
        self.emu.mem_write(at + 0x64, struct.pack("<2H", id, 0xFFFF))
        self.word(self.table + 0x108 + 4 * id, at)
        self.word(self.table + 0x308 + 4 * (ROUND * 128 + id), self.pair)
        return at

    def owner(self, receiver=True, player=0):
        """Whose a thing is: whom hits on it are told to, and the player that is, if one."""
        at = self._thing(self.owner_vtable)
        self.word(at + 4, at if receiver else 0)
        self.word(at + 8, player)
        return at

    def thing(self, material=SOFT, owner=0):
        """What a ray meets."""
        at = self._thing(self.thing_vtable)
        self.word(at + 0xC, owner)
        self.short(at + 0x10, material)
        return at

    def _thing(self, vtable):
        at, self.things = self.things, self.things + 0x40
        assert at < self.materials
        self.emu.mem_write(at, bytes(0x40))
        self.word(at, vtable)
        return at

    # -- the bullet
    def shot(self, start, velocity, born=0, damage=0.5, pierce=1.0, gun=None, ammo=None, shooter=None, at=None):
        """`shooter`: a player, by its address."""
        at = at or self.bullet
        self.shots += 1
        self.emu.mem_write(at, bytes(0x8C))
        for where, value in ((0, BULLET_VTABLE), (4, 1000 + self.shots), (8, (shooter or self.player) + 0x110), (0xC, (gun or self.gun) + 0x10),
                             (0x40, ammo or self.ammo), (0x44, self.manager), (0x48, self.materials + 0x80 * ROUND), (0x5C, born)):
            self.word(at + where, value)
        for where, value in ((0x10, start), (0x1C, velocity), (0x28, start), (0x34, velocity)):
            self.floats(at + where, *value)
        self.floats(at + 0x70, damage, pierce, 1.0, 0.0)
        self.emu.mem_write(at + 0x8A, b"\xFF\xFF")
        return at

    def met(self, thing, point, normal=(0.0, 0.0, 0.0), part=0, share=0.5, child=0):
        return struct.pack("<3f f 3f 2I 4B", *point, share, *normal, thing, part, child, 0, 0, 0)

    def tick(self, now, stack, bullet=None, count=40_000_000):
        """Ticks it to `now`, on a stack that ends at `stack`; whether it flies on."""
        emu, bullet, done = self.emu, bullet or self.bullet, self.at + 0x60
        self.hits, self.asked = [], []
        emu.mem_write(stack, struct.pack("<2I", done, bullet))
        for register, value in {**KEPT, UC_X86_REG_EAX: now, UC_X86_REG_ECX: 0x0C0C0C0C, UC_X86_REG_ESP: stack}.items():
            emu.reg_write(register, value)
        try:
            emu.emu_start(TICK, done, count=count)
        except UcError as error:
            raise RuntimeError(f"a tick that faults at {emu.reg_read(UC_X86_REG_EIP):#x}: {error}") from error
        assert emu.reg_read(UC_X86_REG_EIP) == done, f"a tick that stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
        assert emu.reg_read(UC_X86_REG_ESP) == stack + 8 and all(emu.reg_read(r) == v for r, v in KEPT.items()), "a tick that keeps nothing"
        return self.vector(bullet + 0x34) != (0.0, 0.0, 0.0)

    def damage(self, bullet=None):
        """Its damage, and how it pierces."""
        return self.vector((bullet or self.bullet) + 0x70, 2)

    def turns(self, bullet=None):
        """How many of its stretches are behind it."""
        return self.word((bullet or self.bullet) + 0x84)

    # -- what it calls
    def _told(self, n):
        return self.word(self.emu.reg_read(UC_X86_REG_ESP) + 4 * n)

    def _ray(self, *_):
        result, start, direction, length = self._told(1), self._told(2), self._told(3), self.vector(self.emu.reg_read(UC_X86_REG_ESP) + 16, 1)[0]
        self.asked.append((self.vector(start), self.vector(direction), length))
        self.emu.mem_write(result, self.way.pop(0) if self.way else bytes(0x28))
        self.emu.reg_write(UC_X86_REG_EAX, result)

    def _hit(self, *_):
        damage, pierce = self.vector(self.emu.reg_read(UC_X86_REG_ESP) + 20, 2)
        ray = struct.unpack("<3f f 3f 2I B", self.emu.mem_read(self._told(8), 0x25))
        self.hits.append(Hit(self.emu.reg_read(UC_X86_REG_ECX), self._told(1), self._told(2), damage, pierce, self._told(10), ray))
