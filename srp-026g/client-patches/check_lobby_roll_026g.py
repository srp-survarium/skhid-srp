"""Exercise the native modifier row writer and both lobby movie callbacks."""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import STACK, base, image


def check(patched):
    cpu = image(patched)
    arena = 0x21000000
    cpu.mem_map(arena, 0x4000)
    menu, game, rows, state = (arena + i * 0x1000 for i in range(4))

    def word(address, value):
        cpu.mem_write(address, struct.pack("<I", value))

    def run(site, end, **registers):
        cpu.reg_write(x.UC_X86_REG_ESP, STACK + 0x8000)
        for reg, value in registers.items():
            cpu.reg_write(getattr(x, "UC_X86_REG_" + reg.upper()), value)
        cpu.emu_start(site, end, count=50000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == end

    # At CreateObject's return, run the real row writer. Capture only the Scaleform
    # SetMember call and feed its uint back through the same pay/choice argument.
    value, interface, record, target = (state + off for off in (0x700, 0x800, 0x900, 0xa00))
    word(value, interface)
    word(value + 4, 8)
    word(value + 8, target)
    word(interface, 0x8fc288)
    members = {}
    def set_member(cpu, address, size, data):
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        ret, obj, name, arg, display = struct.unpack("<5I", cpu.mem_read(sp, 20))
        assert obj == target and display == 0
        assert bytes(cpu.mem_read(name, 3)) == b"id\x00"
        kind, number = struct.unpack("<II", cpu.mem_read(arg + 4, 8))
        assert kind == 4  # GFx uint
        members["id"] = number
        cpu.reg_write(x.UC_X86_REG_EAX, 1)
        cpu.reg_write(x.UC_X86_REG_ESP, sp + 20)
        cpu.reg_write(x.UC_X86_REG_EIP, ret)
    cpu.hook_add(UC_HOOK_CODE, set_member, begin=0x7c6a20, end=0x7c6a20)
    word(record, 1001)
    run(0x229a8d, 0x229a92, ebp=value, ebx=record)
    assert members["id"] == cpu.reg_read(x.UC_X86_REG_ESI) == 1001

    # The movie can select an offer before the native menu has its updated array.
    word(menu + 0x9c, game)
    word(rows + 8, 2004)
    for site in (0x29fed6, 0x29ff66):
        run(site, site + 9, esi=menu, eax=rows, edx=1)
        assert cpu.reg_read(x.UC_X86_REG_EDI) == 2004
        assert cpu.reg_read(x.UC_X86_REG_ECX) == game
        run(site, site + 9, esi=menu, eax=0, edx=(1 << 31) | members["id"])
        assert cpu.reg_read(x.UC_X86_REG_EDI) == 1001
        assert cpu.reg_read(x.UC_X86_REG_ECX) == game


if __name__ == "__main__":
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    check(patched)
    print("Modifier IDs and stock indices resolve through both native callbacks")
