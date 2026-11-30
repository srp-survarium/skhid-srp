#!/usr/bin/env python3
"""Compare the two projectile vector functions and their stock callers in 0.26g."""
import random
import struct
import sys
from pathlib import Path

from unicorn import x86_const as x86

from check_animation_math_026g import DATA, GAME, Run, base, bits

POSITION, VELOCITY = 0x32CB10, 0x32C950
TRAJECTORY_POSITION, TRAJECTORY_VELOCITY = 0x32CCC0, 0x32CA60
BULLET, RESULT = DATA, DATA + 0x100
# The third component is the last readable float in the allocation.
GRAVITY = DATA + 0x100000 - 12
SPECIAL = (0, 0x80000000, 1, 0x80000001, 0x7fffff, 0x800000, 0x3f800000, 0x7f7fffff,
           0x7f800000, 0xff800000, 0x7fc12345, 0xffc12347, 0x7fa12351)


def evaluate(run, entry, bullet, gravity, time, destination, mode):
    cpu = run.emu
    cpu.mem_write(BULLET, bullet)
    cpu.mem_write(GRAVITY, gravity)
    cpu.mem_write(RESULT, bytes(16))
    cpu.reg_write(x86.UC_X86_REG_MXCSR, mode)
    cpu.reg_write(x86.UC_X86_REG_XMM7, 0x123456789abcdef0123456789abcdef0)
    # Run.call seeds EDX itself for animation calls. These engine functions take gravity in EDX.
    sp = 0x21080000
    regs = {**GAME, x86.UC_X86_REG_EDX: GRAVITY, x86.UC_X86_REG_ESP: sp}
    if entry in (POSITION, VELOCITY):
        regs[x86.UC_X86_REG_EAX] = destination
        args = (BULLET, time)
    else:
        regs[x86.UC_X86_REG_EDI if entry == TRAJECTORY_POSITION else x86.UC_X86_REG_EAX] = BULLET
        regs[x86.UC_X86_REG_ESI] = destination
        args = (time,)
    stop = 0x22000000
    cpu.mem_write(sp, struct.pack(f"<{1 + len(args)}I", stop, *args))
    for reg, value in regs.items():
        cpu.reg_write(reg, value)
    cpu.emu_start(entry, stop, count=2000)
    assert cpu.reg_read(x86.UC_X86_REG_EIP) == stop
    assert cpu.reg_read(x86.UC_X86_REG_ESP) == sp + (1 + len(args)) * 4
    if entry == VELOCITY:
        assert cpu.reg_read(x86.UC_X86_REG_XMM7) == 0x123456789abcdef0123456789abcdef0
    return (run.read(BULLET, 0x8c), run.read(GRAVITY, 12), run.read(RESULT, 16),
            tuple(cpu.reg_read(r) for r in (*GAME, x86.UC_X86_REG_EAX, x86.UC_X86_REG_ECX,
                                            x86.UC_X86_REG_EDX, x86.UC_X86_REG_MXCSR)))


def main():
    original = Path(sys.argv[1]).read_bytes()
    image, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    stock, packed = Run(original), Run(image)
    for entry in (POSITION, VELOCITY):
        assert stock.read(entry, 5) != packed.read(entry, 5)
    rng = random.Random(263)
    count = 0
    for case in range(1024):
        def value():
            if case % 2 == 0:
                return bits(rng.uniform(-2048, 2048))
            return rng.choice(SPECIAL) if rng.randrange(2) else rng.getrandbits(32)
        bullet = [value() for _ in range(35)]
        if case % 7 == 0:
            bullet[13] = bullet[15] = 0   # near-vertical branch
        gravity = struct.pack("<3I", value(), value(), value())
        time = value()
        for entry in (POSITION, VELOCITY, TRAJECTORY_POSITION, TRAJECTORY_VELOCITY):
            destination = rng.choice((BULLET + 0x28, BULLET + 0x38, RESULT, GRAVITY))
            # The trajectory wrappers' callers use separate scratch results. Only the
            # individual motion functions define their behavior on overlapping buffers.
            if entry in (TRAJECTORY_POSITION, TRAJECTORY_VELOCITY):
                destination = RESULT
            for flush in (0, 0x40, 0x8000, 0x8040):
                mode = 0x1f80 | flush | ((case % 4) << 13)
                args = (entry, struct.pack("<35I", *bullet), gravity, time, destination, mode)
                assert evaluate(stock, *args) == evaluate(packed, *args), (case, hex(entry), hex(mode))
                count += 1
    print(f"{count} projectile position/velocity evaluations match the original bytes, registers and FP status")


if __name__ == "__main__":
    main()
