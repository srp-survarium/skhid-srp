"""Lobby inventory in Unicorn. Patch 397 runs the automatic ammo choice on equip
(0x289D58..0x289FDD), including the game's dictionary and compatibility lookups.
Only the two config values are stubbed. The manual ammo dialog is a separate function.

Patch 294: what the movie is given after 83 46 07, 08 and 09, and the timing.

The three cases of process_succeeded_inventory_action (0x275520) run from their hooked sites to
the instruction after their fill_inventory_contents call, in the patched exe; the movie's two
ways in are caught where they start: fill_inventory_contents (0x288520, the whole inventory) and
update_inventory_item (0x287CC0, one item; ESI the record, then the menu and is_attached_to):

- 07 gives nothing; 08 the chosen item alone, the whole inventory for an item that is not in the
  inventory, that another item's upgrade records hold or whose dict id a weapon kit names, with
  ESI and EBX as the case reads them after (0x2759F0, 0x275A15);
- 09 gives nothing after the movie's craft_item said its result is shown (its fourth argument 1,
  at lobby.callback), the whole inventory after one that said not, or with none asked;
- the original exe calls the whole inventory's fill in each case.

The timing's hooks are on demand: the patched exe keeps the game's bytes at their sites, and so
does a game started without SKHID_LOBBY_TIMING. Started with it on (patch 127's harness: the
start at memory.arenas_ready, kernel32 stubbed), the six sites are written; a whole inventory's
fill, its root.setup_inventory_data call and that call's end, timed by a stubbed performance
counter, give one line in srp_patches.log; a frame with the movie's advance and its mark in it
(request_players_range at ACTION_MARK, at lobby.callback, back at GFx's handler) gives the call's
line and the frame's, a click.
"""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import STACK, base, image
import check_memory_profile_026g as profile

CLIENT = 0x30000000            # a lobby client: its inventory vector at +1EA978h, its game at +1E56C0h
GAME, MENU, RECORDS, CALL = 0x30400000, 0x30500000, 0x30600000, 0x30700000
OFFER, CHOICE, UPGRADE = (0x2758C2, 0x2758D4), (0x2759CD, 0x2759DF), (0x275C18, 0x275C2A)
LOBBY_CALLBACK = (0x28C2C0, 0x28C2C7)
FILL, UPDATE = 0x288520, 0x287CC0
TIMING_SITES = (0x288520, 0x511600, 0x511668, 0x220AF4, 0x21D665, 0x2AF96B)
GFX_UINT = 4
ACTION_MARK = 2_097_500_000    # LocalPlayerProfile.ACTION_MARK
KIT = (5000, 900, 7, 0xA7030000, 3)   # a kit record (a scope's): camouflage dict 7 named (bits 0..15)


def word(cpu, address, value):
    cpu.mem_write(address, struct.pack("<I", value))


def setup(cpu):
    cpu.mem_map(CLIENT, 0x200000, UC_PROT_ALL)
    for block in (GAME, MENU, RECORDS, CALL):
        cpu.mem_map(block, 0x10000, UC_PROT_ALL)
    word(cpu, CLIENT + 0x1E56C0, GAME)
    word(cpu, GAME + 0x5390, MENU)


def inventory(cpu, items):
    """Item records of (id, dict, upgrade records), 0xB4 bytes each, their upgrades inline at +6Ch;
    an upgrade record an id (a plain one) or (id, dict, value low, value high, slot)."""
    cpu.mem_write(RECORDS, bytes(0xB4 * 8))
    for n, (item, dict_id, upgrades) in enumerate(items):
        record = RECORDS + n * 0xB4
        word(cpu, record, item)
        cpu.mem_write(record + 4, struct.pack("<H", dict_id))
        inline = record + 0x6C
        for k, upgrade in enumerate(upgrades):
            fields = upgrade if isinstance(upgrade, tuple) else (upgrade, 900 + k, 0, 0, 1)
            cpu.mem_write(inline + k * 0x18, struct.pack("<IIIIB", *fields))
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


def craft_call(cpu, arguments):
    """The lobby movie's craft_item(arguments) at lobby.callback, to its span's end."""
    name, values = CALL, CALL + 0x100
    cpu.mem_write(name, b"craft_item\0")
    for i, value in enumerate(arguments):
        cpu.mem_write(values + 24 * i, struct.pack("<IIII", 0, GFX_UINT, value, 0) + bytes(8))
    sp = STACK + 0x8000
    cpu.mem_write(sp, struct.pack("<5I", 0x11111111, 0, name, values, len(arguments)))
    cpu.reg_write(x.UC_X86_REG_ESP, sp)
    cpu.reg_write(x.UC_X86_REG_ECX, CALL + 0x800)
    cpu.emu_start(LOBBY_CALLBACK[0], LOBBY_CALLBACK[1], count=200000)
    assert cpu.reg_read(x.UC_X86_REG_EIP) == LOBBY_CALLBACK[1], hex(cpu.reg_read(x.UC_X86_REG_EIP))


def check(original, patched):
    cpu = image(patched)
    setup(cpu)
    inventory(cpu, [(1001, 3, []), (1002, 7, []), (1003, 20, [])])
    whole = [("fill", MENU)]

    assert run(cpu, OFFER) == [], "83 46 07: nothing given"
    got = run(cpu, CHOICE, ebx=1002, esi=0x77)
    assert got == [("update", RECORDS + 0xB4, MENU, 0)], f"83 46 08: the item alone ({got})"
    assert (cpu.reg_read(x.UC_X86_REG_ESI), cpu.reg_read(x.UC_X86_REG_EBX)) == (0x77, 1002), \
        "83 46 08: ESI and EBX as the case reads them after"
    assert run(cpu, CHOICE, ebx=4444) == whole, "83 46 08, an item not in the inventory: the whole inventory"

    # The chosen item is another's upgrade, or of a dict id a weapon kit names: fill_inventory_contents
    # would give it its host.
    inventory(cpu, [(1001, 3, [1002]), (1002, 7, []), (1003, 20, [])])
    assert run(cpu, CHOICE, ebx=1002) == whole, "83 46 08, an attached item: the whole inventory"
    inventory(cpu, [(1001, 3, [KIT]), (1002, 7, []), (1003, 20, [])])
    assert run(cpu, CHOICE, ebx=1002) == whole, "83 46 08, an item of a dict id a kit names: the whole inventory"
    assert run(cpu, CHOICE, ebx=1003) == [("update", RECORDS + 2 * 0xB4, MENU, 0)], \
        "83 46 08, an item a kit does not name: the item alone"

    # 09 after the movie's craft_item: shown at once (its fourth argument 1) or not; none asked.
    assert run(cpu, UPGRADE, esi=0x55) == whole, "83 46 09 with no upgrade asked: the whole inventory"
    craft_call(cpu, [1001, 1003, 0, 1])
    assert run(cpu, UPGRADE, esi=0x55) == [] and cpu.reg_read(x.UC_X86_REG_ESI) == 0x55, \
        "83 46 09 after an upgrade shown at once: nothing given, ESI kept"
    assert run(cpu, UPGRADE) == whole, "83 46 09 again, nothing asked since: the whole inventory"
    craft_call(cpu, [1001, 1003, 0, 0])
    assert run(cpu, UPGRADE) == whole, "83 46 09 after an upgrade not shown: the whole inventory"
    craft_call(cpu, [1001, 1003, 0])
    assert run(cpu, UPGRADE) == whole, "83 46 09 after a craft_item of three arguments: the whole inventory"

    stock = image(original)
    setup(stock)
    inventory(stock, [(1001, 3, []), (1002, 7, [])])
    for site, regs in ((OFFER, {}), (CHOICE, {"ebx": 1002}), (UPGRADE, {})):
        assert run(stock, site, **regs) == whole, f"the original gives the whole inventory at {site[0]:#x}"

    for at in TIMING_SITES:
        offset = file_offset(original, at)
        assert patched[offset:offset + 7] == original[offset:offset + 7], f"the timing site {at:#x} is written"
    timing(original, patched)


class Timed(profile.Run):
    """Patch 127's harness with the performance counter stubbed: each read the next of `ticks`."""

    def __init__(self, data, timing, ticks):
        self.ticks, self.reads = list(ticks), 0
        others = {"SKHID_LOBBY_TIMING": timing} if timing else {}
        super().__init__(data, others=others)

    def stub(self, emu, address, size, _):
        name, count = self.stubs[address]
        if name not in ("QueryPerformanceCounter", "QueryPerformanceFrequency"):
            return super().stub(emu, address, size, _)
        sp = emu.reg_read(x.UC_X86_REG_ESP)
        out = self.read(sp + 4)
        if name == "QueryPerformanceFrequency":
            value = 10_000_000
        else:
            value = self.ticks[min(self.reads, len(self.ticks) - 1)]
            self.reads += 1
        emu.mem_write(out, struct.pack("<Q", value))
        emu.reg_write(x.UC_X86_REG_EAX, 1)
        emu.reg_write(x.UC_X86_REG_ESP, sp + 8)
        emu.reg_write(x.UC_X86_REG_EIP, self.read(sp))


def timing(original, patched):
    profile.IMPORTS.setdefault(0x870158, ("QueryPerformanceCounter", 1))
    profile.IMPORTS.setdefault(0x870150, ("QueryPerformanceFrequency", 1))
    stock = {va: original[file_offset(original, va):file_offset(original, va) + 7] for va in TIMING_SITES}

    off = Timed(patched, None, [0])
    off.start()
    assert all(bytes(off.emu.mem_read(va, 7)) == stock[va] for va in TIMING_SITES), \
        "SKHID_LOBBY_TIMING unset: the timing's sites keep the game's bytes"

    on = Timed(patched, "on", [0, 51_000, 285_000, 300_000, 310_000, 500_000, 530_000, 720_000])
    on.start()
    assert all(on.emu.mem_read(va, 1)[0] == 0xE9 for va in TIMING_SITES), "SKHID_LOBBY_TIMING=on: the six sites written"
    emu, sp = on.emu, profile.STACK + 0x8000
    method = profile.STRINGS + 0x400
    emu.mem_write(method, b"root.setup_inventory_data\0")
    for site, end, frame in ((0x288520, 0x288526, [profile.RETURN, MENU]),
                             (0x511600, 0x511607, [profile.RETURN, method, 0, 0, 0]),
                             (0x511668, 0x51166F, [0, 0, 0, 0, 0, 0, profile.RETURN])):
        emu.mem_write(sp, struct.pack(f"<{len(frame)}I", *frame))
        emu.reg_write(x.UC_X86_REG_ESP, sp)
        emu.emu_start(site, end, count=5_000_000)
        assert emu.reg_read(x.UC_X86_REG_EIP) == end, hex(emu.reg_read(x.UC_X86_REG_EIP))
    # A frame: its end (the first: nothing to say), the movie's Advance, in it the movie's mark (its
    # call at lobby.callback, back at GFx's handler: pop esi / ret 10h), the frame's end.
    name, values, menu = profile.STRINGS + 0x500, profile.STRINGS + 0x600, profile.STRINGS + 0x800
    emu.mem_write(name, b"request_players_range\0")
    emu.mem_write(values, struct.pack("<IIII", 0, GFX_UINT, ACTION_MARK, 0) + bytes(8)
                  + struct.pack("<IIII", 0, GFX_UINT, 1, 0) + bytes(8))
    for site, end, frame, ecx in ((0x21D665, 0x21D66B, [profile.RETURN], 0),
                                  (0x220AF4, 0x220AFA, [profile.RETURN], 0),
                                  (LOBBY_CALLBACK[0], LOBBY_CALLBACK[1], [profile.RETURN, 0, name, values, 2],
                                   profile.STRINGS + 0x700),
                                  (0x2AF96B, profile.RETURN, [0x77, profile.RETURN, 0, 0, 0, 0], 0),
                                  (0x21D665, 0x21D66B, [profile.RETURN], 0)):
        emu.mem_write(sp, struct.pack(f"<{len(frame)}I", *frame))
        emu.reg_write(x.UC_X86_REG_ESP, sp)
        emu.reg_write(x.UC_X86_REG_ECX, ecx)
        emu.reg_write(x.UC_X86_REG_EBX, menu)       # the sites' own bytes read the menu (+9Ch, +690h)
        emu.reg_write(x.UC_X86_REG_ESI, menu)
        emu.emu_start(site, end, count=5_000_000)
        assert emu.reg_read(x.UC_X86_REG_EIP) == end, f"{site:#x}: at {emu.reg_read(x.UC_X86_REG_EIP):#x}"
    log = bytes(on.written[on.files["srp_patches.log"]]).decode() if "srp_patches.log" in on.files else ""
    for expected in ("lobby timing: root.setup_inventory_data 23.4 ms in the movie, its objects built in 5.1 ms before",
                     "lobby timing: request_players_range 3.0 ms in the exe (the movie's call)",
                     "lobby timing: movie frame 42.0 ms: its advance 38.0 ms, calls into it 0.0 ms, the exe at its "
                     "calls 3.0 ms, a click: 1 so far, 1 frames of 20 ms or more within 1 s of one"):
        assert expected in log, (expected, log)


def check_auto_ammo(data, patched):
    cpu = image(data)
    setup(cpu)
    profile, dictionary, entries, pairs = CLIENT + 0x10000, CLIENT + 0x20000, CLIENT + 0x30000, CLIENT + 0x40000
    sp = STACK + 0x8000
    word(cpu, MENU + 0x6A0, profile)
    word(cpu, MENU + 0x9C, GAME)
    word(cpu, GAME + 0x53A4, dictionary)
    # Two weapons, two pieces of equipment, four ammo types and a pocket item.
    # Dictionary grades 7, 10 and 11 exercise the public level boundary.
    grades = (7, 1, 10, 11, 6, 10, 11, 8, 15)
    word(cpu, dictionary + 0x130, entries)
    word(cpu, dictionary + 0x134, len(grades))
    for i, grade in enumerate(grades):
        entry = entries + i * 0x3A0
        word(cpu, entry, i + 1)
        cpu.mem_write(entry + 0x384, bytes([grade, grade]))
        if 4 <= i < 8:
            cpu.mem_write(entry + 0x228, b"\x09\0\x01")
            word(cpu, entry + 0x114, CALL)
        if i == 8:
            cpu.mem_write(entry + 0x22A, b"\x01")
    word(cpu, CALL + 0x108, CALL)
    word(cpu, CALL + 4, 10)
    word(cpu, CALL + 8, 1)

    def config(cpu, address, size, data):
        esp = cpu.reg_read(x.UC_X86_REG_ESP)
        ret = struct.unpack("<I", cpu.mem_read(esp, 4))[0]
        cpu.reg_write(x.UC_X86_REG_EAX, CALL + {0x289EC8: 0, 0x289ED2: 4, 0x289EEE: 0, 0x289EF8: 8}[ret])
        cpu.reg_write(x.UC_X86_REG_ESP, esp + 4)
        cpu.reg_write(x.UC_X86_REG_EIP, ret)

    cpu.hook_add(UC_HOOK_CODE, config, begin=0xF6B10, end=0xF6B10)

    def choose(gear, owned, compatible=((1, 6), (1, 7)), second=0, pocket=(0, 0)):
        cpu.mem_write(sp, bytes(0x100))
        word(cpu, sp + 0x5C, MENU)
        word(cpu, sp + 0x54, 1)
        word(cpu, sp + 0x58, second)
        cpu.mem_write(profile + 0x57, b"\x02")
        cpu.mem_write(profile + 0x4632, b"\x01")
        cpu.mem_write(profile + 0x1564, b"\x03")
        # A level 3 item in the other kit and in the active kit's outgoing
        # weapon and ammo slots must not influence the new selection.
        for offset, item in ((0, 0), (0x704, 1)):
            slots = profile + 0x98 + offset
            cpu.mem_write(slots, b"\xff" * (23 * 4))
            word(cpu, slots + 4, item)
            word(cpu, slots + 7 * 4, 0)
            word(cpu, slots + 8 * 4, 0)
        word(cpu, profile + 0x1568 + 4, 4)
        word(cpu, profile + 0x1568 + 0xB4 + 4, gear)
        word(cpu, profile + 0x1568 + 2 * 0xB4 + 4, 9)
        word(cpu, profile + 0x1568 + 2 * 0xB4 + 8, pocket[1])
        word(cpu, profile + 0x704 + 0x98 + 13 * 4, 2 | (pocket[0] << 16))
        inventory(cpu, [(100 + kind, kind, []) for kind, _ in owned])
        for i, (_, count) in enumerate(owned):
            word(cpu, RECORDS + 0xB4 * i + 8, count)
        cpu.mem_write(pairs, b"".join(struct.pack("<HH", *pair) for pair in compatible))
        word(cpu, dictionary + 0x120, pairs)
        word(cpu, dictionary + 0x124, pairs + len(compatible) * 4)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_EAX, CLIENT)
        cpu.reg_write(x.UC_X86_REG_EBX, 0)
        cpu.emu_start(0x289D58, 0x289FDD, count=500000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == 0x289FDD
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp
        return tuple(struct.unpack("<I", cpu.mem_read(sp + at, 4))[0] for at in (0x1C, 0x30))

    owned = [(6, 20), (7, 10)]
    selected = choose(4, owned)
    assert selected == ((107, 0) if patched else (106, 0)), ("level 2 in a level 3 kit", selected)
    if patched:
        assert choose(4, owned[::-1]) == (107, 0)
        assert choose(3, owned) == (106, 0)
        assert choose(3, owned, pocket=(1, 1)) == (107, 0)
        assert choose(3, owned, pocket=(0, 1)) == (106, 0)
        assert choose(3, owned, pocket=(1, 0)) == (106, 0)
        assert choose(3, [(7, 10)]) == (107, 0)
        assert choose(3, [(5, 10), (7, 10)], ((1, 5), (1, 7))) == (105, 0)
        assert choose(3, [(6, 20), (8, 20)], ((1, 6), (1, 8))) == (108, 0)
        assert choose(3, [(6, 9), (7, 9)]) == (0, 0)
        assert choose(4, [(6, 20), (7, 9)]) == (106, 0)
        assert choose(4, [(7, 10), (6, 9)]) == (107, 0)
        assert choose(4, owned, ((1, 6),)) == (106, 0)
        assert choose(4, owned, ((1, 6), (7, 2), (6, 2)), 2) == (106, 107)
        assert choose(4, owned, ((1, 6), (1, 7), (2, 6), (2, 7)), 2) == (107, 107)
        assert choose(2, [(5, 20), (6, 20)], ((1, 5), (1, 6))) == (106, 0)
        print("automatic ammo follows the equipped kit and incoming weapons, in both slots")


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
    check(original, bytes(patched))
    check_auto_ammo(original, False)
    check_auto_ammo(bytes(patched), True)
    print("83 46 07 gives the movie nothing, 08 its item alone (the whole inventory for an attached, kit-named or "
          "unknown item; ESI and EBX kept), 09 nothing after an upgrade shown at once and the whole inventory "
          "otherwise; the original gives the whole inventory each time; the timing's sites are the game's, "
          "written with SKHID_LOBBY_TIMING=on, a fill and its movie call give one timed line, and a frame "
          "with the movie's advance and its mark the call's line and the frame's")
