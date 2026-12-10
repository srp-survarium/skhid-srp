#!/usr/bin/env python3
"""Run patch 326, a sun cascade's cached casters found in the frame before's
casters by a table (rust/patches/src/shadow_caster_find.rs,
vostok/shadow_casters.rs; ../docs/notes/client_patch.md 3.142), in the default
build beside the original exe.

    python check_shadow_caster_find_026g.py <original survarium.exe>

Requires Python `unicorn`. stage_shadow_direct::execute's split of the
cascades' casters for their cache (0x17321E, after `cmp byte [esp+17h],0`, to
0x1732DF, the loop's end) runs in both exes over a made-up stage: for each
cascade its casters of this frame (C, +400F4h + 800Ch x i) and of the frame
before (D, +60124h), each caster 8 bytes (a surface, its crosses-edge byte,
three bytes of whatever), and its static (A, +94h) and moving (B, +200C4h)
lists holding casters of an earlier frame. is_cached_caster (0x172BF0) is a
stub in both, the same answer for a surface and a cascade (it reads the
surface only through the scene); push_back (0x176000) and `find` (0x1762E0)
are the game's. Every import is a failure, GetCurrentThreadId 1.

- Cases: lists of 0 to 4096 casters; surfaces repeated in C and in D (with
  differing crosses-edge bytes: the first of D answers), a surface of 0 in D,
  surfaces of one hash bucket, a C of 4096 new casters against a D of 4096;
  the loop from cascade 0 and from cascade 1 (three cascades).
- After the loop, in the build as in the original: A and B of every cascade
  byte for byte (their ends and every caster, its three loose bytes too),
  C and D untouched, the stub asked about the same casters in the same order,
  EBX, EBP and ESP, and the loop's frame ([esp+28h] C's end).
- EAX, ECX, EDX, ESI and EDI are not compared: the loop leaves them as its
  last caster's search or push left them, and the code after the loop writes
  each before it reads it (0x1732DF..0x173484, 0x1736AF..0x173769).
"""
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

START, END, SITE = 0x17321E, 0x1732DF, 0x173261
IS_CACHED = 0x172BF0
THREAD_SLOT = 0x870118
ENGINE_TSV = "engine_026g.tsv"
DATA, STACK, STUBS = 0x30000000, 0x21000000, 0x31000000
FORBIDDEN, THREAD = STUBS, STUBS + 0x10
STAGE = DATA
SP = STACK + 0x8000
LIST, ROOM = 0x800C, 4096
A, B, C, D = 0x94, 0x200C4, 0x400F4, 0x60124
KEPT = (UC_X86_REG_EBX, UC_X86_REG_EBP)


def list_at(kind, cascade):
    return STAGE + kind + LIST * cascade


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x90000), (STACK, 0x10000), (STUBS, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.forbidden = []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=FORBIDDEN, end=FORBIDDEN)
        emu.hook_add(UC_HOOK_CODE, self.is_cached, begin=IS_CACHED, end=IS_CACHED)
        self.cached, self.asked = None, []

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def dword(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def stub(self, emu, address, size, _):
        self.forbidden.append(hex(self.dword(emu.reg_read(UC_X86_REG_ESP))))
        emu.emu_stop()

    def is_cached(self, emu, address, size, _):
        """is_cached_caster: AL the case's answer for (surface, cascade), ret 4; ECX and EDX
        clobbered as a call may leave them."""
        esp = emu.reg_read(UC_X86_REG_ESP)
        surface, cascade = emu.reg_read(UC_X86_REG_EDI), self.dword(esp + 4)
        self.asked.append((surface, cascade))
        emu.reg_write(UC_X86_REG_EAX, 0x5A5A5A00 | self.cached(surface, cascade))
        emu.reg_write(UC_X86_REG_ECX, 0xC1C1C1C1)
        emu.reg_write(UC_X86_REG_EDX, 0xD1D1D1D1)
        emu.reg_write(UC_X86_REG_ESP, esp + 8)
        emu.reg_write(UC_X86_REG_EIP, self.dword(esp))

    def fill(self, kind, cascade, casters):
        at = list_at(kind, cascade)
        begin = at + 0xC
        self.word(at, begin)
        self.word(at + 4, begin + 8 * len(casters))
        self.word(at + 8, begin + 0x8000)
        self.emu.mem_write(begin, b"".join(casters))

    def caster_bytes(self, kind, cascade):
        at = list_at(kind, cascade)
        begin, end, cap = self.dword(at), self.dword(at + 4), self.dword(at + 8)
        return begin, end, cap, bytes(self.emu.mem_read(begin, max(0, end - begin)))

    def run(self, case):
        emu = self.emu
        emu.mem_write(DATA, bytes(0x90000))
        for cascade, lists in enumerate(case["lists"]):
            for kind in (A, B, C, D):
                self.fill(kind, cascade, lists[kind])
        self.cached, self.asked = case["cached"], []
        emu.mem_write(SP, bytes(range(0x40)))                    # execute's frame, made up
        self.word(SP + 0x20, STAGE)
        self.word(SP + 0x24, case["first"])
        self.word(SP + 0x2C, 4)
        regs = {UC_X86_REG_EAX: 0x11111111, UC_X86_REG_EBX: 4, UC_X86_REG_ECX: 0x22222222,
                UC_X86_REG_EDX: 0x33333333, UC_X86_REG_ESI: 0x44444444, UC_X86_REG_EDI: 0x55555555,
                UC_X86_REG_EBP: 0x66666666}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        emu.emu_start(START, END, count=400_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == END, hex(emu.reg_read(UC_X86_REG_EIP))
        return {
            "lists": {(kind, cascade): self.caster_bytes(kind, cascade) for cascade in range(4) for kind in (A, B, C, D)},
            "asked": list(self.asked),
            "registers": {reg: emu.reg_read(reg) for reg in KEPT},
            "stack pointer": emu.reg_read(UC_X86_REG_ESP) - SP,
            "frame": bytes(emu.mem_read(SP, 0x40)),
        }


def caster(rng, surface, crosses):
    return struct.pack("<IB3s", surface, crosses, bytes(rng.randrange(256) for _ in range(3)))


def make_case(rng, what, first, sizes, surfaces, zero_in_d=False):
    """sizes: per cascade (C, D); surfaces(rng) a surface; the stub keeps 3 of 4 (surface, cascade)."""
    lists = []
    for n_now, n_before in sizes:
        before = [caster(rng, 0 if zero_in_d and rng.randrange(20) == 0 else surfaces(rng), rng.randrange(3) == 0)
                  for _ in range(n_before)]
        now = [caster(rng, surfaces(rng), rng.randrange(2)) for _ in range(n_now)]
        old = [caster(rng, surfaces(rng), 1) for _ in range(rng.randrange(5))]
        lists.append({A: old, B: list(old), C: now, D: before})
    salt = rng.randrange(1 << 32)
    return {"what": what, "first": first, "lists": lists,
            "cached": lambda surface, cascade: int((surface * 2654435761 + cascade * 40503 + salt) % 4 != 0)}


def cases():
    rng = random.Random(326)
    few = lambda pool: (lambda r: 0x1000_0000 + 0x40 * r.randrange(pool))
    heap = lambda r: 0x0A00_0000 + 16 * r.randrange(1 << 16)
    bucket = lambda r: r.randrange(1, 1 << 12) << 20
    yield make_case(rng, "empty lists", 0, [(0, 0)] * 4, heap)
    yield make_case(rng, "casters and no frame before", 0, [(40, 0), (0, 30), (5, 5), (0, 0)], heap)
    yield make_case(rng, "a few surfaces repeated in C and in D", 0, [(120, 150), (90, 60), (30, 200), (1, 1)], few(25))
    yield make_case(rng, "repeats, D with surfaces of 0", 0, [(200, 180), (150, 150), (60, 70), (10, 9)], few(40), True)
    yield make_case(rng, "surfaces of one hash bucket", 0, [(300, 300), (250, 280), (100, 90), (20, 30)], bucket)
    yield make_case(rng, "heap-like surfaces, from cascade 1", 1, [(500, 480), (400, 420), (300, 290), (0, 0)], heap)
    yield make_case(rng, "repeats from cascade 1", 1, [(64, 64), (128, 32), (32, 128), (0, 0)], few(16))
    yield make_case(rng, "full lists: 4096 new casters against 4096", 0, [(ROOM, ROOM), (8, 8), (0, 0), (0, 0)],
                    lambda r: 0x0800_0000 + 16 * r.randrange(1 << 20))
    # a C of D's own surfaces, shuffled: every cached caster found
    case = make_case(rng, "this frame's casters the frame before's, shuffled", 0, [(0, 700), (0, 300), (0, 0), (0, 0)], heap)
    for lists in case["lists"]:
        lists[C] = [d[:4] + bytes([rng.randrange(2)]) + d[5:] for d in lists[D]]
        rng.shuffle(lists[C])
    yield case


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def check(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    check("the site is hooked in the build", bytes(built[SITE - 0x11000 + 0x400:][:1]) == b"\xe9"
          and bytes(original[SITE - 0x11000 + 0x400:][:16]) == bytes.fromhex("8b8330000200 8bab2c000200 89442428"))
    stock_run, build_run = Run(original), Run(bytes(built))
    total = 0
    for case in cases():
        was, now = stock_run.run(case), build_run.run(case)
        what = case["what"]
        drawn = sum(len(was["lists"][(kind, i)][3]) // 8 for kind in (A, B) for i in range(4))
        total += sum(len(lists[C]) for lists in case["lists"])
        for (kind, cascade), lists in was["lists"].items():
            name = {A: "A", B: "B", C: "C", D: "D"}[kind]
            check(f"{what}: cascade {cascade}'s {name} as the original's", lists == now["lists"][(kind, cascade)],
                  f"{len(lists[3]) // 8} / {len(now['lists'][(kind, cascade)][3]) // 8} casters")
        check(f"{what}: is_cached_caster asked the same, in order ({len(was['asked'])})", was["asked"] == now["asked"])
        for key in ("registers", "stack pointer", "frame"):
            check(f"{what}: the {key} as the original's", was[key] == now[key], f"{was[key]!r} / {now[key]!r}")
        if case["what"] == "empty lists":
            check(f"{what}: nothing drawn", drawn == 0)
    if failed:
        raise SystemExit(f"patch 326: {failed} failed")
    print(f"patch 326: the split of {total} casters over 9 stages (repeats, surfaces of 0 in D, one hash bucket, "
          f"4096 against 4096, from cascade 0 and 1): A and B byte for byte, the same questions to "
          f"is_cached_caster, C and D untouched, EBX, EBP, ESP and the frame the original's")


if __name__ == "__main__":
    main()
