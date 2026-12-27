"""Collect a movie's drawings while it updates them, in the original and the build.

    python check_scaleform_drawing_update_026g.py <original survarium.exe>

Runs both of the game's walks over a movie's drawings (MovieImpl::Advance's and
UpdateAllDrawingContexts') on its own UpdateRenderNode, GetSize, Release and
destructors. A collection drops the owners' references inside the mesh
provider's constructor: the dump of 2026-12-26 has the drawing destroyed after
the provider's AddRef of the shape (0x58F1D8) and before 0x57A2B2. That
constructor, the heaps and the render tree's nodes are stand-ins.
"""
import os
from itertools import product
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_INVALID, UcError
from unicorn import x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import RETURN, STACK, base, image

UPDATE, UPDATE_ALL, RELEASE_NTS = 0x57A1E0, 0x512680, 0x505C90
ADVANCE_WALK, ADVANCE_PAST = 0x51FE17, 0x51FE47
CRASH = (0x511378, 0x90)                       # the report's address and what it read
DRAWING_VTABLE, GLOBAL_HEAP, XADD_IMPORT = 0x8C242C, 0xAF30E0, 0x870094
# What the walk calls outside the drawings: the movie heap's and the global
# heap's methods, the render tree's nodes and the shape's own data.
PUSH_BACK, PROVIDER, CREATE_ENTRY, SET_SHAPE, INSERT, DESTROY_ENTRY = (
    0x577F50, 0x58F180, 0x51B7A0, 0x5114A0, 0x57ADC0, 0x50FB90)

DATA = 0x22000000
MOVIE, PAGES, DRAWINGS, OBJECTS, POOL = (DATA + n for n in (0, 0x8000, 0x10000, 0x11000, 0x20000))
HEAP, HEAP_VTABLE, SHAPE_VTABLE, PROVIDER_VTABLE, VICTIMS = (OBJECTS + n for n in (0, 0x100, 0x200, 0x300, 0x400))
ALLOCATE, FREE, FALSE, DELETE, PLAIN, XADD = (RETURN + 16 * n for n in range(1, 7))
SENTINEL = MOVIE + 0x3F88
COUNT, DIRTY = 3, 0x80
SAVED = (x.UC_X86_REG_EBX, x.UC_X86_REG_ESI, x.UC_X86_REG_EDI, x.UC_X86_REG_EBP)


class Movie:
    def __init__(self, data):
        self.cpu = cpu = image(data)
        cpu.mem_map(DATA, 0x40000)
        for at, code in ((ALLOCATE, "c20800"), (FREE, "c20400"), (FALSE, "30c0c3"), (DELETE, "c20400"), (PLAIN, "c3"),
                         (XADD, "8b5424048b442408f00fc102c20800"), (PUSH_BACK, "c20400"), (CREATE_ENTRY, "c3"),
                         (SET_SHAPE, "c20400"), (INSERT, "c20800"), (DESTROY_ENTRY, "c3")):
            cpu.mem_write(at, bytes.fromhex(code))
        # The provider's constructor: Release each victim (a list ended by 0), return this.
        call = struct.pack("<i", RELEASE_NTS - (PROVIDER + 18))
        cpu.mem_write(PROVIDER, b"\x60\xbe" + struct.pack("<I", VICTIMS) + b"\xad\x85\xc0\x74\x09\x89\xc1\xe8" + call
                      + b"\xeb\xf2\x61\x89\xc8\xc2\x08\x00")
        self.word(XADD_IMPORT, XADD)
        self.word(GLOBAL_HEAP, HEAP)
        self.word(HEAP, HEAP_VTABLE)
        self.word(HEAP_VTABLE + 0x28, ALLOCATE)
        self.word(HEAP_VTABLE + 0x30, FREE)
        self.word(SHAPE_VTABLE, DELETE)
        self.word(SHAPE_VTABLE + 4, FALSE)
        self.word(PROVIDER_VTABLE + 8, PLAIN)
        for at, what in ((ALLOCATE, self.allocate), (FREE, self.free), (UPDATE, self.update), (PROVIDER, self.provide),
                         (CREATE_ENTRY, self.create_entry), (INSERT, self.insert), (DESTROY_ENTRY, self.destroy_entry)):
            cpu.hook_add(UC_HOOK_CODE, lambda c, a, s, u, what=what: what(), begin=at, end=at)
        cpu.hook_add(UC_HOOK_MEM_INVALID, self.fault)

    def word(self, address, value):
        self.cpu.mem_write(address, struct.pack("<I", value))

    def read(self, address):
        return struct.unpack("<I", self.cpu.mem_read(address, 4))[0]

    def argument(self, n):
        return self.read(self.cpu.reg_read(x.UC_X86_REG_ESP) + 4 * n)

    def this(self):
        return self.cpu.reg_read(x.UC_X86_REG_ECX)

    # The surroundings.

    def allocate(self):
        size, at = self.argument(1), self.pool
        self.cpu.mem_write(at, bytes(size))
        self.pool += (size + 0xFF) & ~0xFF
        self.cpu.reg_write(x.UC_X86_REG_EAX, at)

    def free(self):
        at = self.argument(1)
        if at in self.drawings:
            self.events.append(("freed", self.drawings.index(at)))
            if self.poison:
                self.cpu.mem_write(at, b"\xdd" * 0xA0)

    def update(self):
        self.updating = self.drawings.index(self.this())
        self.events.append(("updated", self.updating))

    def provide(self):
        provider, shape = self.this(), self.argument(1)
        self.word(provider + 8, PROVIDER_VTABLE)
        self.word(shape + 4, self.read(shape + 4) + 1)
        victims = self.victims if self.updating == self.during else ()
        self.cpu.mem_write(VICTIMS, struct.pack(f"<{len(victims) + 1}I", *(self.drawings[v] for v in victims), 0))

    def create_entry(self):
        self.word(self.pool + 4, 1)
        self.cpu.reg_write(x.UC_X86_REG_EAX, self.pool)
        self.pool += 0x100

    def insert(self):
        assert self.this() == self.container(self.updating)
        node = self.argument(2)
        self.word(node + 4, self.read(node + 4) + 1)   # the container's reference
        self.events.append(("inserted", self.updating))

    def destroy_entry(self):
        page = self.this() & ~0xFFF
        self.word(self.read(page + 0x10) + 0x14, 0)    # as the dump has the drawing's container

    def fault(self, cpu, access, address, size, value, user):
        self.faulted = (cpu.reg_read(x.UC_X86_REG_EIP), address)
        return False

    # A movie of COUNT drawings, each with a shape and a container of its own.

    @staticmethod
    def container(i):
        return PAGES + 0x2000 * i + 0x1C

    def run(self, walk, dirty, during, victims, poison):
        cpu = self.cpu
        self.events, self.faulted, self.pool, self.poison = [], None, POOL, poison
        self.during, self.victims = during, victims
        self.drawings = [DRAWINGS + 0x100 * i for i in range(COUNT)]
        ring = [SENTINEL, *self.drawings, SENTINEL]
        self.word(SENTINEL + 0xC, ring[1])
        self.word(SENTINEL + 8, ring[-2])
        for i, at in enumerate(self.drawings):
            page, snapshot, tree, shape = (PAGES + 0x2000 * i, PAGES + 0x2000 * i + 0x1000,
                                           OBJECTS + 0x1000 + 0x400 * i, OBJECTS + 0x1200 + 0x400 * i)
            cpu.mem_write(at, bytes(0xA0))
            for offset, value in ((0, DRAWING_VTABLE), (4, 1), (8, ring[i]), (0xC, ring[i + 2]), (0x10, HEAP),
                                  (0x14, self.container(i)), (0x18, HEAP), (0x20, shape),
                                  (0x9C, 1 | (DIRTY if i in dirty else 0))):
                self.word(at + offset, value)
            self.word(page + 0x10, snapshot)
            self.word(snapshot + 0x14, tree)
            self.word(self.container(i) + 4, 1)
            self.word(tree + 0x90, 0)
            self.word(shape, SHAPE_VTABLE)
            self.word(shape + 4, 1)
        sp = STACK + 0x8000
        self.word(sp, RETURN)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_ECX, MOVIE)
        for register, value in zip(SAVED, (0x12340000, MOVIE, 0x12340002, 0)):
            cpu.reg_write(register, value)
        start, end = (ADVANCE_WALK, ADVANCE_PAST) if walk == "advance" else (UPDATE_ALL, RETURN)
        try:
            cpu.emu_start(start, end, count=20000)
        except UcError:
            return None
        assert cpu.reg_read(x.UC_X86_REG_EIP) == end
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + (0 if walk == "advance" else 4)
        assert cpu.reg_read(x.UC_X86_REG_ESI) == MOVIE and cpu.reg_read(x.UC_X86_REG_EBP) == 0
        if walk == "all":
            assert [cpu.reg_read(r) for r in SAVED] == [0x12340000, MOVIE, 0x12340002, 0]
        self.whole()
        return self.events

    def whole(self):
        """The list holds the drawings not freed, both ways, each with its owner's reference alone."""
        freed = {i for what, i in self.events if what == "freed"}
        kept = [at for i, at in enumerate(self.drawings) if i not in freed]
        for link, order in ((0xC, kept), (8, kept[::-1])):
            at, seen = self.read(SENTINEL + link), []
            while at != SENTINEL:
                assert len(seen) < COUNT
                seen.append(at)
                at = self.read(at + link)
            assert seen == order
        assert all(self.read(at + 4) == 1 for at in kept)


def expected(dirty, during, victims):
    """Each dirty drawing updated once unless collected before its turn; the one
    being updated freed after its update, every other victim at the collection."""
    events, gone = [], set()
    for i in range(COUNT):
        if i not in dirty or i in gone:
            continue
        events.append(("updated", i))
        if i == during:
            events += [("freed", v) for v in victims if v != i]
            gone |= set(victims)
        events.append(("inserted", i))
        if i == during and i in victims:
            events.append(("freed", i))
    return events


def check(original, patched):
    stock, build = Movie(original), Movie(patched)
    subsets = [tuple(i for i in range(COUNT) if bits >> i & 1) for bits in range(1 << COUNT)]
    crashes = passes = 0
    for walk, dirty, during, victims in product(("advance", "all"), subsets, range(COUNT), subsets):
        if during not in dirty and victims:
            continue                                   # no update, so no collection in it
        want = expected(dirty, during, victims)
        got = build.run(walk, dirty, during, victims, poison=True)
        assert got == want, (walk, dirty, during, victims, got, build.faulted)
        passes += 1
        got = stock.run(walk, dirty, during, victims, poison=False)
        if during in victims:
            assert got is None and stock.faulted == CRASH, (walk, dirty, during, victims, got, stock.faulted)
            crashes += 1
        else:
            assert got == want, (walk, dirty, during, victims, got, stock.faulted)
    assert crashes and passes > crashes
    return passes, crashes


if __name__ == "__main__":
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    passes, crashes = check(original, patched)
    print(f"Scaleform drawings held in their update: {passes} walks passed; the original read "
          f"{CRASH[1]:#x} at {CRASH[0]:#x} in the {crashes} that collect the drawing being updated")
