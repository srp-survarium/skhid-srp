"""A physics world of the game, made and ticked by the exe's own code in Unicorn.

Nothing of the collision or of the movement is stood in for: `bullet_physics_world` is made by its
constructor and `initialize` (its Bullet world, its broadphase, its solver), a box is a body made and put in
by `static_collision::insert` and taken out by the world's `remove`, a walker is a
`bullet_character_controller` made by its constructor and put in by its `insert`, and a tick is
`bullet_physics_world::tick`: every walker's `updateAction`, every sweep through the broadphase's trees, the
enemies' reset and the broadphase's upkeep. Ours are only what the process around it gives: the allocator (a
heap whose addresses a seed scatters, as no two games have the same), the variables startup.cfg sets, the
thread's number and `atexit`.

What each function is, and the layouts read here: `../docs/notes/collision_world.md`, `exactness_rig.md`,
`body_trace.md`; the calling conventions: `tools/re-kit/v026g/abi.tsv`.

Lengths are metres and positions are the map's (z as the game's logic has it; Bullet's is turned over).
"""
import gc
import random
import struct
from dataclasses import dataclass
from itertools import product

from unicorn import (UC_ARCH_X86, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED, UC_MODE_32, UC_PROT_ALL, Uc, UcError)
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_FPCW,
                               UC_X86_REG_MXCSR)

import patch_026g as base

# The functions run, by the re-kit's names.
WORLD_CTOR, WORLD_INITIALIZE, WORLD_TICK = 0x74950, 0x74B20, 0x75550
WORLD_ADD, WORLD_REMOVE, WORLD_UPDATE_BOX = 0x758B0, 0x75A60, 0x750F0
SET_BOX = 0x94C00                       # btAxisSweep3's: a handle's box moved, its pairs with it
CREATE_PRIMITIVE_SHAPE, CREATE_MESH_SHAPE, WRAP_SHAPE = 0x7A390, 0x7A6E0, 0x7A000
COLLISION_INSERT = 0x2F8850
CONTROLLER_CTOR, CONTROLLER_INITIALIZE, CONTROLLER_INSERT, CONTROLLER_REMOVE = 0x7B150, 0x7F310, 0x7F4A0, 0x7F520
CONTROLLER_SERIALIZE, CONTROLLER_DESERIALIZE = 0x7F7F0, 0x7FB10
CONTROLLER_GET_TRANSFORM, CONTROLLER_SET_TRANSFORM = 0x7F5C0, 0x7F6D0
FROM_BULLET, FROM_VOSTOK = 0x74620, 0x74470
ATEXIT = 0x421D91
NODE_ALLOCATE = 0x405FE0                # the standard library's, of a container's node: cdecl, a pointer to the size
PHYSICS_ALLOCATOR = 0x1F1D384           # g_ph_allocator: every `new` of the physics, Bullet's too
CURRENT_THREAD_IMPORT = 0x870118        # GetCurrentThreadId: a shape keeps the thread that made it

# The variables startup.cfg sets (cc_*), as a running game has them.
FLOAT_VARIABLES = {
    0xA7AAF8: 0.030, 0xA7AAFC: 0.040, 0xA7AB00: 0.050, 0xA7AB04: 0.80, 0xA7AB08: 0.80, 0xA7AB0C: 2.0, 0xA7AB10: 4.0,
    0xA7AB14: 0.50, 0xA7AB18: 0.050, 0xA7AB1C: 0.50, 0xA7AB20: 1.0, 0xA7AB24: 0.40, 0xA7AB28: 0.50, 0xA7AB2C: 0.10,
    0xA7AB30: 0.10, 0xA7AB34: 3.0, 0xA7AB38: 0.20, 0xA7D5D8: 0.080,
    0x21E51D8: 0.57358, 0x21E51DC: 0.70711, 0x21E51E0: 0.17365, 0x1F1D388: 0.0,
}
BYTE_VARIABLES = {0xA7203E: 1, 0xA7203F: 1, 0xA7206D: 1, 0xA7206E: 1, 0xA7206F: 1, 0xA72106: 1, 0x1F1D335: 0, 0xA71FA7: 1}

ENGINE_X87, ENGINE_MXCSR = 0x007F, 0x9FC0    # 24-bit precision; flush to zero, denormals are zero

# Our memory.
STACK, STACK_SIZE = 0x30000000, 0x100000
STUBS = 0x30200000
HEAP, HEAP_SIZE = 0x40000000, 0x4000000
RETURN, ALLOCATOR, ALLOCATE, RELEASE, NOTHING, CURRENT_THREAD = (STUBS + i * 0x100 for i in range(6))
DATA_CHUNK = 0x10000

HANDLE = 0xC8                                # btCollisionObject: its broadphase handle
FAR = 1e4                                    # metres: where nothing is

WALKER, BULLET = 2, 8                        # a level's groups: what the walking body meets, what a bullet meets
WALKER_MASK, BULLET_MASK = 4, 16


def placed(at):
    """A float4x4 of the game: no rotation, the position in its last row."""
    return struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *at, 1)


class Process:
    """One exe loaded, with a heap of its own."""

    def __init__(self, data, seed=0):
        gc.collect()                     # one that is done with holds 80 MB, and its hooks hold it, until this
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        self.image_end = 0
        self.mapped = set()                              # the chunks of zeroed data mapped so far
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start, filled = base.IMAGE_BASE + rva, min(rsize, vsize or rsize)
            if filled:
                emu.mem_map(start, (filled + 0xFFF) & ~0xFFF, UC_PROT_ALL)
                emu.mem_write(start, bytes(data[raw:raw + filled]))
            self.image_end = max(self.image_end, start + vsize)
        for at, size in ((STACK, STACK_SIZE), (STUBS, 0x1000), (HEAP, HEAP_SIZE)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.unmapped = None
        emu.hook_add(UC_HOOK_MEM_UNMAPPED, self._zeroed_data)
        self._heap = Heap(seed)
        self._stub(ALLOCATE, 0x14, self._allocate)       # malloc(size, type, function, file, line)
        self._stub(RELEASE, 0x10, self._release)         # free(pointer, function, file, line)
        self._stub(NODE_ALLOCATE, 0, self._allocate_node)
        self._stub(NOTHING, 0, None)
        self.put_words(ALLOCATOR, ALLOCATOR + 0x10)      # the allocator object: its vtable right after it
        self.put_words(ALLOCATOR + 0x20, ALLOCATE, NOTHING, RELEASE)
        self.put_words(PHYSICS_ALLOCATOR, ALLOCATOR)
        emu.mem_write(ATEXIT, b"\x31\xC0\xC3")           # xor eax,eax / ret
        emu.mem_write(CURRENT_THREAD, b"\xB8\x01\x00\x00\x00\xC3")    # mov eax,1 / ret
        self.put_words(CURRENT_THREAD_IMPORT, CURRENT_THREAD)
        for at, value in FLOAT_VARIABLES.items():
            self.put_floats(at, value)
        for at, value in BYTE_VARIABLES.items():
            self.put(at, bytes([value]))

    def _stub(self, at, popped, handler):
        self.emu.mem_write(at, b"\xC2" + struct.pack("<H", popped))
        if handler:
            self.emu.hook_add(UC_HOOK_CODE, handler, begin=at, end=at)

    def _zeroed_data(self, emu, access, address, size, value, _):
        """The image's data past what the file fills: zero, mapped when first touched."""
        if not base.IMAGE_BASE <= address < self.image_end:
            self.unmapped = f"{address:#x} touched at {emu.reg_read(UC_X86_REG_EIP):#x}"
            return False
        self._reach(address)
        return True

    def _reach(self, address):
        """The chunk of the image's data that holds `address`, there to be read and written."""
        start = address & ~(DATA_CHUNK - 1)
        if start in self.mapped or not base.IMAGE_BASE <= address < self.image_end:
            return
        self.mapped.add(start)
        filled = [(low, high) for low, high, _ in self.emu.mem_regions()]
        for page in range(start, start + DATA_CHUNK, 0x1000):
            if not any(low <= page <= high for low, high in filled):
                self.emu.mem_map(page, 0x1000, UC_PROT_ALL)

    def _allocate(self, emu, address, size, _):
        wanted = self.word(emu.reg_read(UC_X86_REG_ESP) + 4)
        emu.reg_write(UC_X86_REG_EAX, self._heap.take(wanted))

    def _allocate_node(self, emu, address, size, _):
        wanted = self.word(self.word(emu.reg_read(UC_X86_REG_ESP) + 4))
        emu.reg_write(UC_X86_REG_EAX, self._heap.take(wanted))

    def _release(self, emu, address, size, _):
        self._heap.give_back(self.word(emu.reg_read(UC_X86_REG_ESP) + 4))

    def new(self, size):
        return self._heap.take(size)

    def free(self, at):
        self._heap.give_back(at)

    def bytes(self, at, count):
        self._reach(at)
        return bytes(self.emu.mem_read(at, count))

    def word(self, at):
        return struct.unpack("<I", self.bytes(at, 4))[0]

    def floats(self, at, count):
        return struct.unpack(f"<{count}f", self.bytes(at, 4 * count))

    def put(self, at, data):
        self._reach(at)
        self.emu.mem_write(at, data)

    def put_words(self, at, *values):
        self.put(at, struct.pack(f"<{len(values)}I", *values))

    def put_floats(self, at, *values):
        self.put(at, struct.pack(f"<{len(values)}f", *values))

    def call(self, function, *stack, **registers):
        """Runs `function` with these words on the stack (a float as its bits) and these registers; EAX."""
        emu = self.emu
        words = [struct.unpack("<I", struct.pack("<f", a))[0] if isinstance(a, float) else a for a in stack]
        esp = STACK + STACK_SIZE - 0x1000 - 4 * len(words)
        self.put_words(esp, RETURN, *words)
        emu.reg_write(UC_X86_REG_ESP, esp)
        emu.reg_write(UC_X86_REG_EBP, 0)
        for name, value in registers.items():
            emu.reg_write(REGISTERS[name], value)
        emu.reg_write(UC_X86_REG_FPCW, ENGINE_X87)
        emu.reg_write(UC_X86_REG_MXCSR, ENGINE_MXCSR)
        try:
            emu.emu_start(function, RETURN)
        except UcError as error:
            raise RuntimeError(f"{function:#x} stopped at {emu.reg_read(UC_X86_REG_EIP):#x}: {error}, "
                               f"{self.unmapped}") from None
        return emu.reg_read(UC_X86_REG_EAX)


REGISTERS = {"eax": UC_X86_REG_EAX, "ebx": UC_X86_REG_EBX, "ecx": UC_X86_REG_ECX, "edx": UC_X86_REG_EDX,
             "esi": UC_X86_REG_ESI, "edi": UC_X86_REG_EDI}


class Heap:
    """The process's heap. With seed 0 one address after the other; with another seed from regions it picks,
    as no two games have the same addresses: nothing computed may rest on them. What is given back is given
    out again, the last first."""

    REGIONS = 64
    REGION_SIZE = 0x80000
    LARGE = 0x10000                      # Bullet's pools: one after the other, past the regions

    def __init__(self, seed):
        self.pick = random.Random(seed) if seed else None
        self.next = [HEAP + i * self.REGION_SIZE for i in range(self.REGIONS + 1)]
        self.sizes = {}                  # address: size, of all given out
        self.free = {}                   # size: addresses given back

    def take(self, size):
        size = (size + 0x1F) & ~0xF
        if self.free.get(size):
            return self.free[size].pop()
        if size > self.LARGE:
            region, end = self.REGIONS, HEAP + HEAP_SIZE
        else:
            region = self.pick.randrange(self.REGIONS) if self.pick else 0
            end = HEAP + (region + 1) * self.REGION_SIZE
        at = self.next[region]
        self.next[region] += size
        assert at + size <= end, "the heap is full"
        self.sizes[at] = size
        return at

    def give_back(self, at):
        self.free.setdefault(self.sizes[at], []).append(at)


# A box's twelve triangles, by its corners' numbers (x, y, z: 4, 2, 1), each seen anticlockwise from outside.
BOX_TRIANGLES = (0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 5, 7, 1, 7, 3)


@dataclass(frozen=True)
class Box:
    """A static body: its middle, its half extents, the groups it is in, its material's number."""
    middle: tuple
    half: tuple
    group: int = WALKER | BULLET
    mask: int = WALKER_MASK | BULLET_MASK
    material: int = 0


class Body:
    """A static body made of a shape by `static_collision::insert`, which also puts it in; taken out and put
    in again by the world's own `remove` and `add`."""

    def __init__(self, world, shape, middle, group, mask):
        process = self.process = world.process
        self.world, self.group, self.mask = world, group, mask
        collision = process.new(0x50)                    # static_collision
        process.put(collision + 4, placed(middle))
        process.put(collision + 0x44, struct.pack("<HH", group, mask))
        process.put_words(collision + 0x48, shape)
        process.call(COLLISION_INSERT, world.at, ecx=collision)
        self.at = process.word(collision + 0x4C)
        self.bullet = process.word(self.at + 0x14)       # its btRigidBody
        self.inside = True

    def put_in(self):
        assert not self.inside
        self.process.call(WORLD_ADD, self.at, self.group, self.mask, ecx=self.world.at)
        self.inside = True

    def take_out(self):
        assert self.inside
        self.process.call(WORLD_REMOVE, self.at, 1, ecx=self.world.at)
        self.inside = False


class Stream:
    """The exe's `buffer_writer` and `buffer_reader` over one block with room for `size` bytes."""

    def __init__(self, process, size):
        self.process, self.size = process, size
        self.data, self.buffer = process.new(size), process.new(0x10)
        self.writes, self.reads = process.new(0x20), process.new(0x10)

    def writer(self):
        self.process.put_words(self.buffer, 0, self.data, self.size, 0)      # the block, its room, its length
        self.process.put_words(self.writes + 0x14, self.buffer)
        return self.writes

    def written(self):
        size = self.process.word(self.buffer + 0xC)
        assert size <= self.size, "more was written than there is room for"
        return self.process.bytes(self.data, size)

    def reader(self, data):
        self.process.put(self.data, data)
        self.process.put_words(self.reads + 4, self.data)
        return self.reads


class Walker:
    """A `bullet_character_controller`: standing 1.8 m, crouched 1.1 m, 0.76 m across."""

    SIZE = 0x2C790
    SAVED = 67                           # what its `serialize` writes
    WALK, LAST_POSITION, POSITION = 0x20, 0x50, 0xB0
    INPUT_CROUCH, LOGIC_CROUCH, CAN_STAND, CAPSULE_CROUCH, SPRINT, MET_ENEMY = 0x200, 0x201, 0x202, 0x203, 0x204, 0x205
    JUMPING, SURFACE, CEILING, CEILING_SLIDE, VELOCITY = 0x2C70C, 0x2C710, 0x2C720, 0x2C730, 0x2C770
    CACHES = (0x210, 0x5290, 0xB3B0, 0x11440, 0x144A0, 0x17500, 0x1C570, 0x215F0, 0x26670)
    # What a step reads and leaves, by name: the walker as the exactness rig compares it.
    STATE = ((0x20, 12, "walk"), (0x40, 12, "step position"), (0x50, 12, "last position"), (0x80, 0x30, "basis"),
             (0xB0, 12, "position"), (0x1D0, 12, "capsule"), (0x200, 6, "flags"), (0x2C70C, 1, "jumping"),
             (0x2C710, 12, "surface normal"), (0x2C720, 12, "ceiling normal"), (0x2C730, 12, "ceiling slide"),
             (0x2C770, 12, "velocity"))

    def __init__(self, world, feet, team=0):
        process = self.process = world.process
        self.world = world
        self.at = process.new(self.SIZE)
        dims = process.new(0x10)
        process.put_floats(dims, 0.76, 1.8, 0.76, 1.1)
        process.call(CONTROLLER_CTOR, self.at, 0, 0, team, dims, dims + 8, 9.8)
        self.matrix, self.feet = process.new(0x40), process.new(0x40)     # Bullet's; the player's own
        self.stream = Stream(process, self.SAVED)
        self.inside = False
        self.enter(feet)

    def enter(self, feet):
        """A spawn: set there as new, and into the world."""
        process = self.process
        process.put(self.feet, placed(feet))
        process.call(FROM_VOSTOK, edx=self.feet, ecx=self.matrix)
        process.call(CONTROLLER_INITIALIZE, self.matrix, eax=self.at)
        self._put_in()

    def _put_in(self):
        assert not self.inside
        self.process.call(CONTROLLER_INSERT, self.at, self.world.bullet)
        self.inside = True

    def leave(self):
        """A death: out of the world. The controller stays the player's, with all it keeps."""
        assert self.inside
        self.process.call(CONTROLLER_REMOVE, esi=self.at)
        self.inside = False

    def state(self):
        return b"".join(self.process.bytes(self.at + offset, size) for offset, size, _ in self.STATE)

    @property
    def position(self):
        x, y, z = self.process.floats(self.at + self.POSITION, 3)
        return x, y, -z

    @property
    def jumping(self):
        return self._flag(self.JUMPING)

    def _flag(self, offset):
        return self.process.bytes(self.at + offset, 1)[0] != 0

    def walk(self, x, y, z, sprint=False, crouch=False):
        """What the game's logic writes before a step: the displacement asked of it (its height only in a
        jump, whose clip gives it) and the keys (`exactness_rig.md` 3a)."""
        self.process.put_floats(self.at + self.WALK, x, y, -z, 0.0)
        self.process.put(self.at + self.SPRINT, bytes([sprint]))
        self.process.put(self.at + self.INPUT_CROUCH, bytes([crouch]))
        if crouch or self._flag(self.CAN_STAND):
            self.process.put(self.at + self.LOGIC_CROUCH, bytes([crouch]))

    def jump(self):
        """`base_player::jump` 0x2D7920, what it writes to the controller."""
        if self._flag(self.CAN_STAND):
            self.process.put(self.at + self.LOGIC_CROUCH, b"\0")
        self.process.put(self.at + self.JUMPING, b"\1")

    def saved(self):
        """The walker as a world carries it: its `serialize`, and its feet, which a player's animation has; of
        one who is not in it nothing (`base_player::deserialize` 0x2DB901)."""
        if not self.inside:
            return None
        process = self.process
        process.call(CONTROLLER_SERIALIZE, esi=self.at, edi=self.stream.writer())
        return self.stream.written() + process.bytes(self.feet, 0x40)

    @classmethod
    def saved_at(cls, controller, feet):
        """A saved walker made of what `serialize` wrote and where his feet are."""
        assert len(controller) == cls.SAVED
        return controller + placed(feet)

    @classmethod
    def feet_of(cls, saved):
        return struct.unpack_from("<3f", saved, cls.SAVED + 0x30)

    def stand_at(self, feet):
        """Set down there, nothing else of him changed."""
        self.process.put(self.feet, placed(feet))
        self._stand()

    def load(self, saved):
        """`base_player::deserialize`'s part of it (0x2DB90D..0x2DB934), and his way in or out before it."""
        if saved is None:
            if self.inside:
                self.leave()
            return
        if not self.inside:
            self._put_in()
        process = self.process
        process.put(self.feet, saved[self.SAVED:])
        process.call(CONTROLLER_DESERIALIZE, eax=self.at, ecx=self.stream.reader(saved[:self.SAVED]))
        self._stand()

    def settle(self):
        """`base_player::assign_physics_transform`'s part after a step (0x2D9451..0x2D94C2): the feet read
        into the player's own matrix, and the walker set there again, its box in the broadphase with it."""
        self.process.call(CONTROLLER_GET_TRANSFORM, esi=self.at, ecx=self.matrix)
        self.process.call(FROM_BULLET, self.feet, self.matrix)
        self._stand()

    def _stand(self):
        self.process.call(FROM_VOSTOK, edx=self.feet, ecx=self.matrix)
        self.process.call(CONTROLLER_SET_TRANSFORM, self.at, eax=self.matrix)

    def step_back(self):
        """The step just made taken back: the position is again where the step began."""
        self.process.put(self.at + self.POSITION, self.process.bytes(self.at + self.LAST_POSITION, 12))

    def _forget_sweeps(self):
        """Every kept answer of its sweeps gone: each cache's head and tail as the constructor leaves them. The
        world's alone to call, when what stands in it changes (`World.switch`)."""
        for cache in self.CACHES:
            self.process.put_words(self.at + cache, 0, 0)


class World:
    """A `bullet_physics_world` with what is put in it."""

    def __init__(self, process):
        self.process = process
        self.at = process.new(0x60)
        process.call(WORLD_CTOR, 0, eax=self.at)
        process.put_words(self.at + 0x24, ALLOCATOR)
        process.call(WORLD_INITIALIZE, ecx=self.at)
        self.bullet = process.word(self.at + 0x3C)
        self.bodies, self.walkers, self.things = [], [], []     # `things`: thing_rig_026g.py's, which add themselves

    def box(self, box):
        """One box, as a primitive."""
        process = self.process
        dims, scale = process.new(0x10), process.new(0x10)
        process.put_floats(dims, *box.half)
        process.put_floats(scale, 1.0, 1.0, 1.0)
        shape = process.call(CREATE_PRIMITIVE_SHAPE, scale, box.material, edx=1, ecx=dims)
        return self._body(shape, box.middle, box)

    def mesh(self, boxes):
        """Several boxes as one triangle mesh, as a map's building is: it lies in the map's own frame."""
        process = self.process
        corners, triangles, materials = [], [], []
        for box in boxes:
            first = len(corners)
            corners += [tuple(m + s * h for m, s, h in zip(box.middle, signs, box.half))
                        for signs in product((-1, 1), repeat=3)]
            triangles += [first + corner for corner in BOX_TRIANGLES]
            materials += [box.material] * 12
        scale, points, indices = process.new(0x10), process.new(12 * len(corners)), process.new(4 * len(triangles))
        faces, wrapper = process.new(2 * len(materials)), process.new(0x118)
        no_resource = process.new(4)                     # what holds the points and the indices: nothing here
        process.put_words(no_resource, 0)
        process.put_floats(scale, 1.0, 1.0, 1.0)
        process.put_floats(points, *(x for corner in corners for x in corner))
        process.put_words(indices, *triangles)
        process.put(faces, struct.pack(f"<{len(materials)}H", *materials))      # its walker behaviour by the slope
        shape = process.call(CREATE_MESH_SHAPE, points, indices, len(triangles), faces, no_resource,
                             no_resource, eax=scale, ecx=len(corners))
        process.call(WRAP_SHAPE, shape, eax=wrapper)
        process.put_words(wrapper + 0x10C, faces)
        return self._body(wrapper, (0.0, 0.0, 0.0), boxes[0])

    def _body(self, shape, middle, box):
        self.bodies.append(Body(self, shape, middle, box.group, box.mask))
        return self.bodies[-1]

    def fixed_order(self):
        """The bodies (by their number in `bodies`) in the order the broadphase offers them to a sweep: its
        tree's leaves, the second child of a node before the first (`btDbvt::rayTestInternal` 0xB5CA0). Of two
        hits at one fraction the first offered stays, so this order is part of what a step computes."""
        process, order = self.process, []
        tree = process.word(process.word(self.at + 0x30) + 0x74) + 4       # the axis sweep's ray accelerator
        nodes = [process.word(tree)]
        while nodes:
            node = nodes.pop()
            first, second = process.word(node + 0x24), process.word(node + 0x28)
            if second:
                nodes += [first, second]
            else:
                order.append(process.word(first))
        number = {body.bullet: i for i, body in enumerate(self.bodies)}
        return tuple(number[at] for at in order if at in number)

    def walker(self, feet, team=0):
        self.walkers.append(Walker(self, feet, team))
        return self.walkers[-1]

    def switch(self, body, answers):
        """From now on everything meets `body`, or nothing does. One operation, as no part of it holds alone:

        - the groups in its broadphase handle, which every sweep and every ray asks first (`needsCollision`
          0x73D70, 0x75BD0), are its own or none. The body stays in, at its place in the tree;
        - every walker's kept answers go, of those who are not in the world now too: they tell of the body as
          it was, a man who comes back asks them again, and nothing else ever throws them away;
        - the pairs of everything that moves by itself are made anew: the broadphase asks the groups only when
          two boxes begin to overlap, so what touches the body now would go on as if nothing had changed."""
        handle = self.process.word(body.bullet + HANDLE)
        self.process.put(handle + 4, struct.pack("<HH", *((body.group, body.mask) if answers else (0, 0))))
        for walker in self.walkers:
            walker._forget_sweeps()
        for thing in self.things:
            if thing.inside:
                self._pair_anew(thing.bullet)

    def _pair_anew(self, bullet):
        """A body's pairs as in a game where it comes in now: its box put far away, then where it is."""
        process = self.process
        broadphase, dispatcher = process.word(self.at + 0x30), process.word(self.at + 0x2C)
        far = process.new(0x10)
        process.put_floats(far, *[FAR] * 4)
        process.call(SET_BOX, process.word(bullet + HANDLE), far, far, dispatcher, ecx=broadphase)
        process.free(far)
        process.call(WORLD_UPDATE_BOX, bullet, ecx=self.at)

    def tick(self, ms=50):
        self.process.call(WORLD_TICK, ms, 0, ecx=self.at)
        for walker in self.walkers:
            if walker.inside:
                walker.settle()
