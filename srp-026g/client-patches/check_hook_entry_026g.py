#!/usr/bin/env python3
"""Every Rust lohook's and entry's generated entry (hooks_026g.py) against the
entry as generated until 2026-12-17 (reference_lohook, reference_entry: fxsave and
fxrstor, a `ret` through the dispatch slot), in Unicorn, over the same
machine at the site: random registers, flags (DF too), xmm0..7, MXCSR (0x9FC0
and 0x1FC0, random sticky flags), x87 control word, x87 status word (random
condition codes and sticky flags), x87 stacks of 0 to 8 values of every kind
(and an empty one whose TOP is not 0), and the site's stack. A stub handler
logs what it sees (its stack's alignment, the Regs, the dispatch slot, the
saved xmm0..7, the site's stack, the live MXCSR, x87 words and xmm) and then,
by the case, writes through the Context (a register, the flags, xmm0 and
xmm3), clobbers xmm0..7 and raises MXCSR flags, works the x87 stack (balanced,
or leaving a value), clears its flags, loads other control words; and returns
each Flow its site has (Continue, Skip, each exit), behind each gate, `only`
and filter state. A whole replacement goes directly to its single exit.

A bare entry (hooks_026g.py: a function's start that nothing calls directly)
keeps the general registers and the flags only: those, ESP, the site's stack
and what the handler saw must be the reference's, its handler is given no
xmm registers, and the floating-point machine where it leaves must be, bit
for bit, what the same handler by itself leaves of the same machine.

Where the entry leaves (the replay's first byte, past the span, an exit, the
entry's caller), everything the game can observe must be equal: the general
registers, ESP, the flags, xmm0..7, MXCSR, the x87 control, status and tag
words, the x87 registers that hold a value, the site's stack, and the stop
itself; and what the handler saw. Not compared, and counted where they differ
(hooks_026g.py, MACHINE_AREA): the x87 last-instruction and operand pointers,
the contents of empty x87 registers, the stack below the site's ESP; and at a
site with the light save, a stack of eight values (TOP 0), which x87_room
rules out there by the game's own code.

    python check_hook_entry_026g.py <original survarium.exe> [--every N | --bare]

`--every N`: each Nth entry; `--bare`: the bare entries alone, all of them.

Requires Python `unicorn`, NASM and ld (the dev shell).
"""
import random
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL
from unicorn import x86_const as X

import patch_026g as base
import hooks_026g as H

BLOB = 0x70000000                   # the entries, the stub and the setup, linked here
CFG = 0x7F000000                    # the case: the stub's orders, the site's x87 values, the logs
STACK = 0x7E000000
SITE_ESP = STACK + 0x80000 - 0x40   # the site's ESP (4-aligned, not 16)
GP = ("eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi")
REG = {r: getattr(X, f"UC_X86_REG_{r.upper()}") for r in GP}
# The stub's behaviours (bits of CFG+4): Context writes (a register and the
# flags; xmm0 and xmm3), SSE work (xmm0..7 clobbered, MXCSR's ZE, IE, PE
# raised), x87 work (two pushes, a compare, a store, both popped), fnclex,
# other control words loaded (x87 0x027F, MXCSR's rounding), a value left on
# the x87 stack.
BEHAVIOURS = (0, 1 | 2, 4, 8, 8 | 16, 32 | 64, 128, 0xFF)
X87_WORK = 8 | 16 | 128             # the behaviours that push onto the x87 stack or change its status word
SETUP = f"""
%define CFG {CFG:#x}
setup:                              ; the site's x87 stack, status and control words, MXCSR
    fninit
    mov ecx, [CFG + 0x24]
.empty: test ecx, ecx
    jz .values
    fdecstp
    dec ecx
    jmp .empty
.values: xor edx, edx
.next: cmp edx, [CFG + 0x20]
    jae .env
    lea eax, [edx + edx * 4]
    fld tword [CFG + 0x40 + eax * 2]
    inc edx
    jmp .next
.env: fnstenv [CFG + 0x100]
    mov ax, [CFG + 0x2C]
    mov [CFG + 0x100], ax
    mov ax, [CFG + 0x104]
    and ax, 0x3800
    or ax, [CFG + 0x28]
    mov [CFG + 0x104], ax
    fldenv [CFG + 0x100]
    ldmxcsr [CFG + 0x30]
global setup_end
setup_end:
    nop
global probe
probe:
    fxsave [CFG + 0x400]
global probe_end
probe_end:
    nop
global caller_return
caller_return:
    nop
global alone
alone:                              ; the stub by itself on the site's machine: what it leaves of the floating point
    pushfd
    pushad
    cld
    mov ebp, esp
    and esp, -16
    sub esp, 4
    push 0
    push ebp
    push esp
    call stub_handler
global alone_end
alone_end:
    nop
stub_handler:                       ; cdecl (&Frame): log, act, return the case's Flow
    push ebx
    push esi
    push edi
    push ebp
    mov ebx, [esp + 20]
    mov esi, [ebx]                  ; Regs
    mov edi, [ebx + 4]              ; xmm0..7 as saved (at XMM0, the Context's offset); none at a bare entry
    test edi, edi
    jz .bare
    add edi, XMM0
.bare:
    lea eax, [esp + 20]
    and eax, 15
    mov [CFG + 0x200], eax          ; ESP at the call, mod 16
    xor ecx, ecx
.regs: mov eax, [esi + ecx * 4]     ; the Regs and the dispatch slot above them
    mov [CFG + 0x204 + ecx * 4], eax
    inc ecx
    cmp ecx, 10
    jb .regs
    test edi, edi
    jz .site
    xor ecx, ecx
.xmm: mov eax, [edi + ecx * 4]
    mov [CFG + 0x240 + ecx * 4], eax
    inc ecx
    cmp ecx, 32
    jb .xmm
.site: mov edx, [esi + 12]
    add edx, 8                      ; the site's ESP (Context::site_esp)
    xor ecx, ecx
.stack: mov eax, [edx + ecx * 4]
    mov [CFG + 0x2C0 + ecx * 4], eax
    inc ecx
    cmp ecx, 16
    jb .stack
    stmxcsr [CFG + 0x300]
    fnstcw [CFG + 0x304]
    fnstsw [CFG + 0x306]
""" + "".join(f"    movups [CFG + {0x310 + 16 * i:#x}], xmm{i}\n" for i in range(8)) + """
    mov eax, [CFG + 4]
    test eax, 1
    jz .b2
    mov dword [esi + 24], 0xC0FFEE  ; ecx
    xor dword [esi + 32], 0x8C1     ; CF, ZF, SF, OF
.b2: test eax, 2
    jz .b4
    test edi, edi                   ; no handler writes what its entry does not keep
    jz .b4
    mov dword [edi + 48], 0x3FC00000
    mov dword [edi], 0x12345678
.b4: test eax, 4
    jz .b8
    pxor xmm0, xmm0
    movss xmm1, [CFG + 0xA0]
    divss xmm1, xmm0                ; ZE
    movss xmm2, [CFG + 0xA4]
    sqrtss xmm2, xmm2               ; IE
    movss xmm3, [CFG + 0xA0]
    divss xmm3, [CFG + 0xA8]        ; PE
    pcmpeqd xmm4, xmm4
    pcmpeqd xmm5, xmm5
    pcmpeqd xmm6, xmm6
    pcmpeqd xmm7, xmm7
.b8: test eax, 8
    jz .b16
    fld1
    fldpi
    fdivp st1, st0
    fcom dword [CFG + 0xA0]
    fstp dword [CFG + 0xAC]
    fild dword [CFG + 0xA8]
    fstp st0
.b16: test eax, 16
    jz .b32
    fnclex
.b32: test eax, 32
    jz .b64
    fldcw [CFG + 0x10]
.b64: test eax, 64
    jz .b128
    ldmxcsr [CFG + 0x14]
.b128: test eax, 128
    jz .done
    fldz
.done: mov eax, [CFG]
    pop ebp
    pop edi
    pop esi
    pop ebx
    ret
"""


def reference_lohook(h):
    """The lohook entry as hooks_026g.py generated it until this change (at
    6ad6f8d32c), the reference."""
    e, past = h["entry"], h["site"] + len(h["original"])
    lines = [f"global {e}", f"extern {h['shim']}", f"{e}:"]
    if h.get("gate"):
        gate = H.gate_name(h)
        lines += [f"extern {gate}", "    pushfd", f"    cmp byte [{gate}], 0",
                  f"    jne {e}_save", "    popfd", f"    jmp {e}_replay",
                  f"{e}_save:", "    popfd"]
    save = ["    lea esp, [esp - 4]", "    pushfd"]
    if h.get("only") and h["only"].index:
        only = h["only"]
        lines += [f"extern {e}_only", "    pushfd", *only.index.instructions(),
                  "    cmp eax, 256", f"    jae {e}_pass",
                  f"    bt dword [{e}_only], eax", f"    jc {e}_found",
                  f"{e}_pass:", "    pop eax", "    popfd", f"    jmp {e}_replay",
                  f"{e}_found:", "    xchg eax, [esp + 4]", "    xchg eax, [esp]"]
        save = []
    elif h.get("only"):
        reg = h["only"].register
        lines += [f"extern {e}_only", "    pushfd",
                  f"    cmp {reg}, 256", f"    jae {e}_pass",
                  f"    bt dword [{e}_only], {reg}", f"    jc {e}_save",
                  f"{e}_pass:", "    popfd", f"    jmp {e}_replay",
                  f"{e}_save:", "    popfd"]
    if h.get("filter"):
        lines += [f"extern {h['filter']}", "    pushfd", f"    call {h['filter']}",
                  f"    jc {e}_enter", "    popfd", f"    jmp {e}_replay",
                  f"{e}_enter:", "    popfd"]
    lines += [*save, "    pushad", "    cld", "    mov ebp, esp",
              "    sub esp, 512", "    and esp, -16", "    fxsave [esp]", "    mov edi, esp",
              "    sub esp, 8", "    and esp, -16", "    mov [esp], ebp", "    mov [esp+4], edi",
              "    mov eax, esp", "    sub esp, 12", "    push eax", f"    call {h['shim']}",
              f"    mov edx, {e}_replay", "    cmp eax, 0", f"    je {e}_go",
              f"    mov edx, {past:#x}", "    cmp eax, 1", f"    je {e}_go"]
    for i, (_, addr) in enumerate(h["exits"]):
        lines += [f"    mov edx, {addr:#x}", f"    cmp eax, {2 + i}", f"    je {e}_go"]
    lines += ["    ud2", f"{e}_go:", "    mov [ebp + 36], edx",
              "    fxrstor [edi]", "    mov esp, ebp", "    popad", "    popfd", "    ret",
              f"{e}_replay:", "    db " + ", ".join(f"0x{b:02x}" for b in h["original"]), f"    jmp {past:#x}"]
    return lines


def reference_entry(h):
    e = h["entry"]
    return [f"global {e}", f"extern {h['shim']}", f"{e}:", "    lea esp, [esp - 4]", "    pushfd", "    pushad",
            "    cld", "    mov ebp, esp", "    sub esp, 512", "    and esp, -16", "    fxsave [esp]", "    mov edi, esp",
            "    sub esp, 8", "    and esp, -16", "    mov [esp], ebp", "    mov [esp+4], edi",
            "    mov eax, esp", "    sub esp, 12", "    push eax", f"    call {h['shim']}",
            "    cmp eax, 0", f"    je {e}_go", "    ud2",
            f"{e}_go:", "    fxrstor [edi]", "    mov esp, ebp", "    popad", "    popfd",
            "    lea esp, [esp + 4]", "    ret"]


def build(hs, entry_of, routines, xmm0):
    """The entries of `hs` (entry_of(h)'s lines), the routines, the stub
    standing in for every shim (its Context's xmm0 at `xmm0` past the
    Frame's pointer), the gates', `only` sets' and filters' data, linked at
    BLOB: (code, {symbol: VA})."""
    lines = ["bits 32", "section .text", f"%define XMM0 {xmm0}", SETUP, *routines]
    stand_ins = {}
    for h in hs:
        lines += [line for line in entry_of(h) if not line.startswith("extern ")]
        stand_ins[h["shim"]] = "    jmp stub_handler"
        if h.get("gate"):
            stand_ins[H.gate_name(h)] = "    dd 0"
        if h.get("only"):
            stand_ins[h["entry"] + "_only"] = "    times 8 dd 0"
        if h.get("filter"):
            stand_ins[h["filter"]] = f"    bt dword [{CFG + 8:#x}], 0\n    ret"
    for symbol, body in stand_ins.items():
        lines += [f"global {symbol}", "align 4", f"{symbol}:", body]
    with tempfile.TemporaryDirectory() as folder:
        f = lambda n: str(Path(folder) / n)
        Path(f("t.asm")).write_text("\n".join(lines) + "\n")
        subprocess.run(["nasm", "-f", "elf32", f("t.asm"), "-o", f("t.o")], check=True)
        subprocess.run(["ld", "-m", "elf_i386", "-Ttext", hex(BLOB), "-e", "setup", "--no-warn-rwx-segments",
                        "-o", f("t.elf"), f("t.o")], check=True, capture_output=True)
        subprocess.run(["objcopy", "-O", "binary", "-j", ".text", f("t.elf"), f("t.bin")], check=True)
        code = Path(f("t.bin")).read_bytes()
        symbols = {}
        for line in subprocess.run(["nm", f("t.elf")], capture_output=True, text=True, check=True).stdout.splitlines():
            parts = line.split()
            if len(parts) == 3:
                symbols[parts[2]] = int(parts[0], 16)
    return code, symbols


class Machine:
    def __init__(self, original, code, symbols):
        self.uc = uc = Uc(UC_ARCH_X86, UC_MODE_32)
        headers = base.Headers(original)
        size = struct.unpack_from("<I", original, headers.size_of_image_at)[0]
        uc.mem_map(base.IMAGE_BASE, (size + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        for _, rva, _, raw, rsize, _ in headers.sections(original):
            uc.mem_write(base.IMAGE_BASE + rva, bytes(original[raw:raw + rsize]))
        uc.mem_map(BLOB, (len(code) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
        uc.mem_write(BLOB, code)
        uc.mem_map(CFG, 0x1000, UC_PROT_ALL)
        uc.mem_map(STACK, 0x100000, UC_PROT_ALL)
        self.symbols = symbols

    def alone(self, case):
        """What the stub by itself leaves of the floating-point machine, from the case's."""
        return self.run(case, self.symbols["alone"], self.symbols["alone_end"])

    def run(self, case, start, stop):
        """The case's machine at `start`, run to `stop`: what the game sees
        there, and what the handler saw."""
        uc = self.uc
        uc.mem_write(CFG, bytes(case["cfg"]))
        uc.mem_write(SITE_ESP - 0x1000, bytes(0x1000))
        uc.mem_write(SITE_ESP, bytes(case["stack"]))
        uc.emu_start(self.symbols["setup"], self.symbols["setup_end"])
        for name, value in case["regs"].items():
            uc.reg_write(REG[name], value)
        uc.reg_write(X.UC_X86_REG_EFLAGS, case["eflags"])
        for i, value in enumerate(case["xmm"]):
            uc.reg_write(getattr(X, f"UC_X86_REG_XMM{i}"), value)
        uc.emu_start(start, stop, count=100000)
        out = {r: uc.reg_read(REG[r]) for r in GP}
        out["eip"], out["eflags"] = uc.reg_read(X.UC_X86_REG_EIP), uc.reg_read(X.UC_X86_REG_EFLAGS)
        out["stack"] = bytes(uc.mem_read(SITE_ESP, 0x100))
        out["seen"] = bytes(uc.mem_read(CFG + 0x200, 0x190))
        uc.emu_start(self.symbols["probe"], self.symbols["probe_end"])
        fx = bytes(uc.mem_read(CFG + 0x400, 512))
        out.update(fcw=fx[0:2], fsw=fx[2:4], ftw=fx[4], mxcsr=fx[24:28], xmm=fx[160:288],
                   pointers=fx[6:24], st=[fx[32 + 16 * i:42 + 16 * i] for i in range(8)])
        top = (struct.unpack("<H", out["fsw"])[0] >> 11) & 7
        out["held"] = [i for i in range(8) if out["ftw"] >> ((top + i) & 7) & 1]
        return out


VALUES = [b"\0" * 10, struct.pack("<QH", 0x8000000000000000, 0x3FFF), struct.pack("<QH", 0xC90FDAA22168C235, 0x4000),
          struct.pack("<QH", 0x8000000000000000, 0x7FFF), struct.pack("<QH", 0xC000000000000000, 0xFFFF),
          struct.pack("<QH", 0x0000000000000001, 0x0000), struct.pack("<QH", 0x8000000000000000, 0x3F81)]


def case_for(rng, depth, mxcsr, flow, behaviour):
    """A site's machine (depth -1: an empty stack whose TOP is 3) and the
    stub's orders: `cfg` the stub's and the set-up's memory, `writes` the
    gate's and the `only` set's bytes."""
    values = b"".join(rng.choice(VALUES) if rng.random() < 0.3 else
                      struct.pack("<QH", rng.getrandbits(64) | 1 << 63, rng.randrange(0x3F00, 0x4100) | rng.choice((0, 0x8000)))
                      for _ in range(8))
    sw = rng.choice((0, 0x100, 0x200, 0x400, 0x4000, 0x4500)) | rng.getrandbits(7)    # C3..C0, SF and the flags
    cfg = bytearray(0x400)                         # the logs below 0x400 cleared too
    struct.pack_into("<III", cfg, 0, flow, behaviour, 0)
    struct.pack_into("<HxxI", cfg, 0x10, 0x027F, (mxcsr ^ 0x6000) | 0x3F)
    struct.pack_into("<IIHHI", cfg, 0x20, max(depth, 0), 3 if depth < 0 else 0, sw,
                     rng.choice((0x007F, 0x007F, 0x027F, 0x037F, 0x0C7F)), mxcsr | rng.getrandbits(6))
    cfg[0x40:0x90] = values
    struct.pack_into("<fff", cfg, 0xA0, 1.0, -1.0, 3.0)
    regs = {r: rng.getrandbits(32) for r in GP}
    regs["esp"] = SITE_ESP
    return {"regs": regs, "eflags": 0x202 | (rng.getrandbits(32) & 0xCD5),
            "xmm": [rng.getrandbits(128) for _ in range(8)], "stack": bytearray(rng.getrandbits(8) for _ in range(0x100)),
            "cfg": cfg, "writes": []}


#: what of the machine is the floating point's
FLOATING = ("fcw", "fsw", "ftw", "mxcsr", "xmm", "held", "st")
#: where in what the stub saw the saved xmm0..7 are
SEEN_XMM = slice(0x40, 0xC0)


def compare_bare(old, new, alone):
    """The same of a bare entry, which keeps the general registers and the flags and leaves the floating-point
    machine to its handler: the first as the reference's, the second as the handler by itself leaves it."""
    seen = lambda out: out["seen"][:SEEN_XMM.start] + out["seen"][SEEN_XMM.stop:]
    differ = [k for k in (*GP, "eflags", "stack") if old[k] != new[k]]
    differ += ["seen"] if seen(old) != seen(new) or any(new["seen"][SEEN_XMM]) else []
    return differ + [f"{k}, which is not as the handler left it" for k in FLOATING if new[k] != alone[k]]


def compare(old, new):
    """The observable fields that differ, and the excluded ones that do."""
    differ = [k for k in (*GP, "eflags", "stack", "seen", "fcw", "fsw", "ftw", "mxcsr", "xmm", "held")
              if old[k] != new[k]]
    differ += [f"st{i}" for i in old["held"] if old["st"][i] != new["st"][i]]
    excluded = []
    if old["pointers"] != new["pointers"]:
        excluded.append("x87 pointers")
    if any(old["st"][i] != new["st"][i] for i in range(8) if i not in old["held"]):
        excluded.append("empty x87 registers")
    return differ, excluded


def ways(h, entered):
    """(Flow code, its name, where the entry leaves for it): every Flow the
    site has; an `entry` returns to its caller."""
    if h["kind"] == "entry":
        return [(0, "Continue", lambda m: m.symbols["caller_return"])]
    if h.get("replaces"):
        # The reference stub returns the first named exit. The generated entry jumps there unconditionally.
        ((name, address),) = h["exits"]
        return [(2, name, lambda m: address)]
    past = h["site"] + len(h["original"])
    return [(0, "Continue", entered), (1, "Skip", lambda m: past)] + [
        (2 + i, name, lambda m, a=address: a) for i, (name, address) in enumerate(h["exits"])]


def prefixes(h, entered, first):
    """(how a case's prefix state is set, where the entry leaves without the
    handler): the handler's way (a gate on, a value in the `only` set, the
    filter's carry), and on a case's first run the way past it (None)."""
    e = h["entry"]
    if h.get("gate"):
        def gate(on):
            return lambda case: case["writes"].append((H.gate_name(h), struct.pack("<I", on)))
        return [(gate(1), None)] + ([(gate(0), entered)] if first else [])
    if h.get("only"):
        only = h["only"]

        def held(inside):
            def prepare(case):
                index = case["regs"]["eax"] & 0xFF
                bits = bytearray(32)
                if inside:
                    bits[index // 8] |= 1 << index % 8
                case["writes"].append((e + "_only", bytes(bits)))
                if only.index:
                    base_reg = case["regs"][only.index.base]
                    case["regs"][only.index.element] = (base_reg + only.index.offset + index * only.index.stride) & 0xFFFFFFFF
                else:
                    case["regs"][only.register] = index
            return prepare
        return [(held(True), None)] + ([(held(False), entered)] if first else [])
    if h.get("filter"):
        def carry(on):
            return lambda case: struct.pack_into("<I", case["cfg"], 8, on)
        return [(carry(1), None)] + ([(carry(0), entered)] if first else [])
    return [(lambda case: None, None)]


def main():
    exe = sys.argv[1]
    every = int(sys.argv[sys.argv.index("--every") + 1]) if "--every" in sys.argv else 1
    original = open(exe, "rb").read()
    hs = [h for h in H.hooks(exe=H.original_reader(original)) if h["kind"] in ("lohook", "entry")]
    hs = [h for h in hs if h.get("bare")] if "--bare" in sys.argv else hs[::every]
    old = Machine(original, *build(hs, lambda h: reference_lohook(h) if h["kind"] == "lohook" else reference_entry(h),
                                   [], 160))         # the Context's XMM0 until this change: the fxsave area's
    new = Machine(original, *build(hs, lambda h: H.lohook_entry(h) if h["kind"] == "lohook" else H.entry_template(h),
                                   H.machine_routines(), 0))
    assert old.symbols["caller_return"] == new.symbols["caller_return"]
    rng = random.Random(2026_12_17)
    counts = {"cases": 0, "equal": 0, "x87 pointers": 0, "empty x87 registers": 0, "eight values, light save": 0, "bare": 0}
    failures = []
    for n, h in enumerate(hs):
        e = h["entry"]
        replayed = lambda m, e=e: m.symbols[f"{e}_replay"]
        if h.get("replaces") and f"{e}_replay" in new.symbols:
            failures.append(f"{e}: the replacement still has a replay of retired code")
        for m in (old, new):
            if h["kind"] == "lohook" and not h.get("replaces"):
                at, span = replayed(m), h["original"]
                tail = bytes(m.uc.mem_read(at + len(span), 5))
                if (bytes(m.uc.mem_read(at, len(span))) != span or tail[0] != 0xE9
                        or (at + len(span) + 5 + struct.unpack("<i", tail[1:])[0]) & 0xFFFFFFFF != h["site"] + len(span)):
                    failures.append(f"{e}: the replay is not the span and a jump past it")
        for flow, label, leaves in ways(h, replayed):
            for b, behaviour in enumerate(BEHAVIOURS):
                for k in range(3):
                    depth = (n + 3 * b + k + flow) % 10 - 1
                    mxcsr = (0x9FC0, 0x1FC0)[(b + k) % 2]
                    for prepare, passed in prefixes(h, replayed, b == 0 and k == 0):
                        case = case_for(rng, depth, mxcsr, flow, behaviour)
                        if h["kind"] == "entry":         # called: the return address, then the arguments
                            struct.pack_into("<I", case["stack"], 0, old.symbols["caller_return"])
                        prepare(case)
                        stop = passed or leaves
                        outs = []
                        for m in (old, new):
                            for symbol, data in case["writes"]:
                                m.uc.mem_write(m.symbols[symbol], data)
                            outs.append(m.run(case, m.symbols[e], stop(m)))
                        counts["cases"] += 1
                        if h.get("bare"):
                            counts["bare"] += 1
                            differ, excluded = compare_bare(*outs, new.alone(case)), []
                        else:
                            differ, excluded = compare(*outs)
                        if outs[0]["eip"] != stop(old) or outs[1]["eip"] != stop(new):
                            differ.append(f"stops at {outs[0]['eip']:#x} / {outs[1]['eip']:#x}")
                        for item in excluded:
                            counts[item] += 1
                        if differ and h.get("save") == H.SAVE and depth == 8 and behaviour & X87_WORK:
                            counts["eight values, light save"] += 1
                        elif differ:
                            failures.append(f"{h.get('site_name')} {e} {label if passed is None else 'passed by'} "
                                            f"behaviour {behaviour:#x} depth {depth} MXCSR {mxcsr:#x}: {', '.join(differ)}")
                        else:
                            counts["equal"] += 1
    light = sum(h.get("save") == H.SAVE for h in hs)
    print(f"{len(hs)} entries ({light} lohooks with the light save, "
          f"{sum(h['kind'] == 'lohook' for h in hs) - light} with the full one, "
          f"{sum(h['kind'] == 'entry' for h in hs)} entries of our own code), {counts['cases']} cases:")
    print(f"  {counts['equal']} equal in everything compared")
    print(f"  of them at a bare entry, whose general registers, flags and stack are the reference's and whose "
          f"floating-point machine is as its handler left it: {counts['bare']} cases")
    print(f"  not compared, different in: x87 pointers {counts['x87 pointers']}, "
          f"empty x87 registers {counts['empty x87 registers']} cases")
    print(f"  eight x87 values (TOP 0) at a light save's site, ruled out there by x87_room, and a handler that "
          f"works the x87 stack: {counts['eight values, light save']} cases differ")
    for f in failures[:40]:
        print("  FAIL", f)
    print(f"{len(failures)} failures")
    raise SystemExit(1 if failures else 0)


if __name__ == "__main__":
    main()
