#!/usr/bin/env python3
"""Compare the ordered child callbacks, ABI and allocations of compound volume sweeps."""
import random
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn import x86_const as x

import check_dbvt_ray_026g as dbvt
from check_compound_ray_stack_026g import ALLOCS, FREES, ENTRY_SP, TESTER, pending, relocated_cleanup

WALK, PROCESS = 0xA58F0, 0xA2C30
QUERY = dbvt.OBJ + 0x601  # input may be unaligned


class Sweep(dbvt.Machine):
    def __init__(self, image):
        super().__init__(image)
        # Each tester holds a nested tester/root pair. Consume it once, while
        # the calling walk still owns its pending siblings. WALK returns with ret 8.
        nested = bytes.fromhex("8b 06 85 c0 74 14"  # mov eax,[esi]; test eax,eax; jz ret
                               " c7 06 00 00 00 00"  # clear the request
                               " 50 ff 76 04 b8") + struct.pack("<I", QUERY)
        call = struct.pack("<i", WALK - (PROCESS + len(nested) + 5))
        self.emu.mem_write(PROCESS, nested + b"\xe8" + call + b"\xc3")
        self.emu.hook_add(UC_HOOK_CODE, self.child, begin=PROCESS, end=PROCESS)

    def child(self, cpu, _address, _size, _user):
        self.leaves.append((cpu.reg_read(x.UC_X86_REG_ESI), cpu.reg_read(x.UC_X86_REG_EDX)))
        for reg in (*dbvt.XMMS, x.UC_X86_REG_EAX, x.UC_X86_REG_ECX, x.UC_X86_REG_EDX):
            cpu.reg_write(reg, self.rng.getrandbits(128 if reg in dbvt.XMMS else 32))

    def trace(self, case, roots, volume):
        cpu = self.emu
        self.leaves, self.steps, self.live, self.heap, self.allocations = [], 0, set(), dbvt.HEAP, 0
        cpu.mem_write(dbvt.NODES, bytes(case.nodes))
        cpu.mem_write(QUERY, struct.pack("<8f", *volume[0], 0, *volume[1], 0))
        for i in range(len(roots)):
            tester = TESTER + 8 * i
            nested = (tester + 8, roots[i + 1]) if i + 1 < len(roots) else (0, 0)
            cpu.mem_write(tester, struct.pack("<2I", *nested))
        sp = ENTRY_SP
        cpu.mem_write(sp, struct.pack("<3I", dbvt.RETURN, roots[0], TESTER))
        for reg, value in dbvt.GAME.items():
            cpu.reg_write(reg, value)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_EAX, QUERY)
        before = self.read(ALLOCS), self.read(FREES)
        cpu.emu_start(WALK, dbvt.RETURN, count=10_000_000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == dbvt.RETURN
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + 12
        assert all(cpu.reg_read(reg) == value for reg, value in dbvt.GAME.items())
        assert not self.live
        assert (self.read(ALLOCS) - before[0], self.read(FREES) - before[1]) == (self.allocations,) * 2
        assert bytes(cpu.mem_read(dbvt.NODES, len(case.nodes))) == case.nodes
        return self.leaves, self.allocations


def main():
    original = Path(sys.argv[1]).read_bytes()
    p = dbvt.base
    image, _ = p.build(original, "section", Path(p.default_bin("section")).read_bytes(), None,
                       Path(p.late_join_bin()).read_bytes())
    stock, patched = Sweep(original), Sweep(image)
    relocated_cleanup(original, image, patched, ((WALK, 6), (0xA5A9A, 6), (0xA5AEA, 6)),
                      0x70, 0xA5AFA, 0xA5AF0)
    rng = random.Random(266)
    total = 0
    for _ in range(160):
        case = dbvt.Case(rng, "tree")
        volume = (case.origin, case.target)
        leaves, allocations = stock.trace(case, [case.roots[0]], volume)
        assert allocations == 1
        assert patched.trace(case, [case.roots[0]], volume) == (leaves, 0)
        total += len(leaves)
    for depths in ((0,), (62,), (63,), (64,), (65,), (127,), (128,), (512,),
                   (2, 3, 5), (65, 260, 3), (3, 65, 260)):
        case = dbvt.Case(rng, "tree")
        roots = [pending(case, depth) for depth in depths]
        volume = ([0] * 3, [0] * 3)
        leaves, allocations = stock.trace(case, roots, volume)
        assert len(leaves) == sum(d + 1 for d in depths)
        assert patched.trace(case, roots, volume) == (leaves, allocations - len(depths))
        assert (allocations > len(depths)) == (max(depths) >= 64)
        total += len(leaves)
    print(f"171 sweeps, {total} ordered callbacks match, one fewer allocation per invocation; "
          "nested walks, balanced spills and relocated cleanup verified")


if __name__ == "__main__":
    main()
