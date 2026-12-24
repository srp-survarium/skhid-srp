"""The game's things that come into a running match and leave it, over `physics_rig_026g.py`'s world, by the exe's
own code in Unicorn: a thrown grenade, the battery that is let fall and taken up, a laid trap.

Each is put into the world, followed in every tick, taken out, and carried in a saved world by its own class's
functions. The body of the first two is the exe's `bt_dynamic_rigid_body`, moved by the world's tick.

- `Grenade`: a `grenade_core` made by its constructor, its body by its `load`, thrown by `throw_grenade`. Made up
  as data: the item set it asks for its thrower, the game world it asks for the physics, and the one number its
  config gives. Its fuse is not lit: a scene says when it is gone.
- `Battery`: a `victory_item_core` lying in the world with no user and in no container. Its constructor reads a
  whole config; here its body is made as the constructor makes it (0x30030A..0x300485), with the game data's
  size, and the fields it reads of the game world are made up.
- `Trap`: a `booby_trap_core` with the body that bullets hit, made as its config's load makes it (0x339200) with
  the game data's size and groups. Made up as data: its set's numbers, its owner, and no sensor for feet and no
  shape for Use, which no sweep and no bullet's ray meets.

What is read here of them: `../docs/notes/grenade_ccd.md`, `using_the_world.md`, `bear_traps.md`,
`trap-stock-hit.md`, `tools/re-kit/v026g/abi.tsv`.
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

# booby_trap_core's, as its constructor sets them (0x3044A4..0x3044DD).
TRAP_VTABLES = {0x00: 0xA141A4, 0x10: 0xA141EC, 0x14: 0xA14238, 0x34: 0xA14244, 0x38: 0xA14290, 0x74: 0xA14298}
TRAP_INSERT, TRAP_REMOVE, TRAP_TICK = 0x304E80, 0x304F00, 0x304DB0
TRAP_SERIALIZE, TRAP_DESERIALIZE = 0x3052E0, 0x3053C0
CREATE_STATIC_BODY = 0x356D60

TICK_LIST = 0x188A0                      # game_world_core: the list that a battery's and a trap's tick joins


class Thing:
    """What they have in common: an object of zeroed memory, and the stream its worlds go through."""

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

    def _shapes(self):
        """A list of shapes that follow a thing (vtable +20h), with one in it that does nothing."""
        process = self.process
        shapes, shape, table, follow = (self._zeroed(size) for size in (4, 4, 0x24, 4))
        process.put_words(shapes, shape)
        process.put_words(shape, table)
        process.put_words(table + 0x20, follow)
        process.put(follow, b"\xC2\x04\x00")             # ret 4
        return shapes

    def after_steps(self):
        """What the walkers' own steps bring with them, before the thing's tick: here nothing."""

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

    def __init__(self, world):
        super().__init__(world)
        process = self.process
        for place, table in BATTERY_VTABLES.items():
            process.put_words(self.at + place, table)
        process.put_words(self.at + self.CORE, self._zeroed(0x10) - TICK_LIST)
        process.put_words(self.at + self.USE_SHAPES, self._shapes())
        process.put_words(self.at + self.PHYSICS, world.at)
        process.put_words(self.at + self.BODY, self._body())
        self.starts_later = False                            # let fall by a man who lives, in this tick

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


class Trap(Thing):
    """A laid trap: the cylinder of 0.25 m that a bullet hits, 0.2 m high. A hit of the set's kind disarms it: it
    leaves the physics at once, in the bullet's own flight, and the world `GONE_AFTER` ms later."""

    SIZE = 0x280
    SAVED = 1 + 4 + 0x40 + 2 * 4 + 1                     # its state, its start, its place, two times, no users
    SAVED_PLACE = 1 + 4
    BODY, PHYSICS_NOW, GROUPS, SENSOR_SHAPES, USE_SHAPES, SERIALIZABLE = 0x4, 0x8, 0xC, 0x24, 0x6C, 0x74
    SET, STATE, CORE, TICK_LISTED, PHYSICS, ACTS_AT = 0x194, 0x198, 0x19C, 0x238, 0x23C, 0x260
    GROUP, MASK = 0x808, 0x10
    HALF = (0.25, 0.1, 0.25)
    GONE_AFTER = 500                                     # after a disarming; the game data's is 8 s
    DISARMED_BY = 0                                      # the kind of damage of `bullet_rig_026g.py`'s round

    def __init__(self, world):
        super().__init__(world)
        process, self.owner = self.process, self._zeroed(0x330)
        trap_set = self._zeroed(0x29C)
        process.put_words(trap_set + 0x290, self.GONE_AFTER, 0, self.DISARMED_BY)
        for place, table in TRAP_VTABLES.items():
            process.put_words(self.at + place, table)
        process.put_words(self.at + self.BODY, self._body())
        process.put(self.at + self.GROUPS, struct.pack("<HH", self.GROUP, self.MASK))
        process.put_words(self.at + self.SENSOR_SHAPES, self._shapes())
        process.put_words(self.at + self.USE_SHAPES, self._shapes())
        process.put_words(self.at + self.SET, trap_set)
        process.put_words(self.at + self.CORE, self._zeroed(0x10) - TICK_LIST)
        process.put(self.at + self.TICK_LISTED, b"\xFF")
        process.put_words(self.at + self.PHYSICS, world.at)
        process.put_words(self.at + self.ACTS_AT, 0xFFFFFFFF)            # no foot in it

    def _body(self):
        """The hit body, a static one."""
        process = self.process
        half, scale, description = process.new(0x10), process.new(0x10), self._zeroed(0x50)
        process.put_floats(half, *self.HALF)
        process.put_floats(scale, 1.0, 1.0, 1.0)
        shape = process.call(CREATE_PRIMITIVE_SHAPE, scale, 0, edx=2, ecx=half)
        process.put(description, struct.pack("<f I 6f B3x 10f", 0, shape, 0, 0, 0.5, 0, 0.8, 1.0, 0,
                                             0.005, 0.01, 0.01, 0.01, *[1.0] * 6))
        return process.call(CREATE_STATIC_BODY, eax=description)

    @property
    def inside(self):
        return self.process.word(self.at + self.PHYSICS_NOW) != 0

    @property
    def laid(self):
        """Laid, or disarmed and not yet gone."""
        return self.process.word(self.at + self.STATE) != 0

    def put(self, start):
        """Laid there."""
        self.process.put(self.matrix, placed(start))
        self.process.call(TRAP_INSERT, self.matrix, eax=self.at, edi=self.owner)

    def take(self):
        """Gone, as when its owner lays it anew."""
        self.process.call(TRAP_REMOVE, esi=self.at)

    def tick(self, dt, ms):
        if self.laid:
            self.process.call(TRAP_TICK, dt, ms, 1, ecx=self.at)

    def saved(self):
        self.process.call(TRAP_SERIALIZE, self.stream.writer(), 0, ecx=self.at + self.SERIALIZABLE)
        return self.stream.written()

    def load(self, saved):
        self.process.call(TRAP_DESERIALIZE, self.stream.reader(saved), 0, 0, ecx=self.at + self.SERIALIZABLE)
