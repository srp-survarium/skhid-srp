#!/usr/bin/env python3
"""Run patch 229, srp's own player modifiers (rust/patches/src/srp_modifiers.rs, vostok/srp_modifiers.rs;
../docs/notes/srp-modifiers.md), through a kit's life in the default build beside the original exe.

    python check_srp_modifiers_026g.py <original survarium.exe> [--patched <built exe>]

Requires Python `unicorn`. A made-up player (check_movement_bonuses_026g.py's: two kits of 68 floats and
node lists, its speed tables) and items made from configs at the constructors' entries (armor::armor
0x33EAA0, booster::booster 0x33F690: patch 229's reads), destroyed at their destructors' entries
(0x33EFE0, 0x33F850), linked by the game's own add_modifiers (0x33F3A0, 0x33F990), and every place the
game empties a kit's lists run whole: base_player::initialize (a spawn and a
respawn), base_player::deserialize (a world load: a rollback) and base_player::reset_kit (all three
whole_life_026g.py's), profile_kit_record's constructor (0x2F7BB0) and player_profile::copy_kit (0x284EA0). After
each step, in both exes:

- the game's own lists give the original's sums (getter 0x2D5AE0 on list 4, an armour's native node);
- the build's kit value is what the items linked into the current kit since its lists were last emptied
  carry (read where patch 228 reads it: a crouch state's speed in base_player::movement_speed, 1 + the
  crouch-walk speed), the original's speed without it: a respawn and a world load count each item once,
  a kit change counts the new kit's, a destroyed item nothing, an item without srp modifiers nothing;
  and what the kit's whole armour set adds: its block's modifier 37 as srp packs a set's lines
  (srp-modifier-kinds SetLines; 0 for a kit with a piece of its set off or in no set, a value that is
  no packing adds nothing, another kit's set is not this kit's). The original ignores modifier 37.

Then the head pain, on this machine's CPU (calls_026g.py, over check_player_hit_026g.py's rows): bodies with a face and a
brain are hit, in kits whose modifier 37 is the wrapped helmet's line, another set's, two lines, none or no packing. The
built exe must leave of each row what the original leaves of the same row with every share of the face's and the brain's
into pain written as max(0, share + share x the line) beforehand, bit for bit: so every other share, part and kit is the
original's too.

The replay covers the sites the patch hooks. Before it, a census of the original exe (objdump's
disassembly of .text, the image's dwords) lists every place that links a node into a kit's lists, empties
them, or reaches the armour's and the booster's add_modifiers, and holds it to CENSUS: each is hooked or
classified with why it does not matter. A site a new exe or patch adds, or one gone, fails the check.
"""
import random
import re
import struct
import subprocess
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP

import calls_026g as calls
import check_movement_bonuses_026g as movement
import check_player_hit_026g as player_hit
import native_run_026g as native
import patch_026g as base
import whole_life_026g as whole_life
from check_movement_bonuses_026g import (CROUCH, DATA, END, INVENTORY, MOVEMENT, MOVEMENT_SPEED, PLAYER, PROFILE,
                                         STUBS, Run, bits, config_bytes, expected)

BOOSTER_MADE = (0x33F690, 0x33F696)
ARMOUR_UNMADE, BOOSTER_UNMADE = (0x33EFE0, 0x33EFE5), (0x33F850, 0x33F855)
BOOSTER_ADD = 0x33F990
SPAWN, LOAD, RESET = "a spawn", "a world load", "a reset"
KIT_RECORD, COPY_KIT = 0x2F7BB0, 0x284EA0
CROUCHING = (movement.FORWARD, 1, 1, False, 6)                 # direction, posture, mode, aimed; the state
ITEMS = DATA + 0x50000                                         # 1000h an item, its nodes at +900h, config +C00h
# A kit change is another player object (the constructor 0x2D6A20 alone writes +115h), on the same
# profile: the second kit's player, its inventory, its holder and the holder's getter of it.
PLAYER_2, INVENTORY_2, HOLDER_2, GET_PLAYER_2 = DATA + 0x60000, DATA + 0x80000, DATA + 0x81000, STUBS + 0x40


HOOKED, OTHER = "hooked", "other"
CENSUS = {
    # every `inc dword [..+204h]` (a profile's kit list) or `[..+110h]` (a container's list): a link
    "link": {
        0x2D5A96: (OTHER, "modifier_list link helper 0x2D5A90 itself: its callers are the census's \"helper\""),
        0x2DAE98: (OTHER, "base_player::initialize links the player's own node (+2F4h): no item"),
        0x2DB980: (OTHER, "base_player::deserialize links the player's own node again: no item"),
        0x300C4C: (OTHER, "victory_item_core::initialize: the battery's node, not armour or a booster"),
        0x311B0D: (OTHER, "artefact_spring_core::add_passive_modifiers: a Spring's nodes"),
        0x311B71: (OTHER, "artefact_spring_core::add_passive_modifiers: a Spring's nodes"),
        0x311BFD: (OTHER, "artefact_spring_core::add_active_modifiers: a Spring's nodes"),
        0x311C61: (OTHER, "artefact_spring_core::add_active_modifiers: a Spring's nodes"),
        0x311CC3: (OTHER, "artefact_spring_core::add_active_modifiers: patch 54's nodes"),
        0x329479: (OTHER, "player_stamina::deserialize: the stamina's own nodes"),
        0x32950C: (OTHER, "player_stamina::deserialize: the stamina's own nodes"),
        0x3295CA: (OTHER, "player_stamina::reset: the stamina's own nodes"),
        0x32964B: (OTHER, "player_stamina::reset: the stamina's own nodes"),
        0x32AD06: (OTHER, "body_part::apply_threshold_affects: a body part's threshold node"),
        0x32B19C: (OTHER, "body_part_parameters::deserialize: a body part's threshold node"),
        0x33F3E7: (HOOKED, "armor::add_modifiers: armor.linked 0x33F3A0, all of it (patch 492)"),
        0x33F9D7: (HOOKED, "booster::add_modifiers: srp.booster_linked 0x33F9A4 before its loop"),
        0x525FC8: (OTHER, "Scaleform's MovieImpl code: no kit stride, not a modifier list"),
        0x571AE6: (OTHER, "STLport stream code: no kit stride, not a modifier list"),
    },
    # every call or jump to the link helper 0x2D5A90
    "helper": {
        0x2E2C9C: (OTHER, "weapon_core::initialize: the weapon's own node (+610h)"),
        0x2E37E4: (OTHER, "weapon_core::deserialize: the weapon's own node"),
        0x30177D: (OTHER, "victory_item_core::deserialize: the battery's node"),
        0x33D892: (OTHER, "medkit::tick: a medicine's node while active"),
        0x33DDC1: (OTHER, "medkit::deserialize: a medicine's node while active"),
    },
    # every loop writing 68 empty list headers (count 44h, stride 14h, the sorted byte 1)
    "empty": {
        0x284ED6: (HOOKED, "player_profile::copy_kit: srp.kit_copied 0x284EF4 after it"),
        0x2DACF6: (HOOKED, "base_player::initialize: player_life.birth, all of it (patch 519)"),
        0x2DB779: (HOOKED, "base_player::deserialize: player_state.load, all of it (patch 520)"),
        0x2DBF0D: (HOOKED, "base_player::reset_kit: player_life.reset, all of it (patch 519)"),
    },
    # every use of the list constructor 0x2D59A0
    "list constructor": {
        0x2F7BC6: (HOOKED, "profile_kit_record's constructor: srp.kit_made 0x2F7BE1 after its lists"),
    },
    # every code reference to the two add_modifiers and their thunks
    "add_modifiers": {
        0x33F373: (HOOKED, "armour slot +38h 0x33F370 calls armor::add_modifiers"),
        0x33F397: (HOOKED, "armour slot +6Ch 0x33F380 calls armor::add_modifiers after deserialize"),
        0x33F963: (HOOKED, "booster slot +38h 0x33F960 calls booster::add_modifiers"),
        0x33F987: (HOOKED, "booster slot +6Ch 0x33F970 calls booster::add_modifiers after deserialize"),
    },
    # every dword of the image naming one of them: the two vtables' slots
    "add_modifiers data": {
        0xA1C944 + 0x38: (HOOKED, "armor's vtable slot +38h: 0x33F370"),
        0xA1C944 + 0x6C: (HOOKED, "armor's vtable slot +6Ch: 0x33F380"),
        0xA1CA34 + 0x38: (HOOKED, "booster's vtable slot +38h: 0x33F960"),
        0xA1CA34 + 0x6C: (HOOKED, "booster's vtable slot +6Ch: 0x33F970"),
    },
    # every call through an item's slot +38h, +3Ch, +40h or +6Ch in the inventory's and its items' code
    "item slots": {
        0x2FD1B6: (HOOKED, "setup_from_profile calls every slot's +38h: armour and booster link (their hooks)"),
        0x2FDEDB: (OTHER, "resupply_from_profile calls +40h: armour's and booster's 0x2FFCE0 refills a stack's count"),
        0x2FE336: (OTHER, "reset_items calls +3Ch: armour's and booster's a bare ret (0x1AF330)"),
        0x2FE7CE: (HOOKED, "inventory::deserialize calls every slot's +6Ch: armour and booster link (their hooks)"),
    },
}
ADD_MODIFIERS = (0x33F3A0, 0x33F990, 0x33F370, 0x33F380, 0x33F960, 0x33F970)
INVENTORY_CODE = (0x2FC4B0, 0x300100)                         # inventory:: and inventory_item:: functions


def census(original, path):
    """Every site of the census in the original exe, by kind."""
    listing = subprocess.run(["objdump", "-d", "-M", "intel", "--no-show-raw-insn", "-j", ".text", path],
                             capture_output=True, text=True, check=True).stdout
    code = [(int(m.group(1), 16), m.group(2).strip())
            for m in re.finditer(r"^\s+([0-9a-f]+):\s+(.*)$", listing, re.M)]
    found = {kind: set() for kind in CENSUS}
    names = "|".join(f"{va:#x}" for va in ADD_MODIFIERS)
    for i, (va, text) in enumerate(code):
        window = [t for _, t in code[i + 1:i + 12]]
        if re.fullmatch(r"inc\s+DWORD PTR \[[^\]]*\+0x(204|110)\]", text):
            found["link"].add(va)
        if re.fullmatch(r"(call|jmp)\s+0x2d5a90", text):
            found["helper"].add(va)
        if re.fullmatch(r"mov\s+e[a-d]x,0x44", text) and any(re.fullmatch(r"add\s+e[a-z]{2},0x14", t) for t in window) \
                and any(re.fullmatch(r"mov\s+BYTE PTR \[e[a-z]{2}\+0x8\],(0x1|dl)", t) for t in window):
            found["empty"].add(va)
        if "0x2d59a0" in text:
            found["list constructor"].add(va)
        if re.search(rf"(?:{names})\b", text):
            found["add_modifiers"].add(va)
        if INVENTORY_CODE[0] <= va < INVENTORY_CODE[1]:
            slot = re.fullmatch(r"mov\s+(e[a-z]{2}),DWORD PTR \[e[a-z]{2}\+0x(38|3c|40|6c)\]", text)
            if slot and any(re.fullmatch(rf"call\s+{slot.group(1)}", t) for t in window[:4]) \
                    or re.fullmatch(r"call\s+DWORD PTR \[e[a-z]{2}\+0x(38|3c|40|6c)\]", text):
                found["item slots"].add(va)
    for _, rva, vsize, raw, rsize, _ in base.Headers(original).sections(original):
        for offset in range(0, min(rsize, vsize or rsize) - 3, 4):
            if struct.unpack_from("<I", original, raw + offset)[0] in ADD_MODIFIERS:
                found["add_modifiers data"].add(base.IMAGE_BASE + rva + offset)
    return found


def kit_block(kit):
    return PROFILE + 0xF4 + kit * 0x704


# srp's packing of a whole set's srp lines into modifier 37 (srp-modifier-kinds' test pins the same):
# a line is its kind's place + 1 (crouch speed 1, quiet steps 6) above its steps of half a percent.
SET_CROUCH_5 = float(1 << 8 | 10)                                    # crouch speed +5 %
SET_CROUCH_5_QUIET_10 = float((1 << 8 | 10) | (6 << 8 | 20) << 12)   # and quiet steps +10 %


class Life(Run):
    def __init__(self, data, patched):
        super().__init__(data, (), {})
        for index in range(68):
            self.emu.mem_write(kit_block(1) + 0x120 + index * 0x14, b"\1")
        for kit in (0, 1):                                        # nothing is in its slots
            self.emu.mem_write(PROFILE + 0x98 + kit * 0x704, struct.pack("<HH", 0xFFFF, 0) * 23)
        self.emu.mem_write(PLAYER_2, bytes(self.emu.mem_read(PLAYER, 0x700)))
        self.emu.mem_write(PLAYER_2 + 0x115, b"\1")
        self.emu.mem_write(GET_PLAYER_2, b"\xb8" + struct.pack("<I", PLAYER_2) + b"\xc3")
        self.word(INVENTORY_2 + 0x174, PLAYER_2 + 0x108)
        self.word(PLAYER_2 + 0x108, HOLDER_2 + 0x10)
        self.word(HOLDER_2 + 0x10 + 0xC, GET_PLAYER_2)
        self.kind, self.now = {}, 1000
        self.player, self.inventory = PLAYER, INVENTORY
        for player, inventory in ((PLAYER, INVENTORY), (PLAYER_2, INVENTORY_2)):
            self.word(player + 0x10C, inventory)
            self.word(inventory + 0x170, 23)                      # nothing is in use
        self.lives = {player: whole_life.Life(self.emu, player, movement.SP, patched) for player in (PLAYER, PLAYER_2)}

    def item(self, n, kind, parameters, nodes=()):
        """Item n made from a config of `parameters`, held by the player's inventory, with its native nodes."""
        at = ITEMS + n * 0x1000
        self.emu.mem_write(at, bytes(0x1000))
        self.word(at + 0x250, INVENTORY)
        for i, (index, value) in enumerate(nodes):
            self.emu.mem_write(at + 0x900 + 0x10 * i, struct.pack("<IIIf", 0, 0, index, value))
        nodes_at, count_at = (0x838, 0x83C) if kind == "armour" else (0x268, 0x26C)
        self.word(at + nodes_at, at + 0x900)
        self.word(at + count_at, len(nodes))
        if kind == "armour":
            self.made(at, parameters, at + 0xC00)
        else:
            self.emu.mem_write(at + 0xC00, config_bytes({"parameters": parameters}, at + 0xC00))
            self.call(BOOSTER_MADE[0], (), {UC_X86_REG_EDI: at, UC_X86_REG_EAX: at + 0xC00}, BOOSTER_MADE[1])
        self.kind[n] = kind
        return at

    def unmade(self, n):
        span = ARMOUR_UNMADE if self.kind[n] == "armour" else BOOSTER_UNMADE
        self.call(span[0], (), {UC_X86_REG_ECX: ITEMS + n * 0x1000}, span[1])

    def linked(self, n):
        """The current player's inventory holds item n; the game's add_modifiers links it."""
        add = movement.ADD_MODIFIERS if self.kind[n] == "armour" else BOOSTER_ADD
        self.word(ITEMS + n * 0x1000 + 0x250, self.inventory)
        self.call(add, (), {UC_X86_REG_EDI: ITEMS + n * 0x1000})

    def emptied(self, by):
        life, self.now = self.lives[self.player], self.now + 1000
        if by == SPAWN:
            life.is_born(self.now)
        elif by == LOAD:
            life.loaded(life.saved().holding(0xFF), self.now)            # with nothing in the hands
        else:
            life.begins_again()

    def kit(self, kit):
        """The player object of `kit` (0 the first, 1 the second) plays."""
        self.player, self.inventory = (PLAYER, INVENTORY) if kit == 0 else (PLAYER_2, INVENTORY_2)

    def record_made(self, kit):
        self.call(KIT_RECORD, (), {UC_X86_REG_ECX: PROFILE + 0x58 + kit * 0x704})

    def record_copied(self, kit, source):
        self.call(COPY_KIT, (PROFILE + 0x58 + source * 0x704,), {UC_X86_REG_EAX: PROFILE + 0x58 + kit * 0x704})

    def native(self, kit):
        """The game's own sum of list 4 in `kit`: the getter's 1 x max(0, 1 + S4)."""
        return self.call(movement.GETTER, (bits(1.0), bits(1.0)), {UC_X86_REG_EAX: kit_block(kit), UC_X86_REG_ESI: MOVEMENT})

    def set_block(self, kit, packed):
        """What srp put in `kit`'s modifier 37 for the kit's whole set (0: no whole set)."""
        self.emu.mem_write(kit_block(kit) + 37 * 4, struct.pack("<f", packed))

    def crouching(self):
        direction, posture, mode, aimed, _ = CROUCHING
        return self.call(MOVEMENT_SPEED, (self.player, posture, mode, int(aimed)), {UC_X86_REG_EAX: direction}, END)


class Model:
    """What the kits' items carry: every item's srp crouch speed and native movement node, and the kit
    whose lists the game linked it into since they were last emptied."""

    def __init__(self):
        self.items, self.kit, self.current = {}, {}, 0
        self.set = {0: 0.0, 1: 0.0}

    def made(self, n, crouch, movement_node):
        self.items[n] = (crouch, movement_node)
        self.kit.pop(n, None)

    def linked(self, n):
        self.kit[n] = self.current

    def emptied(self, kit):
        self.kit = {n: k for n, k in self.kit.items() if k != kit}

    def unmade(self, n):
        self.items.pop(n)
        self.kit.pop(n, None)

    def sums(self, kit):
        linked = [self.items[n] for n, k in self.kit.items() if k == kit and n in self.items]
        return sum(c for c, _ in linked), sum(m for _, m in linked)


def check_grenade_times(life, patched):
    """From the parent expression entry to the clip argument."""
    parent, weapon = DATA + 0x70000, DATA + 0x71000
    pull, hold, throw = DATA + 0x73000, DATA + 0x74000, DATA + 0x75000
    life.word(weapon + 8, PLAYER)
    for i, (state, methods) in enumerate(((pull, 0xA052C4), (hold, 0xA05340), (throw, 0xA053BC))):
        life.word(parent + 0x130 + 4*i, state)
        life.word(state, methods)
        life.word(state + 0x120, weapon)
        life.word(state + 0x130, state + 0x140)
        life.word(state + 0x138, parent)
        for variant in (0, 1):
            life.word(state + 0x140 + 8*variant, 0x100 + 2*i + variant)

    for percent in (0, 2, 4, 6, 8, 10):
        life.item(5, "armour", {"srp_grenade_throw_time_modifier": -percent/100})
        life.linked(5)
        for state in (pull, hold, throw):
            life.word(parent + 0x150, state)
            for variant in (0, 1):
                life.call(0x33A6A0, (0, 0, variant, 0, 0), {UC_X86_REG_ECX: parent}, 0x310396)
                sp = life.emu.reg_read(UC_X86_REG_ESP)
                clip, _, scale = struct.unpack("<IIf", life.emu.mem_read(sp + 4, 12))
                assert clip == state + 0x140 + 8*variant
                duration = 1/scale
                expected = 1 - percent/100 if patched and state != hold else 1
                assert abs(duration - expected) < 1e-6, (patched, percent, state, variant, duration)
        life.unmade(5)
    print("  ok  grenade pull, held idle and release in both clip variants, baseline and all five glove ranks"
          + (" (patched)" if patched else " (original)"))


#: a whole set's line in a kit's modifier 37: its kind's place + 1 above its steps of half a percent (srp-modifier-kinds)
KIND_OF = {"crouch speed": 1, "quiet steps": 6, "green medkits": 11, "head pain": 12}
KINDS_KNOWN, LINE_BITS, STEPS_PER_UNIT = 12, 12, 200.0
#: the parts a death asks for, and those of a head and of elsewhere that pass a share of their hits on
ASKED_FOR, OF_A_HEAD, ELSEWHERE = ("infection", "pain", "body", "head"), ("face", "brain"), ("front", "left_hip")
HEAD_ROWS, HEAD_SEED = 4000, 229


def single(value):
    return struct.unpack("<f", struct.pack("<f", value))[0]


def line(kind, percent):
    return KIND_OF[kind] << 8 | round(percent * 2) & 0xFF


def head_pain_of(packed):
    """What a kit's modifier 37 adds to the head pain: its lines of that kind, 0 for what is no packing of one or two lines."""
    bits = int(packed)
    if bits != packed or bits >> 2 * LINE_BITS:
        return 0.0
    lines = [bits & (1 << LINE_BITS) - 1, bits >> LINE_BITS]
    if any(one and not 1 <= one >> 8 <= KINDS_KNOWN for one in lines) or lines[1] and not lines[0]:
        return 0.0
    steps = [(one & 0xFF) - (one & 0x80) * 2 for one in lines if one >> 8 == KIND_OF["head pain"]]
    return single(sum(single(step / STEPS_PER_UNIT) for step in steps))


def lightened(share, change):
    """The share of a hit on the face or the brain that pain takes, with the kit's head pain: max(0, share + share x change)."""
    return max(single(share + single(share * change)), 0.0) if change else share


def head_parts(rng):
    """In any order, but pain after the face and the brain: a part has shares only for those after it."""
    names = [*(name for name in ASKED_FOR if name != "pain"), *OF_A_HEAD, *rng.sample(ELSEWHERE, rng.choice((0, 1)))]
    names = rng.sample(names, len(names))
    names.insert(rng.randrange(max(map(names.index, OF_A_HEAD)) + 1, len(names) + 1), "pain")
    return names


def head_row(rng):
    """Hits on a body with a face and a brain, in a kit of some set: the row, and the same with every share of the two into
    pain as the kit's head pain leaves it; where in the row's dumps those shares are; whether any was changed."""
    wrap, green = float(line("head pain", -15)), float(line("green medkits", 0.5))
    packed = rng.choice((wrap, wrap, wrap, 0.0, green, wrap + 0.5, float(line("head pain", -15) << LINE_BITS | line("quiet steps", 10)),
                         float(line("crouch speed", 5) | line("head pain", 25) << LINE_BITS), float(line("head pain", -63.5)),
                         float(line("head pain", -15) << LINE_BITS), float(13 << 8 | 236)))
    program, target = player_hit.hits(rng, head_parts, {37: packed})
    change, changed = head_pain_of(packed), []
    for at, source, to in target.routes:
        if rng.random() < 0.7:                                       # the game's own shares, and none
            program.fill(at, struct.pack("<f", rng.choice((1.5, 1.5, 1.0, 0.9, 0.0))))
    plain = program.frame()
    for at, source, to in target.routes:
        share, = struct.unpack_from("<f", program.things, at - calls.FRAME - calls.THINGS)
        if source in OF_A_HEAD and to == "pain" and share > 0 and lightened(share, change) != share:
            program.fill(at, struct.pack("<f", lightened(share, change)))
            changed.append(at)
    dumped, = (at for at, _, of, _ in program.compared if of == "body")
    return program, plain, program.frame(), [dumped + at - target.start for at in changed]


def check_head_pain(original, built):
    """A hit on the face or on the brain passes a share on to pain (hit_type_parameters::apply_damage 0x33FA80, which the
    hit on a part calls for every part it has shares for). In a kit whose whole set has a line of head pain that share is
    max(0, share + share x line), and nothing else of a hit is another: so the built exe must leave of each row of hits,
    bit for bit, what the original leaves of the same row with those shares written so beforehand. Rows as
    check_player_hit_026g.py makes them, natively in both exes."""
    check = player_hit.CHECK
    original, built = check.exes(original, built)
    rng = random.Random(f"head pain {HEAD_SEED}")
    rows = [head_row(rng) for _ in range(HEAD_ROWS)]
    made = calls.assembled(calls.code(check.setup, check.extra))
    memory = made.ljust(calls.ROOM + calls.ROOM_SIZE + check.room - calls.DATA, b"\0")
    run = lambda exe, frames: native.Runner().run(exe, native.Job(calls.DATA, (), calls.DATA, memory, calls.FRAME, frames))
    as_it_is = run(original, [plain for _, plain, _, _ in rows])
    as_the_set_has_it = run(original, [given for _, _, given, _ in rows])
    ours = run(built, [plain for _, plain, _, _ in rows])
    seen = {"rows": len(rows), "rows with a share the set lightens": 0, "of them, rows where that is another hit": 0}
    failed = []
    for n, ((program, _, _, places), (plain, _), (expected, left), (got, kept)) in enumerate(zip(rows, as_it_is, as_the_set_has_it, ours)):
        expected = bytearray(expected)
        for at in places:                                            # the shares themselves: the config is the row's own
            expected[at:at + 4] = plain[at:at + 4]
        seen["rows with a share the set lightens"] += bool(places)
        told = check.difference(program, plain, bytes(expected))
        seen["of them, rows where that is another hit"] += bool(told)
        found = check.difference(program, bytes(expected), got)
        if not native.keeps(left, 0) or not native.keeps(kept, 0):
            found = "the registers", 0, 0, 0
        if told and not check.difference(program, plain, got):
            found = "the whole row", 0, 0, 0                         # as the original without the set
        if found:
            what, at, was, now = found
            failed.append(f"  FAIL head pain, row {n}: {what} +{at:X}h is {now:#x} ({calls.as_float(now):.8g}), "
                          f"with the share as the set has it {was:#x} ({calls.as_float(was):.8g})")
    print("  " + ", ".join(f"{count} {what}" for what, count in seen.items()))
    print("\n".join(failed[:20]))
    if failed or seen["of them, rows where that is another hit"] < HEAD_ROWS // 50:
        raise SystemExit(f"patch 229: the head pain differs in {len(failed)} rows")
    print("  ok  a hit on the face or the brain passes max(0, share + share x the set's head pain) on to pain, bit for bit; "
          "every other share, part and kit as the original's")


def main():
    original = open(sys.argv[1], "rb").read()
    if sys.argv[2:3] == ["--patched"]:
        built = open(sys.argv[3], "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, build, model = Life(original, False), Life(bytes(built), True), Model()
    failed = 0
    check_grenade_times(stock, False)
    check_grenade_times(build, True)
    check_head_pain(original, bytes(built))

    for kind, sites in census(original, sys.argv[1]).items():
        listed = set(CENSUS[kind])
        ok = sites == listed
        failed += not ok
        hooked = sum(1 for how, _ in CENSUS[kind].values() if how == HOOKED)
        print(f"  {'ok' if ok else 'FAIL'}  census, {kind}: {len(sites)} sites, {hooked} hooked, the rest classified"
              + ("" if ok else f"\n      not listed {sorted(map(hex, sites - listed))}, gone {sorted(map(hex, listed - sites))}"))

    def both(f):
        f(stock)
        f(build)

    def check(step):
        nonlocal failed
        crouch, node = model.sums(model.current)
        natives = (stock.native(model.current), build.native(model.current))
        want_native = max(0.0, 1.0 + node)
        _, _, _, aimed, state = CROUCHING
        with_set = crouch + model.set[model.current]
        want = (expected(state, aimed, {MOVEMENT: node}, False), expected(state, aimed, {MOVEMENT: node, CROUCH: with_set}, True))
        speeds = (stock.crouching(), build.crouching())
        ok = all(abs(n - want_native) < 1e-5 for n in natives) and all(abs(s - w) < 1e-5 for s, w in zip(speeds, want))
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {step}: kit {model.current}, crouch +{crouch:.2f} items +{model.set[model.current]:.2f} set, list 4 {want_native:.2f}"
              + ("" if ok else f"\n      natives {natives}, speeds {speeds}, want {want}"))

    def made(n, kind, crouch, node=0.0, mark=0.0):
        parameters = {CROUCH: crouch} if crouch else {}
        if mark:
            parameters["srp_artefact_wear_modifier"] = mark
        nodes = ((MOVEMENT, node),) if node else ()
        both(lambda life: life.item(n, kind, parameters, nodes))
        model.made(n, crouch, node)

    def linked(*items):
        for n in items:
            both(lambda life: life.linked(n))
            model.linked(n)

    def emptied(place):
        both(lambda life: life.emptied(place))
        model.emptied(model.current)

    def switch(kit):
        both(lambda life: life.kit(kit))
        model.current = kit

    def whole_set(kit, packed, crouch):
        both(lambda life: life.set_block(kit, packed))
        model.set[kit] = crouch

    made(1, "armour", 0.12, node=0.05)                        # trousers: crouch +12 %, a movement node
    made(2, "booster", 0.04, mark=1.0)                        # a booster with two srp modifiers
    made(3, "armour", 0.06)                                   # other trousers, for kit 1
    made(4, "armour", 0.0, node=0.03)                         # a piece without srp modifiers
    check("made, nothing linked")
    emptied(SPAWN); linked(1, 2, 4)
    check("the spawn links the kit's items")
    emptied(SPAWN); linked(1, 2, 4)
    check("a respawn counts each item once")
    emptied(SPAWN); linked(1, 4)
    check("a respawn without the booster")
    emptied(LOAD); linked(1, 2, 4)
    check("a world load (a rollback) counts each item once")
    emptied(LOAD); linked(2, 4)
    check("a world load to a moment without the trousers")
    emptied(RESET)
    check("reset_kit empties the kit")
    emptied(SPAWN); linked(1, 2, 4)
    switch(1); emptied(SPAWN); linked(3)
    check("a kit change (the kit's own player object) counts the new kit's items, the old kit's links kept")
    switch(0)
    check("back on kit 0's player before its spawn: its lists as they were")
    emptied(SPAWN); linked(1, 2)
    check("kit 0 spawned again")
    both(lambda life: life.unmade(2)); model.unmade(2)
    check("a destroyed booster counts nowhere")
    made(2, "booster", 0.0)
    linked(2)
    check("a new item at its address, without srp modifiers")
    both(lambda life: life.record_made(0)); model.emptied(0)
    check("a kit record made over kit 0")
    linked(1)
    check("linked into the new record")
    both(lambda life: life.record_copied(0, 1)); model.emptied(0)
    check("kit 1 copied over kit 0")
    both(lambda life: life.unmade(1)); model.unmade(1)
    made(1, "armour", 0.08)
    emptied(LOAD); linked(1, 4)
    check("a world load after the trousers were made again")
    whole_set(0, SET_CROUCH_5, 0.05)
    check("a whole set: its crouch line (modifier 37) beside the trousers'")
    whole_set(0, SET_CROUCH_5_QUIET_10, 0.05)
    check("a whole set of two lines: the crouch line only")
    emptied(SPAWN); linked(1, 4)
    check("a respawn in the whole set: the items once, the set once")
    whole_set(0, 0.0, 0.0)
    check("a piece of the set off (srp sends 0): the items alone")
    whole_set(0, 266.5, 0.0)
    check("a modifier 37 that is no packing adds nothing")
    whole_set(0, 0.0, 0.0); whole_set(1, SET_CROUCH_5, 0.05)
    check("kit 1's whole set is not kit 0's")
    switch(1); emptied(SPAWN); linked(3)
    check("kit 1 in its whole set: its trousers and its set")
    if failed:
        raise SystemExit(f"patch 229: {failed} failed")
    print("patch 229: a kit's srp modifiers are what the items linked into its lists carry, through spawns, respawns, "
          "world loads, resets, kit changes, records made and copied and items destroyed, with the kit's whole set's lines; "
          "the game's own lists as the original's")


if __name__ == "__main__":
    main()
