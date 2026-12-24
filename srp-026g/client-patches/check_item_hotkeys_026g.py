#!/usr/bin/env python3
"""Run patch 149 (a key per item type uses it: item_hotkeys_026g.asm's moved
action table, rust/patches/src/item_hotkeys.rs at the input builder's end) in
the default build on made-up game objects, beside the original.

    python check_item_hotkeys_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
arena with them; check_hide_ui_026g.py's and check_blackout_026g.py's
harnesses. The game's own code runs:

- the action table: the build's `actions` is the game's 60 rows (the rows
  other patches change: artefact's default key kH, patch 78's;
  hide_interface kF9, screenshot kF11 and screenshot_no_ui kF12, patch 152's;
  ptt_nearby of kind 8, patch 66's), then the sixteen (4Ah..59h) and patch
  206's scope_next (5Ah, default kY); id_to_action_name
  (0x2079D0) and action_name_to_ptr (0x207AD0) answer every row of the build,
  the game's as the original;
- the key binder's bindings, 60h of them: the game's init allocates the
  binder 60h x 0Ch + 4 bytes (0x1EA265; the original 364h); its construction
  (0x207540 to 0x207573) clears the 60h, gives every id the original gives a
  description the same row's bytes (the changed rows aside) and the
  seventeen their rows, 48h, 49h and 5Bh.. none, and puts the game after the bindings,
  nothing past it; the binder's bind (0x207DC0, `use_onyx kF5` and
  `use_oxygen_tank kF6` as user.cfg's lines have them) makes them those
  actions' for get_binded_action (0x207D50) with the game world's kind 1 and
  the input handler's 4, not the lobby's 2 or the chat's 8; the bind
  command's save (0x207450) writes both lines; `bind quick_use_1 kF6` takes F6
  from 57h (bind_key's pass over the bindings); unbind (0x207FF0) clears
  4Ah's key; an unbind of an unknown name clears binding 49h's, inside the
  build's binder (past the original's); the options (game_options 0x2013A0,
  0x201F20): a key set for 4Ah is kept in its row and the accept runs
  `bind use_onyx kF5`;
- the input: process_first_person_mode (0x241250 to its `ret 8`, no keyboard
  look) on a made-up handler whose game world's network client's local
  player holds a kit (pockets, gear, artefact containers: the game's own
  quick_slot_to_inventory_slot 0x2FE7F0 orders them; an oxygen pack has the
  game's oxygen_tank vtable 0xA1C874 and no quick slot, patch 254). For each
  of the thirteen type keys (the oxygen tank's is patch 252's,
  check_tank_autostart_026g.py),
  each kit, each event (down, held, up, held from before) the build's mask
  for that key is the original's for the quick-use key (39h + n) of the
  first quick slot holding its item, and the original's mask with nothing
  pressed when no quick slot of the six does; the group keys (the next
  artefact, the next medkit) on three kits of ready and busy items (a
  medicine active or a used-up stack, the antitoxin and the painkiller no
  medkit; an artefact active, cooling, or a fifth copy past the 4 of its
  kind that count) are the quick key of the first
  quick slot a press would use, nothing when none; two keys at once are both
  quick keys; with H (patch 78's carry key) held the build's masks for the
  key are its masks for that quick key, tick by tick.
"""
import struct
import sys

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBP, UC_X86_REG_ESI, \
    UC_X86_REG_EDI

import patch_026g as base
import check_hide_ui_026g as hide
import check_blackout_026g as blackout

GAME_TABLE, GAME_ROWS, ROWS = base.ITEM_HOTKEYS_TABLE, base.ITEM_HOTKEYS_GAME_ROWS, base.ITEM_HOTKEYS_ROWS
ARTEFACT, KH = 0x23, 0x9FDCA8                       # patch 78's carry key, "kH"
KF9, KF11, KF12 = 0x9FDC1C, 0x9FDF1C, 0x9FDB60      # patch 152's keys' names


def built_row(row):
    """The build's row of a game's row {name, id, kinds, toggle, default key}:
    the rows other patches change (patches 78, 152 and 66), the others as
    they are."""
    name = base.arena().symbols
    return {ARTEFACT: lambda r: r[:4] + (KH,),
            0x19: lambda r: (name["hide_interface_action"],) + r[1:4] + (KF9,),
            0x1A: lambda r: (name["screenshot_action"],) + r[1:4] + (KF11,),
            0x1B: lambda r: (name["screenshot_no_ui_action"],) + r[1:4] + (KF12,),
            0x37: lambda r: (name["ptt_nearby_action"], 0x37, 8) + r[3:]}.get(row[1], lambda r: r)(row)
CONSTRUCT, CONSTRUCTED = 0x207540, 0x207573         # the binder's construction: its rows into the bindings
ID_TO_NAME, NAME_TO_PTR, GET_BOUND = 0x2079D0, 0x207AD0, 0x207D50
BUILDER = 0x241250                                  # process_first_person_mode (handler, keyboard look), ret 8
PUSH_BACK, CARRY_KEY = 0x242580, (0x23FE42, 0x23FE48)
QUICK_USE = 0x39                                    # quick_use_1; _n is 39h + n - 1
DOWN, UP, HOLD = 0, 1, 2                            # an event's state (player_input_handler::action_state_enum)
WORLD = 0x26000000                                  # the made-up game world and what it holds
GW, GAMEOBJ, CLIENT, PLAYER = (WORLD + 0x100 * i for i in range(4))
INVENTORY = WORLD + 0x400                           # its artefact containers are the pockets after the others
ITEMS, VTABLE, RET0 = WORLD + 0x1000, WORLD + 0x800, WORLD + 0x900
ARTEFACT_VTABLE, RET_SELF = WORLD + 0x880, WORLD + 0x910     # what is in a container is an artefact (+58h: itself)
HELD = 0x2A8
# (name, id, item's dict id) as item_hotkeys.rs has them
OXYGEN, OXYGEN_VTABLE = "an oxygen pack", 0xA1C874       # any item of oxygen_tank's class (its ctor 0x33E029)
KEYS = (("use_onyx", 0x4A, 76), ("use_spring", 0x4B, 74), ("use_lifebone", 0x4C, 54),
        ("use_bandages", 0x4D, 66), ("use_medkit", 0x4E, 67), ("use_military_medkit", 0x4F, 390),
        ("use_blackmarket_medkit", 0x50, 1196), ("use_science_medkit", 0x51, 391),
        ("use_antitoxin", 0x52, 82), ("use_painkiller", 0x53, 65), ("use_rgd5", 0x54, 5), ("use_rdgm", 0x55, 219),
        ("use_trap", 0x56, 68), ("use_oxygen_tank", 0x57, OXYGEN))
GROUPS = (("use_next_artefact", 0x58), ("use_next_medkit", 0x59))   # a group's first ready item
# patch 206's row after them: the second sight's switch, kinds 5, default kY (the exe's name 0x9FDCC8)
RETICLE = [
    ("reticle_next", 0x5C, 5, 0, 0x9FDA78),
    ("reticle_size", 0x5D, 5, 0, 0x9FDA70),
    ("reticle_colour", 0x5E, 5, 0, 0x9FDA80),
    ("reticle_brighter", 0x5F, 5, 0, 0x9FDA60),
    ("reticle_dimmer", 0x60, 5, 0, 0x9FDA58),
    ("reticle_previous", 0x61, 5, 0, 0x9FDA68),
    ("pump_weapon", 0x62, 5, 0, 0),
]
SCOPE_NEXT = ("scope_next", 0x5A, 0x9FDCC8)
PTT_ALL = ("ptt_all", 0x5B, 0x9FDD30)                # patch 66's push-to-talk of the radio to all, kind 8, kI
TANK_DEFAULT = 0x9FDC70                              # use_oxygen_tank's default key, kZ (the exe's name)
MEDKIT_VTABLE = 0xA1C79C                            # every drug's (medkit's ctor 0x33CAE6)
ONYX_VT, SPRING_VT = 0xA06084, 0xA05F44              # the image's artefact vtables: an artefact's kind (vostok::artefact::kind)
# Group kits: (slot or "c" for the next container, dict id, vtable, {offset: (struct format, value)}), then
# the quick ordinal (0-based) each group key must press, None for none. A medicine: +2B0h active, its
# entry's +22Ah stack, +260h count (medkit::action 0x33D700); an artefact: +280h state (3 passive, 4
# active), +28Ch cooldown left (artefact_base::action 0x313300).
ACTIVE, STACK, COUNT, STATE, COOLDOWN = 0x2B0, -0x22A, 0x260, 0x280, 0x28C   # STACK: in the item's entry
GROUP_KITS = (
    ("antitoxin; a Medikit in use; Military; an active Onyx, a cooling Onyx, a ready Spring",
     [(13, 82, MEDKIT_VTABLE, {}), (14, 67, MEDKIT_VTABLE, {ACTIVE: ("B", 1)}), (15, 390, MEDKIT_VTABLE, {}),
      ("c", 76, None, {STATE: ("I", 4)}), ("c", 76, None, {STATE: ("I", 3), COOLDOWN: ("I", 5000)}),
      ("c", 74, None, {STATE: ("I", 3)})], {"use_next_medkit": 2, "use_next_artefact": 5}),
    ("used-up bandages; a painkiller; a ready Lifebone, a cooling Spring",
     [(13, 66, MEDKIT_VTABLE, {STACK: ("B", 1), COUNT: ("H", 0)}), (14, 65, MEDKIT_VTABLE, {}),
      ("c", 54, None, {STATE: ("I", 3)}), ("c", 74, None, {STATE: ("I", 3), COOLDOWN: ("I", 1)})],
     {"use_next_medkit": None, "use_next_artefact": 2}),
    ("five Onyx, the first four cooling, the fifth ready (past the 4 that count, patch 109); a ready Spring",
     [("c", 76, ONYX_VT, {STATE: ("I", 3), COOLDOWN: ("I", 9000)})] * 4 + [("c", 76, ONYX_VT, {STATE: ("I", 3)}),
                                                                       ("c", 74, SPRING_VT, {STATE: ("I", 3)})],
     {"use_next_medkit": None, "use_next_artefact": 5}),
    ("a Science Medkit (a stack of 2); no artefact",
     [(13, 391, MEDKIT_VTABLE, {STACK: ("B", 1), COUNT: ("H", 2)})], {"use_next_medkit": 0, "use_next_artefact": None}),
)
ONYX, BANDAGES, OXYGEN_KEY = 0x4A, 0x4D, 0x57
BINDINGS = base.ITEM_HOTKEYS_BINDINGS               # the build's bindings (the game's 48h)
ALLOCATE, ALLOCATED, ALLOCATOR = 0x1EA265, 0x1EA26F, 0xE4F90     # the game's init: mov eax,size / call alloc
UNBIND = 0x207FF0                                   # unbind (thiscall binder; name, which; ret 8)
UNKNOWN = 0x208019                                  # its way for a name of no row (esi the binder)
# Kits: {fixed slot: dict id}, then the artefact containers (None: empty). The
# quick slots in the game's order: pockets 0Dh..12h, the gear's, then every
# container (an empty one too); only the first six have a key.
KITS = (
    ("pockets bandages, medkit; gear painkiller, antitoxin; Onyx, an empty container, Spring, Onyx",
     {13: 66, 14: 67, 0: 65, 1: 82}, [76, None, 74, 76]),
    ("pockets military, (empty), black market, science (18); Lifebone, Spring",
     {13: 390, 15: 1196, 18: 391}, [54, 74]),
    ("pockets RGD-5, RDG-M, a trap; an oxygen pack (scav_oxygen_1, the back); Spring, Onyx",
     {13: 5, 14: 219, 15: 68, 3: (9, OXYGEN_VTABLE)}, [74, 76]),
    ("pocket RDG-M (17); an oxygen pack (ren_back_5); Lifebone",
     {17: 219, 3: (133, OXYGEN_VTABLE)}, [54]),
)


def quick_order(fixed, containers):
    """What the quick slots hold in the build's order: a dict id, None (an empty container); the back's
    oxygen pack has none (patch 254)."""
    order = [fixed[s] for s in (13, 14, 15, 16, 17, 18, 0, 1, 2, 4, 5, 6) if s in fixed]
    return order + list(containers)


def first_container(fixed, containers):
    """The first of the pockets that are the containers: as many in a row as there are, with nothing else in them."""
    return next(slot for slot in range(13, 20) if not any(slot + n in fixed for n in range(len(containers))))


class Game(blackout.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(WORLD, 0x10000, UC_PROT_ALL)
        self.emu.mem_write(RET0, b"\x31\xc0\xc3")             # xor eax,eax / ret: an item's +58h
        self.word(VTABLE + 0x58, RET0)

    def kit(self, fixed, containers):
        """The local player's inventory: `fixed` {slot: dict id}, `containers` [dict id or None]."""
        emu = self.emu
        emu.mem_write(WORLD, bytes(0x10000))
        emu.mem_write(RET0, b"\x31\xc0\xc3")
        emu.mem_write(RET_SELF, b"\x89\xc8\xc3")
        self.word(VTABLE + 0x58, RET0)
        self.word(ARTEFACT_VTABLE + 0x58, RET_SELF)
        self.word(INVENTORY + 0x174, PLAYER + 0x108)   # its holder (base_player's interface, +108h)
        self.word(GW + 0x9C, GAMEOBJ)
        self.word(GAMEOBJ + 0x53AC, CLIENT)
        self.word(CLIENT + 4, PLAYER)
        self.word(PLAYER + 0x10C, INVENTORY)
        n = 0

        def item(dict_id, vtable_of=VTABLE):
            """An item: a dict id (a made-up class, its +58h 0), (dict id, its game vtable), or
            (dict id, vtable or None, {offset: (format, value)}: negative an offset of its entry)."""
            nonlocal n
            spec = dict_id if isinstance(dict_id, tuple) else (dict_id,)
            dict_id, vtable, fields = spec[0], spec[1] if len(spec) > 1 else None, spec[2] if len(spec) > 2 else {}
            vtable = vtable or vtable_of
            at, entry = ITEMS + 0x800 * n, ITEMS + 0x800 * n + 0x400
            n += 1
            self.word(at, vtable)
            self.word(at + 0x24C, 1)
            self.word(at + 0x25C, entry)
            self.word(at + 0x250, INVENTORY)
            emu.mem_write(entry, struct.pack("<H", dict_id))
            for offset, (form, value) in fields.items():
                emu.mem_write(entry - offset if offset < 0 else at + offset, struct.pack("<" + form, value))
            return at
        for slot, dict_id in fixed.items():
            self.word(INVENTORY + 0x10C + 4 * slot, item(dict_id))
        first = first_container(fixed, containers)
        for slot, dict_id in enumerate(containers, first):
            self.word(INVENTORY + 0x10C + 4 * slot, item(dict_id, ARTEFACT_VTABLE) if dict_id is not None else 0)
        self.word(INVENTORY + 0x168, INVENTORY + 0x10C + 4 * first)
        emu.mem_write(INVENTORY + 0x16C, bytes([len(containers)]))

    def push(self, action, state):
        pair, sp = blackout.WORK + 0x6000, hide.STACK + 0x8000
        self.word(pair, action)
        self.word(pair + 4, state)
        self.word(sp, hide.SENTINEL)
        self.run(PUSH_BACK, (hide.SENTINEL,), sp, {**hide.GAME, UC_X86_REG_ECX: hide.HANDLER + 0x98,
                                                   UC_X86_REG_EDX: pair})

    def build(self, events=(), held=(), carry=None):
        """process_first_person_mode on the handler with `events` [(action, state)] and `held`
        actions; `carry`: H's event this tick (pushed, and given to patch 78's key site)."""
        handler = hide.HANDLER
        self.emu.mem_write(handler, bytes(0x1000))
        self.word(handler + 0x334, GW)
        for action, state in events:
            self.push(action, state)
        if carry is not None:
            self.push(ARTEFACT, carry)
            frame, sp = hide.STACK + 0xA000, hide.STACK + 0x8000
            self.word(frame + 0x10, carry + 1)
            self.run(CARRY_KEY[0], (CARRY_KEY[1],), sp, {**hide.GAME, UC_X86_REG_EDI: ARTEFACT,
                                                         UC_X86_REG_EBP: frame})
            assert self.stopped == CARRY_KEY[1], hex(self.stopped or 0)
        items = handler + 0x800
        for i, action in enumerate(held):
            self.word(items + 4 * i, action)
        self.word(handler + HELD, items)
        self.word(handler + HELD + 4, items + 4 * len(held))
        sp = hide.STACK + 0x8000
        for i, value in enumerate((hide.SENTINEL, handler, 0)):
            self.word(sp + 4 * i, value)
        regs, esp = self.run(BUILDER, (hide.SENTINEL,), sp, dict(hide.GAME))
        kept = self.stopped == hide.SENTINEL and esp == sp + 12 \
            and all(regs[r] == hide.GAME[r] for r in (UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP,
                                                     blackout.UC_X86_REG_EBX))
        return self.read(handler + blackout.INPUT_MASK), kept


class Binder(hide.Options):
    """The options' harness, its binder made by the exe's own construction."""

    def __init__(self, data):
        super().__init__(data)
        self.descriptions, _ = self.construct(hide.BINDER)

    def construct(self, binder):
        """The construction on 600h bytes of 0x5A: the bindings' descriptions, and what it wrote."""
        self.emu.mem_write(binder, b"\x5a" * 0x600)
        sp = hide.STACK + 0x8000
        self.run(CONSTRUCT, (CONSTRUCTED,), sp, {**hide.GAME, UC_X86_REG_EAX: 0x12345678, UC_X86_REG_ESI: binder})
        assert self.stopped == CONSTRUCTED, hex(self.stopped or 0)
        written = bytes(self.emu.mem_read(binder, 0x600))
        return [self.read(binder + 12 * i) for i in range(BINDINGS)], written

    def allocation(self):
        """The size the game's init asks the allocator for the binder."""
        asked = []

        def allocator(emu, *_):
            asked.append(emu.reg_read(UC_X86_REG_EAX))
            sp = emu.reg_read(hide.UC_X86_REG_ESP)
            emu.reg_write(UC_X86_REG_EAX, hide.OUT + 0x4000)
            emu.reg_write(hide.UC_X86_REG_ESP, sp + 8)
            emu.reg_write(hide.UC_X86_REG_EIP, self.read(sp))
        hook = self.emu.hook_add(hide.UC_HOOK_CODE, allocator, begin=ALLOCATOR, end=ALLOCATOR)
        sp = hide.STACK + 0x8000
        self.word(sp, 0)                               # the allocator argument the init pushed
        self.run(ALLOCATE, (ALLOCATED,), sp, dict(hide.GAME))
        self.emu.hook_del(hook)
        return asked, self.stopped == ALLOCATED and self.emu.reg_read(hide.UC_X86_REG_ESP) == sp + 4

    def unbind(self, name, which=0):
        self.emu.mem_write(hide.OUT + 0x500, name.encode() + b"\0")
        _, popped = self.call(UNBIND, [hide.OUT + 0x500, which], {UC_X86_REG_ECX: hide.BINDER})
        return popped

    def unbind_unknown(self, which):
        """unbind past action_name_to_ptr's answer for a name of no row (0x208019; its log not run)."""
        sp = hide.STACK + 0x8000
        for i, value in enumerate((0x55555555, hide.SENTINEL, hide.OUT + 0x500, which)):
            self.word(sp + 4 * i, value)
        self.run(UNKNOWN, (hide.SENTINEL,), sp, {**hide.GAME, UC_X86_REG_ESI: hide.BINDER})
        return self.stopped == hide.SENTINEL

    def bind(self, line):
        self.emu.mem_write(hide.OUT + 0x100, line.encode() + b"\0")
        self.call(hide.BIND_KEY, [hide.OUT + 0x100, 0], {UC_X86_REG_ECX: hide.BINDER})

    def string(self, at):
        return self.text(at).decode() if at else None

    def id_to_name(self, action):
        out, _ = self.call(ID_TO_NAME, [], {UC_X86_REG_EDX: action})
        return self.string(out[UC_X86_REG_EAX])

    def name_to_ptr(self, name):
        self.emu.mem_write(hide.OUT + 0x500, name.encode() + b"\0")
        out, popped = self.call(NAME_TO_PTR, [hide.OUT + 0x500])
        return out[UC_X86_REG_EAX], popped

    def bound(self, key, kinds):
        toggle = hide.OUT + 0x600
        self.word(toggle, 0x7E7E7E7E)
        out, _ = self.call(GET_BOUND, [toggle], {UC_X86_REG_EAX: hide.BINDER, UC_X86_REG_EDI: kinds,
                                                 UC_X86_REG_ESI: key})
        return out[UC_X86_REG_EAX], self.read(toggle)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    actions = base.arena().symbols["actions"]
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    print("the action table (item_hotkeys.data's `actions`; the key binder 0x207540, 0x2079D0, 0x207AD0, 0x207D50)")
    stock, patched = Binder(original), Binder(built)
    row = lambda run, at: struct.unpack("<5I", run.emu.mem_read(at, 20))
    game = [row(stock, GAME_TABLE + 20 * i) for i in range(GAME_ROWS)]
    moved = [row(patched, actions + 20 * i) for i in range(ROWS)]
    named = lambda run, r: (run.string(r[0]),) + r[1:]
    want = [named(patched, built_row(r)) for r in game] \
        + [(name, action, 5, 0, TANK_DEFAULT if action == OXYGEN_KEY else 0) for name, action, _ in KEYS] + [(name, action, 5, 0, 0) for name, action in GROUPS] \
        + [(SCOPE_NEXT[0], SCOPE_NEXT[1], 5, 0, SCOPE_NEXT[2]), (PTT_ALL[0], PTT_ALL[1], 8, 0, PTT_ALL[2])] + RETICLE
    report([named(patched, r) for r in moved] == want
           and game == [row(patched, GAME_TABLE + 20 * i) for i in range(GAME_ROWS)],
           f"`actions` ({actions:#x}): the game's {GAME_ROWS} rows (artefact kH, hide_interface kF9, screenshot kF11, "
           "screenshot_no_ui kF12, ptt_nearby kind 8), then the sixteen "
           "(4Ah..59h, kinds 5, no toggle, no default key), scope_next (5Ah, kinds 5, kY) and ptt_all (5Bh, kind 8, "
           "kI), six reticle actions with defaults; the game's table "
           "unchanged in the build")

    print(f"the key binder's bindings: {BINDINGS:#x} (the game's 48h; 0x1EA265, 0x207540, 0x207D50, 0x207DC0, "
          "0x207450, 0x207FF0)")
    asked = (stock.allocation(), patched.allocation())
    report(asked == (([0x364], True), ([12 * BINDINGS + 4], True)),
           f"the game's init allocates the binder: {asked[1][0][0]:#x} bytes ({BINDINGS:#x} bindings and the game), "
           f"the original {asked[0][0][0]:#x}")
    (a, a_bytes), (b, b_bytes) = stock.construct(hide.BINDER), patched.construct(hide.BINDER)
    new = {action for _, action, _ in KEYS} | {action for _, action in GROUPS} | {SCOPE_NEXT[1], PTT_ALL[1]} | {r[1] for r in RETICLE}
    at = {action: actions + 20 * i for i, (_, action, *_) in enumerate(moved)}
    game_place = lambda written, n: struct.unpack_from("<I", written, 12 * n)[0]

    def same(action, x, y):
        if not x:
            return not y
        want = row(stock, x)
        return y and row(patched, y) == built_row(want)
    report(all(same(i, x, y) for i, (x, y) in enumerate(zip(a[:0x48], b)))
           and all(b[action] == at[action] for action in new) and not any(b[0x48:0x4A]) and not any(b[0x63:])
           and all(actions <= y < actions + 20 * ROWS for y in b if y)
           and game_place(b_bytes, BINDINGS) == 0x12345678 and b_bytes[12 * BINDINGS + 4:] == b"\x5a" * (0x600 - 12 * BINDINGS - 4)
           and game_place(a_bytes, 0x48) == 0x12345678 and a_bytes[0x364:] == b"\x5a" * (0x600 - 0x364),
           f"the construction: {BINDINGS:#x} bindings cleared, every game id's description the same row as the "
           "original's (in `actions`), 4Ah..61h theirs, 48h, 49h and 62h.. none; the game at "
           f"+{12 * BINDINGS:#x} (the original's +360h), nothing past it")
    names = [(patched.string(r[0]), r[1]) for r in moved]
    report(all(patched.id_to_name(action) == name for name, action in names)
           and all(stock.id_to_name(r[1]) == stock.string(r[0]) for r in game),
           "id_to_action_name: every row's id its name, the game's as the original")
    found = [(patched.name_to_ptr(name), actions + 20 * i) for i, (name, _) in enumerate(names)]
    report(all(ptr == want and popped == 8 for (ptr, popped), want in found)
           and all(stock.name_to_ptr(stock.string(r[0]))[0] == GAME_TABLE + 20 * i for i, r in enumerate(game)),
           "action_name_to_ptr: every name its row of `actions` (its argument popped), the original its own "
           "table's")
    key = lambda name: hide.key_entry(original, name=name)
    dik = lambda entry: struct.unpack("<I", patched.emu.mem_read(entry + 4, 4))[0]
    f5, f6 = key(b"kF5"), key(b"kF6")
    patched.bind("use_onyx kF5")
    patched.bind("use_oxygen_tank kF6")
    kinds = {k: patched.bound(dik(f5), k) for k in (1, 4, 2, 8)}
    report(patched.read(hide.BINDER + 12 * ONYX + 4) == f5 and patched.bound(dik(f6), 1) == (OXYGEN_KEY, 0)
           and kinds[1] == kinds[4] == (ONYX, 0) and kinds[2][0] == kinds[8][0] == 0x49,
           f"bind `use_onyx kF5` and `use_oxygen_tank kF6` (0x207DC0): F5 is 4Ah's for the game world (kind 1) and "
           f"the input handler (4), toggle 0, F6 57h's (the last); none for the lobby (2) or the chat (8): {kinds}")
    # the bind command's save (as check_hide_ui_026g.py runs it)
    command, saved, allocator = hide.CONSOLE + 0x600, hide.OUT + 0x2000, hide.OUT + 0x3000
    patched.word(command + 0x10, hide.CONSOLE + 0x800)
    patched.word(command + 0x60, 0)
    patched.word(command + 0x64, hide.BINDER)
    patched.word(allocator, allocator + 0x20)
    patched.word(allocator + 0x20 + 0x10, hide.STUBS + 0x40)
    for field, value in ((0, hide.OUT + 0x2100), (4, hide.OUT + 0x2100), (0xC, hide.OUT + 0x2400), (0x10, allocator)):
        patched.word(saved + field, value)
    patched.call(hide.BIND_SAVE, [saved], {UC_X86_REG_ECX: command})
    lines = [patched.text(patched.read(at)) for at in range(hide.OUT + 0x2100, patched.read(saved + 4), 4)]
    report(lines == [b"bind use_onyx kF5", b"bind use_oxygen_tank kF6"],
           f"the bind command's save (0x207450) writes {lines}")
    # bind_key clears a key from every other binding of its kinds, the new ones too
    patched.bind("quick_use_1 kF6")
    report(patched.read(hide.BINDER + 12 * OXYGEN_KEY + 4) == 0 and patched.bound(dik(f6), 1) == (QUICK_USE, 0),
           "bind `quick_use_1 kF6` takes F6 from use_oxygen_tank (57h): bind_key's pass over the bindings reaches it")
    popped = patched.unbind("use_onyx")
    report(popped == 12 and patched.read(hide.BINDER + 12 * ONYX + 4) == 0 and patched.bound(dik(f5), 1)[0] == 0x49,
           "unbind `use_onyx` (0x207FF0) clears its key; F5 is no action's")
    patched.bind("reticle_previous kF5")
    report(patched.bound(dik(f5), 4) == (0x61, 0) and patched.bound(dik(f5), 2)[0] == 0x49,
           "last reticle control binds to F5 in play only")
    patched.bind("reticle_next kF5")
    report(patched.bound(dik(f5), 4) == (0x5C, 0) and patched.read(hide.BINDER + 12 * 0x61 + 4) == 0,
           "reassigning F5 clears the last reticle control")
    for run in (stock, patched):
        run.construct(hide.BINDER)
        assert run.unbind_unknown(1)
    tail = lambda run, size: bytes(run.emu.mem_read(hide.BINDER + size, 0x10))
    report(patched.read(hide.BINDER + 12 * 0x49 + 8) == 0 and patched.read(hide.BINDER + 12 * BINDINGS) == 0x12345678
           and stock.read(hide.BINDER + 12 * 0x49 + 8) == 0 and 12 * 0x49 + 8 >= 0x364,
           "unbind of a name of no row (0x208019) clears binding 49h's second key: inside the build's binder (the game's "
           f"+{12 * 0x49 + 8:#x} past its {0x364:#x} bytes in the original)")
    options = Binder(built)
    options.emu.mem_write(hide.OUT, b"kF5\0")
    options.call(hide.KEY_SET, [hide.OPTIONS, ONYX], {UC_X86_REG_EAX: hide.OUT})
    row = options.control_row(base.arena().symbols["controls"], ONYX)
    options.lines = []
    options.call(hide.APPLY, [])
    report(options.text(options.read(row + 0x10)) == b"kF5"
           and options.lines == [(b"bind", b"use_onyx kF5")],
           f"the options: kF5 set for 4Ah (0x2013A0) is kept in its row; the accept (0x201F20) runs "
           f"{options.lines}")

    print("the input (process_first_person_mode 0x241250, its end's chain: patch 149, then patch 78's chord)")
    stock, patched = Game(original), Game(built)
    for what, fixed, containers in KITS:
        order = quick_order(fixed, containers)
        for run in (stock, patched):
            run.kit(fixed, containers)
        nothing, _ = stock.build()
        lines, wrong = [], 0
        for name, action, dict_id in KEYS:
            if dict_id == OXYGEN:
                continue
            slot = next((n for n, d in enumerate(order[:6]) if d == dict_id), None)
            quick = None if slot is None else QUICK_USE + slot
            for state, how in ((DOWN, "down"), (HOLD, "held"), (UP, "up"), (None, "held from before")):
                events = [] if state is None else [(action, state)]
                keys = [] if state is None else [(quick, state)]
                held = [action] if state is None else []
                mask, kept = patched.build(events, held)
                want, stock_kept = stock.build(keys if quick else [], [quick] if quick and state is None else [])
                ok = kept and stock_kept and mask == want and (quick is not None or mask == nothing)
                wrong += not ok
                if not ok:
                    print(f"  FAIL  {what}: {name} {how}: {mask:#x}, the original's quick key {want:#x}")
            lines.append(f"{name} {'slot %d' % (slot + 1) if slot is not None else 'nothing'}")
        report(not wrong, f"{what}: down, held, up and held from before as the original's quick key of "
                          + ", ".join(lines))
    # the group keys: the first quick slot whose item a press would use now
    for what, items, want_slots in GROUP_KITS:
        fixed = {slot: (d, v, f) for slot, d, v, f in items if slot != "c"}
        containers = [(d, v, f) for slot, d, v, f in items if slot == "c"]
        for run in (stock, patched):
            run.kit(fixed, containers)
        nothing, _ = stock.build()
        wrong = 0
        for name, action in GROUPS:
            slot = want_slots[name]
            quick = None if slot is None else QUICK_USE + slot
            for state in (DOWN, HOLD, UP, None):
                events = [] if state is None else [(action, state)]
                mask, kept = patched.build(events, [action] if state is None else [])
                use = None if name == "use_next_medkit" and state != DOWN else quick
                want, stock_kept = stock.build([] if use is None or state is None else [(use, state)],
                                               [use] if use and state is None else [])
                ok = kept and stock_kept and mask == want and (quick is not None or mask == nothing)
                wrong += not ok
                if not ok:
                    print(f"  FAIL  {what}: {name} state {state}: {mask:#x}, the original's quick key {want:#x}")
        report(not wrong, f"{what}: " + ", ".join(f"{name} {'slot %d' % (want_slots[name] + 1) if want_slots[name] is not None else 'nothing'}"
                                                 for name, _ in GROUPS) + ", as the original's quick key")
    # Readiness changes between the down and the up of the very same press.
    medkit = dict(GROUPS)["use_next_medkit"]
    patched.kit({13: (67, MEDKIT_VTABLE, {}), 14: (390, MEDKIT_VTABLE, {})}, [])
    first, _ = patched.build([(medkit, DOWN)])
    patched.kit({13: (67, MEDKIT_VTABLE, {ACTIVE: ("B", 1)}), 14: (390, MEDKIT_VTABLE, {})}, [])
    later = [patched.build([(medkit, state)])[0] for state in (HOLD, UP, DOWN)]
    report(first == 1 << 14 and later == [nothing, nothing, 1 << 15],
           "one press uses just the first medkit, the next press selects the ready type")
    # two keys at once
    stock.kit(*KITS[0][1:])
    patched.kit(*KITS[0][1:])
    mask, kept = patched.build([(ONYX, DOWN), (BANDAGES, DOWN)])
    want, _ = stock.build([(QUICK_USE + 4, DOWN), (QUICK_USE, DOWN)])
    report(kept and mask == want == (1 << 18 | 1 << 14), f"Onyx and bandages at once: {mask:#x}, the original's "
                                                          f"quick keys 5 and 1 {want:#x}")
    # H held (patch 78's chord): the key's masks are the quick key's, tick by tick, in two games
    with_key, with_quick = Game(built), Game(built)
    for run in (with_key, with_quick):
        run.kit(*KITS[0][1:])
    ticks = [((DOWN,), DOWN), ((HOLD,), HOLD), ((HOLD,), None), ((UP,), UP), ((), None), ((DOWN,), None), ((UP,), None),
             ((), DOWN), ((DOWN,), HOLD), ((UP,), UP)]
    masks = []
    for states, carry in ticks:
        a, ka = with_key.build([(ONYX, s) for s in states], carry=carry)
        b, kb = with_quick.build([(QUICK_USE + 4, s) for s in states], carry=carry)
        masks.append((a, b, ka and kb))
    report(all(a == b and k for a, b, k in masks) and any(a & 1 << 29 for a, _, _ in masks),
           "H with use_onyx is H with quick key 5, tick by tick (the chord's marker bit 29 among them): "
           + ", ".join(f"{a:#x}" for a, _, _ in masks))

    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
