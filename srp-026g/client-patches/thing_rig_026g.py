"""The game's moving things over `physics_rig_026g.py`'s world, by the exe's own code in Unicorn: a thrown
grenade, and the battery that is let fall and taken up.

Each is put into the world, followed in every tick, taken out, and carried in a saved world by its own class's
functions; its body is the exe's `bt_dynamic_rigid_body`, moved by the world's tick.

- `Grenade`: a `grenade_core` made by its constructor, its body by its `load`, thrown by `throw_grenade`. Made up
  as data: the item set it asks for its thrower, the game world it asks for the physics, and the one number its
  config gives. Its fuse is not lit: a scene says when it is gone.
- `Battery`: a `victory_item_core` lying in the world with no user and in no container. Its constructor reads a
  whole config; here its body is made as the constructor makes it (0x30030A..0x300485), with the game data's
  size, and the fields it reads of the game world are made up.

What is read here of them: `../docs/notes/grenade_ccd.md`, `using_the_world.md`, `tools/re-kit/v026g/abi.tsv`.
"""
import struct

from physics_rig_026g import CREATE_PRIMITIVE_SHAPE, NOTHING, Stream, placed

GRENADE_CTOR, GRENADE_LOAD, GRENADE_THROW, GRENADE_REMOVE = 0x303640, 0x303890, 0x303C10, 0x303D50
GRENADE_TICK, GRENADE_SERIALIZE, GRENADE_DESERIALIZE = 0x303A60, 0x303DA0, 0x303F80
CONFIG_CHILD = 0xF6B10                   # a config value's child by its key
WORLD_PHYSICS = 0x18FA4                  # game_world_core: its bullet_physics_world

# victory_item_core's vtables by their place in it (its destructor, 0x3004CE..0x3004F1): the thing itself, what
# is used, what a bullet asks for the thing it struck.
BATTERY_VTABLES = {0x00: 0xA13DBC, 0x14: 0xA13E8C, 0x18: 0xA13ED8, 0x54: 0xA13EE0, 0x58: 0xA13EEC, 0x60: 0xA13F2C}
BATTERY_INSERT, BATTERY_START, BATTERY_DEACTIVATE_PHYSICS, BATTERY_TICK = 0x300900, 0x300DC0, 0x300690, 0x301140
BATTERY_SERIALIZE, BATTERY_DESERIALIZE = 0x301470, 0x301660
CREATE_DYNAMIC_BODY = 0x357100


class Thing:
    """What the two have in common: an object of zeroed memory, and the stream its worlds go through."""

    def __init__(self, world):
        self.process = world.process
        self.at = self._zeroed(self.SIZE)
        self.stream = Stream(self.process, self.SAVED)
        self.matrix = self.process.new(0x40)
        world.things.append(self)

    def _zeroed(self, size):
        at = self.process.new(size)
        self.process.put(at, bytes(size))
        return at

    @property
    def bullet(self):
        """Its btRigidBody."""
        return self.process.word(self.process.word(self.at + self.BODY) + 0x14)

    @classmethod
    def place_of(cls, saved):
        """Where a saved world has it."""
        return struct.unpack_from("<3f", saved, cls.SAVED_PLACE + 0x30)


class Grenade(Thing):
    """A thrown grenade: a capsule of 0.3 kg, 0.1 m across."""

    SIZE = 0x400
    SAVED = 1 + 0x40 + 2 * 0xC           # its flags, its place, its velocity and its spin
    SAVED_PLACE = 1
    ITEM_SET, SERIALIZABLE, IN_PHYSICS, GAME_WORLD, BODY = 0xC, 0x10, 0x148, 0x188, 0x18C

    def __init__(self, world):
        super().__init__(world)
        process = self.process
        process.call(GRENADE_CTOR, edi=self.at)
        number = self._zeroed(0x10)                      # what its config answers to any key: material 0
        process.put(CONFIG_CHILD, b"\xB8" + number.to_bytes(4, "little") + b"\xC3")     # mov eax, number / ret
        process.call(GRENADE_LOAD, number, ecx=self.at)
        physics = process.new(4)
        process.put_words(physics, world.at)
        process.put_words(self.at + self.GAME_WORLD, physics - WORLD_PHYSICS)
        process.put_words(self.at + self.ITEM_SET, self._item_set())
        self.speed = process.new(0x10)

    def _item_set(self):
        """What a grenade asks its thrower's place of (`[[set+250h]+174h]`, its vtable's +0Ch), and nobody there."""
        process = self.process
        item_set, inventory, owner, owner_table = (self._zeroed(size) for size in (0x260, 0x180, 0x10, 0x10))
        process.put_words(item_set + 0x250, inventory)
        process.put_words(inventory + 0x174, owner)
        process.put_words(owner, owner_table)
        process.put_words(owner_table + 0xC, NOTHING)
        return item_set

    @property
    def inside(self):
        return self.process.word(self.at + self.IN_PHYSICS) != 0

    def put(self, start, velocity):
        """Thrown from there."""
        self.process.put(self.matrix, placed(start))
        self.process.put_floats(self.speed, *velocity)
        self.process.call(GRENADE_THROW, self.matrix, self.speed, ecx=self.at)

    def take(self):
        """Gone, as when it goes off."""
        self.process.call(GRENADE_REMOVE, ecx=self.at)

    def after_steps(self):
        """Nothing of it waits for the walkers' steps."""

    def tick(self, dt, ms):
        if self.inside:
            self.process.call(GRENADE_TICK, dt, ms, 1, ecx=self.at)

    def saved(self):
        self.process.call(GRENADE_SERIALIZE, self.stream.writer(), 0, ecx=self.at + self.SERIALIZABLE)
        return self.stream.written()

    def load(self, saved):
        self.process.call(GRENADE_DESERIALIZE, self.stream.reader(saved), 0, 0, ecx=self.at + self.SERIALIZABLE)


class Battery(Thing):
    """The battery, lying in the world or carried: a box of 10 kg. A carried one has no body in the physics (its
    `deactivate_physics`), and a saved world has nothing of it here."""

    SIZE = 0x300
    SAVED = 4 + 2 + 2 * 0x40 + 2 * 0xC + 2 * 4 + 1       # who spotted it, no user, no container; its last safe
                                                         # place, its place, velocity, spin, its sleep, no users
    SAVED_PLACE = 4 + 2 + 0x40
    CORE, USE_SHAPES, PHYSICS, BODY, IN_PHYSICS = 0x4, 0x4C, 0x1B0, 0x2A8, 0x2C8
    HALF = (0.30, 0.12, 0.16)                            # the game data's, of which its body has nine tenths
    TICK_LIST = 0x188A0                                  # game_world_core: the list its tick joins

    def __init__(self, world):
        super().__init__(world)
        process = self.process
        for place, table in BATTERY_VTABLES.items():
            process.put_words(self.at + place, table)
        process.put_words(self.at + self.CORE, self._zeroed(0x10) - self.TICK_LIST)
        process.put_words(self.at + self.USE_SHAPES, self._use_shapes())
        process.put_words(self.at + self.PHYSICS, world.at)
        process.put_words(self.at + self.BODY, self._body())
        self.starts_later = False                            # let fall by a man who lives, in this tick

    def _use_shapes(self):
        """The shapes its use is tested by, which follow it (vtable +20h): one that does nothing."""
        process = self.process
        shapes, shape, table, follow = (self._zeroed(size) for size in (4, 4, 0x24, 4))
        process.put_words(shapes, shape)
        process.put_words(shape, table)
        process.put_words(table + 0x20, follow)
        process.put(follow, b"\xC2\x04\x00")             # ret 4
        return shapes

    def _body(self):
        """Its constructor's own: 10 kg, friction 1, no bounce, asleep under 2 m/s and 4 rad/s."""
        process = self.process
        half, scale, description = process.new(0x10), process.new(0x10), self._zeroed(0x50)
        process.put_floats(half, *(0.9 * h for h in self.HALF))
        process.put_floats(scale, 1.0, 1.0, 1.0)
        shape = process.call(CREATE_PRIMITIVE_SHAPE, scale, 0, edx=1, ecx=half)
        process.put(description, struct.pack("<8f B3x 10f", 10.0, 0, 0, 0, 1.0, 0, 2.0, 4.0, 0,
                                             0.005, 0.01, 0.01, 0.01, *[1.0] * 6))
        body = process.call(CREATE_DYNAMIC_BODY, description, shape)
        process.put_floats(process.word(body + 0x14) + 0x100, 0.01, 0.01)    # the swept sphere, and from what motion on
        return body

    @property
    def inside(self):
        return self.process.bytes(self.at + self.IN_PHYSICS, 1) != b"\0"

    def put(self, start, carrier_lives):
        """Let fall from there, as `victory_item_core::drop` 0x300E50 does it: into the world, then started, which
        wakes the body. Of a carrier who lives the start waits for his own step's end (`base_player`'s call that
        is put off, 0x2D9570, run by `assign_physics_transform`), of a dead one it does not."""
        self.process.put(self.matrix, placed(start))
        self.process.call(BATTERY_INSERT, self.matrix, ecx=self.at)
        self.starts_later = carrier_lives
        if not carrier_lives:
            self._start()

    def _start(self):
        self.process.call(BATTERY_START, ecx=self.at)

    def after_steps(self):
        """What the walkers' own steps bring with them, before the battery's tick."""
        if self.starts_later:
            self._start()
            self.starts_later = False

    def take(self):
        """Taken up."""
        self.process.call(BATTERY_DEACTIVATE_PHYSICS, ecx=self.at)

    def tick(self, dt, ms):
        if self.inside:
            self.process.call(BATTERY_TICK, dt, ms, 1, ecx=self.at)

    def saved(self):
        if not self.inside:
            return None
        self.process.call(BATTERY_SERIALIZE, self.stream.writer(), 0, ecx=self.at)
        return self.stream.written()

    def load(self, saved):
        if saved is None:
            if self.inside:
                self.take()
            return
        self.process.call(BATTERY_DESERIALIZE, self.stream.reader(saved), 0, 0, ecx=self.at)
