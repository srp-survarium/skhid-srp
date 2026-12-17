#!/usr/bin/env python3
"""Exercise the actual startup region filler and its generated Rust hook (patch 267), and the
resource arenas' size (patch 413): calculate_desirable_resource_arenas (0xE8DC0) whole, from a
call to its return, over the memory statistics of a player's start."""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_XMM3)
import patch_026g as patch
from check_memory_defaults_026g import Machine, STACK, STATE, STOP

BLOCK = 65536
TOP = 0xfffe0000
MIB = 1 << 20

# calculate_desirable_resource_arenas and what it reads: the memory_stats platform::allocate_arenas
# fills (0x1B3A1C0), the key max_resources_size (0xA827C0) through is_set_as_number (0xDDF20), its
# value to an integer (_ftol2 0x424B86) and the 2 GiB process test (0xFF100); 0x113580 is the
# engine's fatal exit.
DESIRABLE, STATS, MAX_RESOURCES = 0xE8DC0, 0x1B3A1C0, 0xA827C0
KEY_READ, FTOL, TWO_GIB, FATAL = 0xDDF20, 0x424B86, 0xFF100, 0x113580
# A laptop's start (the report of 2026-11-30, revision 76, Windows 11, Ryzen 5 7520U: 8 threads,
# Radeon 610M): the startup dump's "memory stats for process" (the free address space, as
# GlobalMemoryStatusEx gave it), RAM, kernel and VRAM; "engine(fixed)" is its arenas' 3466985464
# bytes less the resource arenas' 1932722176 and the "CRT allocator"'s 16 MiB (a static of the
# image), plus the stacks' term (8 x 2 + 8) x 2 MiB.
LAPTOP = dict(address_space=4037455872, physical=16455823360, kernel=1031516160,
              fixed=3466985464 - 1932722176 - 16 * MIB + (8 * 2 + 8) * 2 * MIB)
FLOOR, LEAST_VIDEO = 768 * MIB, 320 * MIB


def region(image, base, size, minimum, *, probes, expected, available=False,
           granularity=BLOCK):
    machine = Machine(image)
    uc = machine.uc
    reserve, release = STOP + 0x100, STOP + 0x200
    machine.word(0x87015c, reserve)
    machine.word(0x870160, release)
    machine.word(STACK + 0x2c, base)
    machine.word(STACK + 0x54, minimum)
    machine.word(STACK + 0x5c, STATE)
    machine.word(STATE, STATE + 16)
    cursor = (base + size) & 0xffffffff
    uc.reg_write(UC_X86_REG_EBX, cursor)
    uc.reg_write(UC_X86_REG_ECX, size)
    uc.reg_write(UC_X86_REG_EBP, granularity)
    uc.reg_write(UC_X86_REG_XMM3, 0x123456789abcdef)
    calls, inserted = [], []

    def step(uc, address, _length, _context):
        sp = uc.reg_read(UC_X86_REG_ESP)
        if address == reserve:
            assert [machine.read(sp + offset) for offset in (4, 8, 12, 16)] == [TOP, BLOCK, 0x2000, 1]
            calls.append('reserve')
            uc.reg_write(UC_X86_REG_XMM3, 0)
            machine.returned(TOP if available else 0, pop=16)
        elif address == release:
            assert [machine.read(sp + offset) for offset in (4, 8, 12)] == [TOP, 0, 0x8000]
            calls.append('release')
            machine.returned(1, pop=12)
        elif address == 0xe2280:
            assert uc.reg_read(UC_X86_REG_ESI) == STATE + 16
            desc = uc.reg_read(UC_X86_REG_EDI)
            inserted.append(tuple(machine.read(desc + offset) for offset in (0, 4, 8, 12)))
            machine.returned(0)

    uc.hook_add(UC_HOOK_CODE, step)
    machine.run(0xe9fe8, 0xea013)
    assert calls == probes, calls
    assert inserted == ([] if expected is None else [(expected, 0, base, 0)]), inserted
    assert uc.reg_read(UC_X86_REG_EBX) == cursor
    assert uc.reg_read(UC_X86_REG_EBP) == granularity
    assert uc.reg_read(UC_X86_REG_ESP) == STACK
    assert uc.reg_read(UC_X86_REG_XMM3) == 0x123456789abcdef


def resource_arenas(image, video, max_resources=None, *, address_space, physical, kernel, fixed):
    """calculate_desirable_resource_arenas' answer for the statistics and the adapter's `video`
    bytes, the floor 768 MiB, and -max_resources_size absent or `max_resources` MiB; with the video
    budget it stores."""
    machine = Machine(image)
    uc = machine.uc
    for at, value in ((0x08, 8 << 40), (0x10, physical), (0x28, address_space), (0x30, video),
                      (0x40, kernel), (0x48, fixed)):
        uc.mem_write(STATS + at, struct.pack('<Q', value))
    uc.mem_write(STATS + 0x50, b'\x01')
    sp = STACK - 0x100
    uc.mem_write(sp, struct.pack('<IIQQ', STOP, STATS, LEAST_VIDEO, FLOOR))
    uc.reg_write(UC_X86_REG_ESP, sp)

    def step(uc, address, _length, _context):
        assert address != FATAL, 'Not enough memory to run Vostok Engine'
        if address == KEY_READ:
            assert uc.reg_read(UC_X86_REG_ESI) == MAX_RESOURCES
            if max_resources is not None:
                uc.mem_write(uc.reg_read(UC_X86_REG_EDI), struct.pack('<f', max_resources))
            machine.returned(int(max_resources is not None))
        elif address == FTOL:
            machine.returned(max_resources)
        elif address == TWO_GIB:
            machine.returned(0)

    uc.hook_add(UC_HOOK_CODE, step)
    uc.emu_start(DESIRABLE, STOP, count=100000)
    assert uc.reg_read(UC_X86_REG_ESP) == sp + 4
    size = uc.reg_read(UC_X86_REG_EAX) | uc.reg_read(UC_X86_REG_EDX) << 32
    budget = struct.unpack('<Q', uc.mem_read(STATS + 0x38, 8))[0]
    return size - size % BLOCK, budget


def floors(stock, built):
    """Patch 413 on the laptop's start: the original sizes the resource arenas exactly as its dump
    says (1288503296 + 644218880 bytes) and leaves the driver its 512 MiB; the build keeps them at
    the floor, as either does for a card of 2 GiB; the video budget is the same in both. A given
    -max_resources_size still sets the cap, raised to the floor."""
    laptop = resource_arenas(stock, 512 * MIB, **LAPTOP)
    assert laptop == (1288503296 + 644218880, 512 * MIB), laptop
    assert resource_arenas(built, 512 * MIB, **LAPTOP) == (FLOOR, 512 * MIB)
    for image in (stock, built):
        card = resource_arenas(image, 2048 * MIB, **LAPTOP)
        assert card == (FLOOR, LAPTOP['address_space'] - LAPTOP['fixed'] - FLOOR), card
        assert resource_arenas(image, 512 * MIB, 2048, **LAPTOP) == laptop
        assert resource_arenas(image, 512 * MIB, 1024, **LAPTOP) == (1024 * MIB, 512 * MIB)
        assert resource_arenas(image, 512 * MIB, 256, **LAPTOP) == (FLOOR, 512 * MIB)
    freed = laptop[0] - FLOOR
    print(f'laptop: resource arenas {laptop[0] // MIB} -> {FLOOR // MIB} MiB, '
          f'{freed / MIB:.1f} MiB more left beside the arenas')


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    floors(stock, built)
    base, size = 0x7fff0000, 0x80000000  # actual 11.23 trace
    region(stock, base, size, BLOCK, probes=[], expected=size)
    region(built, base, size, BLOCK, probes=['reserve', 'release'], expected=size, available=True)
    region(built, base, size, BLOCK, probes=['reserve'], expected=size - BLOCK)
    region(built, base, size, size - BLOCK, probes=['reserve'], expected=size - BLOCK)
    region(built, base, size, size, probes=['reserve'], expected=None)
    region(built, TOP, BLOCK, 0, probes=['reserve'], expected=None)
    region(built, base, size - BLOCK, BLOCK, probes=[], expected=size - BLOCK)
    region(built, TOP, 2 * BLOCK, BLOCK, probes=[], expected=2 * BLOCK)
    region(built, base, size, BLOCK, probes=[], expected=size, granularity=2 * BLOCK)
    print('PASS: startup region insertion, reservation/release, minimum size, iterator and stack; '
          'the resource arenas at their floor')


if __name__ == '__main__':
    main()
