#!/usr/bin/env python3
"""Run patch 418 (rust/patches/src/range_bench.rs, range_bench.toml, range_bench_026g.asm and the
entry patch 48's find calls: the shooting range's sandbox weapon on the lobby's workbench;
client_patch.md section 3.156) in the default build on a made-up lobby.

    python check_range_bench_026g.py <original survarium.exe>

Requires Python `unicorn`. check_upgrade_value_026g.py's harness (the exe's sections as they are,
the arena with them, kernel32's log calls recorded, the menu's native dispatch 0x2812E0 recorded
and answered al 0). The lobby's own character, the account's profile (the lobby client's,
+1E6344h, its inventory after it) and a squad mate's profile are made up; the account's records
are made by the game's own constructor (0x2F7C10). Stubbed and recorded: item_by_id (0x1F0090,
the made-up dictionary's categories), the allocator (0xE4F90: one block for patch 32's scratch),
setup_profile's body (0x284B16, after its prologue: the profile, character and kit it was asked,
and the scratch's sandbox record as it was then), patch 45's camera (the setter's way, `ret 4`),
place_decal_markers (0x265F80, `ret 8`) and the virtual calls start_item_upgrade and
exit_item_upgrade make on the game and the character's render context. The game's own
start_item_upgrade, exit_item_upgrade, setup_profile's hook chain (the stash's, patch 32's,
patch 48's find), the markers' release (0x2662E0), the profile constructor and copy, the record
constructor and copy and the inventory's find run.

What must hold:
- srp_range_preview(stock rifle, nothing fitted) on a lobby with no window open: the callback
  returns `ret 10h` with al 1 and no native dispatch; start_item_upgrade ran (the workbench byte
  +D515h 1, patch 32's mode 1 and window item the sandbox id); setup_profile was asked once, for
  the scratch, the lobby's character and the chosen kit; in the scratch the chosen kit's weapon 1
  is a record after the account's last one: the sandbox id, the rifle's dict id, whole condition,
  its two vectors empty in their own inline room; the kit's revision a new one (bit 31) and
  patch 32's serial it; place_decal_markers never entered, the markers' release once with the
  character; the account's profile and inventory byte for byte as before;
- the same call again: nothing asked; the lobby's own refresh (setup_profile on the account's
  profile) gets the scratch again, a new revision (as the stash's); a squad mate's setup_profile
  its own profile;
- refused, nothing asked, the state as it was, one log line each: a scope (no modules table
  fits it), a parts mask the weapon has no parts for, armour as the weapon, an unknown dict id,
  a side 2, seven arguments, an owned item of another weapon;
- the account's own rifle (a decal record, a rolled modification) as the sandbox's: the
  character asked once more, the scratch's record its decal and its roll with the sandbox id, a
  new revision;
- while the sandbox is open the workshop's calls that change the account (the decal editor, a
  drop, an upgrade taken off, a second sight's side, a reticle) are answered al 1 without the
  native dispatch;
- patch 48's find: the account's profile and the sandbox id give the chosen kit and the scratch;
  another profile, or another item, -1 and the profile as given;
- srp_range_preview_exit: exit_item_upgrade ran (+D515h 0, patch 32's mode 0), setup_profile
  asked for the account's profile; after it the find gives -1 and the workshop's calls go to the
  native dispatch again;
- the movie's own start_item_upgrade while the sandbox is open goes to the native dispatch and
  closes the sandbox (the find gives -1), and the sandbox's exit still ends the game's window;
- a full item table (69): the sandbox's record stands in the chosen kit's weapon 1's place; with
  no weapon 1 there, nothing is shown (the find -1) and the start still returns;
- start_item_upgrade of a real item: place_decal_markers entered with the character and that
  item, as the original.
Says nothing about what the game draws.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBP, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EIP

import patch_026g as base
import check_hide_ui_026g as hide
import check_upgrade_value_026g as uv

SANDBOX = 0xFFFFFE00
ITEM_BY_ID, ALLOCATE, SETUP, SETUP_BODY = 0x1F0090, 0x0E4F90, 0x284B10, 0x284B16
ALLOCATION_NAME, ALLOCATION_WHERE = 0x420789, 0xAC1220
START, EXIT, MARKERS, CLEAR = 0x265DE0, 0x265F10, 0x265F80, 0x2662E0
GAME_ALLOCATOR, IMAGE_GAME = 0x1F1D9C4, 0xA96848

CHARACTER, SQUAD = 0x41000000, 0x41010000
DICTIONARY = 0x41100000
SCRATCH, OTHER = 0x41200000, 0x41300000
STUBS = 0x41400000                      # vtables and their stub code
ALLOCATOR = 0x41500000
ACCOUNT = uv.LOBBY + 0x1E6344
INVENTORY = uv.INVENTORY

KIT0, KIT_SIZE, SLOTS, ITEMS, TABLE, ITEM_SIZE = 0x58, 0x704, 0x40, 0x1564, 0x1568, 0xB4
REVISIONS, CHOSEN, KITS = 0x45FC, 0x4632, 0x57

RIFLE, PISTOL, OTHER_GUN, VEST, SCOPE = 2296, 2297, 2298, 900, 640
CATEGORIES = {RIFLE: 15, PISTOL: 8, OTHER_GUN: 13, VEST: 3, SCOPE: 22, 190: 25}

STOCK_ARGS = (RIFLE, 0, 0, 0, 0, 0, 0, 0)
SWALLOWED = ("start_decal_edit", "cancel_decal_edit", "relocate_upgrade_item", "drop_upgrade_item",
             "srp_set_upgrade_value", "srp_set_reticle")


class Bench(uv.Run):
    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        for at in (CHARACTER, SQUAD, DICTIONARY, SCRATCH, OTHER, STUBS, ALLOCATOR):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        late = open(base.late_join_bin(), "rb").read()
        self.preview_state = base.late_join_state_va(late) + base.WEAPON_PREVIEW_STATE_OFFSET
        self.upgrade_state = base.late_join_state_va(late) + base.UPGRADE_PREVIEW_STATE_OFFSET
        self.camera = base.weapon_camo_va(late) + base.WEAPON_TABLE_OFFSET
        self.find_entry = base.weapon_camo_va(late) + base.UPGRADE_PREVIEW_OFFSET + base.UPGRADE_PREVIEW_FIND
        for at in (ITEM_BY_ID, ALLOCATE, ALLOCATION_NAME, SETUP_BODY, MARKERS, self.camera):
            emu.hook_add(UC_HOOK_CODE, self.bench_stub, begin=at, end=at)
        emu.hook_add(UC_HOOK_CODE, self.cleared, begin=CLEAR, end=CLEAR)
        # the virtual calls: the game's +38h gives an object whose +10h (start) and +14h (exit)
        # take the character (`ret 4`); the render context's +2Ch (start, three arguments) and
        # +38h (exit, two)
        code = STUBS + 0x800
        stubs = {"object": b"\xB8" + struct.pack("<I", STUBS + 0x100) + b"\xC3",
                 "ret4": b"\xC2\x04\x00", "ret8": b"\xC2\x08\x00", "ret12": b"\xC2\x0C\x00"}
        where = {}
        for name, body in stubs.items():
            emu.mem_write(code, body)
            where[name] = code
            code += 0x10
        self.word(STUBS + 0x000 + 0x38, where["object"])         # the game's vtable at STUBS
        self.word(STUBS + 0x100, STUBS + 0x200)                  # the object, its vtable
        self.word(STUBS + 0x200 + 0x10, where["ret4"])
        self.word(STUBS + 0x200 + 0x14, where["ret4"])
        self.word(STUBS + 0x300, STUBS + 0x400)                  # the render context, its vtable
        self.word(STUBS + 0x400 + 0x2C, where["ret12"])
        self.word(STUBS + 0x400 + 0x38, where["ret8"])

    def run(self, start, stops, sp, regs):
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.stops, self.stopped, self.started, self.calls, self.invoked = stops, None, False, [], []
        self.emu.emu_start(start, 0, count=20000000)
        return {reg: self.emu.reg_read(reg) for reg in hide.REGS}, self.emu.reg_read(UC_X86_REG_ESP)

    def ret(self, value, pop):
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        self.emu.reg_write(UC_X86_REG_EAX, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp + 4 + pop)
        self.emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def bench_stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == ITEM_BY_ID:
            dict_id = self.read(sp + 4)
            self.ret(DICTIONARY + 0x1000 + 0x400 * list(CATEGORIES).index(dict_id) if dict_id in CATEGORIES else 0, 4)
        elif address == ALLOCATE:
            self.allocations.append(emu.reg_read(UC_X86_REG_EAX))
            self.ret(SCRATCH, 4)
        elif address == ALLOCATION_NAME:       # the stash's name of its allocation
            self.ret(ALLOCATION_WHERE + 8, 0)
        elif address == SETUP_BODY:            # after push ebp / mov ebp,esp / and esp,-8
            ebp = emu.reg_read(UC_X86_REG_EBP)
            profile = emu.reg_read(UC_X86_REG_EAX)
            kit = self.read(ebp + 12) & 0xFF
            seen = None
            if profile == SCRATCH:
                index = self.half(SCRATCH + KIT0 + kit * KIT_SIZE + SLOTS + 4 * 7)
                seen = (index, self.read(SCRATCH + ITEMS, 1)[0], self.record(SCRATCH + TABLE + ITEM_SIZE * index),
                        self.read(SCRATCH + REVISIONS + 4 * kit))
            self.setups.append((profile, self.read(ebp + 8), kit, seen))
            emu.reg_write(UC_X86_REG_ESP, ebp + 4)
            emu.reg_write(UC_X86_REG_EBP, self.read(ebp))
            self.ret(profile, 8)
        elif address == MARKERS:
            self.markers.append((self.read(sp + 4), self.read(sp + 8)))
            self.ret(0, 8)
        else:                                  # patch 45's camera: the setter's `ret 4`
            self.cameras += 1
            self.ret(emu.reg_read(UC_X86_REG_EAX), 4)

    def cleared(self, emu, address, size, _):
        self.clears.append(self.read(emu.reg_read(UC_X86_REG_ESP) + 4))

    def half(self, at):
        return struct.unpack("<H", self.emu.mem_read(at, 2))[0]

    def record(self, at):
        """An item record: (id, dict, condition, modifiers [(id, state)], upgrades [(id, dict, value, slot)],
        both vectors in its own room)."""
        rid, dict_id, condition = struct.unpack("<IHxxI", self.emu.mem_read(at, 12))
        mb, me, mc, ub, ue, uc = (self.read(at + o) for o in (0x14, 0x18, 0x1C, 0x60, 0x64, 0x68))
        own = (mb, mc, ub, uc) == (at + 0x20, at + 0x60, at + 0x6C, at + 0xB4)
        mods = [struct.unpack("<IB", self.emu.mem_read(mb + 8 * i, 5)) for i in range((me - mb) // 8)] if own else None
        ups = [struct.unpack("<IIQB", self.emu.mem_read(ub + 0x18 * i, 0x11)) for i in range((ue - ub) // 0x18)] \
            if own else None
        return rid, dict_id, condition, mods, ups, own

    def call0(self, address, regs, stack=()):
        """`address` called with `regs` and `stack` (after its return address) until it returns."""
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        for i, value in enumerate(stack):
            self.word(sp + 4 + 4 * i, value)
        self.reset_records()
        return self.run(address, (hide.SENTINEL,), sp, {**hide.GAME, **regs})

    def reset_records(self):
        self.setups, self.markers, self.clears, self.allocations, self.cameras = [], [], [], [], 0

    def construct(self, at):
        self.call0(0x2F7C10, {UC_X86_REG_ECX: at})

    def lobby(self, table, inventory, chosen=0, weapon1=None):
        """table: the account profile's items [(id, dict)], kit `chosen`'s weapon 1 the record of
        `weapon1` (its id; None: empty); inventory: [(id, dict, [(id, dict, value, slot)], [(id, state)])]."""
        emu = self.emu
        for at in (CHARACTER, SQUAD, uv.MENU, SCRATCH, OTHER, INVENTORY):
            emu.mem_write(at, bytes(0x10000))
        emu.mem_write(self.preview_state, bytes(base.WEAPON_PREVIEW_STATE_SIZE))
        emu.mem_write(self.upgrade_state, bytes(base.UPGRADE_PREVIEW_STATE_SIZE))
        self.word(self.upgrade_state + 0xC, 0xFFFF)
        self.word(GAME_ALLOCATOR, ALLOCATOR)
        self.word(IMAGE_GAME + 0x53A4, DICTIONARY)
        self.word(IMAGE_GAME + 0x53AC, uv.NC)
        self.word(uv.GAME, STUBS)
        self.word(uv.GAME + 0x53AC, uv.NC)
        self.word(uv.LOBBY + 0x1E56C0, IMAGE_GAME)       # the stash's and patch 48's way to the dictionary
        self.word(uv.MENU + 0x9C, uv.GAME)
        self.word(uv.LOGIC + 0x2A24, uv.MENU)
        self.word(uv.MENU + 0x694, CHARACTER)
        self.word(uv.MENU + 0x6A0, ACCOUNT)
        for character in (CHARACTER, SQUAD):
            self.word(character + 0xD2BC, uv.MENU)
            self.word(character + 0xD2C0, STUBS + 0x300)
            self.word(character + 0xD2C4, 0xFFFFFFFF)
        for i, dict_id in enumerate(CATEGORIES):
            entry = DICTIONARY + 0x1000 + 0x400 * i
            emu.mem_write(entry, struct.pack("<H", dict_id))
            emu.mem_write(entry + 0x228, bytes([CATEGORIES[dict_id]]))
        for profile in (ACCOUNT, OTHER):
            emu.mem_write(profile, bytes(0x4644))
            self.call0(0x2F73F0, {UC_X86_REG_ECX: profile})
            self.emu.mem_write(profile + KITS, bytes([3]))
            self.emu.mem_write(profile + CHOSEN, bytes([chosen]))
            for k in range(3):
                for slot in range(23):
                    emu.mem_write(profile + KIT0 + k * KIT_SIZE + SLOTS + 4 * slot, struct.pack("<HH", 0xFFFF, 1))
                self.word(profile + REVISIONS + 4 * k, 3 + k)
            for i, (rid, dict_id) in enumerate(table):
                at = profile + TABLE + ITEM_SIZE * i
                self.word(at, rid)
                emu.mem_write(at + 4, struct.pack("<H", dict_id))
                self.word(at + 8, 1000000)
                if rid == weapon1:
                    emu.mem_write(profile + KIT0 + chosen * KIT_SIZE + SLOTS + 4 * 7, struct.pack("<HH", i, 1))
            emu.mem_write(profile + ITEMS, bytes([len(table)]))
        for i, (rid, dict_id, ups, mods) in enumerate(inventory):
            at = INVENTORY + ITEM_SIZE * i
            self.construct(at)
            self.word(at, rid)
            emu.mem_write(at + 4, struct.pack("<H", dict_id))
            self.word(at + 8, 777000 + i)
            for j, (mid, state) in enumerate(mods):
                emu.mem_write(at + 0x20 + 8 * j, struct.pack("<IB3x", mid, state))
            self.word(at + 0x18, at + 0x20 + 8 * len(mods))
            for j, up in enumerate(ups):
                emu.mem_write(at + 0x6C + 0x18 * j, struct.pack("<IIQB7x", *up))
            self.word(at + 0x64, at + 0x6C + 0x18 * len(ups))
        self.word(ACCOUNT + 0x4634, INVENTORY)
        self.word(ACCOUNT + 0x4638, INVENTORY + ITEM_SIZE * len(inventory))
        self.word(ACCOUNT + 0x463C, ALLOCATOR)
        self.word(ACCOUNT + 0x4640, INVENTORY + ITEM_SIZE * len(inventory))
        self.reset_records()

    def account(self):
        return bytes(self.emu.mem_read(ACCOUNT, 0x4644)) + bytes(self.emu.mem_read(INVENTORY, 0x2000))

    def movie(self, method, numbers):
        self.reset_records()
        popped, regs, events, *_rest = self.call(method, [(uv.GFX_UINT, n) for n in numbers])
        lines = _rest[-1]
        return popped, regs[UC_X86_REG_EAX] & 0xFF, events, lines

    def find(self, profile, item):
        regs, _ = self.call0(self.find_entry, {UC_X86_REG_EAX: profile, UC_X86_REG_ECX: item})
        return regs[UC_X86_REG_EDX], regs[UC_X86_REG_EAX]

    def state(self):
        mode = self.read(self.preview_state, 1)[0]
        return (self.read(CHARACTER + 0xD515, 1)[0], mode, self.read(self.preview_state + 4),
                self.read(self.preview_state + 0xC), self.read(self.preview_state + 0x10))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    r = Bench(bytes(built))
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    handled = lambda result: result[0] == 0x14 and result[1] == 1 and result[2] == []
    table = [(101, 2299), (102, VEST), (103, 190)]
    owned_ups = [(55, 190, 0x1234, 0)]                 # a decal-slot record of dict 190
    inventory = [(101, 2299, [], []), (102, VEST, [], []), (103, 190, [], []),
                 (201, RIFLE, owned_ups, [(3001, 1)]), (202, PISTOL, [], [])]

    print("srp_range_preview: a stock rifle, nothing fitted, no window open")
    r.lobby(table, inventory, chosen=1, weapon1=101)
    before = r.account()
    result = r.movie("srp_range_preview", STOCK_ARGS)
    workbench, mode, window, scratch, serial = r.state()
    shown = r.setups[0][3] if len(r.setups) == 1 else None
    report(handled(result), f"the callback answers al 1 by its ret 10h, no native dispatch ({result[:3]})")
    report((workbench, mode, window) == (1, 1, SANDBOX),
           f"start_item_upgrade ran: +D515h {workbench}, patch 32's mode {mode}, window item {window:#x}")
    report(len(r.setups) == 1 and r.setups[0][:3] == (SCRATCH, CHARACTER, 1) and scratch == SCRATCH,
           f"setup_profile asked once, for the scratch, the character, the chosen kit ({r.setups})")
    report(shown is not None and shown[0] == 3 and shown[1] == 4
           and shown[2] == (SANDBOX, RIFLE, 1000000, [], [], True)
           and shown[3] == serial and serial & 0x80000000,
           f"the chosen kit's weapon 1 is the sandbox's record after the account's three: {shown}, serial {serial:#x}")
    report(r.markers == [] and r.clears == [CHARACTER] and r.cameras == 1 and r.allocations == [0x4634],
           f"place_decal_markers not entered, the markers released once ({r.clears}), one camera, the scratch "
           f"allocated once ({r.allocations})")
    report(r.account() == before, "the account's profile and inventory byte for byte as before")

    print("the same build again; the lobby's refresh; a squad mate")
    result = r.movie("srp_range_preview", STOCK_ARGS)
    report(handled(result) and r.setups == [] and r.cameras == 0, "the same call: nothing asked")
    sp_regs = {UC_X86_REG_EAX: ACCOUNT}
    r.call0(SETUP, sp_regs, (CHARACTER, 1))
    report(len(r.setups) == 1 and r.setups[0][:3] == (SCRATCH, CHARACTER, 1)
           and r.setups[0][3][2] == (SANDBOX, RIFLE, 1000000, [], [], True)
           and r.setups[0][3][3] not in (serial, 0) and r.setups[0][3][3] & 0x80000000,
           f"the lobby's setup_profile of the account: the scratch again, a new revision ({r.setups})")
    serial = r.setups[0][3][3]
    r.call0(SETUP, {UC_X86_REG_EAX: OTHER}, (SQUAD, 0))
    report([s[:3] for s in r.setups] == [(OTHER, SQUAD, 0)], f"a squad mate's: its own profile ({r.setups})")
    report(r.account() == before, "the account untouched")

    print("refused: nothing asked, a log line each")
    refusals = [
        ("a scope (no modules table fits it)", (RIFLE, SCOPE, 0, 0, 0, 0, 0, 0)),
        ("a parts mask the rifle has no parts for", (RIFLE, 0, 0, 0, 0, 0, 1, 0)),
        ("armour as the weapon", (VEST, 0, 0, 0, 0, 0, 0, 0)),
        ("an unknown dict id", (4321, 0, 0, 0, 0, 0, 0, 0)),
        ("a side 2", (RIFLE, 0, 0, 0, 0, 2, 0, 0)),
        ("seven arguments", STOCK_ARGS[:7]),
        ("an owned item of another weapon", (RIFLE, 0, 0, 0, 0, 0, 0, 202)),
        ("an owned item the account lacks", (RIFLE, 0, 0, 0, 0, 0, 0, 999)),
    ]
    for what, numbers in refusals:
        state = r.state()
        result = r.movie("srp_range_preview", numbers)
        said = [line for line in result[3] if "range bench" in line]
        report(handled(result) and r.setups == [] and r.cameras == 0 and r.state() == state,
               f"{what}: {said[0] if said else 'no line (the log repeats a line once a second)'}")
    report(r.account() == before, "the account untouched")

    print("the account's own rifle as the sandbox's")
    result = r.movie("srp_range_preview", (RIFLE, 0, 0, 0, 0, 0, 0, 201))
    seen = r.setups[0][3] if len(r.setups) == 1 else None
    report(handled(result) and seen is not None and seen[2] == (SANDBOX, RIFLE, 777003, [(3001, 1)],
                                                                 [owned_ups[0]], True)
           and seen[3] != serial and seen[3] & 0x80000000,
           f"made again once: its roll and its decal record, the sandbox id, a new revision ({seen})")
    report(r.account() == before, "the account untouched")

    print("the workshop's calls while the sandbox is open")
    for method in SWALLOWED:
        result = r.movie(method, (201, 55, 1))
        report(handled(result), f"{method}: al 1, no native dispatch")

    print("patch 48's find")
    edx, eax = r.find(ACCOUNT, SANDBOX)
    report((edx, eax) == (1, SCRATCH), f"the account and the sandbox id: kit {edx}, profile {eax:#x}")
    edx, eax = r.find(OTHER, SANDBOX)
    report((edx, eax) == (0xFFFFFFFF, OTHER), f"another profile: kit {edx:#x}, profile {eax:#x}")
    edx, eax = r.find(ACCOUNT, 4242)
    report((edx, eax) == (0xFFFFFFFF, ACCOUNT), f"an item nobody has: kit {edx:#x}, profile {eax:#x}")
    report(r.account() == before, "the account untouched")

    print("srp_range_preview_exit")
    result = r.movie("srp_range_preview_exit", ())
    workbench, mode, *_ = r.state()
    report(handled(result) and (workbench, mode) == (0, 0) and [s[:3] for s in r.setups] == [(ACCOUNT, CHARACTER, 1)]
           and r.cameras == 1,
           f"exit_item_upgrade ran (+D515h {workbench}, mode {mode}); setup_profile of the account ({r.setups})")
    report(r.find(ACCOUNT, SANDBOX)[0] == 0xFFFFFFFF, "the find gives -1 after it")
    result = r.movie("relocate_upgrade_item", (201, 55, 1))
    report(result[2] != [], f"relocate_upgrade_item goes to the native dispatch again ({result[2]})")
    report(r.account() == before, "the account untouched")

    print("the movie's own window over the sandbox")
    r.movie("srp_range_preview", STOCK_ARGS)
    result = r.movie("start_item_upgrade", (201,))
    report(result[2] != [] and r.find(ACCOUNT, SANDBOX)[0] == 0xFFFFFFFF,
           f"start_item_upgrade: the native dispatch ({result[2]}), the sandbox closed (the find -1)")
    result = r.movie("srp_range_preview_exit", ())
    report(handled(result) and r.state()[:2] == (0, 0), "the sandbox's exit still ends the game's window")

    print("a full item table")
    full = [(1000 + i, 2299) for i in range(69)]
    r.lobby(full, inventory, chosen=0, weapon1=1005)
    before = r.account()
    r.movie("srp_range_preview", STOCK_ARGS)
    shown = r.setups[0][3] if len(r.setups) == 1 else None
    report(shown is not None and shown[0] == 5 and shown[1] == 69 and shown[2][:3] == (SANDBOX, RIFLE, 1000000),
           f"69 records: the sandbox's in weapon 1's place ({shown and shown[:2]})")
    r.movie("srp_range_preview_exit", ())
    report(r.account() == before, "the account untouched")
    r.lobby(full, inventory, chosen=0, weapon1=None)
    before = r.account()
    result = r.movie("srp_range_preview", STOCK_ARGS)
    report(handled(result) and r.setups == [] and r.state()[:2] == (1, 0) and r.find(ACCOUNT, SANDBOX)[0] == 0xFFFFFFFF,
           "69 records and no weapon 1: nothing shown, the start returns")
    r.movie("srp_range_preview_exit", ())
    report(r.account() == before and r.state()[:2] == (0, 0), "closed again, the account untouched")

    print("start_item_upgrade of a real item")
    r.lobby(table, inventory, chosen=1, weapon1=101)
    r.call0(START, {UC_X86_REG_ESI: CHARACTER, UC_X86_REG_EDI: 202})
    report(r.markers == [(CHARACTER, 202)], f"place_decal_markers(character, item) as the original ({r.markers})")

    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
