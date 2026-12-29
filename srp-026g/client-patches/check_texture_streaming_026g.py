#!/usr/bin/env python3
"""Run the original's and the build's texture streaming bookkeeping (patch 137, the Rust patch
texture_streaming) on made-up scenes and texture registries, and count the instructions each
runs.

    python check_texture_streaming_026g.py <original survarium.exe>

Requires Python `unicorn` (2.1.4) and the arena's tools (`nix develop ./srp-026g`: the build
links the arena). The exe's sections are loaded as they are; each function runs from its
entry, as its one caller calls it, to its `ret`:

- scene::update_streaming_data (0x155980, EAX the scene) on a frame that launches the streaming
  worker (no texture in flight, +1CA164h, and none loaded, +210170h): a scene's streamable textures (148h
  bytes each) with lists of records whose proxies are the exe's three classes (their own
  vtables: the original runs their methods, the math::sqrt 0x38960 among them), the values
  random and the special ones (zeros of both signs, infinities, quiet and signalling NaNs of
  both signs, denormals, ones whose squares overflow or vanish), proxies shared between lists;
  every byte of the made-up memory after the run is the same in both (the records, the
  surfaces' marks, and nothing else written), under the x87 control word 27Fh (53 bits, the
  MSVC runtime's) and 37Fh (64 bits). And an empty vector, of zeros or not. No signalling
  NaN where the native loads a float with `fld` (a surface's time and factor): Unicorn's x87
  keeps it signalling there, the CPU makes it quiet; the patch does as the CPU, which its host
  tests prove against this CPU's x87 (`cargo test`, vostok::streaming). On a frame that does
  not launch it (a texture in flight or one loaded), the build writes nothing (the original's
  records are read by the worker alone, and rewritten before its next launch). The records are
  slots of the scene's pool (a single_size_buffer_allocator<36> at +118h: 8000h slots of 24h from
  +148h), taken and given back as the game's allocator does, so free slots lie between them. The
  original finds them by the textures' lists; the build, from 1024 records on, in the pool's
  slots: the scenes are of both sizes (and of 1023 and 1024 records), one over a pool once full
  (a free slot whose link is 0 below the last record), and some after pending removals.
- scene::clear_streaming (0x153EF0, ESI the scene; a match's end) on scenes with records listed
  and proxies in the scene's vector, the engine's free (doug_lea_allocator::free_impl 0x1539D0)
  stood in. The original empties both vectors and frees nothing: every record stays taken in
  the pool, on no list. The build gives each listed record back to the pool (its count 0, the
  free list every slot in the slots' order, as the pool's constructor chains it) and each proxy
  to the render's allocator once; every byte but the pool's and the dropped textures' lists is
  the same in both. Then textures are gathered again from the pool the build left, and the
  update run on that scene in both exes: every byte the same.
- resource_manager::get_texture_video_memory_size (0x3BE280, EAX the manager): a registry map
  (an STLport red-black tree, its header at +8809Ch) of names with and without "$user$" at
  every place, at every alignment, inline in their node as the engine keeps them or elsewhere,
  one ending on the last byte of a page with nothing mapped after it, with the render statistics
  drawn (r_show_detailed_statistics, 0x1F1D9C9): the same EAX in both, and no byte written. And an
  empty registry. With the statistics not drawn the build answers 0 (nothing else reads it).
- renderer::render's statistics from its load of the texture pools (0x13D8A2) to their end
  (0x13D921): texture_storage::occupied_memory (0x3D3420) and total_allocated_memory (0x3D33E0)
  over a pool map (an STLport tree at the manager's +94914h, each pool's slots 1Ch bytes), the
  two sums in MiB into the statistics' "texture pool used" and "texture pool total" (+9BF8h,
  +9CF0h). With the statistics drawn: both functions entered once in both, every byte and the
  registers at 0x13D921 the same. With them not drawn the build enters neither and writes
  nothing, and arrives at 0x13D921 as the original does for a manager without pools.
- the callee-saved registers, ESP and the x87 stack after each, as the original leaves them.

Then both on a scene and a registry of a match's size (1000 streamable textures with 9000
records; 3000 textures named as the game names them), and how many instructions each runs.
Says nothing about the real scene's sizes, which only the game has (the measured share of the
render thread is in client_patch.md 3.79).
"""
import math
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_FPCW, UC_X86_REG_FPSW)

import patch_026g as base

UPDATE, UPDATE_RET = 0x155980, 0x1559FE
REMOVE = 0x155A00                              # process_pending_remove_texture_instances, [esp+4] the scene
SCENE_REMOVALS, SCENE_PROXIES, SCENE_WORKER = 0x2AA194, 0x2A2188, 0x9B765C
SCENE_SIZE = 0x9B7670                          # past everything of the scene the code under test touches
# The records' pool (single_size_buffer_allocator<36> at scene +118h): the free list's head, the
# records in use, the slots in all, the buffer's address; the buffer itself, 24h a slot.
RECORDS_FREE, RECORDS_USED, RECORDS_SLOTS, RECORDS_BUFFER, RECORDS_FIRST, RECORD = 0x138, 0x13C, 0x140, 0x144, 0x148, 0x24
POOL_WALK_FROM = 1024                          # the build walks the pool from that many records in use
CLEAR = 0x153EF0                               # scene::clear_streaming, ESI the scene
COMMAND_LINE_KEYS = 0xA9405C                   # clear_streaming's command line key: 0 not yet read, 1 set
EMPTIED = (0x98054C, 0x120148, 0x9734F4)       # vectors clear_streaming empties besides (begin, end)
FREE, RENDER_ALLOCATOR = 0x1539D0, 0x1F1D960   # doug_lea_allocator::free_impl (ECX it, EAX the block); the render's
TEXTURE_MEMORY, TEXTURE_MEMORY_RET = 0x3BE280, 0x3BE2C7
SURFACE_VTABLE, GRASS_VTABLE, DECAL_VTABLE = 0x9F7060, 0x9F7080, 0x9F70A0
SCENE_STREAMABLE, REGISTRY = 0x126158, 0x8809C
SCENE_IN_FLIGHT, SCENE_LOADED = 0x1CA164, 0x210170      # vectors: begin, end
STATISTICS_SHOWN = 0x1F1D9C9                           # r_show_detailed_statistics's byte
POOL_SUMS, POOL_SUMS_END = 0x13D8A2, 0x13D921          # renderer::render's statistics: the pools' two sums
OCCUPIED, ALLOCATED = 0x3D3420, 0x3D33E0               # texture_storage::occupied_memory, total_allocated_memory
MANAGER_SLOT, STATISTICS_SLOT = 0x226047C, 0x226048C   # the image's pointers to the two objects
MANAGER_POOLS, POOL_USED, POOL_TOTAL = 0x94914, 0x9BF8, 0x9CF0
DATA, DATA_SIZE = 0x30000000, 0x01000000      # the made-up objects
EDGE = 0x33000000                              # one page, nothing mapped after it
STACK, STOP = 0x2F000000, 0x2E000000
SAVED = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


class Memory:
    """The made-up objects, laid out once and written into each machine the same."""

    def __init__(self, seed):
        self.rng = random.Random(seed)
        self.data = bytearray(self.rng.randbytes(DATA_SIZE))   # canaries: a stray write shows
        self.edge = bytearray(self.rng.randbytes(0x1000))
        self.next = DATA + 0x1000

    def alloc(self, size, align=16):
        at = (self.next + align - 1) & ~(align - 1)
        self.next = at + size
        assert self.next <= DATA + DATA_SIZE
        return at

    def put(self, at, raw):
        if EDGE <= at < EDGE + 0x1000:
            self.edge[at - EDGE:at - EDGE + len(raw)] = raw
        else:
            self.data[at - DATA:at - DATA + len(raw)] = raw

    def word(self, at, value):
        self.put(at, struct.pack("<I", value & 0xFFFFFFFF))

    def get(self, at):
        return struct.unpack_from("<I", self.data, at - DATA)[0]

    def after(self, state):
        """The same objects as a machine left them (`state`, its memory()), to lay more out."""
        later = Memory.__new__(Memory)
        later.rng, later.next = self.rng, self.next
        later.data, later.edge = bytearray(state[0]), bytearray(state[1])
        return later

    def floats(self, at, bits):
        self.put(at, struct.pack(f"<{len(bits)}I", *bits))


SPECIAL = [0x00000000, 0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000, 0xFFC00000, 0x7FC12345, 0xFFC00001,
           0x7F800001, 0xFF80ABCD, 0x7FA00000, 0x00000001, 0x807FFFFF, 0x00400000, 0x7F7FFFFF, 0x5F800000,
           0x1F800000, 0x9F000001]


def fbits(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def signalling(bits):
    return bits & 0x7F800000 == 0x7F800000 and bits & 0x7FFFFF and not bits & 0x400000


def a_float(rng, special, loaded=False):
    """Random bits, one in `special` a special value; for a float the native loads with the
    x87's `fld` (`loaded`), no signalling NaN: Unicorn's x87 keeps one signalling there, where
    the CPU makes it quiet (Intel SDM, FLD's #IA); the host tests compare the patch with this
    CPU's x87 on them (vostok::streaming, the_x87_model_is_this_cpus_x87)."""
    if rng.random() < special:
        return rng.choice([bits for bits in SPECIAL if not (loaded and signalling(bits))])
    return fbits(rng.uniform(-50.0, 50.0) * rng.choice((1.0, 0.01, 100.0)))


class Pool:
    """A scene's pool of records, kept in the made-up memory as the game's allocator keeps it."""

    def __init__(self, memory, scene):
        self.memory, self.scene = memory, scene

    @classmethod
    def make(cls, memory, scene, slots):
        """As the allocator's constructor leaves it (0x1523E0): every slot on the free list in
        ascending order, the last one's link 0."""
        buffer = scene + RECORDS_FIRST
        for n in range(slots):
            memory.word(buffer + RECORD * n, buffer + RECORD * (n + 1) if n + 1 < slots else 0)
        for offset, value in ((RECORDS_FREE, buffer), (RECORDS_USED, 0), (RECORDS_SLOTS, slots), (RECORDS_BUFFER, buffer)):
            memory.word(scene + offset, value)
        return cls(memory, scene)

    def used(self):
        return self.memory.get(self.scene + RECORDS_USED)

    def take(self):
        """allocate (0x156F40) and gather's count (0x1551C1)."""
        slot = self.memory.get(self.scene + RECORDS_FREE)
        assert slot, "the made-up pool is empty"
        self.memory.word(self.scene + RECORDS_FREE, self.memory.get(slot))
        self.memory.word(self.scene + RECORDS_USED, self.used() + 1)
        return slot

    def give(self, slot):
        """A free, as the game's (0x155AA6..0x155AB9)."""
        self.memory.word(slot, self.memory.get(self.scene + RECORDS_FREE))
        self.memory.word(self.scene + RECORDS_FREE, slot)
        self.memory.word(self.scene + RECORDS_USED, self.used() - 1)

    def free(self):
        """The free list's slots, checked: each a slot of the buffer, none twice."""
        buffer, slots = self.scene + RECORDS_FIRST, self.memory.get(self.scene + RECORDS_SLOTS)
        out, slot = [], self.memory.get(self.scene + RECORDS_FREE)
        while slot:
            assert buffer <= slot < buffer + RECORD * slots and (slot - buffer) % RECORD == 0, hex(slot)
            out.append(slot)
            assert len(out) <= slots, "the free list loops"
            slot = self.memory.get(slot)
        assert len(set(out)) == len(out)
        return out


def gather(memory, at, textures, records, special, share=0.3, each=None, spare=0.3):
    """Streamable textures for the scene `at`, as gather_streamable_textures leaves them:
    `textures` of them with about `records` records (`each`: that many a texture), proxies of
    the three classes (one in `share` taken again from an earlier record), each record a slot
    taken from the scene's pool. One slot in `spare` more is taken between them and given back
    after, in any order: free slots between the records, their links into the buffer."""
    rng = memory.rng
    pool = Pool(memory, at)
    table = memory.alloc(0x148 * textures + 16)
    proxies, spares = [], []
    memory.owners, memory.records = [], []
    for t in range(textures):
        head = 0
        for _ in range(each if each is not None else rng.choice((0, 1, 2)) if records == 0
                       else max(0, int(rng.gauss(records / textures, 3)))):
            if proxies and rng.random() < share:
                proxy = rng.choice(proxies)
            else:
                proxy = memory.alloc(0x20)
                kind = rng.choices(("surface", "grass", "decal"), (8, 1, 1))[0]
                owner = rng.getrandbits(32) if rng.random() < 0.5 or not memory.owners else rng.choice(memory.owners)
                memory.word(proxy + 4, owner)                     # its owner, some shared
                memory.owners.append(owner)
                if kind == "surface":
                    instance, surface, matrix = memory.alloc(0x60), memory.alloc(0x50), memory.alloc(0x40, 4)
                    memory.word(proxy, SURFACE_VTABLE)
                    memory.word(proxy + 0xC, instance)
                    memory.floats(instance + 0x10, [a_float(rng, special) for _ in range(4)])
                    memory.word(instance + 0x38, surface)
                    memory.floats(instance + 0x48, [a_float(rng, special, loaded=True)])
                    memory.put(instance + 0x4C, bytes([rng.choice((0, 1))]))
                    memory.word(instance + 0x50, matrix)
                    memory.floats(surface + 0x4C, [a_float(rng, special, loaded=True)])
                    memory.floats(matrix, [a_float(rng, special) for _ in range(16)])
                elif kind == "grass":
                    memory.word(proxy, GRASS_VTABLE)
                else:
                    decal = memory.alloc(0x90)
                    memory.word(proxy, DECAL_VTABLE)
                    memory.word(proxy + 0xC, decal)
                    memory.floats(decal + 0x74, [a_float(rng, special) for _ in range(6)])
                proxies.append(proxy)
            while rng.random() < spare and pool.used() + 1 < memory.get(at + RECORDS_SLOTS):
                spares.append(pool.take())
            node = pool.take()
            memory.word(node, proxy)
            memory.word(node + 4, head)
            memory.word(node + 8, memory.get(proxy + 4))          # the owner's copy
            memory.records.append(node)
            head = node
        memory.word(table + 0x148 * t + 0x110, head)
        memory.word(table + 0x148 * t + 0x114, 0)                 # no texture for clear_streaming to release
    rng.shuffle(spares)
    for slot in spares:
        pool.give(slot)
    memory.proxies = proxies
    memory.word(at + SCENE_STREAMABLE, table)
    memory.word(at + SCENE_STREAMABLE + 4, table + 0x148 * textures)


def scene(memory, textures, records, special, share=0.3, waiting=None, each=None, slots=0x8000, full=False):
    """A scene of `textures` streamable textures and about `records` records (gather), its
    records' pool of `slots` (`full`: every slot taken once before, and given back in any
    order: the free list's end, a link of 0, is then some slot among the others), its in-flight
    and loaded vectors empty but the one `waiting` names, the other vectors the code under test
    reads empty, no streaming work in flight; returns its address."""
    rng = memory.rng
    at = memory.alloc(SCENE_SIZE)
    pool = Pool.make(memory, at, slots)
    if full:
        taken = [pool.take() for _ in range(slots)]
        rng.shuffle(taken)
        for slot in taken:
            pool.give(slot)
    gather(memory, at, textures, records, special, share, each)
    for name, offset, size in (("in flight", SCENE_IN_FLIGHT, 0x118), ("loaded", SCENE_LOADED, 0x124)):
        begin = rng.getrandbits(32) & ~3
        memory.word(at + offset, begin)
        memory.word(at + offset + 4, begin + size if waiting == name else begin)
    empty = memory.alloc(4)
    for offset in (SCENE_REMOVALS, SCENE_PROXIES) + EMPTIED:
        memory.word(at + offset, empty)
        memory.word(at + offset + 4, empty)
    memory.put(at + SCENE_WORKER, b"\0")                 # no worker job in flight
    return at


NAMES = ("textures/terrain/grass_01", "textures/weapons/ak74/ak74_d", "$user$rt_scene_0", "$user$/camo/baked_17",
         "textures/characters/stalker/body_n", "lightmaps/level_14/lm_0007", "$use$r", "$user", "x$user$",
         "textures/objects/barrel_$user$", "$$user$$", "$us$user$", "textures/very/long/path/to/an/" + "x" * 60)


def a_game_name(rng):
    """A name as the game's are: a texture's path, a few of the game's own "$user$" ones."""
    if rng.random() < 0.05:
        return f"$user$rt_{rng.randrange(100)}".encode()
    folder = rng.choice(("terrain", "weapons/ak74", "characters/stalker", "objects/barrels", "lightmaps/level_14",
                         "vegetation/trees", "decals/blood", "items/armor/suit_seva"))
    return f"textures/{folder}/{rng.choice(('wall', 'metal', 'body', 'leaf', 'lm'))}_{rng.randrange(1000):03}_" \
        f"{rng.choice('dnsf')}".encode()


def a_name(rng, game=False):
    if game:
        return a_game_name(rng)
    name = rng.choice(NAMES)
    if rng.random() < 0.3:
        cut = rng.randrange(len(name) + 1)
        name = name[:cut] + rng.choice(("$user$", "$", "$user", "user$", "/")) + name[cut:]
    return name.encode()


def registry(memory, count, edge=True, game=False):
    """A texture registry of `count` names (an STLport map's tree, its header at +8809Ch of the
    returned manager), names inline in their node or elsewhere at any alignment, one ending on
    the edge page's last byte; returns the manager and the expected sum."""
    rng = memory.rng
    header = memory.alloc(0x20, 4)
    nodes = [memory.alloc(0x128, 4) for _ in range(count)]
    total = 0
    for n, node in enumerate(nodes):
        name = a_name(rng, game)
        if n == 0 and edge:
            where = EDGE + 0x1000 - len(name) - 1
        elif rng.random() < 0.6:
            where = node + 0x1C                                  # the buffer string's own room
            name = name[:0x103]
        else:
            where = memory.alloc(len(name) + 1, 1) + rng.randrange(16)
            memory.next += 16
        memory.put(where, name + b"\0")
        memory.word(node + 0x10, where)
        memory.word(node + 0x14, where + len(name))
        texture = memory.alloc(0x40, 4)
        size = rng.getrandbits(32) if rng.random() < 0.05 else rng.randrange(1 << 24)
        memory.word(texture + 0x30, size)
        memory.word(node + 0x124, texture)
        if b"$user$" not in name:
            total = (total + size) & 0xFFFFFFFF

    def link(lo, hi, parent):
        if lo >= hi:
            return 0
        mid = (lo + hi) // 2 if rng.random() < 0.7 else rng.randrange(lo, hi)
        node = nodes[mid]
        memory.word(node + 4, parent)
        memory.word(node + 8, link(lo, mid, node))
        memory.word(node + 0xC, link(mid + 1, hi, node))
        return node

    root = link(0, count, header)
    memory.word(header + 4, root)
    memory.word(header + 8, nodes[0] if count else header)
    memory.word(header + 0xC, nodes[-1] if count else header)
    return header - REGISTRY, total


def pools(memory, counts):
    """A resource manager whose texture pools (+94914h: an STLport map, the pool at its node's
    +28h) have `counts` slots each (1Ch bytes: +14h its bytes, +18h in use), none when `counts`
    is None, and a statistics object; returns both and the two sums in MiB as the game rounds
    them (a float's quotient, math::ceil)."""
    rng = memory.rng
    manager, statistics = memory.alloc(MANAGER_POOLS + 4, 4), memory.alloc(0xA200, 4)
    if counts is None:
        memory.word(manager + MANAGER_POOLS, 0)
        return manager, statistics, None
    storage = memory.alloc(0x14, 4)
    header = storage + 4
    nodes = [memory.alloc(0x2C, 4) for _ in counts]
    used = total = 0
    for node, count in zip(nodes, counts):
        pool, slots = memory.alloc(0x6C, 4), memory.alloc(0x1C * count + 4, 4)
        memory.word(node + 0x28, pool)
        memory.word(pool + 0x64, slots)
        memory.word(pool + 0x68, slots + 0x1C * count)
        for slot in range(slots, slots + 0x1C * count, 0x1C):
            size = rng.getrandbits(32) if rng.random() < 0.02 else rng.randrange(1 << 23)
            in_use = rng.choice((0, 0, 1, 0xFF))
            memory.word(slot + 0x14, size)
            memory.put(slot + 0x18, bytes([in_use]))
            total += size
            used += size if in_use else 0

    def link(lo, hi, parent):
        if lo >= hi:
            return 0
        mid = (lo + hi) // 2 if rng.random() < 0.7 else rng.randrange(lo, hi)
        node = nodes[mid]
        memory.word(node + 4, parent)
        memory.word(node + 8, link(lo, mid, node))
        memory.word(node + 0xC, link(mid + 1, hi, node))
        return node

    memory.word(header + 4, link(0, len(nodes), header))
    memory.word(header + 8, nodes[0] if nodes else header)
    memory.word(header + 0xC, nodes[-1] if nodes else header)
    memory.word(manager + MANAGER_POOLS, storage)
    mib = lambda size: math.ceil(struct.unpack("<f", struct.pack("<f", (size & 0xFFFFFFFF) / 1048576.0))[0])
    return manager, statistics, (mib(used), mib(total))


class Machine:
    def __init__(self, exe, memory):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        headers = base.Headers(exe)
        for _, rva, vsize, raw, rsize, _ in headers.sections(exe):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(exe[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, DATA_SIZE, UC_PROT_ALL)
        emu.mem_write(DATA, bytes(memory.data))
        emu.mem_map(EDGE, 0x1000, UC_PROT_ALL)
        emu.mem_write(EDGE, bytes(memory.edge))
        emu.mem_map(STACK - 0x10000, 0x20000, UC_PROT_ALL)
        emu.mem_map(STOP, 0x1000, UC_PROT_ALL)
        # The dispatch history lock uses GetCurrentThreadId here and during clear.
        emu.mem_write(STOP + 0x10, bytes.fromhex("b8 01 00 00 00 c3"))
        emu.mem_write(0x870118, struct.pack("<I", STOP + 0x10))
        self.counted = 0
        self.counting = None

    def count(self, on):
        if on and self.counting is None:
            def one(*_):
                self.counted += 1
            self.counting = self.emu.hook_add(UC_HOOK_CODE, one)
        elif not on and self.counting is not None:
            self.emu.hook_del(self.counting)
            self.counting = None

    def call(self, entry, eax, control=0x27F, shown=True, argument=None):
        emu = self.emu
        emu.mem_write(STATISTICS_SHOWN, bytes([shown]))
        emu.mem_write(STACK, struct.pack("<I", STOP) + (b"" if argument is None else struct.pack("<I", argument)))
        emu.reg_write(UC_X86_REG_ESP, STACK)
        emu.reg_write(UC_X86_REG_EAX, eax)
        emu.reg_write(UC_X86_REG_FPCW, control)
        for n, register in enumerate(SAVED):
            emu.reg_write(register, 0x51510000 + n)
        self.counted = 0
        emu.emu_start(entry, STOP, count=200_000_000)
        assert emu.reg_read(UC_X86_REG_EIP) == STOP
        assert emu.reg_read(UC_X86_REG_ESP) == STACK + (4 if argument is None else 8), hex(emu.reg_read(UC_X86_REG_ESP))
        assert all(emu.reg_read(register) == 0x51510000 + n for n, register in enumerate(SAVED)), "callee-saved"
        assert emu.reg_read(UC_X86_REG_FPSW) & 0x3800 == 0, "the x87 stack left non-empty"
        assert emu.reg_read(UC_X86_REG_FPCW) == control
        return emu.reg_read(UC_X86_REG_EAX)

    def pool_walked(self, scene):
        """Tells, after the run, whether the pool's size or buffer was read: the build's walk of
        the pool's slots reads them, a walk of the lists does not."""
        read = []
        self.emu.hook_add(UC_HOOK_MEM_READ, lambda *_: read.append(1), begin=scene + RECORDS_SLOTS, end=scene + RECORDS_BUFFER + 3)
        return lambda: bool(read)

    def clear(self, scene, allocator):
        """scene::clear_streaming from its entry to its `ret`, its command line key read and not
        set (no wait of its own: the pending removal's follows), the engine's free stood in: the
        block's address is noted, the caller's pointer zeroed as free_impl does. Returns the
        blocks freed, with their allocator."""
        emu = self.emu
        emu.mem_write(COMMAND_LINE_KEYS, struct.pack("<I", 2))
        emu.mem_write(RENDER_ALLOCATOR, struct.pack("<I", allocator))
        emu.mem_write(FREE, bytes.fromhex("8b542404 c70200000000 c3"))   # mov edx,[esp+4] / mov dword [edx],0 / ret
        freed = []
        hook = emu.hook_add(UC_HOOK_CODE, lambda *_: freed.append((emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_EAX))),
                            begin=FREE, end=FREE)
        emu.mem_write(STACK, struct.pack("<I", STOP))
        emu.reg_write(UC_X86_REG_ESP, STACK)
        emu.reg_write(UC_X86_REG_FPCW, 0x27F)
        for n, register in enumerate(SAVED):
            emu.reg_write(register, scene if register == UC_X86_REG_ESI else 0x51510000 + n)
        emu.emu_start(CLEAR, STOP, count=200_000_000)
        emu.hook_del(hook)
        assert emu.reg_read(UC_X86_REG_EIP) == STOP and emu.reg_read(UC_X86_REG_ESP) == STACK + 4
        assert all(emu.reg_read(register) == (scene if register == UC_X86_REG_ESI else 0x51510000 + n)
                   for n, register in enumerate(SAVED)), "callee-saved"
        return freed

    def pool_sums(self, manager, statistics, shown):
        """renderer::render from its load of the pools to the end of its statistics, in its
        frame there (math::ceil's argument still pushed, the divisor 1048576.0 above it);
        returns the registers the code after reads, and which of the two sums were entered."""
        emu = self.emu
        emu.mem_write(STATISTICS_SHOWN, bytes([shown]))
        emu.mem_write(MANAGER_SLOT, struct.pack("<I", manager))
        emu.mem_write(STATISTICS_SLOT, struct.pack("<I", statistics))
        emu.mem_write(STACK, struct.pack("<I12xf", 0x0BADF00D, 1048576.0))        # [esp+10h] the divisor
        emu.reg_write(UC_X86_REG_ESP, STACK)
        emu.reg_write(UC_X86_REG_EDI, manager)
        emu.reg_write(UC_X86_REG_ESI, statistics)
        emu.reg_write(UC_X86_REG_EBX, 0x51510000)
        emu.reg_write(UC_X86_REG_EBP, 0x51510001)
        emu.reg_write(UC_X86_REG_FPCW, 0x27F)
        entered = []
        hooks = [emu.hook_add(UC_HOOK_CODE, lambda *_, at=at: entered.append(at), begin=at, end=at)
                 for at in (OCCUPIED, ALLOCATED)]
        self.counted = 0
        emu.emu_start(POOL_SUMS, POOL_SUMS_END, count=200_000_000)
        for hook in hooks:
            emu.hook_del(hook)
        assert emu.reg_read(UC_X86_REG_EIP) == POOL_SUMS_END
        assert emu.reg_read(UC_X86_REG_FPSW) & 0x3800 == 0, "the x87 stack left non-empty"
        registers = (UC_X86_REG_ESP, UC_X86_REG_EDI, UC_X86_REG_EBX, UC_X86_REG_EBP)
        return tuple(emu.reg_read(register) for register in registers), entered

    def memory(self):
        return bytes(self.emu.mem_read(DATA, DATA_SIZE)), bytes(self.emu.mem_read(EDGE, 0x1000))


def differences(before, after):
    out = []
    for i in range(0, len(before), 4):
        if before[i:i + 4] != after[i:i + 4]:
            out.append((DATA + i, before[i:i + 4].hex(), after[i:i + 4].hex()))
            if len(out) > 8:
                break
    return out


def ordered_removals(original, patched):
    # A surviving owner collides with a in the filter. A queued key repeats
    # and the matches on one list appear in a different order than the queue.
    def bucket(owner):
        return ((owner * 0x9E3779B1) & 0xFFFFFFFF) >> 22

    a, b = 16, 32
    other = next(x for x in range(48, 1 << 20, 16) if bucket(x) == bucket(a))
    for queue in ([], [a], [b, a, b], [a, b], [48, 64, 80], [a] * 40 + [b]):
        memory = Memory(260)
        # Include the high bit of a full batch, then a short final batch.
        lists = [(other,) * 6] * 31 + [
            (other, other, a, b, b, a), (b, a, b, a, b, a), (other,) * 6, (a,) * 6,
        ]
        at = scene(memory, textures=len(lists), records=0, special=0.0, share=0.0, each=6)
        for t, owners in enumerate(lists):
            for record, owner in zip(reversed(memory.records[6 * t:6 * t + 6]), owners, strict=True):
                memory.word(memory.get(record) + 4, owner)
                memory.word(record + 8, owner)
        keys = memory.alloc(4 * max(1, len(queue)))
        for n, owner in enumerate(queue):
            memory.word(keys + 4 * n, owner)
        memory.word(at + SCENE_REMOVALS, keys)
        memory.word(at + SCENE_REMOVALS + 4, keys + len(queue) * 4)
        states = []
        for exe in (original, patched):
            machine = Machine(exe, memory)
            machine.call(REMOVE, 0, argument=at)
            states.append(machine.memory())
        assert states[0] == states[1], (queue, differences(states[0][0], states[1][0]))
    print("Pending owners: empty, duplicates, collisions, retained prefix and adjacent frees in both orders: PASS")


def cut_dispatch(patched):
    """Run the count, dispatch hook and empty branch in process_streaming.
    Each marker fills the whole request so a partial swap also fails."""
    memory = Memory(2049)
    at = scene(memory, 0, 0, False)
    first, vector = memory.alloc(0x64 * 2048), at + 0x98054C
    machine = Machine(patched, memory)
    m = machine.emu
    for target in (0x154430, 0x1548D3):
        m.hook_add(UC_HOOK_CODE, lambda uc, *_: uc.emu_stop(), begin=target, end=target)

    def row(i, old, new, fmt=0x46, layers=1):
        block = bytearray([i & 255] * 0x64)
        struct.pack_into("<III", block, 0, i, old, new)
        w, r = 2 << new, 2 << old
        struct.pack_into("<6I", block, 0x14, layers, fmt, w, w, r, r)
        return bytes(block)

    def run(x, rows=(), swaps=(), key=vector, the_scene=at):
        table = b"".join(rows)
        m.mem_write(key, struct.pack("<II", first, first + len(table)))
        m.mem_write(first - 4, b"left" + table + b"tail")
        m.mem_write(STACK + 0x108, struct.pack("<I", the_scene))     # process_streaming's argument, by which a cut is a scene's
        m.mem_write(STACK + 0x110, struct.pack("<fff", x, 12.5, 1.0))
        m.mem_write(at + 0x2AE1B8, b"\x01")
        registers = {UC_X86_REG_EDI: at, UC_X86_REG_ESI: key, UC_X86_REG_EBP: STACK + 0x100,
                     UC_X86_REG_ESP: STACK, UC_X86_REG_EBX: len(rows), UC_X86_REG_EDX: 0}
        for reg, value in registers.items():
            m.reg_write(reg, value)
        m.emu_start(0x15441E, STOP, count=3_000_000)
        assert m.reg_read(UC_X86_REG_EIP) == (0x154430 if rows else 0x1548D3)
        assert all(m.reg_read(reg) == value for reg, value in registers.items())
        assert m.mem_read(at + 0x2AE1B8, 1) == b"\0"
        expected = list(rows)
        for a, b in swaps:
            expected[a], expected[b] = expected[b], expected[a]
        assert m.mem_read(first - 4, len(table) + 8) == b"left" + b"".join(expected) + b"tail", (x, len(rows), swaps)

    batch = [row(0, 9, 8), row(1, 8, 9), row(2, 9, 8), row(3, 5, 6), row(4, 5, 7), row(5, 5, 7, 0x4C)]
    run(0, batch)                           # first launch
    run(2, batch)
    run(2, batch)                           # exactly two metres
    run(14)                                 # cut detected on an empty dispatch
    run(14, batch, [(0, 4), (2, 5)])        # answer for the new eye
    run(14, batch)                          # consumed once
    run(2, batch)
    run(14, batch)                          # cut again while the old answer arrives
    run(14)
    run(14, batch)                          # an empty answer also consumes the cut
    run(2)
    run(2, batch, key=vector + 16, the_scene=at + 16)   # another scene
    run(14)
    run(2)
    machine.clear(at, memory.alloc(4))
    run(2, batch)                           # a new match reuses the address
    run(14)
    run(14, batch[:1] + batch[-2:])         # already fits in four uploads
    run(2)
    run(2, [row(0, 6, 5)] * 4 + [row(1, 5, 7)])  # more work than the reduction
    run(14)
    run(14, [row(0, 9, 8)] * 4 + [row(1, 5, 7, layers=2), row(2, 5, 7, fmt=0)])
    run(2)
    full = [row(i, 9, 8) for i in range(2040)] + [row(i, 5, 7) for i in range(2040, 2048)]
    run(2, full, [(i, 2040 + i) for i in range(4)])
    print("Streaming dispatch after camera cuts, including empty, stale and full batches: PASS")


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    patched, _ = base.build(original, "section", code, None, late_join)
    cut_dispatch(patched)
    checks = 0

    def updated(memory, at, control=0x27F, what=None):
        """The update in both exes on the same scene: every byte the same; the build walks the
        pool's slots from POOL_WALK_FROM records in use, else the lists. Returns the state."""
        states = []
        for exe in (original, patched):
            machine = Machine(exe, memory)
            walked = machine.pool_walked(at)
            machine.call(UPDATE, at, control)
            states.append(machine.memory())
            assert walked() == (exe is patched and Pool(memory, at).used() >= POOL_WALK_FROM), (what, exe is patched)
        assert states[0] == states[1], (what, hex(control), differences(states[0][0], states[1][0]))
        return states[0]

    # Streaming records: random and special values, both control words; by the lists and by the pool.
    walks = {"the lists": 0, "the pool": 0}
    shapes = [dict(textures=40, records=160)] * 8 + [dict(textures=40, records=700)] * 4    # 700: over two chunks of 256
    shapes += [dict(textures=60, records=1500)] * 3 + [dict(textures=120, records=3000)] * 2
    shapes += [dict(textures=31, records=0, each=33), dict(textures=32, records=0, each=32)]   # 1023 and 1024 records
    shapes += [dict(textures=50, records=1400, slots=2048, full=True)]
    for seed, shape in enumerate(shapes):
        memory = Memory(seed)
        at = scene(memory, special=0.15 if seed % 3 else 0.5, **shape)
        used = Pool(memory, at).used()
        assert used == len(memory.records) and (shape.get("each") is None or used in (1023, 1024)), (seed, used)
        if shape.get("full"):
            zero = [slot for slot in Pool(memory, at).free() if memory.get(slot) == 0]
            assert zero and zero[0] < max(memory.records), "a free slot of link 0 below the last record"
        for control in (0x27F, 0x37F):
            state = updated(memory, at, control, seed)
            assert state[0] != bytes(memory.data), "the records written"
            walks["the pool" if used >= POOL_WALK_FROM else "the lists"] += 1
            checks += 1
    for empty in ("zeros", "begin == end"):
        memory = Memory(99)
        at = scene(memory, textures=0, records=0, special=0.0)
        holder = at + SCENE_STREAMABLE
        memory.word(holder, 0 if empty == "zeros" else holder + 0x100)
        memory.word(holder + 4, 0 if empty == "zeros" else holder + 0x100)
        assert updated(memory, at, what=empty) == (bytes(memory.data), bytes(memory.edge)), empty
        checks += 1
    print(f"update_streaming_data: {checks} scenes, every byte the same in the original and the build "
          f"({walks['the lists']} the build walks by the lists, {walks['the pool']} by the pool's slots)")
    for seed, waiting in enumerate(("in flight", "loaded", "in flight", "loaded")):
        memory = Memory(200 + seed)
        at = scene(memory, textures=40, records=160, special=0.15, waiting=waiting)
        states = []
        for exe in (original, patched):
            machine = Machine(exe, memory)
            machine.call(UPDATE, at)
            states.append(machine.memory())
        assert states[0][0] != bytes(memory.data), "the original writes the records"
        assert states[1] == (bytes(memory.data), bytes(memory.edge)), (waiting, "the build writes nothing")
    print("update_streaming_data: 4 scenes with a texture in flight or loaded, the build writes nothing")

    ordered_removals(original, patched)

    # The pending removals: every record of the owners to remove leaves every list, onto the pool;
    # then the update over what is left (the last four: enough records for the pool's walk).
    for seed in range(12):
        memory = Memory(300 + seed)
        at = scene(memory, textures=30 if seed < 8 else 100, records=150 if seed < 8 else 2500, special=0.1, share=0.5)
        keys = memory.alloc(4 * 8)
        owners = memory.rng.sample(memory.owners, min(seed % 8, len(memory.owners))) + [0x5A5A5A5A]
        for n, owner in enumerate(owners):
            memory.word(keys + 4 * n, owner)
        memory.word(at + SCENE_REMOVALS, keys)
        memory.word(at + SCENE_REMOVALS + 4, keys + 4 * len(owners))
        empty = memory.alloc(4)
        memory.word(at + SCENE_PROXIES, empty)            # no proxy to free: the second loop finds none
        memory.word(at + SCENE_PROXIES + 4, empty)
        states = []
        for exe in (original, patched):
            machine = Machine(exe, memory)
            if seed == 0 and exe is patched:
                # Only an absent owner was queued: no store but the scene's queue, cleared, and
                # its worker's state (both past the records' pool; every texture, proxy and
                # instance is past the scene).
                def unexpected_store(emu, access, address, size, value, user):
                    raise AssertionError(f"absent texture owner caused a store at {address:#x}")
                machine.emu.hook_add(UC_HOOK_MEM_WRITE, unexpected_store, begin=DATA, end=at + SCENE_REMOVALS - 1)
                machine.emu.hook_add(UC_HOOK_MEM_WRITE, unexpected_store, begin=at + SCENE_SIZE, end=DATA + DATA_SIZE - 1)
            machine.call(REMOVE, 0, argument=at)
            states.append(machine.memory())
        assert states[0] == states[1], (seed, differences(states[0][0], states[1][0]))
        left = memory.after(states[0])
        assert seed % 8 == 0 or Pool(left, at).used() < Pool(memory, at).used(), "records removed"
        assert seed < 8 or Pool(left, at).used() >= POOL_WALK_FROM, "enough left for the pool's walk"
        assert updated(left, at, what=("after the removal", seed))[0] != states[0][0], "the records written"
    print("process_pending_remove_texture_instances: 12 scenes, every byte the same in the original and the build, "
          "and after the update of what is left")

    # clear_streaming: the original drops the records and the proxies; the build frees both.
    for seed, shape in enumerate((dict(textures=20, records=120), dict(textures=60, records=1500),
                                  dict(textures=100, records=3000), dict(textures=0, records=0))):
        memory = Memory(400 + seed)
        at = scene(memory, special=0.1, **shape)
        pool = Pool(memory, at)
        records, proxies, slots = memory.records, memory.proxies + [0], memory.get(at + RECORDS_SLOTS)
        memory.rng.shuffle(proxies)                           # a 0 among them: a proxy whose allocation failed
        vector, allocator = memory.alloc(4 * len(proxies)), memory.alloc(0x40)
        for n, proxy in enumerate(proxies):
            memory.word(vector + 4 * n, proxy)
        memory.word(at + SCENE_PROXIES, vector)
        memory.word(at + SCENE_PROXIES + 4, vector + 4 * len(proxies))
        table, table_end = memory.get(at + SCENE_STREAMABLE), memory.get(at + SCENE_STREAMABLE + 4)
        assert pool.used() == len(records) and len(pool.free()) == slots - len(records)
        states = {}
        for name, exe in (("original", original), ("build", patched)):
            machine = Machine(exe, memory)
            freed = machine.clear(at, allocator)
            states[name] = after = memory.after(machine.memory())
            assert after.get(at + SCENE_STREAMABLE + 4) == after.get(at + SCENE_STREAMABLE) == table, "no texture left"
            assert after.get(at + SCENE_PROXIES + 4) == after.get(at + SCENE_PROXIES) == vector, "no proxy left"
            if exe is original:
                # every record still taken, on no list any more; no proxy freed
                assert freed == [] and Pool(after, at).used() == len(records), (seed, len(freed))
                assert sorted(Pool(after, at).free()) == sorted(pool.free())
            else:
                assert Pool(after, at).used() == 0, (seed, "no slot taken")
                assert Pool(after, at).free() == [at + RECORDS_FIRST + RECORD * n for n in range(slots)], "every slot free, in order"
                assert sorted(freed) == sorted((allocator, proxy) for proxy in proxies if proxy), (seed, "each proxy once")
                assert all(after.get(texture + 0x110) == 0 for texture in range(table, table_end, 0x148))
        # every other byte the same: the build wrote the pool (its list, its count, the freed
        # records' first words) and the dropped textures' lists
        ours = [(at + RECORDS_FREE, at + RECORDS_FIRST + RECORD * slots)]
        ours += [(texture + 0x110, texture + 0x114) for texture in range(table, table_end, 0x148)]
        for name in states:
            for begin, end in ours:
                states[name].put(begin, bytes(end - begin))
        assert states["original"].data == states["build"].data, (seed, differences(states["original"].data, states["build"].data))
        # a new match's textures from the pool the build left, and the update on them
        again = memory.after(machine.memory())
        gather(again, at, textures=80, records=2000, special=0.1)
        assert Pool(again, at).used() == len(again.records) >= POOL_WALK_FROM
        assert updated(again, at, what=("after the clear", seed))[0] != bytes(again.data), "the records written"
    print("clear_streaming: 4 scenes; the original leaves every listed record taken in the pool and frees no proxy; "
          "the build gives every one back (the pool's count 0, its free list every slot in order) and frees each proxy "
          "once, every other byte the same; the update on textures gathered after it the same in both")

    # The registry's texture memory.
    sums = 0
    for seed in range(12):
        memory = Memory(1000 + seed)
        manager, total = registry(memory, count=rng_count(seed))
        for exe in (original, patched):
            machine = Machine(exe, memory)
            assert machine.call(TEXTURE_MEMORY, manager) == total, (seed, exe is patched)
            assert machine.memory() == (bytes(memory.data), bytes(memory.edge)), "nothing written"
            sums += 1
    memory = Memory(77)
    manager, total = registry(memory, count=0, edge=False)
    for exe in (original, patched):
        assert Machine(exe, memory).call(TEXTURE_MEMORY, manager) == total == 0
        sums += 1
    print(f"get_texture_video_memory_size: {sums} registries, the same sum in the original and the build")
    for seed in range(3):
        memory = Memory(1100 + seed)
        manager, total = registry(memory, count=rng_count(seed + 4))
        assert Machine(original, memory).call(TEXTURE_MEMORY, manager, shown=False) == total
        machine = Machine(patched, memory)
        assert machine.call(TEXTURE_MEMORY, manager, shown=False) == 0, seed
        assert machine.memory() == (bytes(memory.data), bytes(memory.edge)), "nothing written"
    print("get_texture_video_memory_size: 3 registries, the statistics not drawn: 0 in the build")

    # The statistics' two sums over the texture pools.
    def words(state, statistics):
        return tuple(struct.unpack_from("<I", state[0], statistics + offset - DATA)[0] for offset in (POOL_USED, POOL_TOTAL))

    for seed, counts in enumerate(([], [0], [1], [7, 0, 3], [40] * 30, [100] * 100)):
        memory = Memory(1200 + seed)
        manager, statistics, sums = pools(memory, counts)
        untouched = (bytes(memory.data), bytes(memory.edge))
        runs = {}
        for name, exe, shown in (("original", original, True), ("original, not drawn", original, False),
                                 ("build", patched, True), ("build, not drawn", patched, False)):
            machine = Machine(exe, memory)
            machine.count(True)
            registers, entered = machine.pool_sums(manager, statistics, shown)
            runs[name] = (registers, entered, machine.memory(), machine.counted)
        registers, entered, state, counted = runs["original"]
        assert entered == [OCCUPIED, ALLOCATED] and words(state, statistics) == sums, (seed, entered)
        assert registers == (STACK + 4, manager, 0x51510000, 0x51510001), seed
        assert runs["original, not drawn"][:3] == runs["build"][:3] == (registers, entered, state), (seed, "drawn or the original")
        quiet = runs["build, not drawn"]
        assert quiet[:3] == (registers, [], untouched), (seed, "the build, not drawn: no sum, nothing written")
    none = Memory(1299)
    manager, statistics, _ = pools(none, None)
    for exe, shown in ((original, True), (patched, True), (patched, False)):
        machine = Machine(exe, none)
        after = ((STACK + 4, manager, 0x51510000, 0x51510001), [])
        assert machine.pool_sums(manager, statistics, shown) == after, "a manager without pools"
        assert machine.memory() == (bytes(none.data), bytes(none.edge))
    print("the statistics' texture pool sums: 6 pool maps, the statistics drawn: the same two sums and registers in "
          "the original and the build; not drawn: the build sums nothing, writes nothing and goes on as the "
          "original does without pools")
    print(f"100 pools of 100 slots: {runs['original'][3]} instructions in the original, {runs['build'][3]} in the "
          f"build with the statistics drawn, {quiet[3]} with them not drawn")

    # A match's size, counted.
    memory = Memory(4242)
    at = scene(memory, textures=1000, records=9000, special=0.0)
    keys = memory.alloc(4)
    memory.word(keys, memory.owners[len(memory.owners) // 2])
    memory.word(at + SCENE_REMOVALS, keys)
    memory.word(at + SCENE_REMOVALS + 4, keys + 4)
    manager, total = registry(memory, count=3000, game=True)
    counts = {}
    for name, exe in (("original", original), ("build", patched)):
        machine = Machine(exe, memory)
        machine.count(True)
        machine.call(UPDATE, at)
        update = machine.counted
        assert machine.call(TEXTURE_MEMORY, manager) == total
        memory_counted = machine.counted
        machine.call(REMOVE, 0, argument=at)
        counts[name] = (update, memory_counted, machine.counted)
    (u0, t0, r0), (u1, t1, r1) = counts["original"], counts["build"]
    print(f"a frame of 1000 streamable textures, 9000 records: update_streaming_data {u0} instructions in the "
          f"original, {u1} in the build ({u1 / u0:.0%})")
    print(f"one owner removed from them: process_pending_remove_texture_instances {r0} instructions in the "
          f"original, {r1} in the build ({r1 / r0:.0%})")
    print(f"a registry of 3000 textures: get_texture_video_memory_size {t0} instructions in the original, "
          f"{t1} in the build ({t1 / t0:.0%})")


def rng_count(seed):
    return (1, 2, 3, 7, 31, 64, 200, 500, 1, 15, 100, 300)[seed]


if __name__ == "__main__":
    main()
