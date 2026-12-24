"""The game's bullets over `physics_rig_026g.py`'s world, by the exe's own code in Unicorn.

`bullet_manager` is made by its constructor; a shot is `emit_bullet`, a tick `bullet_manager::tick` (the
flight, the ray at the world, the pierce or the ricochet, the fall-off, the end of a bullet), a world's
bullets are its `serialize` and `deserialize`. Made up as data: one shooter, his gun and its round, and the
materials. The manager has no engine (the renderer's and the sounds' side, which a hit then skips) but while
a world is loaded, when a bullet asks it for its shooter.

The fields: `fields_026g.tsv`, `../docs/notes/bullet_flight.md`; the numbers are a rifle's.
"""
import struct
from dataclasses import dataclass

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX

from physics_rig_026g import Stream

MANAGER_CTOR, MANAGER_TICK, MANAGER_SERIALIZE, MANAGER_DESERIALIZE = 0x3219A0, 0x321D10, 0x321B90, 0x321C50
EMIT_BULLET = 0x322830
COMPLETE_OBJECT = 0x42A390               # dynamic_cast<void *> of a bullet let go: itself; its frame wants a thread's block
TASK_TYPE = 0x10DDE0                     # the tasks' type the manager's constructor asks for: used from 256 bullets on

BULLETS, POOL = 192, 0x40000             # the pool's slots (+0A0h), and more room than it takes
BULLET_SAVED, MANAGER_SAVED = 69, 16     # what a bullet writes at most, and the manager before them
WEAPON_VTABLE = 0xA04174                 # survarium::weapon: the build looks for it before it takes a bullet's record
AMMO_SLOT = 8                            # the kit's slot of the round


@dataclass(frozen=True)
class Material:
    """What a bullet asks of a surface."""
    armor: float
    ricochets: float = 1.0               # k_ricochet and k_ricochet_chance


@dataclass(frozen=True)
class Record:
    """What is read here of a bullet in a world."""
    id: int
    segment: int                         # its changes of course: pierces and ricochets
    ricochets: int
    struck: int                          # the number of the material it last met


class Bullets:
    """The bullet manager, a shooter with one gun, and the materials by the numbers the bodies carry."""

    def __init__(self, world, materials):
        process = self.process = world.process
        self._stub_calls()
        self.at = process.new(0xC0)
        self._make_shooter()
        self.engine = process.new(0x10)
        engine_table = process.new(0x40)
        process.put_words(self.engine, engine_table)
        process.put_words(engine_table + 0x24, self.get_player)
        process.call(MANAGER_CTOR, self._materials(materials), world.at, 0, process.new(POOL), eax=self.at)
        self.stream = Stream(process, MANAGER_SAVED + BULLETS * BULLET_SAVED)

    def _stub_calls(self):
        """The two virtual calls a bullet makes of what is made up here, and two calls of the process."""
        process = self.process
        code = process.new(0x20)
        self.get_player, self.receiver_player = code, code + 0x10
        process.put(self.get_player, b"\xC2\x04\x00")                    # ret 4
        process.put(self.receiver_player, b"\xC3")                       # ret
        process.emu.hook_add(UC_HOOK_CODE, self._answer_shooter, begin=self.get_player, end=self.receiver_player)
        process.put(TASK_TYPE, b"\x31\xC0\xC3")
        process.put(COMPLETE_OBJECT, b"\x8B\x44\x24\x04\xC3")            # mov eax,[esp+4] / ret

    def _answer_shooter(self, emu, address, size, _):
        emu.reg_write(UC_X86_REG_EAX, self.player)

    def _make_shooter(self):
        """A player with an inventory that holds one gun and one round, and the gun's and the round's numbers."""
        process = self.process
        player, inventory, gun, round_ = (process.new(size) for size in (0x800, 0x200, 0x700, 0x400))
        for at, size in ((player, 0x800), (inventory, 0x200), (gun, 0x700), (round_, 0x400)):
            process.put(at, bytes(size))
        self.player, self.gun, self.ammo = player, gun, round_ + 0x268
        self.owner, self.receiver = player + 0x110, player + 0x118       # what a bullet keeps of its shooter
        receiver_table, ammo_slots = process.new(0x40), process.new(4)
        process.put_words(player + 0x10C, inventory)
        process.put_words(self.receiver, receiver_table)
        process.put_words(receiver_table + 8, self.receiver_player)
        process.put_words(gun, WEAPON_VTABLE)
        process.put_words(gun + 8, player)
        process.put_words(gun + 0x260, inventory)
        gun_slot = 7
        process.put(gun + 0x264, bytes([gun_slot]))
        process.put_words(inventory + 0x10C + 4 * gun_slot, gun + 0x10)
        process.put_words(inventory + 0x10C + 4 * AMMO_SLOT, round_)
        process.put_words(ammo_slots, AMMO_SLOT)
        process.put_words(gun + 0x5AC, ammo_slots)
        process.put(gun + 0x5B0, b"\x01")                                # one slot of rounds
        process.put_words(round_ + 0xD0, 1)                              # its count: never let go here
        process.put_floats(gun + 0x51C, 0.5, 0.4)                        # bullet_damage, bullet_pierce
        process.put_floats(gun + 0x52C, 20.0, 100.0, 0.6)                # where the damage is most and least; the least
        process.put_floats(self.ammo, 1000.0, 1.0, 1.0)                  # distance, -, k_damage
        process.put_floats(self.ammo + 0x18, 1.0, 1.0, 1.0, 1.0, 1.0)    # the k of both distances, the least, arp; the air
        process.put_floats(self.ammo + 0x2C, 0.5, 0.05, 0.05, 0.7)       # ricochet: angle; two dispersions; its chance
        process.put(self.ammo + 0x44, struct.pack("<HH", 1, 0xFFFF))     # one pellet, no material of its own

    def _materials(self, materials):
        """The material manager: `materials` by number from 1; for any other number the first of them."""
        process = self.process
        manager = process.new(0x10400)
        process.put(manager, bytes(0x10400))
        made = []
        for number, material in enumerate(materials, 1):
            at = process.new(0x80)
            process.put(at, bytes(0x80))
            process.put_floats(at + 0x4C, material.armor, 1.0, material.ricochets, 1.0, 0.5, material.ricochets)
            process.put_words(at + 0x64, number)
            process.put_words(manager + 0x108 + 4 * number, at)
            made.append(at)
        process.put_words(manager + 0x10308, made[0])
        return manager

    def shoot(self, start, velocity, ms):
        """A shot at the time `ms` (it first moves at the next grid tick)."""
        process = self.process
        point, speed = process.new(0x10), process.new(0x10)
        process.put_floats(point, *start)
        process.put_floats(speed, *velocity)
        process.call(EMIT_BULLET, self.at, point, speed, self.ammo, ms, self.owner, self.receiver, 0, edi=self.gun)
        process.free(point)
        process.free(speed)

    def tick(self, ms):
        """The world's step that ends at `ms`, on the 50 ms grid."""
        self.process.call(MANAGER_TICK, 0, ms, 1, ecx=self.at)

    @property
    def flying(self):
        first, last = (self.process.word(self.at + offset) for offset in (8, 0xC))
        return (last - first) // 4

    @staticmethod
    def records(saved):
        """The bullets of a world. The quiet byte that ends a record is the build's alone (`bullet.save_quiet`)."""
        count = struct.unpack_from("<I", saved, MANAGER_SAVED - 4)[0]
        out = []
        for i in range(count):
            at = MANAGER_SAVED + i * ((len(saved) - MANAGER_SAVED) // count)
            ricochets, segment = saved[at + 56], saved[at + 57]
            out.append(Record(struct.unpack_from("<I", saved, at)[0], segment, ricochets, saved[at + 67]))
        return out

    def saved(self):
        self.process.call(MANAGER_SERIALIZE, self.stream.writer(), edi=self.at)
        return self.stream.written()

    def load(self, saved):
        self.process.put_words(self.at + 0x90, self.engine)
        self.process.call(MANAGER_DESERIALIZE, self.stream.reader(saved), eax=self.at)
        self.process.put_words(self.at + 0x90, 0)
