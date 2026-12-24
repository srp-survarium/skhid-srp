#!/usr/bin/env python3
"""Exercise patch 87's shared semantic validator at both native world loads.

    python check_world_check_026g.py ORIGINAL_EXE [--drift VERDICTS.tsv]

Uses current player pickup records, statistics and rules. Valid snapshots preserve
stock call arguments/registers; refusals consume the reader and close once. The
host drift file is srp-validate's drift_dump (including inferred match context).
Native deserialization/resource creation are stubbed: this is a boundary check,
not evidence that a complete match or weapon resource cook succeeded.
The standalone boundary check stops immediately after native deserialize,
before the successful-load receipt and memory/module/executable reporting.
The shared Run fixture still defaults to the later endpoint for its receipt
lifecycle consumers; rejected worlds retain their full rejection path here.
Each section may pass the original's inline buffer (patch 98 grows them); the body
stops at 0xF000 bytes. Each load leaves one World entry in the crash report's ring.
"""
import argparse
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

from check_arms_race_026g import OPTIONS_READ, OPTIONS_READ_PAST, ladder
from check_blackout_026g import srpx
import patch_026g as base

MISSION_MODE = 200                      # srp_validate::mode::MISSION
RAW_SITE, UNPACKED_SITE = 0x27C0FF, 0x27C0D0
LOAD, LOADED, EPILOGUE, CLOSE = 0x2D0B70, 0x27C11B, 0x27C1E0, 0x27A790
DESERIALIZED = 0x27C116  # both native load calls return here, before world_load.loaded
CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870048, 0x870108, 0x870040   # the import slots
QPC, QPF = 0x870158, 0x870150                                            # QueryPerformanceCounter / -Frequency
# GetTickCount (engine_get_tick_count) and GetCurrentProcessId, a constant: a
# clock read from the wrong slot stands still, and its refusals' log lines
# after the first are dropped (each case expects one).
TICK_COUNT, PROCESS_ID = 0x870090, 0x8701B8
# Imports that find nothing here (their slot: their arguments, their answer): the hooks after the
# receipt at a world's load (patches 125, 126 and 218) find no memory region, no module and no file.
ABSENT = {0x870168: (3, 0),            # VirtualQuery(address, &info, size)
          0x87003C: (1, 0),            # GetModuleHandleA(name)
          0x870238: (2, 0xFFFFFFFF)}   # FindFirstFileA(pattern, &data): INVALID_HANDLE_VALUE
BREADCRUMB_CHECK = int.from_bytes(b"BRCS", "little")                     # vostok/breadcrumbs.rs CHECK
# The 0xE0 carriers a game sends on its match link, by their magic: a world receipt (patch 97,
# srp_validate::recovery::MAGIC), kept in `receipts`, or a client report (patch 126 on, report::MAGIC).
RECEIPT, REPORT = bytes([255] * 6 + [1, 0]), bytes([255] * 6 + [3, 0])
CLIENT, GAME, READER = 0x40000000, 0x40400000, 0x40500000
WORLD, STACK, STUBS = 0x41000000, 0x42000000, 0x43000000
HOLDER, POOL, PACKET = 0x44000000, 0x44100000, 0x44200000
# The match's animations registry (`pvp_match` +19238h): its ids' vector at +E044h..+E048h, numbered
# (+10050h) by the match's load. Patch 87 bounds a world's clip ids by its count; this one numbers
# every id a node record's 10 bits hold, unless a case says otherwise.
REGISTRY, CLIP_IDS = 0x45000000, 0x400
# The stack below the handler's frame. The game runs it on its logic thread, whose stack is 2 MiB
# (patch 128). Checking a live battery world (mode 2, 10 batteries; srp_validate's battery rules)
# takes 0x8068 bytes of it, past the 0x7FD0 this harness used to give. Only the stack is mapped there.
WORLD_ROOM, STACK_ROOM = 0x20000, 0x40000
FRAME = STACK + 0x38000                    # the handler's EBP
CORE = GAME + 0x1F8                        # [client+1F1C40h] + 1F8h
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)
MUTATIONS = 16
# The sections' inline buffers in the original's history item (patch 98
# grows them), the state's cap and the body's (world-frame's MAX_BODY).
CAPS = (0x2400, 0xC00, 0x2000, 0x4000, 0x800, 0xC00)
STATE_CAP = 0x1000
MAX_BODY = 0xF000


class Run:
    """One exe's image under Unicorn, kept for every case (its translated
    code with it)."""

    # Set: each load is of an offer of its own, as the server sends them
    # (a refused world is answered with the next generation): the
    # generation the handler stores before the load (0x27C040) goes up by
    # one a load. A receipt is told once per generation.
    offers = None

    def __init__(self, data, *, loaded=LOADED):
        self.loaded = loaded
        self.refusal_log = None
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        self.mapped = []
        for name, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start, section = base.IMAGE_BASE + rva, name.rstrip(b"\0").decode()
            self.map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, f"the image's {section}")
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size, user in ((CLIENT, 0x200000, "CLIENT"), (GAME, 0x20000, "GAME"), (READER, 0x1000, "READER"),
                               (WORLD, WORLD_ROOM, "WORLD"), (STACK, STACK_ROOM, "STACK"), (STUBS, 0x1000, "STUBS"),
                               (HOLDER, 0x60000, "HOLDER"), (POOL, 0x1000, "POOL"), (PACKET, 0x1000, "PACKET"),
                               (REGISTRY, 0x11000, "REGISTRY")):
            self.map(at, size, f"check_world_check's {user}")
        self.word(GAME + 0x19238, REGISTRY)
        self.registry(CLIP_IDS)
        self.word(CLIENT + 0x1F1C40, GAME)
        self.word(CLIENT, STUBS + 0x100)
        # weapon_pickup's before_world_load asks the client its match
        # (network_client::match_options 0x219990, the vtable's +34h): the
        # options at the holder's +0Ch, their seed at +577B0h.
        self.word(STUBS + 0x100 + 0x34, 0x219990)
        self.word(STUBS + 0x150, STUBS + 0x80)
        emu.hook_add(UC_HOOK_CODE, self.player_lookup, begin=STUBS + 0x80, end=STUBS + 0x80)
        self.word(CLIENT+0x1F1C64, 2)
        self.word(CLIENT+0x1F1C68, 5)
        self.word(CLIENT+0x1F1C48, HOLDER)
        self.word(HOLDER, 0xA08864)
        self.word(HOLDER+0x577BC, 0x81234567)
        self.word(HOLDER+0x578B0, POOL)
        self.word(POOL+0x34, 100)
        self.has_ladder = False
        self.match_context()
        for slot, stub in ((CREATE_FILE, STUBS), (WRITE_FILE, STUBS + 0x10), (CLOSE_HANDLE, STUBS + 0x20),
                           (0x870118, STUBS + 0x30),  # GetCurrentThreadId, pickup cache's owner
                           (TICK_COUNT, STUBS + 0x40),  # pickup cache deadlines, refusals' limits
                           (QPC, STUBS + 0x50), (QPF, STUBS + 0x60),  # the crash report's ring
                           (PROCESS_ID, STUBS + 0x70)):
            self.word(slot, stub)
        for i, slot in enumerate(ABSENT):
            self.word(slot, STUBS + 0x300 + 0x10 * i)
            emu.hook_add(UC_HOOK_CODE, self.absent, begin=STUBS + 0x300 + 0x10 * i, end=STUBS + 0x300 + 0x10 * i,
                         user_data=ABSENT[slot])
        for address in (LOAD, CLOSE, 0x279FE0, 0x27A2A0, 0x7AC10, STUBS, STUBS + 0x10, STUBS + 0x20, STUBS + 0x30, STUBS + 0x40,
                        STUBS + 0x50, STUBS + 0x60, STUBS + 0x70):
            handle = emu.hook_add(UC_HOOK_CODE, self.stub, begin=address, end=address)
            if address == CLOSE: self.close_stub = handle
        for address in (self.loaded, EPILOGUE):
            emu.hook_add(UC_HOOK_CODE, self.stop, begin=address, end=address)

    def map(self, at, size, user):
        """Map `size` bytes at `at` for `user`. Every fixture built on this Run picks its addresses by
        hand, so a region another user holds already is refused, naming both."""
        for start, end, other in self.mapped:
            if at < end and start < at + size:
                raise ValueError(f"{user} at {at:#x}..{at + size:#x} overlaps {other} at {start:#x}..{end:#x}")
        self.emu.mem_map(at, size, UC_PROT_ALL)
        self.mapped.append((at, at + size, user))

    def registry(self, ids):
        """The registry numbered with `ids` pairs (their entries are never read)."""
        self.word(REGISTRY + 0xE044, REGISTRY + 0x1000)
        self.word(REGISTRY + 0xE048, REGISTRY + 0x1000 + 4 * ids)
        self.emu.mem_write(REGISTRY + 0x10050, b"\x01")

    def read_ladder_options(self, enabled):
        # Give the native options-read hook a ladder, as when a game enters mode 20.
        options = HOLDER + 0xC
        self.emu.mem_write(options + 0x577B5, bytes([4]))
        block = srpx((11, ladder())) if enabled else srpx()
        self.emu.mem_write(WORLD, block)
        for i, value in enumerate((WORLD, WORLD, len(block))):
            self.word(FRAME - 0x2C + 4 * i, value)
        world = GAME + 0x10000
        self.word(world, world + 0x8000)
        self.word(world + 0x14, world + 0x1000)
        for reg, value in ((UC_X86_REG_ESI, options), (UC_X86_REG_EBP, FRAME),
                           (UC_X86_REG_EDI, world), (UC_X86_REG_ESP, FRAME - 0x100)):
            self.emu.reg_write(reg, value)
        self.emu.emu_start(OPTIONS_READ, OPTIONS_READ_PAST, count=200000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == OPTIONS_READ_PAST

    def match_context(self, mode=4, batteries=0, points=3):
        if self.has_ladder != (mode == 20):
            self.read_ladder_options(mode == 20)
            self.has_ladder = mode == 20
        table, rule, respawn = GAME+0x1a000, GAME+0x1b000, GAME+0x1c000
        self.word(CORE+0x18824, table)
        self.word(CORE+0x18828, table+8)
        self.word(table, rule)
        self.word(table+4, respawn)
        # A mission has no rule object of its mode: its options name it.
        self.word(rule, {2:0xA06AB4,3:0xA06C04,4:0xA06CBC,5:0xA06A54,20:0,MISSION_MODE:0}[mode])
        self.word(rule+0x10c, {5:5,20:7}.get(mode, 0))
        self.word(rule+0x110, table+0x100)
        self.word(rule+0x114, table+0x100+batteries*4)
        self.word(respawn, 0xA06D1C)
        self.word(respawn+0x194, 0 if mode == 20 else points)
        self.word(respawn+0x198, 0)
        self.word(respawn+0x19c, points if mode == 20 else 0)

    def player_lookup(self, emu, address, size, _):
        # Pickup preparation still runs; this fixture has no loaded players
        # or gun resources. Native cooking is tested by the pickup harness.
        sp = emu.reg_read(UC_X86_REG_ESP)
        out = self.read(sp+4)
        self.word(out, 0)
        emu.reg_write(UC_X86_REG_EAX, out)
        emu.reg_write(UC_X86_REG_ESP, sp+12)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        if address == LOAD:                 # (core, reader, 1, 8), ret 10h
            reader = args[1]
            self.calls.append(("load", tuple(args[:4]), tuple(self.read(reader + 4 * i) for i in range(3))))
            pops, result = 16, 1
        elif address == 0x279FE0:
            assert emu.reg_read(UC_X86_REG_ECX) == HOLDER and args[0] == 0xe0
            self.packet_allocations = getattr(self, 'packet_allocations', 0) + 1
            self.word(PACKET+0x98, 0x40)
            pops, result = 4, PACKET
        elif address == 0x7AC10:
            assert args[0] == PACKET+0x2a8
            self.pending_packet = bytes(emu.mem_read(args[1], emu.reg_read(UC_X86_REG_EDI)))
            pops, result = 8, 0
        elif address == 0x27A2A0:
            assert emu.reg_read(UC_X86_REG_ECX) == HOLDER and args[0] == PACKET
            assert not self.read(PACKET+0x98) & 0x40
            carrier = self.pending_packet
            if carrier[:8] == RECEIPT and len(carrier) == 20:
                self.receipts.append(carrier)
            else:
                assert carrier[:8] == REPORT, carrier[:16].hex()
            pops, result = 4, 0
        elif address == CLOSE:              # thiscall (reason), ret 4
            self.calls.append(("close", emu.reg_read(UC_X86_REG_ECX), args[0]))
            pops, result = 4, 0
        elif address == STUBS:              # CreateFileA: 7 arguments, a handle
            pops, result = 28, 0x1234
        elif address == STUBS + 0x10:       # WriteFile(file, bytes, size, &written, 0)
            self.lines.append(bytes(emu.mem_read(args[1], args[2])))
            self.word(args[3], args[2])
            pops, result = 20, 1
        elif address == STUBS + 0x30:        # GetCurrentThreadId
            pops, result = 0, 1
        elif address == STUBS + 0x70:        # GetCurrentProcessId
            pops, result = 0, 4242
        elif address == STUBS + 0x40:        # GetTickCount
            self.ticks = getattr(self, 'ticks', 0) + getattr(self, 'tick_step', 100)
            pops, result = 0, self.ticks
        elif address in (STUBS + 0x50, STUBS + 0x60):   # QueryPerformanceCounter / -Frequency(&out)
            self.counter = getattr(self, "counter", 0) + 1
            value = self.counter if address == STUBS + 0x50 else 10_000_000
            self.emu.mem_write(args[0], struct.pack("<Q", value))
            pops, result = 4, 1
        else:                               # CloseHandle
            pops, result = 4, 1
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def absent(self, emu, address, size, stub):
        (count, answer), sp = stub, emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, answer)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * count)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def stop(self, emu, address, size, _):
        self.stopped = address
        emu.emu_stop()

    def start(self, at, regs, sp):
        self.calls, self.lines, self.stopped, self.receipts = [], [], None, []
        self.ticks = getattr(self, "ticks", 0) + getattr(self, "advance", 2000)
        if self.offers is not None:
            self.offers = (self.offers + 1) & 0xFF
            self.emu.mem_write(CLIENT + 0x1F1C68, bytes([self.offers]))
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            self.emu.emu_start(at, 0, count=20_000_000)
        except UcError as error:
            raise RuntimeError(f"native execution at {self.emu.reg_read(UC_X86_REG_EIP):#x}") from error
        kept = {reg: self.emu.reg_read(reg) for reg in KEPT}
        return self.stopped, kept, self.emu.reg_read(UC_X86_REG_ESP)

    def raw(self, state):
        """The raw load: the packet's reader at the world (after the
        generation and the flag)."""
        assert len(state) + 2 <= WORLD_ROOM
        self.emu.mem_write(WORLD, b"\x05\x00" + state)
        for i, value in enumerate((WORLD, WORLD + 2, len(state) + 2)):
            self.word(READER + 4 * i, value)
        regs = {UC_X86_REG_EDI: CLIENT, UC_X86_REG_ESI: READER, UC_X86_REG_EBP: FRAME,
                UC_X86_REG_EBX: WORLD + 2, UC_X86_REG_EAX: 0, UC_X86_REG_ECX: 0, UC_X86_REG_EDX: 0}
        stopped, kept, sp = self.start(RAW_SITE, regs, FRAME - 0x30)
        return stopped, kept, sp, self.read(READER + 4)

    def unpacked(self, state):
        """The unpacked load: the world in the frame's mutable buffer
        {allocator 0, begin, capacity 8000h, size}, ESI its begin, EDX its
        size, ECX the core, the arguments pushed (8, 1, the frame's reader,
        the core)."""
        assert len(state) <= WORLD_ROOM
        self.emu.mem_write(WORLD, state)
        for at, value in ((-0x24, 0), (-0x20, WORLD), (-0x1C, 0x8000), (-0x18, len(state)),
                          (-0x14, 0), (-0x10, 0), (-0xC, 0)):
            self.word(FRAME + at, value)
        sp = FRAME - 0x30 - 16
        for i, value in enumerate((CORE, FRAME - 0x14, 1, 8)):
            self.word(sp + 4 * i, value)
        regs = {UC_X86_REG_EDI: CLIENT, UC_X86_REG_ESI: WORLD, UC_X86_REG_EBP: FRAME,
                UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_EAX: FRAME - 0x14, UC_X86_REG_ECX: CORE,
                UC_X86_REG_EDX: len(state)}
        stopped, kept, sp = self.start(UNPACKED_SITE, regs, sp)
        return stopped, kept, sp, None


def body(blocks, sections, mask=None):
    """A body of `blocks` (slot, state, animation bytes or None) and six
    sections."""
    out = bytearray(struct.pack("<I", sum(1 << s for s, _, _ in blocks) if mask is None else mask))
    for _, state, animation in blocks:
        out += struct.pack("<H", len(state)) + state
        out += b"\x01" + animation if animation else b"\x00"
    for section in sections:
        out += struct.pack("<H", len(section)) + section
    return bytes(out)


def state(world, time=4500):
    return struct.pack("<I", time) + world


# The smallest tree a client decodes (world-frame's animation_validate): T = 11,
# no node (its 11 header bits), one time (the duration the native always pops,
# 0x3A9A64), the first matrix's 12 floats, not indexed: 465 bits, 59 bytes.
ANIMATION = bytes.fromhex("000b0000080000000006") + bytes(49)

def tree(ids):
    """A tree of one node whose intervals are the clips `ids` (world-frame's one_node_tree): one
    channel, no event, no operand; the duration time, the node's two floats and the matrix's 12."""
    bits = []
    def put(value, width):
        bits.extend((value >> i) & 1 for i in reversed(range(width)))
    put(1, 6); put(0, 1); put(1, 4); put(0, 4); put(0, 6); put(0, 2)
    put(0, 4); put(0, 1); put(len(ids) - 1, 1)
    for interval, clip in enumerate(ids):
        put(clip, 10); put(interval, 1)
    put(0, 1)
    for width in (1, 5, 2, 1, 3, 3, 2, 1, 1, 2):
        put(0, width)
    tree_bits = bits[:]
    bits.clear()
    put(len(tree_bits), 16)
    bits.extend(tree_bits)
    put(1, 10); put(0, 1); put(0, 32)
    put(0, 1); put(14, 10)
    for _ in range(14):
        put(0, 32)
    bits.extend([0] * (-len(bits) % 8))
    return bytes(int("".join(map(str, bits[i:i + 8])), 2) for i in range(0, len(bits), 8))


def sections(time=4500):
    # Twenty current zero-event PlayerStatistics (40 bytes each), then tail.
    statistics = bytes(40*20) + struct.pack('<HHBBBI',0,0,0,0,2,0)
    # Timelimit, respawn (three points), TDM, 20 kd records, blackboard flags.
    rules = struct.pack('<IIIB',0,time,0,3) + struct.pack('<II',0,42) + bytes(6)
    rules += struct.pack('<HHII',100,100,0,0) + bytes(5*20) + b'\xff\xff'
    effects = bytes(12) + struct.pack('<fI',1.0,0)
    return [bytes(16), statistics, b'', b'', rules, effects]


def bullets(count):
    # The section's header, its count at +12, then 69-byte records (place 0,
    # weapon slot 7, finite zero floats).
    records = b"".join(struct.pack("<I", n) + bytes(61) + b"\x07" + bytes(3) for n in range(count))
    return bytes(12) + struct.pack("<I", count) + records


def player():
    # Two kit bytes, version-8 empty pickup record, zero-item head and a
    # native empty inventory header. Bodies after this header are opaque.
    head = bytes(2) + b'\x08' + bytes(28) + bytes(27)
    inventory = bytes(4) + b'\xff\xff' + bytes(29+5) + b'\xff\x00\x00\x00'
    return head+inventory


def cases():
    small = sections()
    two = [(0, player(), None), (19, player(), ANIMATION)]
    yield 'no active players', state(body([],small)), True
    yield 'slots 0 and 19, one animated', state(body(two,small)), True
    yield 'a tree naming clips 5 and 1023', state(body([(0, player(), tree([5, 1023]))], small)), True
    whole = state(body(two,small))
    # Patch 98 grows the sections past the original's inline buffers; the
    # body stops at 0xF000 bytes.
    changed = list(small); changed[0] = bullets(CAPS[0] // 69 + 1)
    yield "bullets past the original's inline buffer", state(body(two, changed)), True
    most = (MAX_BODY - len(body(two, small))) // 69
    for count, ok in ((most, True), (most + 1, False)):
        changed = list(small); changed[0] = bullets(count)
        yield f"a body of {len(body(two, changed)):#x} bytes", state(body(two, changed)), ok
    big = player()+bytes(STATE_CAP-len(player()))
    yield 'player at its cap with a valid head',state(body([(0,big,None)],small)),True
    yield 'player over its cap',state(body([(0,big+b'\0',None)],small)),False
    yield 'slot 20',state(body(two,small,mask=(1<<20)|1)),False
    yield 'cut short',whole[:-1],False
    yield 'trailing byte',whole+b'\0',False
    yield 'missing time',b'\1\2\3',False
    changed=list(small);changed[5]=bytes(20)
    yield 'framed but unsafe effects',state(body([],changed)),False
    changed=list(small);changed[3]=b'\0'
    yield 'nonempty native physics',state(body([],changed)),False
    yield 'time differs from timelimit',state(body([],small),4550),False
    bad=bytearray(player());bad[2]=4
    yield 'obsolete pickup record',state(body([(0,bad,None)],small)),False
    changed=list(small);changed[0]+=b'LMP1'+struct.pack('<II',1,1)
    yield 'current lamp history',state(body([],changed)),True
    changed[0]=changed[0][:-1]
    yield 'truncated lamp history',state(body([],changed)),False


def compare(stock, ours, path, world, can_load):
    """Failures of `ours` against `stock` on one world at one load."""
    load = getattr(stock, path)(world)
    calls = stock.calls
    fails = []
    if load[0] != stock.loaded or [c[0] for c in calls] != ["load"]:
        fails.append(f"the original does not load it ({load[0]}, {calls})")
    got = getattr(ours, path)(world)
    if can_load:
        if got[:3] != load[:3] or ours.calls != calls or got[3] != load[3]:
            fails.append(f"loaded otherwise: {got}, {ours.calls} against {load}, {calls}")
        if ours.lines:
            fails.append(f"a log line: {ours.lines}")
        return fails
    stopped, kept, _, cursor = got
    if stopped != EPILOGUE:
        fails.append(f"not at the epilogue: {stopped}")
    if ours.calls:
        fails.append(f"calls {ours.calls}")
    entry = {UC_X86_REG_EDI: CLIENT, UC_X86_REG_EBP: FRAME,
             UC_X86_REG_ESI: READER if path == "raw" else WORLD,
             UC_X86_REG_EBX: WORLD + 2 if path == "raw" else 0x0B0B0B0B}
    if kept != entry:
        fails.append(f"registers {kept}")
    if path == "raw" and cursor != WORLD + 2 + len(world):
        fails.append(f"the reader not at its end: {cursor:#x}")
    if len(ours.receipts) != 1 or ours.receipts[0][13] != 1:
        fails.append(f"no rejection receipt: {ours.receipts}")
    fails.extend(refusal_log(ours, world))
    return fails


def refusal_log(run, world):
    """These cases repeat identical refusals (raw/unpacked and unknown rules).

    The current logger folds consecutive equal lines and emits their count
    before the next different line. Still require the first refusal's line,
    no extra writes for its repeats, and the exact summary afterwards.
    """
    previous = run.refusal_log
    if previous is not None and previous[0] == world:
        run.refusal_log = (world, previous[1] + 1)
        return [f"duplicate refusal was written again: {run.lines}"] if run.lines else []
    repeats = 0 if previous is None else previous[1]
    summary = [f"srp: (the line above: {repeats} more times)\r\n".encode()] if repeats else []
    run.refusal_log = (world, 0)
    if (len(run.lines) != len(summary) + 1 or run.lines[:-1] != summary
            or b"world_check: a world refused" not in run.lines[-1]):
        return [f"the refusal log and repeat count: {run.lines}"]
    return []


def breadcrumbs(ours, worlds):
    """Failures of the crash report's ring (vostok/breadcrumbs.rs) after
    `worlds` (each case's state, raw then unpacked, in order): found as the
    reporter finds it (its address, then that xor "BRCS"), one World entry a
    load, the last one's bytes, packed and refused."""
    linked = base.arena()
    start, size = linked.va, linked.size
    memory = bytes(ours.emu.mem_read(start, size))
    found = [start + at for at in range(0, size - 8, 4)
             if struct.unpack_from("<II", memory, at) == (start + at, (start + at) ^ BREADCRUMB_CHECK)]
    if len(found) != 1:
        return [f"the ring's header found {len(found)} times"]
    at = found[0] - start
    version, entry_size, capacity, count = struct.unpack_from("<HHII", memory, at + 8)
    fails = []
    if (version, entry_size, capacity) != (1, 32, 1024):
        fails.append(f"the header: version {version}, entry {entry_size}, capacity {capacity}")
    if count != len(worlds):
        fails.append(f"{count} entries for {len(worlds)} loads")
    entries = []
    for n in range(max(0, count - capacity), count):
        seq, kind, a, b, _, time, size_ = struct.unpack_from("<IBBHQII", memory, at + 64 + 32 * (n % capacity))
        entries.append((seq, kind, a, b, time, size_))
    want = [(n + 1, 2, (path == "unpacked") | (ok << 1), 0, struct.unpack("<I", world[:4])[0] if len(world) >= 4 else 0,
             len(world)) for n, (world, path, ok) in enumerate(worlds)]
    if entries != want:
        fails.append(f"the entries differ: first {next((e, w) for e, w in zip(entries, want) if e != w)}")
    return fails


def drift(ours, path):
    """(worlds, checks, the rows that differ)."""
    worlds = checks = 0
    differ = []
    for row in open(path):
        file, time, mode, batteries, points, wanted = row.rstrip("\n").split("\t")
        ours.match_context(int(mode), int(batteries), int(points))
        world = open(file, "rb").read()
        bodies = [world]
        for k in range(MUTATIONS):
            mutated = bytearray(world)
            mutated[len(world) * k // MUTATIONS] ^= 0xFF
            bodies.append(bytes(mutated))
        worlds += 1
        for k, (one, verdict) in enumerate(zip(bodies, wanted)):
            loads = ["raw", "unpacked"] if k == 0 else ["raw"]
            for load in loads:
                try:
                    stopped = getattr(ours, load)(state(one, int(time)))[0]
                except RuntimeError as error:
                    raise RuntimeError(f"{file} copy {k} ({load}): {error}") from error
                checks += 1
                got = "0" if stopped == ours.loaded else "1" if stopped == EPILOGUE else "?"
                if got != verdict:
                    differ.append(f"{file} copy {k} ({load}): the game's build {got}, the host's {verdict}")
    return worlds, checks, differ


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("exe")
    parser.add_argument("--drift")
    args = parser.parse_args()
    original = open(args.exe, "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, ours = Run(original, loaded=DESERIALIZED), Run(bytes(built), loaded=DESERIALIZED)
    ours.offers = 5
    failed = 0
    worlds = []
    for what, world, can_load in cases():
        for path in ("raw", "unpacked"):
            worlds.append((world, path, can_load))
            fails = compare(stock, ours, path, world, can_load)
            failed += bool(fails)
            verdict = "loaded" if can_load else "ignored, recovery requested"
            print(f"  {'FAIL' if fails else 'ok'}  {path}: {what}: {verdict}" + "".join(f"\n      {f}" for f in fails))
    fails = breadcrumbs(ours, worlds)
    failed += bool(fails)
    print(f"  {'FAIL' if fails else 'ok'}  the crash report's ring: one World entry a load"
          + "".join(f"\n      {f}" for f in fails))
    for why, edit in [
        ("missing respawn", lambda r: r.word(CORE+0x18828,GAME+0x1a000+4)),
        ("duplicate mode", lambda r: r.word(GAME+0x1a000+4,GAME+0x1b000)),
        ("unbounded rule list", lambda r: r.word(CORE+0x18828,GAME+0x1a000+65*4)),
        ("unaligned rule list", lambda r: r.word(CORE+0x18828,GAME+0x1a000+9)),
    ]:
        ours.match_context(); edit(ours)
        for path in ("raw","unpacked"):
            fails=compare(stock,ours,path,state(body([],sections())),False)
            failed+=bool(fails)
            print(f"  {'FAIL' if fails else 'ok'}  {path}: {why}"+"".join(f"\n      {f}" for f in fails))
    ours.match_context()
    # A world's clip ids index the registry: id 5 is past five pairs, not past six.
    named = state(body([(0, player(), tree([5]))], sections()))
    for ids, can_load in ((5, False), (6, True)):
        ours.registry(ids)
        for path in ("raw", "unpacked"):
            fails = compare(stock, ours, path, named, can_load)
            # The first refusal's line names the clip (the second is folded into its repeat count).
            said = f"player 0 at 0x{4 + 2 + len(player()) + 1:08x}: clip id 5, past this game's 5 registered pairs"
            if not can_load and path == "raw" and not any(said.encode() in line for line in ours.lines):
                fails.append(f"the refusal does not name the clip: {ours.lines}")
            failed += bool(fails)
            print(f"  {'FAIL' if fails else 'ok'}  {path}: clip 5, a registry of {ids} pairs: "
                  f"{'loaded' if can_load else 'ignored, recovery requested'}" + "".join(f"\n      {f}" for f in fails))
    ours.registry(CLIP_IDS)
    ours.match_context()
    if args.drift:
        worlds, checks, differ = drift(ours, args.drift)
        failed += len(differ)
        for line in differ[:20]:
            print(f"  FAIL  drift: {line}")
        print(f"  {'FAIL' if differ else 'ok'}  drift: {worlds} worlds, {checks} checks with the mutated copies, "
              f"{len(differ)} differ")
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
