#!/usr/bin/env python3
"""Exercise the landing entry, both clip lookups and restore in the linked 0.26g executable."""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI

import check_hide_ui_026g as native
import patch_026g as patch

LANDING, OUTER, SELECTOR, CONTAINER = (native.WORLD + n for n in (0, 0x200, 0x400, 0x600))
PLAYER, RESOURCE, ENTRY, NAME = (native.HANDLER + n for n in (0, 0x1000, 0x1400, 0x1800))
STACK = native.STACK + 0x8000
BEGIN, MAIN, LOOK, RESTORE = 0x34417A, 0x3439EB, 0x343FEE, 0x3442A9


def main():
    original = Path(sys.argv[1]).read_bytes()
    data, _ = patch.build(original, 'section', Path(patch.default_bin('section')).read_bytes(),
                          None, Path(patch.late_join_bin()).read_bytes())
    run = native.Run(data)
    for address, value in ((LANDING + 0x18, OUTER), (OUTER + 0x18, SELECTOR),
                           (OUTER + 0x1c, PLAYER), (SELECTOR + 0x40, CONTAINER),
                           (CONTAINER + 0x52c, RESOURCE), (RESOURCE + 0xb0, ENTRY),
                           (ENTRY + 8, NAME)):
        run.word(address, value)

    def execute(site, registers):
        run.run(site, (site + 6,), STACK, registers)
        assert run.stopped == site + 6, hex(site)
        return run.emu.reg_read(UC_X86_REG_EAX)

    # Isolate the external sprint-permission query; everything from the entry
    # through the generated Rust thunk and back to the native caller executes.
    gate_result = PLAYER + 0x900
    run.emu.mem_write(0x2dbf40, b'\xa1' + struct.pack('<I', gate_result) + b'\xc2\x04\x00')

    def touchdown(name, mask, eligible):
        run.emu.mem_write(NAME, name + b'\0')
        run.word(PLAYER + 0x330, mask)
        run.word(gate_result, int(eligible))
        run.emu.mem_write(LANDING + 0x24, b'\xff\x01')
        execute(BEGIN, {UC_X86_REG_EDI: LANDING, UC_X86_REG_EBX: 0})
        assert run.read(LANDING + 0x25, 1) == b'\0'
        return run.read(LANDING + 0x24, 1)[0]

    tagged = b'resources/animations/single/character_069/landing_v1/base/player/forward_landing_to_sprint'
    for name, mask, gate, expected in [(tagged, 0, True, 0), (tagged, 1, True, 1),
                                       (tagged, 0x205, False, 1), (tagged, 0x209, True, 2),
                                       (b'resources/animations/single/weapons/ak/landing', 0x201, True, 255)]:
        choice = touchdown(name, mask, gate)
        assert choice == expected, (choice, expected)
        # Change input after touchdown. Selection and restore must read the
        # state's saved byte even when the opposite movement is now requested.
        run.word(PLAYER + 0x330, mask ^ 0x201)
        for direction in (36, 44, 52):
            for foot in (0, 4):
                for site in (MAIN, LOOK, RESTORE):
                    look = site == LOOK
                    old = direction + foot + (3 if look else 2)
                    want = old if choice == 255 else direction + (1 if look else (2, 6, 7)[choice])
                    regs = {UC_X86_REG_EBX: LANDING, UC_X86_REG_EAX: old,
                            UC_X86_REG_ESI: OUTER, UC_X86_REG_EDI: OUTER, UC_X86_REG_ECX: 0}
                    assert execute(site, regs) == want, (site, old, choice, want)
    print('passed all four landing hooks, both support feet and three directions, including restore and stock selectors')


if __name__ == '__main__':
    main()
