"""Patch 294 in Unicorn: what the movie is given after 83 46 07, 08 and 09.

The three cases of process_succeeded_inventory_action (0x275520) run from their hooked sites to
the instruction after their fill_inventory_contents call, in the patched exe; the movie's two
ways in are caught where they start: fill_inventory_contents (0x288520, the whole inventory) and
update_inventory_item (0x287CC0, one item; ESI the record, then the menu and is_attached_to). The
original exe calls the whole inventory's fill in each case. The timing's hooks are on demand: the
patched exe keeps the game's bytes at their sites.
"""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import STACK, base, image

CLIENT = 0x30000000            # a lobby client: its inventory vector at +1EA978h, its game at +1E56C0h
GAME, MENU, RECORDS = 0x30400000, 0x30500000, 0x30600000
OFFER, CHOICE, UPGRADE = (0x2758C2, 0x2758D4), (0x2759CD, 0x2759DF), (0x275C18, 0x275C2A)
FILL, UPDATE = 0x288520, 0x287CC0
TIMING_SITES = (0x288520, 0x511600, 0x511668)


def word(cpu, address, value):
    cpu.mem_write(address, struct.pack("<I", value))


def setup(cpu):
    cpu.mem_map(CLIENT, 0x200000, UC_PROT_ALL)
    for block in (GAME, MENU, RECORDS):
        cpu.mem_map(block, 0x10000, UC_PROT_ALL)
    word(cpu, CLIENT + 0x1E56C0, GAME)
    word(cpu, GAME + 0x5390, MENU)


def inventory(cpu, items):
    """Item records of (id, dict, upgrade ids), 0xB4 bytes each, their upgrades inline at +6Ch."""
    cpu.mem_write(RECORDS, bytes(0xB4 * 8))
    for n, (item, dict_id, upgrades) in enumerate(items):
        record = RECORDS + n * 0xB4
        word(cpu, record, item)
        cpu.mem_write(record + 4, struct.pack("<H", dict_id))
        inline = record + 0x6C
        for k, upgrade in enumerate(upgrades):
            cpu.mem_write(inline + k * 0x18, struct.pack("<IIIIB", upgrade, 900 + k, 0, 0, 1))
        begin = inline if upgrades else 0
        end = inline + 0x18 * len(upgrades) if upgrades else 0
        cpu.mem_write(record + 0x60, struct.pack("<III", begin, end, inline + 0x48 if upgrades else 0))
    word(cpu, CLIENT + 0x1EA978, RECORDS)
    word(cpu, CLIENT + 0x1EA97C, RECORDS + 0xB4 * len(items))


def run(cpu, site, **registers):
    start, end = site
    calls = []

    def catch(cpu, address, size, data):
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        ret, first, second = struct.unpack("<III", cpu.mem_read(sp, 12))
        if address == FILL:
            calls.append(("fill", first))
            pops = 4
        else:
            calls.append(("update", cpu.reg_read(x.UC_X86_REG_ESI), first, second))
            pops = 8
        cpu.reg_write(x.UC_X86_REG_ESP, sp + 4 + pops)
        cpu.reg_write(x.UC_X86_REG_EIP, ret)

    hooks = [cpu.hook_add(UC_HOOK_CODE, catch, begin=at, end=at) for at in (FILL, UPDATE)]
    cpu.reg_write(x.UC_X86_REG_ESP, STACK + 0x8000)
    registers.setdefault("ebp", CLIENT)
    for reg, value in registers.items():
        cpu.reg_write(getattr(x, "UC_X86_REG_" + reg.upper()), value)
    cpu.emu_start(start, end, count=200000)
    for hook in hooks:
        cpu.hook_del(hook)
    assert cpu.reg_read(x.UC_X86_REG_EIP) == end, hex(cpu.reg_read(x.UC_X86_REG_EIP))
    assert cpu.reg_read(x.UC_X86_REG_ESP) == STACK + 0x8000, "the stack as at the site"
    return calls


def check(original, patched):
    cpu = image(patched)
    setup(cpu)
    inventory(cpu, [(1001, 3, []), (1002, 7, []), (1003, 20, [])])
    whole = [("fill", MENU)]

    assert run(cpu, OFFER) == [], "83 46 07: nothing given"
    assert run(cpu, UPGRADE, esi=0x55) == [] and cpu.reg_read(x.UC_X86_REG_ESI) == 0x55, \
        "83 46 09: nothing given, ESI kept"
    got = run(cpu, CHOICE, ebx=1002)
    assert got == [("update", RECORDS + 0xB4, MENU, 0)], f"83 46 08: the item alone ({got})"
    assert run(cpu, CHOICE, ebx=4444) == whole, "83 46 08, an item not in the inventory: the whole inventory"

    # The chosen item is another's upgrade: fill_inventory_contents would give it its host.
    inventory(cpu, [(1001, 3, [1002]), (1002, 7, []), (1003, 20, [])])
    assert run(cpu, CHOICE, ebx=1002) == whole, "83 46 08, an attached item: the whole inventory"

    stock = image(original)
    setup(stock)
    inventory(stock, [(1001, 3, []), (1002, 7, [])])
    for site, regs in ((OFFER, {}), (CHOICE, {"ebx": 1002}), (UPGRADE, {})):
        assert run(stock, site, **regs) == whole, f"the original gives the whole inventory at {site[0]:#x}"

    for at in TIMING_SITES:
        offset = file_offset(original, at)
        assert patched[offset:offset + 7] == original[offset:offset + 7], f"the timing site {at:#x} is written"


def file_offset(data, va):
    rva = va - base.IMAGE_BASE
    for _, start, vsize, raw, rsize, _ in base.Headers(data).sections(data):
        if start <= rva < start + max(vsize, rsize):
            return raw + rva - start
    raise AssertionError(f"{va:#x} is in no section")


if __name__ == "__main__":
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    check(original, patched)
    print("83 46 07 and 09 give the movie nothing, 08 its item alone (the whole inventory for an attached "
          "or unknown item); the original gives the whole inventory each time; the timing's sites are the game's")
