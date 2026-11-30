#!/usr/bin/env python3
"""Run the compound-child ray walker in the stock and default-built game.
Check ordered (tester, child) callbacks and the i386 ABI, including callbacks
which start a second and third cast while the outer traversal is suspended.
"""
import random
import struct
import sys
from pathlib import Path

import check_dbvt_ray_026g as dbvt
from check_fov_026g import relocations
from unicorn import UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, Uc
from unicorn import x86_const as x

WALK, PROCESS = 0xA54A0, 0xA10B0
TESTER = dbvt.OBJ + 0x800
ENTRY_SP = dbvt.STACK + 0x80000
ALLOCS, FREES = 0x1F1D38C, 0x1F1D390


class Compound(dbvt.Machine):
    def __init__(self, image):
        super().__init__(image)
        # Process takes the tester in ESI and child in EDX. The optional nested
        # cast takes its own tester and root. Clear the request before reentry.
        stub = bytes.fromhex(
            "8b 06 85 c0 74 18"            # mov eax,[esi] / test eax,eax / jz ret
            " c7 06 00 00 00 00"           # clear the next tester
            " 50 ff 76 04 ff 76 08"        # next tester, from, root
            " 8b 46 0c"                    # mov eax,[esi+0Ch] (ray to)
        )
        call_end = PROCESS + len(stub) + 5
        self.emu.mem_write(PROCESS, stub + b"\xe8" + struct.pack("<i", WALK - call_end)
                           + bytes.fromhex("83 c4 0c c3"))
        self.emu.hook_add(UC_HOOK_CODE, self.child, begin=PROCESS, end=PROCESS)

    def child(self, cpu, _address, _size, _user):
        self.leaves.append((cpu.reg_read(x.UC_X86_REG_ESI), cpu.reg_read(x.UC_X86_REG_EDX)))
        for reg in dbvt.XMMS:
            cpu.reg_write(reg, self.rng.getrandbits(128))

    def trace(self, case, roots):
        cpu = self.emu
        self.leaves, self.steps, self.live, self.heap, self.allocations = [], 0, set(), dbvt.HEAP, 0
        cpu.mem_write(dbvt.NODES, bytes(case.nodes))
        for address, point in ((dbvt.FROM, case.origin), (dbvt.TO, case.target)):
            cpu.mem_write(address, struct.pack("<3f", *point))
        before = self.read(ALLOCS), self.read(FREES)
        for i in range(len(roots)):
            next_tester = TESTER + (i + 1) * 16 if i + 1 < len(roots) else 0
            data = next_tester, dbvt.FROM, roots[i + 1] if next_tester else 0, dbvt.TO
            cpu.mem_write(TESTER + 16 * i, struct.pack("<4I", *data))
        sp = ENTRY_SP
        cpu.mem_write(sp, struct.pack("<4I", dbvt.RETURN, roots[0], dbvt.FROM, TESTER))
        for reg, value in dbvt.GAME.items():
            cpu.reg_write(reg, value)
        cpu.reg_write(x.UC_X86_REG_EAX, dbvt.TO)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.emu_start(WALK, dbvt.RETURN, count=20_000_000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == dbvt.RETURN
        assert not self.live
        assert (self.read(ALLOCS) - before[0], self.read(FREES) - before[1]) == (self.allocations,) * 2
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + 4
        assert all(cpu.reg_read(reg) == value for reg, value in dbvt.GAME.items())
        assert bytes(cpu.mem_read(dbvt.NODES, len(case.nodes))) == case.nodes
        return self.leaves, self.allocations


def pending(case, count):
    # Bullet pushes child 0 then child 1. Following the second child leaves
    # exactly 'count' sibling pointers pending, all of them later visited.
    lo, hi = [-1024.0] * 3, [1024.0] * 3
    root = case.node(lo, hi)
    for _ in range(count):
        root = case.node(lo, hi, (case.node(lo, hi), root))
    return root


def relocated_cleanup(original, image, built):
    # All four detours consist of complete stock instructions. Only the
    # displaced inc [gNumAlignedFree] has a HIGHLOW relocation in its bytes.
    before, after = relocations(original), relocations(image)
    for first, length in ((WALK, 6), (0xA55EE, 6), (0xA5822, 8), (0xA58D0, 6)):
        addresses = range(first - 3, first + length)
        assert [a for a in addresses if before.get(a) == 3] == ([0xA58D2] if first == 0xA58D0 else [])
        assert not any(after.get(a) == 3 for a in addresses)

    # Move the cleanup detour, its target, and the free counter together. The
    # linked instructions must find the counter at that base on the heap path.
    site, delta = 0xA58D0, 0x10000000
    jump = bytes(built.emu.mem_read(site, 6))
    target = site + 5 + struct.unpack_from("<i", jump, 1)[0]
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    for addr in (site, target, FREES):
        cpu.mem_map((addr + delta) & ~4095, 8192)
    cpu.mem_map(dbvt.STACK, 8192)
    cpu.mem_write(site + delta, jump)
    cpu.mem_write(target + delta, bytes(built.emu.mem_read(target, 32)))
    for local, end, expected in ((True, 0xA58E0, 0), (False, 0xA58D6, 1)):
        sp = dbvt.STACK + 1024
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_EDI, sp + 0x90 if local else dbvt.HEAP)
        cpu.emu_start(site + delta, end + delta, count=32)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == end + delta
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp
        assert struct.unpack("<I", cpu.mem_read(FREES + delta, 4))[0] == expected


def main():
    p = dbvt.base
    original = Path(sys.argv[1]).read_bytes()
    image, _ = p.build(original, "section", Path(p.default_bin("section")).read_bytes(), None,
                       Path(p.late_join_bin()).read_bytes())
    stock, patched = Compound(original), Compound(image)
    relocated_cleanup(original, image, patched)
    rng = random.Random(264)
    total = 0
    for n in range(180):
        case = dbvt.Case(rng, "tree")
        roots = [0 if n == 0 else case.roots[0]]
        old, allocations = stock.trace(case, roots)
        new, heap = patched.trace(case, roots)
        assert old == new and allocations == int(roots[0] != 0) and heap == 0, n
        total += len(old)
    for depths in ((126,), (127,), (128,), (129,), (255,), (256,), (799,), (2, 9, 2),
                   (320, 5, 257), (9, 520, 2)):
        case = dbvt.Case(rng, "tree")
        case.origin, case.target = [1.0, 2.0, 3.0], [-14.0, 8.0, 0.5]
        roots = [pending(case, depth) for depth in depths]
        old, allocations = stock.trace(case, roots)
        new, heap = patched.trace(case, roots)
        assert old == new and len(new) == sum(d + 1 for d in depths), depths
        assert allocations - heap == len(depths), depths
        assert bool(heap) == (max(depths) > 127), depths
        total += len(old)
    print(f"190 compound walks including nested casts, {total} ordered child callbacks match; "
          "one fewer allocation for each nonempty invocation, all heap spill blocks freed")


if __name__ == "__main__":
    main()
