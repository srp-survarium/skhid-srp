#!/usr/bin/env python3
"""Run patch 406 (particle_actions_026g.asm) in the default build and the
original exe on the same emitters, require the same results, and count what
it saves on emitters with the game's own action lists.

    python check_particle_actions_026g.py <original survarium.exe>

Requires Python `unicorn` and `capstone`.

Read off the original's particle_emitter_instance::tick (0x35EEB0), every
way through it (capstone):
- each site is the only way into the bytes its hook replaces (the scan's
  0x35F15B, the walks' 0x35F1BE..0x35F200 and 0x3606C5..0x36070E,
  motion 0x35F200..0x35F371, the two position transforms and the frame
  reservation), and
  every way to the second walk passes the scan;
- XMM5 is `movss xmm5,[ebp+8]` (the time delta) on every way into both
  walks, and nothing in the tick writes [ebp+8];
- no instruction of the tick touches the frame's dword [esp+0Ch] (ESP as
  after the prologue's pushes, as it is at the sites and their ways back),
  and every local whose address it takes is at [esp+10h] or above;
- the scratch registers and flags after the scan (0x35F161), the position
  and rotation math (0x35F371), the transforms and the second walk
  (0x36070E) are written before read in the tick or its callees.

The prologue and epilogue run at both 4-byte skews. Then the tick runs
in both from 0x35F15B through its return on
made-up emitters: 0 to 12 actions with the vtables of the 35 classes (the
build's turbulence its copy, patch 297's), visible or not, lights among them
or not, 0 to 8 particles, both ways of moving them (local and world space),
the time delta normal, zero, negative, subnormal or NaN, the MXCSR the
engine's or the default. The empty method and a billboard with no sub-UVs
run their real returns. Each other update is stood in for:
it records its class's function, the action, the instance, the particle and
the delta's bits, changes the particle's velocity by its place in the
sequence, and returns with EAX, ECX, EDX and XMM0..7 changed as a callee may.
Compared: the active calls in order, the render instance's two calls after the loop, every byte
of the instance, the emitter, the actions and the particles, the frame but
[esp+0Ch] and the stack temporaries of the box block patch 298 replaces, the
registers, XMM0..7, MXCSR and the x87's control word, tags and status (but
C1 and the sticky flags a skipped `fld` would raise: a subnormal delta's DE,
a signalling NaN's IE). A scan that never finds the light's update must be
seen to differ.

Last, per live particle, the instructions of the walks and motion (the original's,
0x31AD50's `ret` among them; the patch's, its scan among them) and of the
whole tick (the stood-in updates' own not counted), original and patched, on
emitters with the action lists of the game's effects (`particles/fx/...` in
resources.db).
"""
import os
import random
import struct
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_32, CS_AC_WRITE
from capstone import x86_const as X
from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_EFLAGS, \
    UC_X86_REG_MXCSR, UC_X86_REG_FPCW, UC_X86_REG_FPSW, UC_X86_REG_FPTAG, UC_X86_REG_XMM0

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

TICK, TICK_END, BODY = 0x35EEB0, 0x360820, 0x35EEC8   # BODY: past `push edi`, ESP the frame's base
SCAN, SCAN_BACK = 0x35F15B, 0x35F161
UPDATE_WALK, UPDATE_DONE = 0x35F1BE, 0x35F200
INTEGRATED = 0x35F371
PREVIOUS, PREVIOUS_DONE = 0x35FCC8, 0x35FD87
CURRENT, CURRENT_DONE = 0x35FED1, 0x35FF71
BOX, BOX_DONE = 0x36015A, 0x3606C5                    # patch 298's block, its stack temporaries not written
READY_WALK, READY_DONE = 0x3606C5, 0x36070E
EPILOGUE = 0x360817
NO_UPDATE = 0x31AD50
BILLBOARD, USE_SUB_UV = 0x3689F0, 0xD0
FLAG = 0x0C                                           # the patch's dword of the frame
TURBULENCE, COPY_SLOT = 0xA20B5C, 0x10

DATA, STACK, STUBS = 0x20000000, 0x21000000, 0x22000000
INSTANCE, EMITTER, SYSTEM, RENDER = DATA, DATA + 0x400, DATA + 0x800, DATA + 0xC00
ACTIONS, PARTICLES = DATA + 0x1000, DATA + 0x4000
ACTION_SIZE, PARTICLE_SIZE = 0x100, 0x200
EBP = STACK + 0x80000
LOCAL_BYTES, BATCH_BYTES = 0x2D0, 0xD0                # after the prologue's pushes
RENDER_SLOTS = {0x10: 4, 0x14: 0}                     # set_aabb(box), then the second: their `ret`s
LIMIT = 1_000_000
F = struct.Struct("<f")
GPR = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_EBP,
       UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EFLAGS)


# ---- the exe read with capstone ---------------------------------------------------------------

class Code:
    def __init__(self, data):
        self.data = data
        self.sections = [(base.IMAGE_BASE + rva, max(vsize, rsize), raw, rsize)
                         for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data)]
        self.md = Cs(CS_ARCH_X86, CS_MODE_32)
        self.md.detail = True
        self.cache = {}

    def offset(self, va):
        for start, size, raw, rsize in self.sections:
            if start <= va < start + size:
                return raw + va - start
        raise KeyError(f"{va:#x}")

    def bytes(self, va, n):
        start, size, raw, rsize = next(s for s in self.sections if s[0] <= va < s[0] + s[1])
        return self.data[raw + va - start:raw + min(va - start + n, rsize)]

    def at(self, va):
        if va not in self.cache:
            self.cache[va] = next(self.md.disasm(self.bytes(va, 16), va))
        return self.cache[va]

    def dword(self, va):
        return struct.unpack("<I", self.bytes(va, 4))[0]


def successors(i):
    """The instructions after `i` in its function (a call goes on after it); None for an indirect jump."""
    if i.mnemonic == "ret":
        return []
    if i.mnemonic == "jmp":
        op = i.operands[0]
        return [op.imm] if op.type == X.X86_OP_IMM else None
    if i.mnemonic.startswith("j") or i.mnemonic.startswith("loop"):
        return [i.address + i.size, i.operands[0].imm]
    return [i.address + i.size]


def walk(code, start, strict=True):
    """Every instruction reachable from `start` in its function: {va: successors}; an indirect
    jump refused (`strict`) or not followed."""
    out, todo = {}, [start]
    while todo:
        va = todo.pop()
        if va in out:
            continue
        nxt = successors(code.at(va))
        if nxt is None and strict:
            raise SystemExit(f"FAIL: an indirect jump at {va:#x}")
        out[va] = nxt or []
        todo += out[va]
    return out


def pops(code, va):
    rets = {code.at(a).operands[0].imm if code.at(a).operands else 0
            for a in walk(code, va, strict=False) if code.at(a).mnemonic == "ret"}
    if len(rets) != 1:
        raise SystemExit(f"FAIL: {va:#x}'s rets pop {sorted(rets)}")
    return rets.pop()


def depths(code, cfg):
    """ESP below the frame's base before each instruction of the tick's body. A direct callee
    pops what its rets pop; an indirect one (thiscall here) the arguments pushed for it."""
    out, todo = {}, [(BODY, 0)]
    while todo:
        va, d = todo.pop()
        if va in out:
            if out[va] != d:
                raise SystemExit(f"FAIL: ESP at {va:#x} is {out[va]} and {d} below the frame by two ways")
            continue
        out[va] = d
        i = code.at(va)
        op = i.operands[0] if i.operands else None
        if i.mnemonic == "push":
            d += 4
        elif i.mnemonic == "pop":
            d -= 4
        elif i.mnemonic in ("add", "sub") and op.type == X.X86_OP_REG and op.reg == X.X86_REG_ESP:
            d += i.operands[1].imm * (1 if i.mnemonic == "sub" else -1)
        elif i.mnemonic == "call":
            d = d - pops(code, op.imm) if op.type == X.X86_OP_IMM else 0
        todo += [(n, d) for n in cfg[va] if TICK <= n < TICK_END]
    return out


FULL = {X.X86_REG_AL: X.X86_REG_EAX, X.X86_REG_AH: X.X86_REG_EAX, X.X86_REG_AX: X.X86_REG_EAX,
        X.X86_REG_CL: X.X86_REG_ECX, X.X86_REG_CH: X.X86_REG_ECX, X.X86_REG_CX: X.X86_REG_ECX,
        X.X86_REG_DL: X.X86_REG_EDX, X.X86_REG_DH: X.X86_REG_EDX, X.X86_REG_DX: X.X86_REG_EDX}
FLAGS = ("CF", "PF", "AF", "ZF", "SF", "OF")


def uses(i):
    """(read, written whole) registers of `i`, the flags as one (by its CF, PF, AF, ZF, SF and OF:
    capstone's own list of them is not reliable); a call's are its callee's (searched apart)."""
    read, written = i.regs_access()
    read = {FULL.get(r, r) for r in read} - {X.X86_REG_EFLAGS}
    if i.mnemonic in ("xor", "sub") and len(i.operands) == 2 and all(op.type == X.X86_OP_REG for op in i.operands) \
            and i.operands[0].reg == i.operands[1].reg:
        read -= {FULL.get(i.operands[0].reg, i.operands[0].reg)}     # xor r,r: no read
    whole = {r for r in written if r not in FULL} - {X.X86_REG_EFLAGS}
    if any(i.eflags & getattr(X, f"X86_EFLAGS_TEST_{f}") for f in FLAGS):
        read.add(X.X86_REG_EFLAGS)
    if all(any(i.eflags & getattr(X, f"X86_EFLAGS_{k}_{f}") for k in ("MODIFY", "RESET", "SET", "UNDEFINED")
               if hasattr(X, f"X86_EFLAGS_{k}_{f}")) for f in FLAGS):
        whole.add(X.X86_REG_EFLAGS)                    # not inc or dec: they keep CF
    return read, whole


def read_first(code, start, reg, depth=0):
    """Whether some way from `start` reads `reg` before writing it: 'read', or the set of what
    the ways end in ('written', 'returned'). A direct call is searched into (its ways that
    return go on after it); an indirect one reads ECX (thiscall) and writes EAX, ECX, EDX and
    the flags."""
    ends, seen, todo = set(), set(), [start]
    while todo:
        va = todo.pop()
        if va in seen:
            continue
        seen.add(va)
        i = code.at(va)
        if i.mnemonic == "call":
            op = i.operands[0]
            if op.type != X.X86_OP_IMM:
                if reg == X.X86_REG_ECX or reg in {FULL.get(r, r) for r in i.regs_access()[0]}:
                    return "read"
                ends.add("written")
                continue
            if depth == 4:
                return "read"                          # too deep to tell: refused
            inner = read_first(code, op.imm, reg, depth + 1)
            if inner == "read":
                return "read"
            if "returned" in inner:
                todo.append(va + i.size)
            continue
        read, whole = uses(i)
        # MSVC reserves a float with push ecx and overwrites it before
        # sqrt. Check the exact sequence and no intervening stack read.
        if reg == X.X86_REG_ECX and va == 0x35FDAB and code.bytes(va, 14) == bytes.fromhex(
                "51 f30f58d9 89542470 f30f111c24"):
            read.discard(reg)
        if reg in read:
            return "read"
        if reg in whole:
            ends.add("written")
            continue
        nxt = successors(i)
        if nxt is None:
            return "read"
        if not nxt:
            ends.add("returned")
        todo += nxt
    return ends


def own(code, va):
    """The instructions of the arena's code from `va` to where it jumps back into the game's."""
    out, todo = set(), [va]
    while todo:
        at = todo.pop()
        if at in out or not base.ARENA_VA <= at < base.ARENA_VA + base.ARENA_LIMIT:
            continue
        out.add(at)
        todo += successors(code.at(at)) or []
    return out


def keeps_xmm5(code, va, depth=0):
    """Whether the function at `va`, and every one it calls, writes XMM5 nowhere (no indirect
    call or jump, which could reach anything)."""
    for at in walk(code, va, strict=False):
        i = code.at(at)
        if successors(i) is None or X.X86_REG_XMM5 in i.regs_access()[1]:
            return False
        if i.mnemonic == "call":
            op = i.operands[0]
            if op.type != X.X86_OP_IMM or depth == 4 or not keeps_xmm5(code, op.imm, depth + 1):
                return False
    return True


def static_checks(code):
    out = []
    cfg = walk(code, TICK)
    if any(not (TICK <= va < TICK_END) for va in cfg):
        raise SystemExit("FAIL: the tick leaves its bytes")
    regions = ((0x35EEB6, 0x35EEBC), (SCAN, SCAN_BACK), (UPDATE_WALK, UPDATE_DONE),
               (UPDATE_DONE, INTEGRATED), (PREVIOUS, PREVIOUS_DONE), (CURRENT, CURRENT_DONE), (READY_WALK, READY_DONE))
    into = [(va, n) for va, nxt in cfg.items() for n in nxt for lo, hi in regions
            if lo < n < hi and not lo <= va < hi]
    out.append((not into, "each site is the only way into the bytes its hook replaces"
                + "".join(f"; {va:#x} -> {n:#x}" for va, n in into)))
    seen, todo = set(), [TICK]
    while todo:
        va = todo.pop()
        if va in seen or va == SCAN:
            continue
        seen.add(va)
        todo += cfg[va]
    out.append((READY_WALK not in seen and UPDATE_WALK not in seen,
                "every way to the walks passes the scan (0x35F15B) first"))

    defs = {TICK: frozenset({"entry"})}
    todo = [TICK]
    while todo:
        va = todo.pop()
        i = code.at(va)
        now = defs[va]
        if i.mnemonic == "call" and not (i.operands[0].type == X.X86_OP_IMM and keeps_xmm5(code, i.operands[0].imm)):
            now = frozenset({f"call {va:#x}"})
        elif X.X86_REG_XMM5 in i.regs_access()[1]:
            now = frozenset({va})
        for n in cfg[va]:
            if not now <= defs.get(n, frozenset()):
                defs[n] = defs.get(n, frozenset()) | now
                todo.append(n)
    reload = lambda d: isinstance(d, int) and code.at(d).mnemonic == "movss" \
        and code.at(d).op_str == "xmm5, dword ptr [ebp + 8]"
    bad = [f"{w:#x}: {d}" for w in (UPDATE_WALK, READY_WALK) for d in defs[w] if not reload(d)]
    writes = [va for va in cfg for op in code.at(va).operands if op.type == X.X86_OP_MEM
              and op.mem.base == X.X86_REG_EBP and op.mem.disp == 8 and op.access & CS_AC_WRITE]
    out.append((not bad and not writes, f"XMM5 is movss [ebp+8] on every way into both walks "
                f"({len(defs[UPDATE_WALK] | defs[READY_WALK])} loads), [ebp+8] written nowhere"
                + "".join(f"; {b}" for b in bad) + "".join(f"; written at {w:#x}" for w in writes)))

    depth = depths(code, cfg)
    BOX_TEMPS.update(op.mem.disp - d + k for va, d in depth.items() if BOX <= va < BOX_DONE
                     for op in code.at(va).operands if op.type == X.X86_OP_MEM and op.mem.base == X.X86_REG_ESP
                     and op.access & CS_AC_WRITE for k in range(op.size))
    touched, handed = [], []
    for va, d in depth.items():
        i = code.at(va)
        for op in i.operands:
            if op.type != X.X86_OP_MEM or op.mem.base != X.X86_REG_ESP:
                continue
            at = op.mem.disp - d
            if i.mnemonic == "lea":
                if at < FLAG + 4 and i.operands[0].reg != X.X86_REG_ESP:     # not lea esp,[esp+0]: a nop
                    handed.append(f"{va:#x} [esp+{at:#x}]")
            elif at < FLAG + 4 and at + op.size > FLAG:
                touched.append(f"{va:#x} [esp+{at:#x}]")
    at_sites = [depth[va] for pair in regions[1:] for va in pair]
    out.append((not touched and not handed and len(depth) == len([v for v in cfg if v >= BODY]) and not any(at_sites),
                f"no instruction of the tick ({len(depth)} past the prologue) touches [esp+0Ch]; "
                "no local's address below [esp+10h] is taken; ESP is the frame's base at the sites and their ways back"
                + "".join(f"; {t}" for t in touched + handed) + ("" if not any(at_sites) else f"; ESP {at_sites}")))

    bad_frame = [hex(va) for va, d in depth.items() for op in code.at(va).operands
                 if op.type == X.X86_OP_MEM and
                 ((op.mem.base == X.X86_REG_EBP and op.mem.disp not in (8, 12, 16))
                  or (op.mem.base == X.X86_REG_ESP and
                      (op.mem.index or op.mem.disp - d + op.size > LOCAL_BYTES)))]
    out.append((not bad_frame, f"EBP addresses only arguments, ESP operands inside the original frame: {bad_frame}"))
    names = {X.X86_REG_EAX: "EAX", X.X86_REG_ECX: "ECX", X.X86_REG_EDX: "EDX", X.X86_REG_EFLAGS: "the flags"}
    lanes = tuple(X.X86_REG_XMM0 + k for k in (0, 1, 2, 3, 4, 6))
    names.update({reg: code.at(TICK).reg_name(reg) for reg in lanes})
    for at, regs in ((SCAN_BACK, (X.X86_REG_EAX, X.X86_REG_ECX, X.X86_REG_EDX, X.X86_REG_EFLAGS)),
                     (INTEGRATED, (X.X86_REG_EAX, X.X86_REG_ECX, X.X86_REG_EDX, X.X86_REG_EFLAGS, *lanes)),
                     (PREVIOUS_DONE, (X.X86_REG_XMM3, X.X86_REG_XMM4)),
                     (CURRENT_DONE, (X.X86_REG_XMM1, X.X86_REG_XMM2, X.X86_REG_XMM3, X.X86_REG_XMM4)),
                     (READY_DONE, (X.X86_REG_ECX, X.X86_REG_EDX, X.X86_REG_EFLAGS))):
        found = {names[r]: read_first(code, at, r) for r in regs}
        live = [n for n, f in found.items() if f == "read" or "returned" in f]
        out.append((not live, f"at {at:#x} {', '.join(found)} are written before they are read"
                    + "".join(f"; {n} is not" for n in live)))
    return out


# ---- the tick run with Unicorn ------------------------------------------------------------------

def f32(x):
    return F.unpack(F.pack(x))[0]


def bits(x):
    return struct.unpack("<I", F.pack(x))[0]


class Run:
    def __init__(self, data, code, copy=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK, STUBS):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        emu.mem_write(STUBS, b"\xCC" * 0x200)
        self.vtables = {vt: vt for vt in VTABLES}
        if copy is not None:
            self.vtables[TURBULENCE] = copy
        # every update that is not 0x31AD50, by its class's function (the copy's under the game's)
        self.real = {}
        for vt, own in self.vtables.items():
            for slot in (0x10, 0x14):
                fn = code.dword(own + slot) if copy is None or own != copy else self.dword(own + slot)
                if fn != NO_UPDATE:
                    self.real[fn] = (code.dword(vt + slot), slot)
        for fn in self.real:
            emu.hook_add(UC_HOOK_CODE, self.update, begin=fn, end=fn)
        emu.hook_add(UC_HOOK_CODE, self.empty, begin=NO_UPDATE, end=NO_UPDATE)
        self.render = {STUBS + 0x10 * k: (slot, pops) for k, (slot, pops) in enumerate(RENDER_SLOTS.items())}
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=STUBS, end=STUBS + 0xFF)
        emu.mem_write(STUBS + 0x100, b"\xDB\xE3")       # fninit
        self.steps = self.walked = 0
        self.walks = set()                            # the instructions of the walks (and the scan)
        self.extension = BATCH_BYTES if copy is not None else 0
        self.frame_base = EBP - LOCAL_BYTES - self.extension
        for skew in (0, 4):
            self.check_frame(skew)

    def check_frame(self, skew):
        """Real entry, early out on an inactive emitter, and the same return."""
        emu = self.emu
        entry = EBP + skew + 4
        keep = {UC_X86_REG_EBP: 0x11111111, UC_X86_REG_EBX: 0x22222222,
                UC_X86_REG_ESI: 0x33333333, UC_X86_REG_EDI: 0x44444444}
        self.word(entry, STUBS + 0x180)
        self.word(INSTANCE + 0x1D8, 0)
        for reg, value in {**keep, UC_X86_REG_ESP: entry, UC_X86_REG_ECX: INSTANCE}.items():
            emu.reg_write(reg, value)
        emu.emu_start(TICK, BODY, count=100)
        if emu.reg_read(UC_X86_REG_ESP) != self.frame_base or emu.reg_read(UC_X86_REG_EBP) != entry - 4:
            raise SystemExit("FAIL: wrong particle batch frame")
        emu.emu_start(BODY, STUBS + 0x180, count=100)
        if emu.reg_read(UC_X86_REG_ESP) != entry + 16 or any(emu.reg_read(k) != v for k, v in keep.items()):
            raise SystemExit("FAIL: particle tick leaked its frame or changed a saved register")

    def count(self, emu, address, size, _):
        if address not in self.real and not STUBS <= address < STUBS + 0x200:
            self.steps += 1
            self.walked += address in self.walks

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def dword(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def read(self, at, n):
        return bytes(self.emu.mem_read(at, n))

    def back(self, pops, n):
        """Return from a stood-in callee as one may: EAX, ECX, EDX and XMM0..7 changed by `n`."""
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        for k, reg in enumerate((UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX)):
            emu.reg_write(reg, (0x5A000000 + 0x100 * n + k) & 0xFFFFFFFF)
        for k in range(8):
            emu.reg_write(UC_X86_REG_XMM0 + k, (0x3F8000003F800000 + n * 0x10001 + k) << 64 | n)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.dword(sp))

    def update(self, emu, address, size, _):
        """A stood-in update: recorded, the particle's velocity x changed by its place."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        instance, particle, delta = struct.unpack("<3I", self.read(sp + 4, 12))
        fn, slot = self.real[address]
        n = len(self.calls)
        action = emu.reg_read(UC_X86_REG_ECX)
        if fn == BILLBOARD and self.read(action + USE_SUB_UV, 1) == b"\0":
            self.still += 1
            return  # let the actual disabled method execute
        self.calls.append((fn, slot, action, instance, particle, delta))
        if self.toggle and action == ACTIONS:
            for other in (ACTIONS + ACTION_SIZE, ACTIONS + ACTION_SIZE * 2):
                emu.mem_write(other + 0x10, bytes([self.read(other + 0x10, 1)[0] ^ 1]))
        v = F.unpack(self.read(particle + 0x50, 4))[0]
        self.emu.mem_write(particle + 0x50, F.pack(f32(v * 0.75 + (n + 1) * 0.125)))
        self.back(12, n)

    def empty(self, emu, *_):
        self.empties += 1

    def stub(self, emu, address, size, _):
        slot, pops = self.render[address]
        self.rendered.append((slot, self.read(emu.reg_read(UC_X86_REG_ESP) + 4, pops)))
        self.back(pops, 1000 + len(self.rendered))

    def tick(self, case, count=False, toggle=False):
        emu = self.emu
        self.toggle = toggle
        E0 = self.frame_base
        actions, particles, instance, frame, delta, mxcsr = case
        emu.mem_write(INSTANCE, instance)
        self.word(INSTANCE + 0x1E8, EMITTER)
        self.word(INSTANCE + 0x1D0, SYSTEM)
        self.word(INSTANCE + 0x1D4, RENDER)
        self.word(INSTANCE + 0x19C, PARTICLES if particles else 0)
        emu.mem_write(EMITTER, bytes(0x200))
        self.word(EMITTER + 0x128, ACTIONS if actions else 0)
        emu.mem_write(SYSTEM, bytes(0x400))           # +2F8h 0: no skeleton to follow
        self.word(RENDER, RENDER + 0x100)
        for slot, at in zip(RENDER_SLOTS, self.render):
            self.word(RENDER + 0x100 + slot, at)
        for k, (vtable, visible, filler) in enumerate(actions):
            at = ACTIONS + ACTION_SIZE * k
            emu.mem_write(at, filler)
            self.word(at, self.vtables[vtable])
            self.word(at + 8, at + ACTION_SIZE if k + 1 < len(actions) else 0)
            emu.mem_write(at + 0x10, bytes([visible]))
        for k, particle in enumerate(particles):
            at = PARTICLES + PARTICLE_SIZE * k
            emu.mem_write(at, particle)
            self.word(at + 0x128, at + PARTICLE_SIZE if k + 1 < len(particles) else 0)
        emu.mem_write(E0, frame)
        self.word(E0 + FLAG, 0x0BADF1A6)
        emu.mem_write(EBP, struct.pack("<II3I", EBP + 0x40, STUBS + 0x180, delta, 0, bits(0.75)))
        emu.emu_start(STUBS + 0x100, STUBS + 0x102)   # the x87 as new, no flag of the last case
        regs = (0x11111111, 0x22222222, 0x33333333, INSTANCE, E0, EBP, 0x66666666, 0x77777777, 0x246)
        for reg, value in zip(GPR, regs):
            emu.reg_write(reg, value)
        for k in range(8):
            emu.reg_write(UC_X86_REG_XMM0 + k, (0x0123456789ABCDEF * (k + 1)) & ((1 << 128) - 1))
        emu.reg_write(UC_X86_REG_XMM0 + 5, delta)    # movss xmm5,[ebp+8]: the delta, the rest 0
        emu.reg_write(UC_X86_REG_XMM0 + 6, 0)         # xorps xmm6,xmm6 at 0x35EF1F
        emu.reg_write(UC_X86_REG_FPCW, 0x007F)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        self.calls, self.rendered, self.empties, self.steps, self.walked = [], [], 0, 0, 0
        self.still = 0
        counter = emu.hook_add(UC_HOOK_CODE, self.count) if count else None
        try:
            emu.emu_start(SCAN, EPILOGUE, count=LIMIT)
            if emu.reg_read(UC_X86_REG_EIP) != EPILOGUE:
                return f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
            # The last rep movsd copied the matrix from [esp+20h].
            # Check its frame-relative end, then the actual saved ESI.
            if (emu.reg_read(UC_X86_REG_ESP), emu.reg_read(UC_X86_REG_EBP),
                    emu.reg_read(UC_X86_REG_ESI)) != (E0, EBP, E0 + 0x60):
                return "wrong frame at epilogue"
            emu.emu_start(EPILOGUE, STUBS + 0x180, count=10)
        except UcError as error:
            return f"fault: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}"
        finally:
            if counter is not None:
                emu.hook_del(counter)
        if emu.reg_read(UC_X86_REG_EIP) != STUBS + 0x180 or emu.reg_read(UC_X86_REG_ESP) != EBP + 20:
            return "wrong return"
        return dict(
            calls=self.calls, rendered=self.rendered,
            regs=tuple(emu.reg_read(r) for r in GPR),
            xmm=tuple(emu.reg_read(UC_X86_REG_XMM0 + k) for k in range(8)),
            sse=emu.reg_read(UC_X86_REG_MXCSR),
            x87=(emu.reg_read(UC_X86_REG_FPCW), emu.reg_read(UC_X86_REG_FPTAG), emu.reg_read(UC_X86_REG_FPSW)),
            instance=self.read(INSTANCE, 0x240), emitter=self.read(EMITTER, 0x200),
            actions=b"".join(struct.pack("<I", vt) + self.read(ACTIONS + ACTION_SIZE * k + 4, ACTION_SIZE - 4)
                             for k, (vt, _, _) in enumerate(actions)
                             if self.dword(ACTIONS + ACTION_SIZE * k) == self.vtables[vt]),
            particles=self.read(PARTICLES, PARTICLE_SIZE * len(particles)),
            frame=bytes(0 if FLAG <= k < FLAG + 4 or k in BOX_TEMPS else v for k, v in enumerate(self.read(E0, 0x2D0))))


# ---- the cases ----------------------------------------------------------------------------------

def vtables(code):
    """The 35 action classes' vtables: those whose slot +8 is the actions' shared body."""
    start, size, raw, rsize = next(s for s in code.sections if s[0] == 0x870000)
    words = struct.unpack_from(f"<{rsize // 4}I", code.data, raw)
    shared = code.dword(TURBULENCE + 8)
    return [start + 4 * k - 8 for k in range(2, len(words)) if words[k] == shared]


VTABLES = ()
LIGHT = 0xA20DDC
BOX_TEMPS = set()                                     # the frame's bytes the box block writes


def number(rng):
    r = rng.random()
    if r < 0.02:
        return rng.choice((0.0, -0.0, 1e-40, float("inf"), float("nan")))
    return rng.uniform(-20, 20)


def make_particle(rng):
    p = bytearray(struct.pack(f"<{PARTICLE_SIZE // 4}f", *(number(rng) for _ in range(PARTICLE_SIZE // 4))))
    age, life = rng.uniform(0, 2), rng.choice((rng.uniform(0, 3), 0.0, -1.0, 1e9))
    struct.pack_into("<2f", p, 0x150, age, life)
    p[0x178] = rng.choice((0, 1))                     # younger than three ticks: none dies here
    struct.pack_into("<I", p, 0x174, rng.getrandbits(32))
    return bytes(p)


def make_case(rng, shape=None, count=None, *, sub_uv=True):
    if shape is None:
        n = rng.choice((0, 1, 2, 3, 4, 4, 5, 6, 7, 8, 9, 12))
        pick = [rng.choice(VTABLES) for _ in range(n)]
        if pick and rng.random() < 0.2:
            pick[rng.randrange(n)] = LIGHT
        if pick and rng.random() < 0.3:
            pick[rng.randrange(n)] = TURBULENCE
        actions = []
        for vt in pick:
            visible = rng.choice((1, 1, 1, 1, 0, 0xFF, 2))
            settings = bytearray(rng.randbytes(ACTION_SIZE))
            settings[USE_SUB_UV] &= 1
            actions.append((vt, visible, bytes(settings)))
        particles = [make_particle(rng) for _ in range(rng.choice((0, 1, 1, 2, 3, 5, 8)))]
    else:
        settings = bytearray(ACTION_SIZE)
        settings[USE_SUB_UV] = sub_uv
        actions = [(vt, 1, bytes(settings)) for vt in shape]
        particles = [make_particle(rng) for _ in range(count)]
    instance = bytearray(rng.getrandbits(8) for _ in range(0x240))
    struct.pack_into("<6f", instance, 0x14C, *(rng.uniform(-5, 5) for _ in range(6)))
    instance[0x231] = rng.choice((0, 1))              # world space (0x35F37E) or local (0x35F481)
    instance[0x9] = rng.choice((0, 1))
    frame = bytearray(rng.getrandbits(8) for _ in range(0x2D0))
    struct.pack_into("<16f", frame, 0x20, *(rng.uniform(-2, 2) for _ in range(16)))
    r = rng.random()
    delta = bits(rng.uniform(0.001, 0.1)) if r < 0.85 else rng.choice(
        (0, 0x80000000, bits(-0.016), 0x00000400, 0x80001000, 0x7FC00000, 0x7F800001, 0x7F800000))
    mxcsr = 0x9FC0 if rng.random() < 0.7 else 0x1F80
    return actions, particles, bytes(instance), bytes(frame), delta, mxcsr


def quiet(delta):
    """Whether `fld` of the delta raises no x87 flag: not a subnormal (DE), not a signalling NaN (IE)."""
    exponent, fraction = delta & 0x7F800000, delta & 0x7FFFFF
    return not (exponent == 0 and fraction or exponent == 0x7F800000 and fraction and not fraction & 0x400000)


def compare(a, b, delta):
    """The fields that differ; the original's calls to 0x31AD50 left out, C1 and (for a delta
    whose fld raises a flag) the x87's sticky flags not compared."""
    if not isinstance(a, dict) or not isinstance(b, dict):
        return ["run"] if a != b else []
    out = [k for k in a if k != "x87" and a[k] != b[k]]
    mask = 0xFFFF & ~0x0200 & (0xFFFF if quiet(delta) else ~0x00BF)
    (cw, tag, sw), (cw2, tag2, sw2) = a["x87"], b["x87"]
    if (cw, tag, sw & mask) != (cw2, tag2, sw2 & mask):
        out.append("x87")
    return out


# Enabled emitters from particles/fx, a sample particle count, UseSubUV
# and the classes in list order.
SHAPES = (
    ("artifacts/human_frozen_15 'right_hend'", 1, False,
     ("trail", "initial_size", "animated_source", "color_over_lifetime")),
    ("artifacts/human_forest_protection 'rays'", 100, True, ("animated_source", "initial_size", "billboard")),
    ("weapons/ak_74 'anim_smoke'", 10, False,
     ("billboard", "source", "initial_rotation_rate", "initial_velocity", "initial_size", "initial_rotation",
      "color_over_lifetime", "size_over_lifetime")),
    ("weapons/ak_74 'idle_front_muzzle'", 100, True, ("billboard", "initial_rotation", "initial_size")),
    ("weapons/ak_74 'front_distortion'", 100, False, ("billboard", "initial_size", "color_over_lifetime")),
    ("material_hits/concrete 'debris_cloud'", 100, True,
     ("billboard", "initial_size", "source", "initial_rotation", "color_over_lifetime", "gravity",
      "size_over_lifetime", "turbulence", "acceleration")),
    ("material_hits/concrete 'sparks'", 15, False, ("billboard", "initial_size", "random_velocity")),
    ("explosions/grenade_exp 'rocks_chaos'", 100, True,
     ("billboard", "initial_rotation_rate", "initial_size", "random_velocity", "gravity")),
    ("explosions/smoke_grenade 'smoke'", 100, False,
     ("billboard", "source", "initial_rotation", "initial_size", "initial_rotation_rate", "color_over_lifetime")),
    ("artifacts/human_onix 'up'", 100, False,
     ("animated_source", "billboard", "initial_velocity", "initial_size", "turbulence", "color_over_lifetime")),
    ("explosions/grenade_exp 'flash' (a light)", 100, False,
     ("billboard", "light", "size_over_lifetime", "color_over_lifetime")),
)


def classes(code):
    out = {}
    for vt in VTABLES:
        col = code.dword(vt - 4)
        name = code.bytes(code.dword(col + 12) + 8, 96).split(b"\0")[0].decode()
        out[name[len(".?AVparticle_action_"):-len("@particle@vostok@@")]] = vt
    return out


def main():
    global VTABLES
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = Code(original)
    failed = 0
    for ok, text in static_checks(code):
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    VTABLES = vtables(code)
    slots = [(code.dword(vt + 0x10), code.dword(vt + 0x14)) for vt in VTABLES]
    ok = len(VTABLES) == 35 and LIGHT in VTABLES and TURBULENCE in VTABLES and \
        [vt for vt, (_, ready) in zip(VTABLES, slots) if ready != NO_UPDATE] == [LIGHT]
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {len(VTABLES)} action vtables: +10h is 0x31AD50 in "
          f"{sum(u == NO_UPDATE for u, _ in slots)}, +14h in {sum(r == NO_UPDATE for _, r in slots)} "
          f"(all but particle_action_light's)")

    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    copy = base.arena().symbols["particle_turbulence_methods_vtable"] + 4     # its RTTI word first
    stock, patched = Run(original, code), Run(built, code, copy)
    own_code = Code(built)
    ok = own_code.dword(copy + 0x14) == NO_UPDATE and \
        own_code.dword(copy + COPY_SLOT) != code.dword(TURBULENCE + COPY_SLOT)
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  patch 297's turbulence copy ({copy:#x}): +10h its own, +14h 0x31AD50")

    rng = random.Random(406)
    bad, calls, empties, still, lit, flagged, sticky, cases = [], 0, 0, 0, 0, 0, 0, 20000
    for _ in range(cases):
        case = make_case(rng)
        a, b = stock.tick(case), patched.tick(case)
        if isinstance(a, dict):
            calls += len(a["calls"])
            empties += stock.empties
            still += stock.still
            lit += any(slot == 0x14 for _, slot, *_ in a["calls"])
        if not quiet(case[4]):
            flagged += 1
            sticky += isinstance(a, dict) and isinstance(b, dict) and a["x87"] != b["x87"]
        diff = compare(a, b, case[4])
        if diff or not isinstance(a, dict) or patched.empties or patched.still:
            bad.append((case, diff, a if isinstance(a, str) else "", b if isinstance(b, str) else "",
                        patched.empties + patched.still))
    failed += bool(bad)
    print(f"  {'ok' if not bad else 'FAIL'}  the tick on {cases} made-up emitters: the same {calls} updates in the "
          f"same order with the same arguments ({lit} emitters with a light's), the original's {empties} calls of "
          f"0x31AD50 and {still} disabled billboard calls skipped, the same bytes and registers after, {len(bad)} differ")
    for case, diff, a, b, made in bad[:5]:
        print(f"        {diff} {a} {b}: {len(case[0])} actions {[hex(v) for v, _, _ in case[0]]} visible "
              f"{[v for _, v, _ in case[0]]}, {len(case[1])} particles, delta {case[4]:#x}, empty calls {made}")
    print(f"        of them {flagged} with a subnormal or signalling NaN delta, where the x87 status word differs "
          f"in {sticky} (the DE or IE a skipped fld would have raised)")

    # Fill either batch to its last slot, then go one past. The original
    # walks on overflow still make the empty calls as well.
    for action in (LIGHT, TURBULENCE):
        for n in (12, 13, 30):
            case = make_case(rng, [action] * n, 4)
            a, b = stock.tick(case), patched.tick(case)
            ok = isinstance(a, dict) and not compare(a, b, case[4]) and patched.empties == (stock.empties if n > 12 else 0)
            failed += not ok
            print(f"  {'ok' if ok else 'FAIL'}  {n} actions {action:#x}, {patched.empties} empty calls")

    # A callback switches both a later update and a light on and off.
    case = make_case(rng, [TURBULENCE, TURBULENCE, LIGHT], 6)
    a, b = stock.tick(case, toggle=True), patched.tick(case, toggle=True)
    ok = isinstance(a, dict) and not compare(a, b, case[4]) and sum(slot == 0x14 for _, slot, *_ in a["calls"]) == 3
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  visibility changed during an update is seen in both walks")

    # The real billboard method is a no-op only without sub-UVs. Use
    # the same action and particle addresses again with the flag changed.
    billboard = classes(code)["billboard"]
    for sub_uv in (False, True, False):
        case = make_case(rng, [billboard, LIGHT], 5, sub_uv=sub_uv)
        a, b = stock.tick(case), patched.tick(case)
        ok = (isinstance(a, dict) and not compare(a, b, case[4]) and patched.still == 0
              and stock.still == (0 if sub_uv else 5) and len(b["calls"]) == (10 if sub_uv else 5))
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  billboard with UseSubUV={sub_uv} followed by a light")

    # Distinct NaN payloads catch operand exchanges. The fourth word in
    # each SIMD load is outside xyz and must not contribute exceptions.
    errors = 0
    for mode in (0x1F80, 0x9FC0):
        for world in (0, 1):
            for x, y, z, delta in ((0x80000000, 0, 0x800, 0x80000000),
                                   (0x7FC00011, 0xFFC00012, 0x7F800013, 0x7FC00014),
                                   (bits(1.0), bits(-1.0), 0, bits(0.5))):
                actions, particles, instance, frame, *_ = make_case(rng, [], 1)
                instance, frame, particle = map(bytearray, (instance, frame, particles[0]))
                instance[0x231], instance[9] = world, 1
                for off in (0x20, 0x30, 0x40):
                    struct.pack_into("<4I", frame, off, x, y, z, 0x7F800001)
                for off in (0x2C, 0x12C):
                    struct.pack_into("<3I", particle, off, y, z, x)
                for off in (0x5C, 0x144):
                    struct.pack_into("<3I", particle, off, z, x, y)
                case = actions, [bytes(particle)], bytes(instance), bytes(frame), delta, mode
                a, b = stock.tick(case), patched.tick(case)
                errors += not isinstance(a, dict) or bool(compare(a, b, delta))
    failed += bool(errors)
    print(f"  {'ok' if not errors else 'FAIL'}  local and world motion including NaN payloads: {errors} differ")

    # A unit direction replaces the old render position. Gravity changes
    # how the transformed position is used. Hit all four combinations.
    for direction in (0.0, 1.0):
        for gravity in (0.0, 1.0):
            actions, particles, instance, frame, delta, mode = make_case(rng, [], 1)
            instance, particle = bytearray(instance), bytearray(particles[0])
            instance[0x231] = 0
            struct.pack_into("<3f", particle, 0x68, direction, 0.0, 0.0)
            struct.pack_into("<f", particle, 0x15C, gravity)
            case = actions, [bytes(particle)], bytes(instance), frame, delta, mode
            a, b = stock.tick(case), patched.tick(case)
            ok = isinstance(a, dict) and not compare(a, b, delta)
            failed += not ok
            print(f"  {'ok' if ok else 'FAIL'}  local direction {direction}, gravity {gravity}")

    # Negative: treat every second method as empty, including lights.
    scan = own_code.offset(base.arena().symbols["particle_actions_scan"])
    skip = bytes.fromhex("8b7214 81fe50ad3100 74")     # mov esi,[edx+14h] / cmp esi,NO_UPDATE / je
    at = built.index(skip, scan, scan + 192) + len(skip) - 1
    blind = Run(built[:at] + b"\xeb" + built[at + 1:], code, copy)
    rng = random.Random(406)
    missed = sum(compare(stock.tick(case), blind.tick(case), case[4]) != []
                 for case in (make_case(rng) for _ in range(2000)))
    failed += not missed
    print(f"  {'ok' if missed else 'FAIL'}  a scan that never finds the light's update is caught: {missed} of 2000 differ")

    cfg = walk(code, TICK)
    stock.walks = {va for va in cfg for lo, hi in ((SCAN, SCAN_BACK), (UPDATE_WALK, INTEGRATED),
                                                   (PREVIOUS, PREVIOUS_DONE), (CURRENT, CURRENT_DONE),
                                                   (READY_WALK, READY_DONE)) if lo <= va < hi} | {NO_UPDATE}
    symbols = base.arena().symbols
    patched.walks = {SCAN, UPDATE_WALK, PREVIOUS, CURRENT, READY_WALK}.union(
        *(own(own_code, symbols[f"particle_actions_{s}"]) for s in ("scan", "update", "previous", "current", "ready")))
    names = classes(code)
    print("  per live particle and frame, original -> patched: the instructions of the walks, scan and motion, of the "
          "whole tick (the updates' own not counted; patch 298's box block among them), the calls made:")
    for name, count, sub_uv, shape in SHAPES:
        case = make_case(random.Random(name), [names[c] for c in shape], count, sub_uv=sub_uv)
        a, b = stock.tick(case, True), patched.tick(case, True)
        if not isinstance(a, dict) or not isinstance(b, dict) or compare(a, b, case[4]):
            failed += 1
            print(f"  FAIL  {name}: {a if isinstance(a, str) else ''} {b if isinstance(b, str) else ''}")
            continue
        made = len(a["calls"]) + stock.empties + stock.still
        print(f"        {name}: {len(shape)} actions, {count} particles: walks+motion {stock.walked / count:.1f} -> "
              f"{patched.walked / count:.1f}, tick {stock.steps / count:.1f} -> {patched.steps / count:.1f}, "
              f"calls {made / count:.1f} -> {len(b['calls']) / count:.1f}")
    if failed:
        sys.exit(1)
    print("all checks passed")


if __name__ == "__main__":
    main()
