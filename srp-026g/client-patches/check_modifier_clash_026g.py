#!/usr/bin/env python3
"""Run patch 493 (the Rust patch modifier_clash, rust/patches/src/modifier_clash.rs
over vostok/item_cook.rs: the item cook's "applying several modifiers to the
same key" says what made it) in the default build and the original.

    python check_modifier_clash_026g.py <original survarium.exe>

Requires Python `unicorn` (2.1.4) and `capstone` (the alignment probe). The
harness is check_weapon_kit_026g.py's (the exe's sections and the arena as they
are): translate_query (0x2F1750) runs from its call of 0x2F2060 (0x2F1771)
through the game's own code, the modifiers' loop included (the alloca, the
cook's stack allocator 0xE53B0, find_modifier_target 0x2F1430, the map of keys
and its insert 0x5EB00), until the assertion's span ends (0x2F1C2D, past the
hook) or the loop does (0x2F1DA3). Stubbed: 0x2F2060 (the query's four words),
item_by_id (0x1F0090) over made-up entries, the binary configs' child and has
(0xF6B10, 0xF6C00) over made-up config trees laid out as the loader leaves
them (18h-byte records: data, name, crc, type, count), the log helper's write
(0x111D10: format and argument kept, `ret 8`), has_passed_filters (0x111860)
and kernel32's CreateFileA / WriteFile / CloseHandle / GetTickCount
(srp_patches.log's bytes kept). Checked:

- a weapon with a default modification, an own record and three upgrade
  records (a decal, an own camouflage and a scope variant that both replace
  object/model): the original reaches the assertion's span with nothing
  logged; the build logs, through the game's log ("%s", info) and to
  srp_patches.log, the item, the key and each modification in the cook's
  order with where it came from, the camouflage's marked "stays" and the
  variant's "dropped"; the cook's registers, frame and stack at 0x2F1C2D the
  original's;
- one modification that replaces the key twice itself: it stays (its second
  modifier is the dropped one), no other marked;
- no second replace (the camouflage alone): both run the loop to its end,
  nothing logged;
- the engine's count of ten spent (0xAE0DD8 0): the assertion's start is not
  reached, nothing logged.
"""
import struct
import sys
import zlib

from unicorn import UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBX, UC_X86_REG_ESP, \
    UC_X86_REG_EBP

import align_probe_026g as align
import check_weapon_kit_026g as kit
import patch_026g as base

HAS = 0x0F6C00                          # engine_cfg_has: eax the table, esi the key; al
SITE, PAST, LOOP_DONE = 0x2F1C25, 0x2F1C2D, 0x2F1DA3
COUNT = 0xAE0DD8                        # the assertion's count (-1 before its first: ten a run)
LOG_WRITE, LOG_PASSES = 0x111D10, 0x111860
TICK_SLOT, CREATE_SLOT, WRITE_SLOT, CLOSE_SLOT = 0x870090, 0x870048, 0x870108, 0x870040
NODES, STUBS = 0x30060000, 0x30070000
WEAPON = 501
ROW = 0x2C


class Run(kit.Run):
    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(NODES, 0x10000, UC_PROT_ALL)
        emu.mem_map(STUBS, 0x1000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_CODE, self.has, begin=HAS, end=HAS)
        emu.hook_add(UC_HOOK_CODE, self.log_write, begin=LOG_WRITE, end=LOG_WRITE)
        emu.hook_add(UC_HOOK_CODE, self.log_passes, begin=LOG_PASSES, end=LOG_PASSES)
        stubs = ((TICK_SLOT, b"\x31\xC0\xC3"),
                 (CREATE_SLOT, b"\xB8\x07\x00\x00\x00\xC2\x1C\x00"),
                 (WRITE_SLOT, b"\xB8\x01\x00\x00\x00\xC2\x14\x00"),
                 (CLOSE_SLOT, b"\xB8\x01\x00\x00\x00\xC2\x04\x00"))
        for i, (slot, code) in enumerate(stubs):
            self.u32(slot, STUBS + 0x40 * i)
            emu.mem_write(STUBS + 0x40 * i, code)
        emu.hook_add(UC_HOOK_CODE, self.write_file, begin=STUBS + 0x80, end=STUBS + 0x80)
        self.lines, self.logged, self.free = [], b"", NODES

    # ---- stubs
    def has(self, emu, *_):
        key = (emu.reg_read(UC_X86_REG_EAX), self.text(emu.reg_read(UC_X86_REG_ESI)))
        self.ret(1 if key in self.children else 0, 0)

    def log_write(self, emu, *_):
        """helper::write (ESI the helper; format, va_list; ret 8): the line kept."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        form, va = self.u32(sp + 4), self.u32(sp + 8)
        self.lines.append((self.text(form), bytes(emu.mem_read(self.u32(va), 512)).split(b"\0")[0]))
        self.ret(0, 8)

    def log_passes(self, emu, *_):
        self.ret(1, 8)

    def write_file(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.logged += bytes(emu.mem_read(self.u32(sp + 8), self.u32(sp + 12)))

    # ---- made-up configs, as the loader leaves them
    def take(self, size):
        at = self.free
        self.free += (size + 15) & ~15
        return at

    def string(self, text):
        at = self.take(len(text) + 1)
        self.emu.mem_write(at, text.encode() + b"\0")
        return at

    def place(self, at, name, value):
        """The record at `at` holding `value` (dict a table, list an array, str
        a text, int an integer), its children registered for child/has."""
        name_at = self.string(name) if name else 0
        crc = zlib.crc32(name.encode()) if name else 0
        if isinstance(value, dict):
            items = sorted(value.items(), key=lambda kv: zlib.crc32(kv[0].encode()))
            first = self.take(0x18 * len(items))
            for i, (k, v) in enumerate(items):
                self.place(first + 0x18 * i, k, v)
                self.children[(at, k.encode())] = first + 0x18 * i
            kind, data, count = 3, first, len(items)
        elif isinstance(value, list):
            first = self.take(0x18 * len(value))
            for i, v in enumerate(value):
                self.place(first + 0x18 * i, None, v)
            kind, data, count = 4, first, len(value)
        elif isinstance(value, str):
            kind, data, count = 5, self.string(value), len(value) + 1
        else:
            kind, data, count = 1, value, 0
        self.emu.mem_write(at, struct.pack("<IIIIIHH", data, 0, name_at, 0, crc, kind, count))
        return at

    def tree(self, value):
        return self.place(self.take(0x18), None, value)

    # ---- the case
    def case(self, table_a, table_c, defaults, own, records, item_config):
        """`table_a`: {id: [(path, type, value)]}, the rows of the defaults and own
        records (state 0); `table_c`: {dict id: [...]}, the upgrade's modification
        (its row 10000 + dict id). Runs translate_query to the assertion's span end
        or the loop's end."""
        emu = self.emu
        self.lines, self.logged = [], b""
        known = sorted({r[1] for r in records} | {WEAPON})
        self.dictionary(known)
        emu.mem_write(NODES, bytes(0x10000))
        self.free = NODES
        names = {WEAPON: "ak_74m", 601: "camo_own_ak_74m_victoryday2020", 603: "decals_1_1",
                 2002: "fit_ak_74m_pso_1"}
        entry = kit.ENTRIES + 0xF000
        self.items[WEAPON] = entry
        for d, at in self.items.items():
            self.u32(at + 4, self.string(names.get(d, f"item_{d}")))
        holder = self.take(0x110)
        self.u32(entry + 0x114, holder)
        self.u32(holder + 0x108, self.tree(item_config))
        ids = self.take(4 * max(1, len(defaults)))
        for i, d in enumerate(defaults):
            self.u32(ids + 4 * i, d)
        self.u32(entry + 0x234, ids)
        self.u32(entry + 0x238, ids + 4 * len(defaults))

        def config(mods):
            return self.tree({"modifiers": [{"path": list(path), "type": typ, "value": value}
                                            for path, typ, value in mods]})
        # table A (+140h): the defaults' and own records' modifications
        rows = kit.DICTIONARY + 0x2000
        self.u32(kit.DICTIONARY + 0x140, rows)
        self.u32(kit.DICTIONARY + 0x144, len(table_a))
        for i, (m, mods) in enumerate(table_a.items()):
            self.u32(rows + ROW * i, m)
            self.u32(rows + ROW * i + 4, config(mods))
        # table C (+150h): row i the dict id's 10000 + d (kit.Run.dictionary)
        for i, d in enumerate(known):
            row = kit.DICTIONARY + 0x400 + ROW * i
            self.u32(row + 4, config(table_c.get(d, [])))
        # the item's own records (+14h: begin, end, capacity; 8 bytes each) and upgrades (+60h)
        self.records(kit.ITEM, records)
        storage = kit.ITEM + 0x20
        for i, (m, state) in enumerate(own):
            emu.mem_write(storage + 8 * i, struct.pack("<IB", m, state) + bytes(3))
        self.u32(kit.ITEM + 0x14, storage)
        self.u32(kit.ITEM + 0x18, storage + 8 * len(own))
        self.u32(kit.ITEM + 0x1C, kit.ITEM + 0x60)
        for i, value in enumerate((WEAPON, kit.ITEM + 0x14, kit.ITEM + 0x60, kit.DICTIONARY)):
            self.u32(kit.QUERY + 4 * i, value)
        self.refuse = False
        ebp = kit.STACK
        sp = ebp - kit.ROOM
        emu.mem_write(kit.STACK - 0x20000, bytes(0x40000))
        regs, esp = self.run(kit.CALL_SITE, (PAST, LOOP_DONE), sp,
                             {UC_X86_REG_EBP: ebp, UC_X86_REG_ESI: 0x55555555, UC_X86_REG_EDI: ebp + 0x38,
                              UC_X86_REG_EBX: 0x11111111})
        return self.stopped, regs, esp, self.cook_state(ebp), list(self.lines), self.logged

    def cook_state(self, ebp):
        """What the cook reads next of its frame: the modifier's type, the
        assertion's byte, the counts and the modifier's offset as they are; the
        applied list and the modification applied as places in that list."""
        u8 = self.emu.mem_read(ebp + 0x6B, 1)[0]
        begin, end, applying = (self.u32(ebp + at) for at in (0x8, 0xC, 0x6C))
        return (self.u32(ebp), u8, self.u32(ebp + 0x48), self.u32(ebp + 0x4C), self.u32(ebp + 0x70),
                (end - begin) // 16, (applying - begin) // 16)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    align.install()
    original = open(sys.argv[1], "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None, late_join)
    stock, patched = Run(original), Run(bytes(built))
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    item_config = {"object": {"model": "weapons/ak_74m/ak_74m"}, "data": {"srp_gun": "ak_74m"},
                   "parameters": {"weight": 3, "magazine_capacity": 30}}
    camo = [(("object", "model"), 0, "weapons/remodel_069/ak_74m_victoryday2020/x"),
            (("data", "srp_gun"), 0, "ak_74m_victoryday2020")]
    variant = [(("object", "model"), 0, "weapons/coverage/centered_fit_ak_74m_pso_1")]
    table_a = {1103: [(("parameters", "weight"), 1, 2)], 10006: [(("parameters", "magazine_capacity"), 0, 45)]}
    table_c = {603: [(("parameters", "weight"), 1, 1)], 601: camo, 2002: variant}
    decal, camo_record, variant_record = (1603, 603, 0x0102030405060708, 0), (1601, 601, 0, 2), (1605, 2002, 0, 3)

    print("a second replace of object/model: an own camouflage, then a scope variant")
    records = [decal, camo_record, variant_record]
    a = stock.case(table_a, table_c, [1103], [(10006, 0)], records, item_config)
    b = patched.case(table_a, table_c, [1103], [(10006, 0)], records, item_config)
    want = [
        "srp: item cook: a second replace of object/model on 501 ak_74m: the first stays, the second is dropped; "
        "its 5 modifications, in the cook's order:",
        "srp:  1. default 1103: modification 1103",
        "srp:  2. own record 10006, state 0: modification 10006",
        "srp:  3. upgrade 603 decals_1_1 (item 1603, slot 0): modification 10603",
        "srp:  4. upgrade 601 camo_own_ak_74m_victoryday2020 (item 1601, slot 2): modification 10601, sets "
        "object/model: stays",
        "srp:  5. upgrade 2002 fit_ak_74m_pso_1 (item 1605, slot 3): modification 12002, sets object/model: dropped",
    ]
    got = [argument.decode() for form, argument in b[4]]
    report(a[0] == PAST and a[4] == [] and a[5] == b"", "the original: at the assertion's span end, nothing logged")
    report(b[0] == PAST and got == want and all(form == b"%s" for form, _ in b[4]),
           "the build: the game's log gets\n      " + "\n      ".join(got))
    report(b[5] == b"".join(line.encode() + b"\r\n" for line in want), "srp_patches.log gets the same lines")
    report(a[1] == b[1] and a[2] - kit.ROOM == b[2] and a[3] == b[3],
           "at 0x2F1C2D the registers are the original's, ESP its own less patch 68's room (C0h), and what the "
           f"cook reads next of its frame the same (type, [ebp+6Bh], counts, offset, its list's {a[3][5]} "
           f"modifications, the one applied the {a[3][6] + 1}th)")

    print("one modification that replaces the key twice itself")
    twice = {**table_c, 601: camo + [(("object", "model"), 0, "weapons/remodel_069/again")]}
    a = stock.case(table_a, twice, [], [], [camo_record], item_config)
    b = patched.case(table_a, twice, [], [], [camo_record], item_config)
    got = [argument.decode() for _, argument in b[4]]
    report(a[0] == b[0] == PAST and a[4] == [] and got == [
        "srp: item cook: a second replace of object/model on 501 ak_74m: the first stays, the second is dropped; "
        "its 1 modification, in the cook's order:",
        "srp:  1. upgrade 601 camo_own_ak_74m_victoryday2020 (item 1601, slot 2): modification 10601, sets "
        "object/model: stays"], "it stays (its own second modifier is the dropped one):\n      " + "\n      ".join(got))

    print("no second replace: the camouflage alone")
    a = stock.case(table_a, table_c, [1103], [], [decal, camo_record], item_config)
    b = patched.case(table_a, table_c, [1103], [], [decal, camo_record], item_config)
    report(a[0] == b[0] == LOOP_DONE and a[4] == b[4] == [] and b[5] == b"",
           "both run the modifiers' loop to its end, nothing logged")

    print("the engine's count of ten spent")
    for run in (stock, patched):
        run.u32(COUNT, 0)
    a = stock.case(table_a, table_c, [], [], [camo_record, variant_record], item_config)
    b = patched.case(table_a, table_c, [], [], [camo_record, variant_record], item_config)
    report(a[0] == b[0] == LOOP_DONE and a[4] == b[4] == [] and b[5] == b"",
           "the assertion's start not reached: no line, the loop to its end")

    print("the alignment probe (align_probe_026g.py)")
    align.report(report)
    print(f"modifier clash: {'all passed' if not failed else f'{failed} FAILED'}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
