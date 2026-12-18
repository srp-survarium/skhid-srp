#!/usr/bin/env python3
"""Patch 109 (the artefact tree, docs/notes/artefact-skills.md) in Unicorn on the built exe.

Resistance: body_part_parameters::hit_by_type's armour slice (0x32A083 .. 0x32A0B0, the
game's own clamp and multiply) for every hit type, Resistance 0..5 and refused payloads, on
two kits. Onyx II: the landing (0x2D8220) with and without the skill, an Onyx active, passive,
none, or another artefact active. Larkspur II: the real detoured action entry (0x313300) of a
Larkspur, a press, a repeated press and a key-up, and another kind's activation. Spring II: the
game's Spring loader and its passive and active links and unlinks (0x311AD0, 0x311BC0, 0x311DA0,
0x311D10) through patch 54, the reload modifier (13) by the game's getter, one and two Springs,
the skill taken away between two links. Resonance and Cascade, one aura over a constructed match
(its world core and roster; the engine world's game, its game world and match for the getters):
the shared Springs through the game's getters (0x2D5AE0, the weighted 0x2D5BC0) on every Spring
list and one other, beside the recipient's own Springs linked by the game; the shared Onyx through
hit_by_type's protectors' path (0x32A020 .. 0x32A058), each compared with the game's own Onyx
protect (0x312BF0) run on that Onyx; the shared Lifebone at body_part::regenerate's join
(0x32A53F, with patch 94's handler after it) compared with the Lifebone's own regeneration
callback (0x312590) on its record, and the whole regenerate (0x32A4B0) healing to full; the
team, life, roster, reach (9 m passives, 6 m actives), state and cap (4 of a kind, own first)
rules, a lobby (no match) and a kit that is not the player's current one. The cap of 4 copies of
a kind with own copies (check_own_cap): five own Springs through the getters, five own Onyx
through the game's protect, five own Lifebones through its regeneration callback act as four;
three own with Resonance's shared make four. The same cap for actives (check_active_cap): patch
54's press (the real action 0x313300, each kind's own enable_active) of five ready Springs, Onyx
or Lifebones fires four (getters and Onyx times exactly four's), the fifth ready; Cascade's
recipient takes up to 4 with its own first; a carrier shares only its copies that count. A
constructed player, not a played match. The Pilgrim container's restoration (check_restore): an
armour piece made from a config at armor::armor's entry and linked by the game's add_modifiers gives
the kit srp's restore modifier; the player's tick (battery.carrier_tick to tick_animations, EDI now,
EBP the tick's ms) brings each worn copy in its passive back at the kit's share of full power per
second of game time, a use at a time, whatever the ticks' lengths, never an active copy's, a dead
holder's or a kit's without it; the getters follow the restored power, at the Artifact-master's rate
too.
Usage: python check_artefact_skills_026g.py ORIGINAL_EXE
"""
import struct
import sys
from unicorn.x86_const import *  # noqa: F403
import hooks_026g
import patch_026g as base
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from check_artefacts_026g import PLAYER, STACK, STOP, HOLDER_VT, DM, ENABLE_ACTIVE, KITS, SPRING, ONYX, Game, \
    PASSIVE_LINK, PASSIVE_UNLINK, ACTIVE_LINK, ACTIVE_UNLINK, GETTER, ONYX_HIT, config_bytes
from check_medical_skills_026g import MedicalGame, bits, close

ARMOUR_AT = 0x32A083   # after `movss xmm0,[eax+8]` (the part's armour for the type), the hook
ARMOUR_END = 0x32A0B0  # after `movss [ebx],xmm1` (the damage written back)
RANKS = 40             # artefact_power: the packed ranks


def f32(value):
    return struct.unpack('<f', struct.pack('<f', value))[0]


def hit(g, kind, armour, piercing, damage, pool):
    cell = g.block(16)
    g.word(cell, bits(damage))
    g.emu.reg_write(UC_X86_REG_ESP, STACK - 0x200)
    for reg, value in [(UC_X86_REG_XMM0, armour), (UC_X86_REG_XMM1, piercing), (UC_X86_REG_XMM3, damage)]:
        g.emu.reg_write(reg, bits(value))
    for reg, value in [(UC_X86_REG_EDI, kind), (UC_X86_REG_EBP, pool), (UC_X86_REG_EBX, cell)]:
        g.emu.reg_write(reg, value)
    g.emu.emu_start(ARMOUR_AT, ARMOUR_END, count=200_000)
    assert g.emu.reg_read(UC_X86_REG_EIP) == ARMOUR_END
    return struct.unpack('<f', g.emu.mem_read(cell, 4))[0]


def check_resistance(data, kit):
    outcomes = []
    for payload, rank in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (5 + 8 + 256, 5), (4096 + 5, 5),
                          (6, 0), (7, 0), (2.5, 0), (-1, 0), (1048576, 0), (1048576 + 5, 0),
                          (524288 + 262144 + 5, 5), (262144 + 5, 5),
                          (131072 + 5, 5), (65536 + 5, 5), (32768 + 5, 5), (16384 + 5, 5), (8192 + 5, 5), (512 + 1, 1),
                          (7 * 512 + 1, 0), (8 + 7 * 512 + 5, 0), (8 + 6 * 512 + 5, 5)]:
        g = MedicalGame(data)
        g.emu.mem_write(PLAYER + 0x115, bytes([kit]))
        g.ranks(payload, RANKS)
        for name in ['body', 'head', 'left_leg']:
            pool = g.pools[PLAYER][name]
            for kind in range(8):
                for armour, piercing in [(0, 0), (0.3, 0), (0.3, 0.1), (0.95, 0), (1.0, 0), (0.1, 0.5)]:
                    have = hit(g, kind, armour, piercing, 100.0, pool)
                    a = f32(f32(armour + 0.05 * rank) if kind >= 4 and rank else armour)
                    want = 100.0 * (1 - min(max(f32(a - piercing), 0), 1))
                    close(have, want)
                    outcomes.append((payload, name, kind, armour, piercing, round(have, 4)))
    print(f'Resistance kit {kit}: anomalous hits (4..7) A + 0.05 a rank 0..5 before piercing and the clamp, '
          'other types and refused payloads (6, 7, 2.5, -1, 1048576, a draw of 7) unchanged, a draw without Keeper, Artifact Sight (bit 12), the late mark (bit 13), Courier, Coil II, Sense, Gifts, Sponge II and Rattle II (bits 14–19) accepted: PASS')
    return outcomes


LANDING = 0x2D8220      # base_player::on_physical_controller_landing (thiscall: the speed), ret 4
LANDING_BODY = 0x2D8226 # its second instruction: reached only when the landing goes on
ONYX_ACTIVE = 0x3128C0  # Onyx's enable_active (vtable +80h)
LIFEBONE_ACTIVE = 0x312250
ACTION = 0x313300       # artefact_base::action, patch 54's detoured entry (thiscall: pressed, time)
ONYX_II, LARKSPUR_II = 64, 128


def inventory(g):
    """The player's inventory: its six artefact containers (+168h the first, +16Ch the count) are
    slots 13..18 of its 23, the holder (+174h) the player's inventory_holder (+108h)."""
    at = g.block(0x200)
    g.word(PLAYER + 0x10C, at)
    g.word(PLAYER + 0x108, HOLDER_VT)
    g.word(at + 0x174, PLAYER + 0x108)
    g.word(at + 0x168, at + 0x10C + 13 * 4)
    g.emu.mem_write(at + 0x16C, bytes([6]))
    return at


# An artefact's kind is its vtable (vostok::artefact::kind): the image's own, by the kind's
# enable_active (its +80h), and the one every Rattle has (patch 59's, in the arena).
KIND_VTABLES = {0x3118D0: 0xA05F44, 0x312250: 0xA05FE4, 0x3128C0: 0xA06084}
RATTLE_VT = base.arena().symbols["rt_vtable"] + 4
SPONGE_VT = base.arena().symbols["sponge_artefact_vtable"] + 4
COIL_VT = base.arena().symbols["coil_vtable"] + 4


def kind_vtable(g, enable_active):
    """The vtable of the kind `enable_active` is of; for any other function a made-up vtable with
    it at +80h: an artefact of no kind."""
    if enable_active in KIND_VTABLES:
        return KIND_VTABLES[enable_active]
    vt = g.block(0x100)
    g.word(vt + 0x80, enable_active)
    return vt


def artefact(g, inv, slot, enable_active, state):
    vt = kind_vtable(g, enable_active)
    item = g.block(0x500)
    for off, value in [(0, vt), (0x250, inv), (0x24C, 1), (0x280, state), (0x48C, 3000)]:
        g.word(item + off, value)
    g.word(inv + 0x10C + slot * 4, item)
    return item


def lands(g):
    """The player's landing (0x2D8220): whether the game's landing, its fall damage, goes on."""
    # Harmless and fatal speeds the landing compares with: 100 m/s, a landing at 1 m/s
    # does nothing in the game either, so only the hook decides whether it goes on.
    g.word(PLAYER + 0x30C, bits(100.0))
    g.word(PLAYER + 0x310, bits(100.0))
    reached = []
    hook = g.emu.hook_add(UC_HOOK_CODE, lambda *a: reached.append(1), begin=LANDING_BODY, end=LANDING_BODY)
    esp = STACK - 0x300
    g.word(esp, STOP)
    g.word(esp + 4, bits(1.0))
    g.emu.reg_write(UC_X86_REG_ESP, esp)
    g.emu.reg_write(UC_X86_REG_ECX, PLAYER)
    g.emu.emu_start(LANDING, STOP, count=500_000)
    g.emu.hook_del(hook)
    assert g.emu.reg_read(UC_X86_REG_EIP) == STOP
    assert g.emu.reg_read(UC_X86_REG_ESP) == esp + 8, "ret 4 either way"
    return bool(reached)


def check_onyx(data, kit):
    outcomes = []
    for payload in [0, ONYX_II, ONYX_II + 5 + 32 + 128, LARKSPUR_II, ONYX_II + 0.5]:
        for carried in [[], [(ONYX_ACTIVE, 3)], [(ONYX_ACTIVE, 4)], [(ENABLE_ACTIVE, 4)],
                        [(ENABLE_ACTIVE, 4), (ONYX_ACTIVE, 3), (ONYX_ACTIVE, 4)]]:
            g = MedicalGame(data)
            g.emu.mem_write(PLAYER + 0x115, bytes([kit]))
            g.ranks(payload, RANKS)
            inv = inventory(g)
            for slot, (kind, state) in enumerate(carried, 13):
                artefact(g, inv, slot, kind, state)
            protected = payload in (ONYX_II, ONYX_II + 5 + 32 + 128) and (ONYX_ACTIVE, 4) in carried
            assert lands(g) != protected, (payload, carried)
            outcomes.append((payload, len(carried), protected))
    print(f"Onyx II kit {kit}: the landing skipped only with the skill and an active Onyx (passive Onyx, "
          "another kind active, no skill, a refused payload: the game's landing): PASS")
    return outcomes


def check_larkspur(data, kit):
    outcomes = []
    for payload, kind in [(0, LIFEBONE_ACTIVE), (LARKSPUR_II, LIFEBONE_ACTIVE), (LARKSPUR_II + 5, LIFEBONE_ACTIVE),
                          (LARKSPUR_II, ENABLE_ACTIVE), (LARKSPUR_II + 0.5, LIFEBONE_ACTIVE)]:
        g = MedicalGame(data)
        g.emu.mem_write(PLAYER + 0x115, bytes([kit]))
        g.ranks(payload, RANKS)
        g.word(DM, g.read(PLAYER + 0x2E0))
        inv = inventory(g)
        item = artefact(g, inv, 13, kind, 3)
        stamina = PLAYER + 0x6C0
        g.word(stamina, bits(100.0))
        g.word(stamina + 0x6C, bits(10.0))
        g.call(ACTION, (1, 1234), ecx=item)
        assert g.read(item + 0x280) == 4, "activated"
        filled = payload in (LARKSPUR_II, LARKSPUR_II + 5) and kind == LIFEBONE_ACTIVE
        close(g.float(stamina + 0x6C), 100.0 if filled else 10.0)
        # Active now: a repeated press and a key-up do not fill it again.
        g.word(stamina + 0x6C, bits(10.0))
        for pressed in [1, 0]:
            g.call(ACTION, (pressed, 2234), ecx=item)
            close(g.float(stamina + 0x6C), 10.0)
        outcomes.append((payload, kind, filled))
    # A worn copy (2 uses spent: it fires at 0.8 ** 2) adds its power's share of the whole bar, capped.
    for start, expected in [(10.0, 10.0 + 64.0), (50.0, 100.0)]:
        g = MedicalGame(data)
        g.emu.mem_write(PLAYER + 0x115, bytes([kit]))
        g.ranks(LARKSPUR_II, RANKS)
        g.word(DM, g.read(PLAYER + 0x2E0))
        item = artefact(g, inventory(g), 13, LIFEBONE_ACTIVE, 3)
        g.emu.mem_write(item + 0x286, bytes([2, 0]))
        stamina = PLAYER + 0x6C0
        g.word(stamina, bits(100.0))
        g.word(stamina + 0x6C, bits(start))
        g.call(ACTION, (1, 1234), ecx=item)
        close(g.float(stamina + 0x6C), expected)
    print(f"Larkspur II kit {kit}: a Larkspur's activation fills the stamina with the skill only; "
          "a repeated press, a key-up, another kind and a refused payload do nothing: PASS")
    return outcomes


SPRING_II = 32
RELOAD = 13


def check_spring(data):
    outcomes = []
    for payload, skill in [(0, False), (SPRING_II, True), (SPRING_II + 5 + 8, True), (SPRING_II + 0.5, False)]:
        g = Game(data)
        # The holder as the game's base_player embeds it (+108h), its getter the made-up one.
        g.word(PLAYER + 0x108, HOLDER_VT)
        g.word(g.inventory() + 0x174, PLAYER + 0x108)
        g.word(KITS + 0xF4 + RANKS * 4, bits(payload))
        k = 1 if skill else 0
        a, b = g.spring(SPRING), g.spring(SPRING)
        close(g.modifier(RELOAD, 1.0), 1.0)
        g.call(PASSIVE_LINK, eax=a)
        close(g.modifier(RELOAD, 1.0), 1 + 0.05 * k)
        g.call(ACTIVE_LINK, eax=a)
        close(g.modifier(RELOAD, 1.0), 1 + 0.15 * k)
        g.call(PASSIVE_LINK, eax=b)
        g.call(ACTIVE_LINK, eax=b)
        close(g.modifier(RELOAD, 1.0), 1 + 0.30 * k)
        g.call(ACTIVE_UNLINK, (b,))
        close(g.modifier(RELOAD, 1.0), 1 + 0.20 * k)
        g.call(ACTIVE_UNLINK, (a,))
        close(g.modifier(RELOAD, 1.0), 1 + 0.10 * k)
        g.call(PASSIVE_UNLINK, (b,))
        g.call(PASSIVE_UNLINK, (a,))
        close(g.modifier(RELOAD, 1.0), 1.0)
        assert g.count(RELOAD) == 0, "every reload node out"
        # Linked again (a world load, a transfer) after the skill is gone: the values follow.
        g.word(KITS + 0xF4 + RANKS * 4, bits(0))
        g.call(PASSIVE_LINK, eax=a)
        g.call(ACTIVE_LINK, eax=a)
        close(g.modifier(RELOAD, 1.0), 1.0)
        g.call(ACTIVE_UNLINK, (a,))
        g.call(PASSIVE_UNLINK, (a,))
        assert g.count(RELOAD) == 0
        outcomes.append((payload, skill))
    print("Spring II: each Spring's reload speed +5% passive, +15% while active (two Springs +10%/+30%), "
          "linked and unlinked with the game's own, values from the holder's skill at each link; "
          "no skill or a refused payload: none: PASS")
    return outcomes


RESONANCE, CASCADE = 16, 256
COIL_II = 32768             # modifier 40 bit 15 (535)
ENGINE_WORLD = 0x1F1D310    # the engine world's global: +2D0h its game, +18h its game world, +4D4Ch its match
WEIGHTED = 0x2D5BC0         # apply_modifiers (the kit's modifiers, &{begin, end} of {index, weight}, B), ret 0Ch
SPRING_ACTIVE, LIFEBONE_ACTIVE_, ONYX_ACTIVE_ = 0x3118D0, 0x312250, 0x3128C0
SPRING_LISTS = [4, 49, 3, 19, 42, 13]
# A Spring's nodes as the release's loader and patch 54 make them: {index: value} of its passive
# and active (artefacts.tsv); Spring II's reload (13) +0.05 / +0.10, 0 without the skill.
SPRING_PASSIVE = {4: 0.05, 49: -0.05}
SPRING_ACTIVE_NODES = {4: 0.1, 3: 5.0, 19: -5.0, 49: -0.1, 42: -1.0}


class Match:
    """A match around the medical fixture's player (place 0, team 0, at the origin): the engine
    world's chain (its game, the game's world, the world's match) to its world core, the getters'
    way to their kit's player; players at places with their own inventories and holders,
    artefacts in their containers."""

    def __init__(self, data, in_match=True):
        self.g = g = MedicalGame(data)
        if in_match:
            engine, game = g.block(0x300), g.block(0x5400)
            g.word(ENGINE_WORLD, engine)
            g.word(engine + 0x2D0, game)
            g.word(game + 0x18 + 0x4D4C, g.core - 0x1F8)
        self.inventories = {}
        self.inventory(PLAYER)
        self.ids = 0

    def inventory(self, player):
        """The player's inventory: six containers (slots 13..18), its holder the player's own
        (+108h, a vtable whose +0Ch gives the player, as base_player's inventory_holder)."""
        g = self.g
        if player in self.inventories:
            return self.inventories[player]
        if player == PLAYER:
            g.word(PLAYER + 0x108, HOLDER_VT)
        else:
            stub, vt = g.block(8), g.block(0x10)
            g.emu.mem_write(stub, b'\xB8' + struct.pack('<I', player) + b'\xC3')
            g.word(vt + 0xC, stub)
            g.word(player + 0x108, vt)
        at = g.block(0x200)
        g.word(player + 0x10C, at)
        g.word(at + 0x174, player + 0x108)
        g.word(at + 0x168, at + 0x10C + 13 * 4)
        g.emu.mem_write(at + 0x16C, bytes([6]))
        self.inventories[player] = at
        return at

    def player(self, place, team, position, skills=0, alive=True):
        g = self.g
        at = g.player(place, team, position)
        g.word(g.read(at + 0x6B8) + 0xF4 + RANKS * 4, bits(skills))
        # srp writes Cascade's (542) Medic bit 20 of modifier 43 too.
        g.word(g.read(at + 0x6B8) + 0xF4 + 43 * 4, bits((1 << 20) if skills & CASCADE else 0))
        g.emu.mem_write(at + 0x33C, bytes([int(alive)]))
        self.inventory(at)
        return at

    def register(self, item):
        """The copy registered in the world, as the map's anomalies' are: its world (+248h) and
        its registry id (+27Eh), each copy its own."""
        g = self.g
        g.word(item + 0x248, g.core)
        g.emu.mem_write(item + 0x27E, bytes([self.ids]))
        self.ids += 1

    def activate(self, item, time=1234):
        """The copy's activation (artefact_base::action's hook 0x313333, Medic's path): the
        teammates Cascade reaches now keep its active to its end."""
        # A press (the native action through this site) leaves 0x313339's block translated without
        # the stop at it: dropped, so the step ends there.
        self.g.emu.ctl_remove_cache(0x313333, 0x313348)
        self.g.step(0x313333, 6, esi=item, edi=time)

    def artefact(self, player, enable_active, state, size=0x1000, activate=True, vtable=None):
        """An artefact of the kind `enable_active` (or of `vtable`) in the player's next container;
        one in state 4 activated there (`activate`) as the game's are."""
        g = self.g
        inv = self.inventory(player)
        slot = next(s for s in range(13, 19) if g.read(inv + 0x10C + s * 4) == 0)
        vt = vtable or kind_vtable(g, enable_active)
        item = g.block(size)
        for off, value in [(0, vt), (0x250, inv), (0x24C, 1), (0x280, state)]:
            g.word(item + off, value)
        g.word(inv + 0x10C + slot * 4, item)
        self.register(item)
        if state == 4 and activate:
            self.activate(item)
        return item

    def spring(self, player, state, link=True, activate=True):
        """A Spring by the game's loader in the player's container; its passive linked (and its
        active in state 4, activated: `artefact`) by the game, as a carried one is."""
        g = self.g
        item = g.spring(SPRING)
        inv = self.inventory(player)
        slot = next(s for s in range(13, 19) if g.read(inv + 0x10C + s * 4) == 0)
        vt = KIND_VTABLES[SPRING_ACTIVE]
        for off, value in [(0, vt), (0x250, inv), (0x24C, 1), (0x280, state)]:
            g.word(item + off, value)
        g.word(inv + 0x10C + slot * 4, item)
        self.register(item)
        if link:
            g.call(PASSIVE_LINK, eax=item)
            if state == 4:
                g.call(ACTIVE_LINK, eax=item)
        if state == 4 and activate:
            self.activate(item)
        return item

    def getter(self, index, container=KITS + 0xF4):
        g = self.g
        g.call(GETTER, (bits(1.0), bits(1.0)), eax=container, esi=index)
        return struct.unpack('<f', (g.emu.reg_read(UC_X86_REG_XMM0) & 0xffffffff).to_bytes(4, 'little'))[0]

    def weighted(self, pairs, container=KITS + 0xF4):
        g = self.g
        vec, table = g.block(8), g.block(8 * len(pairs))
        for i, (index, weight) in enumerate(pairs):
            g.word(table + 8 * i, index)
            g.word(table + 8 * i + 4, bits(weight))
        g.word(vec, table)
        g.word(vec + 4, table + 8 * len(pairs))
        g.call(WEIGHTED, (container, vec, bits(1.0)))
        return struct.unpack('<f', (g.emu.reg_read(UC_X86_REG_XMM0) & 0xffffffff).to_bytes(4, 'little'))[0]


def spring_sum(index, passives, actives):
    """The nodes of list `index` of `passives` passive and `actives` active Springs (no Spring II)."""
    return SPRING_PASSIVE.get(index, 0.0) * passives + SPRING_ACTIVE_NODES.get(index, 0.0) * actives


def check_resonance_springs(data):
    outcomes = []
    # (what, the recipient's own Springs' states, carriers (place, team, position, skills, alive,
    # their Springs' states), the recipient alive, in a match, what it shares: (passives,
    # actives), Spring II's (passives, actives) of those).
    near = (3.0, 0.0, 0.0)
    cases = [
        ('one passive, Resonance at 3 m', [], [(1, 0, near, RESONANCE, True, [3])], True, True, (1, 0)),
        ('the reach: 9 m passives, 6 m actives, team, life', [],
         [(1, 0, near, RESONANCE, True, [3]), (2, 0, (0.0, 4.0, 0.0), CASCADE, True, [4]),
          (3, 1, (1.0, 0.0, 0.0), RESONANCE + CASCADE, True, [4]), (4, 0, (9.5, 0.0, 0.0), RESONANCE + CASCADE, True, [4]),
          (5, 0, (1.0, 0.0, 0.0), RESONANCE + CASCADE, False, [4]), (6, 0, (0.0, 0.0, 6.5), RESONANCE + CASCADE, True, [4]),
          (7, 0, (0.0, 8.99, 0.0), RESONANCE, True, [3, 4]), (8, 0, (0.0, 0.0, -5.99), CASCADE, True, [3])],
         True, True, (4, 1)),
        ('no skill, nothing', [], [(1, 0, near, 0, True, [3, 4])], True, True, (0, 0)),
        ('a cooling or collected Spring', [], [(1, 0, near, RESONANCE + CASCADE, True, [1, 5])], True, True, (0, 0)),
        ('two own and three near: two shared', [3, 3], [(1, 0, near, RESONANCE, True, [3, 3, 3])], True, True, (2, 0)),
        ('three own, two near active: one', [3, 3, 4], [(1, 0, near, RESONANCE + CASCADE, True, [4, 4])], True, True, (1, 1)),
        ('four own: none', [3, 3, 3, 3], [(1, 0, near, RESONANCE + CASCADE, True, [4])], True, True, (0, 0)),
        ('two carriers, place order', [], [(1, 0, near, RESONANCE, True, [3, 3, 3]), (2, 0, near, RESONANCE, True, [3, 3])],
         True, True, (4, 0)),
        ('a dead recipient', [], [(1, 0, near, RESONANCE + CASCADE, True, [4])], False, True, (0, 0)),
        ('the lobby: no match', [], [(1, 0, near, RESONANCE + CASCADE, True, [4])], True, False, (0, 0)),
    ]
    for what, own, carriers, alive, in_match, (passives, actives) in cases:
        m = Match(data, in_match)
        g = m.g
        g.emu.mem_write(PLAYER + 0x33C, bytes([int(alive)]))
        for state in own:
            m.spring(PLAYER, state)
        for place, team, position, skills, living, states in carriers:
            at = m.player(place, team, position, skills, living)
            for state in states:
                m.spring(at, state)
        own_p = len(own)
        own_a = sum(1 for s in own if s == 4)
        for index in SPRING_LISTS + [20, 2]:
            have = m.getter(index)
            want = max(0.0, 1 + spring_sum(index, own_p, own_a) + spring_sum(index, passives, actives))
            close(have, want)
            outcomes.append((what, index, round(have, 4)))
        # The weighted getter (movement_speed's {4, 1}, {20, 1}).
        close(m.weighted([(4, 1.0), (20, 1.0)]), max(0.0, 1 + spring_sum(4, own_p + passives, own_a + actives)))
        # Another kit of the same profile is no current kit of a player: nothing shared.
        close(m.getter(4, KITS + 0xF4 + 2 * 0x704), 1.0)
    # Spring II's reload nodes: the carrier's skill, linked by the game, shared as the others.
    m = Match(data)
    at = m.player(1, 0, near, RESONANCE + CASCADE + SPRING_II)
    m.spring(at, 4)
    close(m.getter(13), 1 + 0.05 + 0.10)
    m = Match(data)
    at = m.player(1, 0, near, RESONANCE + CASCADE)
    m.spring(at, 4)
    close(m.getter(13), 1.0)
    print("Resonance and Cascade, Spring: the game's getters (one index, the weighted sum) add a teammate's "
          "Springs' passive nodes within 9 m with Resonance and active nodes within 6 m with Cascade on every "
          "Spring list (Spring II's reload too), none for an enemy, a dead or distant carrier, a cooling or "
          "collected Spring, a dead recipient, the lobby or another kit; at most 4 of a kind with the own ones "
          "(two own and three near: two shared): PASS")
    return outcomes


TICK_SITE = 0x2DAAD3        # base_player::tick after the held object's tick (battery.carrier_tick), EBX the player
TICK_ANIMATIONS = 0x2DAADB  # its `call tick_animations` (0x2D8EE0): select_animations runs there only with +33Eh


QUERY = 0xE5B60             # query_resources (cdecl), which Forest Protection's glow (patch 111) calls at its first tick
LOADED, LOADED_END = 0x27C116, 0x27C11B   # world_load.loaded: a world loaded (EDI the network client), its 5 bytes


def world_loaded(m):
    """The game loads a world: the world_load.loaded site run (a network client with no
    connection; this receipt must preserve the deserialized movement sample)."""
    g = m.g
    client = 0x30000000                          # zeroed: no connection, no options holder (+1F1C48h)
    if not getattr(m, 'client_mapped', False):
        g.emu.mem_map(client, 0x200000, UC_PROT_ALL)
        m.client_mapped = True
    g.emu.reg_write(UC_X86_REG_ESP, STACK - 0x100)
    g.emu.reg_write(UC_X86_REG_EDI, client)
    g.emu.emu_start(LOADED, LOADED_END, count=200_000)
    assert g.emu.reg_read(UC_X86_REG_EIP) == LOADED_END


def tick(m, player, time, elapsed=None):
    """The player's tick at the site, its time (+324h) `time` ms, up to its tick_animations call;
    whether the animations are to be selected again (+33Eh) then, cleared for the next. The other
    hooks of the site run too (the battery's; the glow's, its resource query answered nothing).
    With `elapsed`, the tick's own registers: EDI its time, EBP its ms (else EDI 0)."""
    g = m.g
    if not getattr(m, 'query_stubbed', False):
        def no_query(emu, address, size, _):
            esp = emu.reg_read(UC_X86_REG_ESP)
            emu.reg_write(UC_X86_REG_EIP, g.read(esp))
            emu.reg_write(UC_X86_REG_ESP, esp + 4)
        g.emu.hook_add(UC_HOOK_CODE, no_query, begin=QUERY, end=QUERY)
        m.query_stubbed = True
    g.word(player + 0x324, time)
    g.emu.mem_write(player + 0x33E, b'\0')
    g.emu.reg_write(UC_X86_REG_ESP, STACK - 0x100)
    g.emu.reg_write(UC_X86_REG_EBX, player)
    g.emu.reg_write(UC_X86_REG_EDI, 0 if elapsed is None else time)
    if elapsed is not None:
        g.emu.reg_write(UC_X86_REG_EBP, elapsed)
    g.emu.emu_start(TICK_SITE, TICK_ANIMATIONS, count=2_000_000)
    assert g.emu.reg_read(UC_X86_REG_EIP) == TICK_ANIMATIONS
    return g.emu.mem_read(player + 0x33E, 1)[0] == 1


def check_resonance_movement(data):
    """B runs with one input (+33Eh is set by nothing else); A, a teammate with Resonance and a
    passive Spring, comes into reach, leaves, comes back and dies. movement_speed's sum (the
    weighted getter, {4, 1} {20, 1}) is what select_animations would take."""
    m = Match(data)
    g = m.g
    far, near = (20.0, 0.0, 0.0), (3.0, 0.0, 0.0)
    a = m.player(1, 0, far, RESONANCE)
    m.spring(a, 3)
    speed = lambda: m.weighted([(4, 1.0), (20, 1.0)])
    at = lambda position: g.emu.mem_write(a + 0x43C, struct.pack('<fff', *position))
    steps = []
    def step(time, want, speed_want):
        steps.append((time, tick(m, PLAYER, time)))
        assert steps[-1][1] == want, (time, steps)
        close(speed(), speed_want)
    base, shared = 1.0, 1.0 + SPRING_PASSIVE[4]
    step(1000, False, base)            # out of reach: nothing shared, nothing to select
    step(1050, False, base)
    at(near)
    # One client predicts the carrier in reach between saved ticks. Its getter
    # sees the Spring immediately. The frame must leave tick 1050's sample intact.
    step(1083, False, shared)
    step(1100, True, shared)           # A in reach: selected again, the new speed
    step(1150, False, shared)          # no change
    step(1200, False, shared)
    at(far)
    step(1249, False, base)            # a predicted loss must not erase tick 1200's Spring
    step(1250, True, base)             # A left
    at(near)
    step(1300, True, shared)
    g.emu.mem_write(a + 0x33C, b'\0')
    step(1350, True, base)             # A died
    step(1400, False, base)
    # Exercise the player snapshot hooks (native carry, optional sights, Spring).
    # Both worlds see the same carrier on the first tick after restore.
    def recipient(nearby):
        match = Match(data)
        g = match.g
        # GetEnvironmentVariableA returns missing for the sync log. The carry
        # breadcrumb reads QueryPerformanceCounter. Both use their stdcall ABI.
        for slot, stub in [(0x8701B4, "31 c0 c2 0c 00"), (0x870158, "c2 04 00")]:
            address = g.block(8)
            g.emu.mem_write(address, bytes.fromhex(stub))
            g.word(slot, address)
        carrier = match.player(1, 0, near if nearby else far, RESONANCE)
        match.spring(carrier, 3)
        return match, carrier

    def save(match):
        g = match.g
        data = bytearray()
        def write(emu, address, size, user):
            data.extend(emu.mem_read(emu.reg_read(UC_X86_REG_EAX), 1))
            sp = emu.reg_read(UC_X86_REG_ESP)
            emu.reg_write(UC_X86_REG_EIP, g.read(sp))
            emu.reg_write(UC_X86_REG_ESP, sp + 24)
        hook = g.emu.hook_add(UC_HOOK_CODE, write, begin=0x1F3DE0, end=0x1F3DE0)
        try:
            g.emu.reg_write(UC_X86_REG_EBX, PLAYER)
            g.emu.reg_write(UC_X86_REG_EDI, g.block(16))
            g.emu.reg_write(UC_X86_REG_EBP, STACK - 0x80)
            g.emu.reg_write(UC_X86_REG_ESP, STACK - 0x100)
            g.emu.emu_start(0x2DB47E, 0x2DB483, count=500_000)
            assert g.emu.reg_read(UC_X86_REG_EIP) == 0x2DB483
        finally:
            g.emu.hook_del(hook)
        return bytes(data)

    def begin_restore(match):
        # The core's deserialize entry precedes the per-player records for this mask.
        g = match.g
        sp = STACK - 0x100
        g.word(sp + 4, g.core)
        g.emu.reg_write(UC_X86_REG_ESP, sp)
        g.emu.emu_start(0x2D2770, 0x2D2778, count=500_000)
        assert g.emu.reg_read(UC_X86_REG_EIP) == 0x2D2778

    def load(match, snapshot):
        g = match.g
        buf, reader = g.block(len(snapshot)), g.block(12)
        g.emu.mem_write(buf, snapshot)
        g.emu.mem_write(reader, struct.pack('<III', buf, buf, len(snapshot)))
        g.emu.reg_write(UC_X86_REG_EBX, PLAYER)
        g.emu.reg_write(UC_X86_REG_ESI, reader)
        g.emu.reg_write(UC_X86_REG_ESP, STACK - 0x100)
        g.emu.emu_start(0x2DBAB5, 0x2DBABC, count=500_000)
        assert g.emu.reg_read(UC_X86_REG_EIP) == 0x2DBABC
        assert g.read(reader + 4) == buf + len(snapshot)

    for was_near in (False, True):
        for now_near in (False, True):
            original, carrier = recipient(was_near)
            fresh = save(original)
            assert not tick(original, PLAYER, 1050)
            snapshot = save(original)
            assert snapshot == fresh + struct.pack('<fB', SPRING_PASSIVE[4] if was_near else 0.0, 0x53)
            expected = was_near != now_near
            position = struct.pack('<fff', *(near if now_near else far))
            original.g.emu.mem_write(carrier + 0x43C, position)
            assert tick(original, PLAYER, 1100) == expected
            # New client, then existing client with incompatible local history.
            other, _ = recipient(now_near)
            for age in (0, 4, 70):
                for step in range(age):
                    tick(other, PLAYER, 1100 + step * 50)
                begin_restore(other)
                assert save(other) == fresh  # a place omitted by the mask has no old sample
                load(other, snapshot)
                if age == 0:
                    world_loaded(other)  # network load receipt follows player deserialize
                assert save(other) == snapshot
                assert tick(other, PLAYER, 1100) == expected
            # An old world with no sample discards any local value and round trips.
            load(other, snapshot[:-5])
            assert save(other) == snapshot[:-5]
            assert not tick(other, PLAYER, 1100)
            g = other.g
            g.word(PLAYER + 0x328, 1200)  # same object, a new spawn
            assert save(other) == fresh
            assert not tick(other, PLAYER, 1200)
            g.emu.mem_write(PLAYER + 0x115, bytes([1]))  # a different kit at the same place
            assert save(other) == fresh
            assert not tick(other, PLAYER, 1250)
            g.emu.mem_write(PLAYER + 0x115, bytes([0]))
            assert save(other) == fresh
            assert not tick(other, PLAYER, 1300)
            sp = STACK - 0x100
            g.word(sp + 4, PLAYER)
            g.emu.reg_write(UC_X86_REG_ESP, sp)
            g.emu.emu_start(0x2D6990, 0x2D6995, count=500_000)
            assert g.emu.reg_read(UC_X86_REG_EIP) == 0x2D6995
            assert save(other) == fresh  # object constructed again at the same address

    # Compare saved samples with a known zero under both native floating-point modes.
    for mxcsr in (0x1F80, 0x1F80 | 0x8040):  # ordinary, then DAZ and FTZ
        match, _ = recipient(False)
        match.g.emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        empty = save(match)
        for bits, present, changed in ((0x80000000, True, False), (1, True, True), (0x80000001, False, False)):
            snapshot = empty + struct.pack('<IB', bits, 0x53)
            load(match, snapshot)
            assert save(match) == (snapshot if present else empty), (mxcsr, hex(bits))
            assert tick(match, PLAYER, 1100) == changed, (mxcsr, hex(bits))

    # An enemy's Spring and a Spring without the skill: nothing shared, nothing selected.
    m = Match(data)
    e = m.player(1, 1, (3.0, 0.0, 0.0), RESONANCE)
    m.spring(e, 3)
    n = m.player(2, 0, (3.0, 0.0, 0.0), 0)
    m.spring(n, 3)
    assert not tick(m, PLAYER, 1000) and not tick(m, PLAYER, 1050)
    # The lobby (no match): nothing.
    m = Match(data, in_match=False)
    a = m.player(1, 0, (3.0, 0.0, 0.0), RESONANCE)
    m.spring(a, 3)
    assert not tick(m, PLAYER, 1000)
    print("Resonance, Spring movement: at base_player::tick before tick_animations a running player's "
          "animations are selected again (+33Eh) at the tick its shared movement changes (a teammate's "
          "Spring in reach, out of it, its carrier dead), the getter movement_speed reads then giving the "
          "new speed; not while it stays, nor for an enemy's or a skill-less Spring, nor in the lobby; a "
          "re-simulated tick answers as at first; a game that loads the world mid-match (a late joiner, a "
          "resync from another history) sets it on the next ticks as the game that went on: PASS")
    return steps


def onyx(m, player, state, parts=('body', 'head')):
    """An Onyx with the release's numbers (absorb 5 from its enable_active), protecting `parts`."""
    g = m.g
    item = m.artefact(player, ONYX_ACTIVE_, state)
    for at, value in ONYX.items():
        g.emu.mem_write(item + at, struct.pack('<f' if isinstance(value, float) else '<I', value))
    g.word(item + 0xF18, bits(5.0))
    records = g.block(0x1C * len(parts))
    for i, name in enumerate(parts):
        text = g.block(16)
        g.emu.mem_write(text, name.encode() + b'\0')
        g.word(records + 0x1C * i, text)
    g.word(item + 0xC90, records)
    g.word(item + 0xC94, records + 0x1C * len(parts))
    return item


def native_protect(m, stone, state, kind, damage, piercing):
    """The game's own protect (0x312BF0, patch 54's detour first) of an Onyx like `stone` in
    `state`, alone (no inventory): what that Onyx does to a hit for its holder."""
    g = m.g
    ref = g.block(0x1000)
    g.emu.mem_write(ref, bytes(g.emu.mem_read(stone, 0x1000)))
    g.word(ref + 0x250, 0)
    g.word(ref + 0x280, state)
    hit, cells = g.block(0x40), g.block(8)
    g.word(hit + 0x1C, kind)
    g.word(cells, bits(damage))
    g.word(cells + 4, bits(piercing))
    g.call(ONYX_HIT, (hit, cells, cells + 4), ecx=ref)
    return g.float(cells), g.float(cells + 4)


PROTECTORS_AT, PROTECTORS_END = 0x32A020, 0x32A058   # the hook, after the part's protectors' loop


def protected(m, kind, part, damage, piercing):
    """hit_by_type from after apply_hit_modifiers through the part's protectors (none of its
    own here): EBP the recipient's pool, EDI the hit, EBX &damage, ESP+144h &piercing."""
    g = m.g
    pool = g.pools[PLAYER][part]
    g.word(pool + 0xC4, 0)
    hit, cells = g.block(0x40), g.block(8)
    g.word(hit + 0x1C, kind)
    g.word(cells, bits(damage))
    g.word(cells + 4, bits(piercing))
    stack = [0] * 0x60
    stack[0x144 // 4] = cells + 4
    g.step(PROTECTORS_AT, PROTECTORS_END - PROTECTORS_AT, stack=stack, ebp=pool, edi=hit, ebx=cells)
    return g.float(cells), g.float(cells + 4)


def check_resonance_onyx(data):
    outcomes = []
    near, kind = (3.0, 0.0, 0.0), 7
    # (what, own Onyx states, carriers (place, team, position, skills, alive, Onyx states),
    # the hit's type, the part, (shared passives applied, a shared active applied)).
    cases = [
        ('one passive, Resonance at 3 m', [], [(1, 0, near, RESONANCE, True, [3])], kind, 'body', (1, 0)),
        ('three passives near, one own: three', [3], [(1, 0, near, RESONANCE, True, [3, 3]), (2, 0, near, RESONANCE, True, [3, 3])],
         kind, 'body', (3, 0)),
        ('an active by Cascade at 4 m, twice: once', [], [(1, 0, (0.0, 4.0, 0.0), CASCADE, True, [4]), (2, 0, near, CASCADE, True, [4])],
         kind, 'head', (0, 1)),
        ('both skills: passive and active', [], [(1, 0, near, RESONANCE + CASCADE, True, [3, 4])], kind, 'body', (1, 1)),
        ('own active: no shared active', [4], [(1, 0, near, RESONANCE + CASCADE, True, [3, 4])], kind, 'body', (1, 0)),
        ('an active Onyx gives no passive', [], [(1, 0, near, RESONANCE, True, [4])], kind, 'body', (0, 0)),
        ('another hit type', [], [(1, 0, near, RESONANCE + CASCADE, True, [3, 4])], 0, 'body', (0, 0)),
        ('a part it does not protect', [], [(1, 0, near, RESONANCE + CASCADE, True, [3, 4])], kind, 'left_leg', (0, 0)),
        ('enemy, dead, too far', [], [(1, 1, near, RESONANCE + CASCADE, True, [3, 4]), (2, 0, near, RESONANCE + CASCADE, False, [3, 4]),
                                      (3, 0, (9.1, 0, 0), RESONANCE, True, [3]), (4, 0, (6.1, 0, 0), CASCADE, True, [4])],
         kind, 'body', (0, 0)),
        ('four own: none', [3, 3, 3, 3], [(1, 0, near, RESONANCE + CASCADE, True, [3, 4])], kind, 'body', (0, 0)),
    ]
    for what, own, carriers, hit_kind, part, (passives, actives) in cases:
        m = Match(data)
        for state in own:
            onyx(m, PLAYER, state)
        stone = None
        for place, team, position, skills, living, states in carriers:
            at = m.player(place, team, position, skills, living)
            for state in states:
                stone = onyx(m, at, state)
        for damage, piercing in [(100.0, 0.4), (4.0, 0.9), (0.0, 0.0)]:
            have = protected(m, hit_kind, part, damage, piercing)
            want = (damage, piercing)
            for _ in range(passives):
                want = native_protect(m, stone, 3, hit_kind, *want)
            for _ in range(actives):
                want = native_protect(m, stone, 4, hit_kind, *want)
            close(have[0], want[0])
            close(have[1], want[1])
            outcomes.append((what, damage, round(have[0], 4), round(have[1], 4)))
    print("Resonance and Cascade, Onyx: before a part's protectors, each teammate's passive Onyx within 9 m "
          "(Resonance) and one active Onyx within 6 m (Cascade, none while one of the own is active) do what "
          "the game's own protect does with that Onyx; another hit type, an unprotected part, an active Onyx's "
          "passive, an enemy, a dead or distant carrier, four own: nothing: PASS")
    return outcomes


REGENERATE_JOIN = 0x32A53F
LIFEBONE_CALLBACK = 0x312590   # a Lifebone record's regeneration modifier: (frame, record), ret 8


def lifebone(m, player, state, record):
    """A Lifebone whose passive has `record` {name: (rate +, x, delay s +, x, limit +, x)}."""
    g = m.g
    item = m.artefact(player, LIFEBONE_ACTIVE_, state, 0x500)
    first = g.block(0x34 * len(record))
    for i, (name, values) in enumerate(record.items()):
        text = g.block(16)
        g.emu.mem_write(text, name.encode() + b'\0')
        g.word(first + 0x34 * i, text)
        g.emu.mem_write(first + 0x34 * i + 0x1C, struct.pack('<6f', *values))
    g.word(item + 0x354, first)
    g.word(item + 0x358, first + 0x34 * len(record))
    return item


def check_resonance_lifebone(data):
    outcomes = []
    near = (3.0, 0.0, 0.0)
    release = {'body': (0.1, 1.0, 0.0, 1.0, 1.0, 1.0), 'head': (0.1, 1.0, 0.0, 1.0, 1.0, 1.0)}
    odd = {'body': (0.05, 1.5, -2.0, 0.75, 0.25, 0.8)}
    # (what, own Lifebone states, carriers, the record, the part, how many shared)
    cases = [
        ('one, Resonance at 3 m', [], [(1, 0, near, RESONANCE, True, [3])], release, 'body', 1),
        ('active still gives its passive; two', [], [(1, 0, near, RESONANCE, True, [4, 3])], release, 'head', 2),
        ('other numbers, twice', [], [(1, 0, near, RESONANCE, True, [3, 3])], odd, 'body', 2),
        ('three own: one', [3, 3, 3], [(1, 0, near, RESONANCE, True, [3, 3])], release, 'body', 1),
        ('a part without its record', [], [(1, 0, near, RESONANCE, True, [3])], release, 'left_leg', 0),
        ('Cascade shares no passive; enemy, dead, far', [],
         [(1, 0, near, CASCADE, True, [3]), (2, 1, near, RESONANCE, True, [3]), (3, 0, near, RESONANCE, False, [3]),
          (4, 0, (0, 9.1, 0), RESONANCE, True, [3])], release, 'body', 0),
    ]
    for what, own, carriers, record, part, shared in cases:
        m = Match(data)
        g = m.g
        for state in own:
            lifebone(m, PLAYER, state, record)
        for place, team, position, skills, living, states in carriers:
            at = m.player(place, team, position, skills, living)
            for state in states:
                lifebone(m, at, state, record)
        pool = g.pools[PLAYER][part]
        for rate, delay, limit in [(0.03, 8000, 0.5), (0.0, 1000, 0.2)]:
            stack = [0] * 12
            stack[4], stack[5], stack[6], stack[9] = bits(rate), delay, bits(limit), 12345
            g.step(REGENERATE_JOIN, 6, stack=stack, eax=delay, edi=pool)
            have = (g.float(STACK - 0x100 + 0x10), g.emu.reg_read(UC_X86_REG_EAX), g.float(STACK - 0x100 + 0x18))
            assert g.emu.reg_read(UC_X86_REG_EBP) == 12345
            # The game's own Lifebone callback on the same record, as many times.
            frame = g.block(12)
            g.word(frame, bits(rate))
            g.word(frame + 4, delay)
            g.word(frame + 8, bits(limit))
            entry = g.block(0x34)
            if part in record:
                g.emu.mem_write(entry + 0x1C, struct.pack('<6f', *record[part]))
            for _ in range(shared):
                g.call(LIFEBONE_CALLBACK, (frame, entry), ecx=0)
            want = (g.float(frame), g.read(frame + 4), g.float(frame + 8))
            close(have[0], want[0])
            assert have[1] == want[1], (what, have, want)
            close(have[2], want[2])
            outcomes.append((what, rate, have))
    # The whole regenerate: a body at 10 % regenerates to its 50 % alone, to full with one shared
    # Lifebone (its limit +1), never before its delay.
    for share, now, expected in [(False, 5000, 0.1), (False, 200000, 0.5), (True, 5000, 0.1), (True, 200000, 1.0)]:
        m = Match(data)
        g = m.g
        at = m.player(1, 0, near, RESONANCE if share else 0)
        lifebone(m, at, 3, release)
        body = g.pools[PLAYER]['body']
        g.word(body + 0xA0, bits(0.1))
        g.word(body + 0xA4, bits(0.03))
        g.word(body + 0xA8, bits(0.5))
        g.word(body + 0xB0, 0)
        g.call(0x32A4B0, (now, now), edi=body)
        close(g.float(body + 0xA0), expected)
    print("Resonance, Lifebone: at a part's regeneration tick each teammate's Lifebone within 9 m does to its "
          "rate, delay and limit what the game's own Lifebone callback does with its record for the part, "
          "with patch 94's handler after it; the whole regenerate heals to full with one; three own leave one; "
          "a part without a record, Cascade alone, an enemy, a dead or distant carrier: nothing: PASS")
    return outcomes


def check_own_cap(data):
    """At most 4 copies of a kind count for a player, own copies included (the owner, 2026-11-07):
    a fifth own copy (Artifact Container) gives no passive where the game applies it, and three
    own with Resonance's shared still make four."""
    outcomes = []
    near = (3.0, 0.0, 0.0)
    pairs = [(4, 1.0), (20, 1.0)]

    # Spring: the game's getters on the recipient's own Springs, linked by the game in container
    # order (the fifth container's last). (own states, carriers' Springs by Resonance, the
    # passives and actives that count.)
    def springs(own, carried=(), in_match=True):
        m = Match(data, in_match)
        for state in own:
            m.spring(PLAYER, state)
        if carried:
            at = m.player(1, 0, near, RESONANCE)
            for state in carried:
                m.spring(at, state)
        return [m.getter(index) for index in SPRING_LISTS + [20, 2]] + [m.weighted(pairs)]
    four = springs([3, 3, 3, 3])
    assert springs([3, 3, 3, 3, 3]) == four, "five own passive Springs give exactly four's"
    for what, own, carried, in_match, (passives, actives) in [
        ('five own', [3, 3, 3, 3, 3], (), True, (4, 0)),
        ('five own, the fifth active: nothing of it', [3, 3, 3, 3, 4], (), True, (4, 0)),
        ('five own, the first active', [4, 3, 3, 3, 3], (), True, (4, 1)),
        ('five own and a carrier: none shared', [3, 3, 3, 3, 3], [3, 3], True, (4, 0)),
        ('three own and three shared: four', [3, 3, 3], [3, 3, 3], True, (4, 0)),
        ('no match: the game sums them all', [3, 3, 3, 3, 3], (), False, (5, 0)),
    ]:
        have = springs(own, carried, in_match)
        for index, value in zip(SPRING_LISTS + [20, 2], have):
            close(value, max(0.0, 1 + spring_sum(index, passives, actives)))
        close(have[-1], max(0.0, 1 + spring_sum(4, passives, actives)))
        outcomes.append((what, [round(v, 4) for v in have]))
    assert springs([3, 3, 3], [3, 3, 3]) == springs([3, 3, 3], [3]), "three own take one shared"

    # Onyx: each own Onyx's protect (0x312BF0) as the part's protectors call it, in container
    # order, after the shared ones (0x32A020); compared with the game's protect on a copy.
    kind = 7
    for what, own, carried, (passives, active) in [
        ('five own passive', [3, 3, 3, 3, 3], (), (4, False)),
        ('five own, the first active: three passives and its active', [4, 3, 3, 3, 3], (), (3, True)),
        ('four own: all four', [3, 3, 3, 3], (), (4, False)),
        ('three own and two shared: four', [3, 3, 3], [3, 3], (4, False)),
        ('five own and a carrier: four', [3, 3, 3, 3, 3], [3, 3], (4, False)),
    ]:
        m = Match(data)
        g = m.g
        stones = [onyx(m, PLAYER, state) for state in own]
        if carried:
            at = m.player(1, 0, near, RESONANCE)
            for state in carried:
                onyx(m, at, state)
        for damage, piercing in [(100.0, 0.4), (4.0, 0.9)]:
            have = protected(m, kind, 'body', damage, piercing)
            hit, cells = g.block(0x40), g.block(8)
            g.word(hit + 0x1C, kind)
            g.word(cells, bits(have[0]))
            g.word(cells + 4, bits(have[1]))
            for stone in stones:
                g.call(ONYX_HIT, (hit, cells, cells + 4), ecx=stone)
            have = (g.float(cells), g.float(cells + 4))
            want = (damage, piercing)
            if active:
                want = native_protect(m, stones[0], 4, kind, *want)
            for _ in range(passives):
                want = native_protect(m, stones[-1], 3, kind, *want)
            close(have[0], want[0])
            close(have[1], want[1])
            outcomes.append((what, damage, round(have[0], 4)))

    # Lifebone: each own Lifebone's regeneration modifier (0x312590, ECX the Lifebone, as its
    # subscriber's invoker calls it) with its record for the part, then the shared ones at the
    # join (0x32A53F); compared with the game's callback on that record.
    release = {'body': (0.1, 1.0, 0.0, 1.0, 1.0, 1.0)}
    odd = {'body': (0.05, 1.5, -2.0, 0.75, 0.25, 0.8)}
    for what, own, carried, record, counted in [
        ('five own', [3, 3, 3, 3, 3], (), odd, 4),
        ('five own, one active', [3, 4, 3, 3, 3], (), odd, 4),
        ('four own', [3, 3, 3, 3], (), odd, 4),
        ('three own and two shared: four', [3, 3, 3], [3, 3], release, 4),
        ('five own and a carrier: four', [3, 3, 3, 3, 3], [3], release, 4),
    ]:
        m = Match(data)
        g = m.g
        bones = [lifebone(m, PLAYER, state, record) for state in own]
        if carried:
            at = m.player(1, 0, near, RESONANCE)
            for state in carried:
                lifebone(m, at, state, record)
        pool = g.pools[PLAYER]['body']
        rate, delay, limit = 0.03, 8000, 0.5
        frame = g.block(12)
        g.word(frame, bits(rate))
        g.word(frame + 4, delay)
        g.word(frame + 8, bits(limit))
        for bone in bones:
            g.call(LIFEBONE_CALLBACK, (frame, g.read(bone + 0x354)), ecx=bone)
        stack = [0] * 12
        stack[4], stack[5], stack[6], stack[9] = g.read(frame), g.read(frame + 4), g.read(frame + 8), 12345
        g.step(REGENERATE_JOIN, 6, stack=stack, eax=g.read(frame + 4), edi=pool)
        have = (g.float(STACK - 0x100 + 0x10), g.emu.reg_read(UC_X86_REG_EAX), g.float(STACK - 0x100 + 0x18))
        native = g.block(12)
        g.word(native, bits(rate))
        g.word(native + 4, delay)
        g.word(native + 8, bits(limit))
        entry = g.block(0x34)
        g.emu.mem_write(entry + 0x1C, struct.pack('<6f', *record['body']))
        for _ in range(counted):
            g.call(LIFEBONE_CALLBACK, (native, entry), ecx=0)
        want = (g.float(native), g.read(native + 4), g.float(native + 8))
        close(have[0], want[0])
        assert have[1] == want[1], (what, have, want)
        close(have[2], want[2])
        outcomes.append((what, have))
    print("At most 4 copies of a kind count, own copies included: five own Springs give the game's getters "
          "(one index, the weighted sum) exactly four's passive nodes (a fifth active gives its active no more either), five "
          "own Onyx protect a hit as four through the game's protect (the first active as its active), five own "
          "Lifebones regenerate as four through the game's callback; three own with Resonance take one shared "
          "(four in all), five own none; outside a match the getters sum them all: PASS")
    return outcomes


def check_active_cap(data):
    """At most 4 copies of a kind count when activated too (the owner, 2026-11-07): patch 54's
    press (the real detoured action 0x313300, each copy's own enable_active) fires at most the 4
    copies of the kind that count for the holder (the first 4 in their passive or active, in
    container order); a fifth is not fired and stays ready; Cascade's recipient takes shared
    actives up to 4 with its own counting first, and a carrier shares only its copies that count."""
    outcomes = []
    near = (3.0, 0.0, 0.0)

    def stack(m, make, states):
        """Copies in the player's containers made by `make(state)`, one class: the first's vtable."""
        copies = [make(state) for state in states]
        for copy in copies[1:]:
            m.g.word(copy, m.g.read(copies[0]))
        return copies

    def press(m, copies, at, time=4000):
        m.g.call(ACTION, (1, time), ecx=copies[at])
        return [m.g.read(c + 0x280) for c in copies]

    def springs_match(states):
        m = Match(data)
        return m, stack(m, lambda state: m.spring(PLAYER, state), states)

    def onyx_match(states):
        m = Match(data)
        return m, stack(m, lambda state: onyx(m, PLAYER, state), states)

    def lifebone_match(states):
        m = Match(data)
        m.g.word(DM, m.g.read(PLAYER + 0x2E0))
        record = {'body': (0.1, 1.0, 0.0, 1.0, 1.0, 1.0)}

        def make(state):
            bone = lifebone(m, PLAYER, state, record)
            m.g.word(bone + 0x48C, 3000)
            return bone
        return m, stack(m, make, states)

    def sums(m):
        return [m.getter(index) for index in SPRING_LISTS + [20, 2]] + [m.weighted([(4, 1.0), (20, 1.0)])]

    # Spring: five ready, pressed by the first's key and by the fifth's: four fire, the getters
    # give exactly four active Springs' nodes; the fifth stays ready (state 3, no cooldown, no
    # activation time).
    m4, four = springs_match([3] * 4)
    assert press(m4, four, 0) == [4] * 4
    want = sums(m4)
    for index, value in zip(SPRING_LISTS + [20, 2], want):
        close(value, max(0.0, 1 + spring_sum(index, 4 * .8, 4)))
    for at in (0, 4):
        m, five = springs_match([3] * 5)
        assert press(m, five, at) == [4, 4, 4, 4, 3], ('Spring', at)
        assert (m.g.read(five[4] + 0x28C), m.g.read(five[4] + 0x2A0)) == (0, 0), "the fifth stays ready"
        assert sums(m) == want, ('five Springs fire as four', at, sums(m), want)
        outcomes.append(('Spring', at, [round(v, 4) for v in want]))
    # One of the four counting on its cooldown: three fire; the fifth does not fill in.
    m, five = springs_match([3] * 5)
    m.g.word(five[1] + 0x28C, 500)
    assert press(m, five, 0) == [4, 3, 4, 4, 3], "a cooling one of the four: three fire, not the fifth"

    # Onyx: four fired together are each active 3 s + 3 s; five fire as four (6 s, not 7 s), the
    # fifth stays ready with its time untouched.
    m4, four = onyx_match([3] * 4)
    assert press(m4, four, 0) == [4] * 4
    want = [m4.g.read(o + 0xF14) for o in four]
    assert want == [6000] * 4, want
    for at in (0, 4):
        m, five = onyx_match([3] * 5)
        before = m.g.read(five[4] + 0xF14)
        assert press(m, five, at) == [4, 4, 4, 4, 3], ('Onyx', at)
        have = [m.g.read(o + 0xF14) for o in five]
        assert have[:4] == want and have[4] == before, ('five Onyx fire as four', at, have)
        assert (m.g.read(five[4] + 0x28C), m.g.read(five[4] + 0x2A0)) == (0, 0), "the fifth stays ready"
        outcomes.append(('Onyx', at, have))
    m, five = onyx_match([3] * 5)
    m.g.word(five[2] + 0x28C, 500)
    assert press(m, five, 0) == [4, 4, 3, 4, 3], "a cooling Onyx of the four: three fire"
    assert [m.g.read(o + 0xF14) for o in (five[0], five[1], five[3])] == [5000] * 3, "three: 5 s each"

    # Lifebone: five ready, four fire (each its active: the timer, state 4); the fifth stays ready.
    for at in (0, 4):
        m, five = lifebone_match([3] * 5)
        assert press(m, five, at) == [4, 4, 4, 4, 3], ('Lifebone', at)
        assert (m.g.read(five[4] + 0x28C), m.g.read(five[4] + 0x2A0)) == (0, 0), "the fifth stays ready"
        assert all(m.g.read(b + 0x2A0) == 4000 for b in five[:4])
        outcomes.append(('Lifebone', at))

    # Cascade: three own Springs active and a carrier's two active within 6 m: one shared active
    # (four in all, own first); four own active: none shared.
    for own, shared in [(3, 1), (4, 0), (2, 2)]:
        m, mine = springs_match([3] * own)
        assert press(m, mine, 0) == [4] * own
        at = m.player(1, 0, near, CASCADE)
        for state in (4, 4):
            m.spring(at, state)
        have = sums(m)
        for index, value in zip(SPRING_LISTS + [20, 2], have):
            close(value, max(0.0, 1 + spring_sum(index, own * .8, own + shared)))
        outcomes.append(('Cascade', own, shared))

    # A carrier shares only its copies that count for it: five Springs, the fifth active (loaded
    # so), share no active by Cascade; five Onyx, the first active, share three passives (the
    # second to the fourth) by Resonance.
    m = Match(data)
    at = m.player(1, 0, near, CASCADE)
    for state in (3, 3, 3, 3, 4):
        m.spring(at, state)
    for value in sums(m):
        close(value, 1.0)
    m = Match(data)
    at = m.player(1, 0, near, RESONANCE)
    stones = [onyx(m, at, state) for state in (4, 3, 3, 3, 3)]
    for damage, piercing in [(100.0, 0.4), (4.0, 0.9)]:
        have = protected(m, 7, 'body', damage, piercing)
        want = (damage, piercing)
        for _ in range(3):
            want = native_protect(m, stones[1], 3, 7, *want)
        close(have[0], want[0])
        close(have[1], want[1])
        outcomes.append(('carrier', damage, round(have[0], 4)))
    print("At most 4 copies of a kind count when activated: a press of five ready Springs, Onyx or "
          "Lifebones (the first's key or the fifth's) fires the first four, the getters and the Onyx "
          "durations exactly four's (6 s), the fifth not fired and ready; a cooling one of the four leaves "
          "three fired, the fifth not filling in; Cascade: three own active take one shared active, four "
          "none, two two; a carrier shares only its copies that count (its fifth active Spring none, its "
          "five Onyx with the first active three passives): PASS")
    return outcomes


def on_kit(m, at, kit, skills):
    """Makes `at` its place's kit-`kit` object, as a match has it: each kit of a place is a player
    object of its own (kit byte +115h), core_active_player gives the place entry's +0Ch kit's
    (the entry's +0 a stale kit-0 object, dead), and srp writes the skills into every kit (Cascade,
    542, sets Medic's bit 20 of modifier 43 too)."""
    g = m.g
    g.emu.mem_write(at + 0x115, bytes([kit]))
    for k in range(3):
        g.word(g.read(at + 0x6B8) + 0xF4 + k * 0x704 + RANKS * 4, bits(skills))
        g.word(g.read(at + 0x6B8) + 0xF4 + k * 0x704 + 43 * 4, bits((1 << 20) if skills & CASCADE else 0))
    place = g.emu.mem_read(at + 0x114, 1)[0]
    stale = g.block(0xF500)
    g.word(stale + 0x6B8, g.read(at + 0x6B8))
    g.word(g.places + place * 0x30, stale)
    g.word(g.places + place * 0x30 + 4 * kit, at)
    g.emu.mem_write(g.places + place * 0x30 + 0xC, bytes([kit]))


STAGGER = 0x2DBCD0      # base_player's stagger (eax the player; the time, ret 4): patch 54's list-42 factor


def stagger(m, time=10000):
    """The recipient's stagger after two recent hits (0.15 and 0.3 stopping power, at most 0.5): its
    movement node's value (+300h), -0.45 unslowed, 0 while an active Spring's -1 applies (patch 54)."""
    g = m.g
    recent = g.block(24)
    for i, (age, power) in enumerate([(100, 0.15), (200, 0.3)]):
        g.emu.mem_write(recent + 8 * i, struct.pack("<If", time - age, power))
    g.word(PLAYER + 0x2E8, recent)
    g.word(PLAYER + 0x2EC, recent + 16)
    g.emu.mem_write(PLAYER + 0x31C, struct.pack("<ff", 0.5, 0.5))
    g.word(PLAYER + 0x2FC, 4)
    g.call(STAGGER, (time,), eax=PLAYER)
    return g.float(PLAYER + 0x300)


def check_share_matrix(data):
    """Every kind with each skill, a teammate carrying one copy (the owner's rev51 report: only
    Larkspur's active was shared, and only its share made the teammates glow): Resonance shares a
    Spring's, Lifebone's and Onyx's passive, Cascade every part of a Spring's and an Onyx's active
    and the activation of each kind, each through the game's own code, with the carrier and the
    recipient playing kit 1 (kit objects of their own, kit 0's stale in the roster entry):
    - Spring: the getters on each of its lists (passive 4, 49; active 4, 3, 19, 49, 42), and the
      stagger's slow (patch 54's list 42) taken away;
    - Onyx: before the part's protectors, as the game's protect of that Onyx;
    - Lifebone: its passive at the part's regeneration tick;
    - the activation (artefact_base::action's hook 0x313333, Medic's path, every kind since the
      owner's rev51 games): the recipient plays the kind's activation glow (the copy's
      active_resource, the active's length, the timed clock) and a Lifebone's heals it (every body
      part full). On main only a Lifebone's did: a Spring's and an Onyx's played nothing.
    Up to the reach and past it: Resonance 9 m, Cascade 6 m (the owner, 2026-11-07; were 8 m and
    5 m, so 8.5 m and 5.5 m fail before it)."""
    outcomes = []
    container = KITS + 0xF4 + 0x704
    release = {'body': (0.1, 1.0, 0.0, 1.0, 1.0, 1.0)}
    for skill, phase, reach, edge in [(RESONANCE, 3, (7.5, 8.5, 8.99), 9.0), (CASCADE, 4, (4.5, 5.5, 5.99), 6.0)]:
        for distance in reach + (edge + 0.01, 12.0):
            shared = distance <= edge
            # Spring: the getters on each of its lists, and the stagger's slow.
            m = Match(data)
            on_kit(m, PLAYER, 1, 0)
            at = m.player(1, 0, (0.0, distance, 0.0))
            on_kit(m, at, 1, skill)
            m.spring(at, phase)
            nodes = SPRING_PASSIVE if phase == 3 else SPRING_ACTIVE_NODES
            for index, node in nodes.items():
                want = max(0.0, 1 + node) if shared else 1.0
                have = m.getter(index, container)
                close(have, want)
                close(m.weighted([(index, 1.0)], container), want)
                outcomes.append(('Spring', skill, distance, index, round(have, 4)))
            close(stagger(m), 0.0 if shared and phase == 4 else -0.45)
            # Onyx: before the part's protectors, as the game's protect of that Onyx.
            m = Match(data)
            on_kit(m, PLAYER, 1, 0)
            at = m.player(1, 0, (0.0, 0.0, distance))
            on_kit(m, at, 1, skill)
            stone = onyx(m, at, phase)
            have = protected(m, 7, 'body', 100.0, 0.4)
            want = native_protect(m, stone, phase, 7, 100.0, 0.4) if shared else (100.0, 0.4)
            close(have[0], want[0])
            close(have[1], want[1])
            outcomes.append(('Onyx', skill, distance, round(have[0], 4)))
            # Lifebone: its passive at the part's regeneration tick (Resonance's alone).
            m = Match(data)
            g = m.g
            on_kit(m, PLAYER, 1, 0)
            at = m.player(1, 0, (distance, 0.0, 0.0))
            on_kit(m, at, 1, skill)
            lifebone(m, at, phase, release)
            stack = [0] * 12
            stack[4], stack[5], stack[6] = bits(0.03), 8000, bits(0.5)
            g.step(REGENERATE_JOIN, 6, stack=stack, eax=8000, edi=g.pools[PLAYER]['body'])
            have = g.float(STACK - 0x100 + 0x10), g.float(STACK - 0x100 + 0x18)
            want = (0.13, 1.5) if shared and skill == RESONANCE else (0.03, 0.5)
            close(have[0], want[0])
            close(have[1], want[1])
            outcomes.append(('Lifebone', skill, distance, round(have[0], 4)))
            # The activation: the kind's glow on the recipient for the active's length, a Lifebone's heal.
            for kind, enable, left, length in [('Spring', SPRING_ACTIVE, 0x394, 10000), ('Lifebone', LIFEBONE_ACTIVE_, 0x494, 3000),
                                               ('Onyx', ONYX_ACTIVE_, 0xF14, 4000)]:
                m = Match(data)
                g = m.g
                on_kit(m, PLAYER, 1, 0)
                at = m.player(1, 0, (0.0, distance, 0.0))
                on_kit(m, at, 1, skill)
                item = m.artefact(at, enable, 4)
                g.word(item + 0x290, g.effect_resource())
                g.word(item + left, length)
                for pool in g.pools[PLAYER].values():
                    g.word(pool + 0xA0, bits(0.1))
                g.effects.clear()
                g.step(0x313333, 6, esi=item, edi=1234)
                gets = shared and skill == CASCADE
                assert g.effects == ([PLAYER] if gets else []), (kind, skill, distance, g.effects)
                if gets:
                    close(g.float(g.effect_instances[-1] + 0x24), length / 1000)
                healed = gets and kind == 'Lifebone'
                for pool in g.pools[PLAYER].values():      # the limbs too (the owner, 2026-11-14)
                    close(g.float(pool + 0xA0), g.float(pool + 0x9C) if healed else 0.1)
                outcomes.append((kind, 'activation', skill, distance, gets))
    print("Resonance and Cascade, every kind: a teammate on kit 1 (kit objects of their own) gives a "
          "recipient on kit 1 its Spring's passive (Resonance) or whole active (Cascade: every list through "
          "the getters, the stagger's slow away), its Onyx's passive or active before the protectors, its "
          "Lifebone's passive (Resonance) at the regeneration tick, and with Cascade every kind's activation: "
          "the kind's glow for the active's length, a Lifebone's heal; up to 9 m (Resonance) and 6 m (Cascade), "
          "nothing past them: PASS")
    return outcomes


SAVE_AT = 0x313735   # artefact_base::serialize after the cooldown (ESI the copy, EDI the writer), 6 bytes
LOAD_AT = 0x3137EC   # artefact_base::deserialize after the state's fields (EBX the copy, EDI the reader), 5 bytes
WRITE_U8 = 0x1F3DE0  # the game's byte writer (EAX the byte; five arguments, ret 14h)


def save(m, item):
    """The bytes the patches write at artefact_base::serialize's site for `item` (the game's byte
    writer stubbed to record them)."""
    g = m.g
    if not hasattr(m, 'saved'):
        m.saved = bytearray()

        def write(emu, address, size, _):
            esp = emu.reg_read(UC_X86_REG_ESP)
            m.saved.extend(emu.mem_read(emu.reg_read(UC_X86_REG_EAX), 1))
            emu.reg_write(UC_X86_REG_EIP, g.read(esp))
            emu.reg_write(UC_X86_REG_ESP, esp + 4 + 20)
        g.emu.hook_add(UC_HOOK_CODE, write, begin=WRITE_U8, end=WRITE_U8)
    m.saved.clear()
    g.step(SAVE_AT, 6, esi=item, edi=g.block(0x20), ebx=0)
    return bytes(m.saved)


def load(m, item, stream):
    """artefact_base::deserialize's site for `item` over `stream`: how many bytes the patches read."""
    g = m.g
    at, reader = g.block(len(stream) + 4), g.block(12)
    g.emu.mem_write(at, stream)
    for off, value in ((0, at), (4, at), (8, len(stream))):
        g.word(reader + off, value)
    g.step(LOAD_AT, 5, ebx=item, edi=reader, esi=0)
    return g.read(reader + 4) - at


def check_cascade_activation(data):
    """Cascade gives an active copy to the teammates its activation reached (the owner, 2026-11-11:
    "they should get full effect"), to its end: within 6 m at the activation, then wherever the
    carrier (or the recipient) goes; one out of reach then gets none, however near it comes later.
    The places are saved with the active copy (4 bytes after its cooldown, between patch 78's state 6
    bytes and none in another state) and a load gives them back: a late joiner shares as the game
    that saw the activation, and saves the bytes it loaded."""
    near, far = (0.0, 4.0, 0.0), (0.0, 30.0, 0.0)
    for start, end, gets in [(near, far, True), (near, (0.0, 0.0, 0.0), True), ((0.0, 7.0, 0.0), (1.0, 0.0, 0.0), False)]:
        m = Match(data)
        at = m.player(1, 0, start, CASCADE)
        m.spring(at, 4)
        m.g.emu.mem_write(at + 0x43C, struct.pack('<fff', *end))
        close(m.getter(4), 1 + (SPRING_ACTIVE_NODES[4] if gets else 0.0))
    # Onyx alike: activated at 4 m, the hit taken at 30 m.
    m = Match(data)
    at = m.player(1, 0, near, CASCADE)
    stone = onyx(m, at, 4)
    m.g.emu.mem_write(at + 0x43C, struct.pack('<fff', *far))
    have, want = protected(m, 7, 'body', 100.0, 0.4), native_protect(m, stone, 4, 7, 100.0, 0.4)
    close(have[0], want[0])
    close(have[1], want[1])
    # The record: the places reached (the recipient's 0, not place 2 at 30 m, nor an enemy at 1 m).
    m = Match(data)
    at = m.player(1, 0, near, CASCADE)
    m.player(2, 0, far)
    m.player(3, 1, (1.0, 0.0, 0.0))
    spring = m.spring(at, 4)
    record = save(m, spring)
    assert record == struct.pack('<I', 1 << 0), record.hex()
    passive = m.spring(at, 3)
    assert save(m, passive) == b''
    # Without Cascade an activation reaches none.
    m2 = Match(data)
    assert save(m2, m2.spring(m2.player(1, 0, near, 0), 4)) == struct.pack('<I', 0)
    # A late joiner: the same copy active, never activated in its game, the carrier far.
    late = Match(data)
    at = late.player(1, 0, far, CASCADE)
    spring = late.spring(at, 4, activate=False)
    close(late.getter(4), 1.0)
    assert load(late, spring, record + b'\xAA' * 4) == 4
    close(late.getter(4), 1 + SPRING_ACTIVE_NODES[4])
    assert save(late, spring) == record
    # A passive copy reads nothing; a load of none (a rollback before the activation): no share.
    assert load(late, late.spring(at, 3), b'\xAA' * 4) == 0
    assert load(late, spring, struct.pack('<I', 0)) == 4
    close(late.getter(4), 1.0)
    print("Cascade, the activation's: a teammate within 6 m at a Spring's or an Onyx's activation keeps its "
          "active to its end wherever the carrier goes, one out of reach then gets none however near later; "
          "the places saved with the active copy (4 bytes, none for a passive one, none reached without "
          "Cascade) and loaded back by a late joiner, which shares as the game that saw it and saves the same "
          "bytes: PASS")


def check_cascade_seconds(data):
    """Onyx II and Larkspur II go with what their holder's Cascade shares, by the holder's skill (as
    Spring II's reload nodes, check_resonance_springs): a teammate an Onyx's activation reached lands
    unhurt while that Onyx is active, wherever the carrier goes; one a Larkspur's activation reached
    has its stamina filled, as the holder's. Not without the carrier's skill (the recipient's own is
    for its own copies), without Cascade (Resonance shares passives), for a copy in its passive, out
    of reach at the activation, for an enemy, or for another kind."""
    near, far = (0.0, 4.0, 0.0), (0.0, 30.0, 0.0)
    for team, skills, own, make, start, unhurt in [
            (0, CASCADE + ONYX_II, 0, lambda m, at: onyx(m, at, 4), near, True),
            (0, CASCADE, ONYX_II, lambda m, at: onyx(m, at, 4), near, False),
            (0, ONYX_II, 0, lambda m, at: onyx(m, at, 4), near, False),
            (0, RESONANCE + ONYX_II, 0, lambda m, at: onyx(m, at, 4), near, False),
            (0, CASCADE + ONYX_II, 0, lambda m, at: onyx(m, at, 3), near, False),
            (0, CASCADE + ONYX_II, 0, lambda m, at: m.artefact(at, LIFEBONE_ACTIVE_, 4), near, False),
            (0, CASCADE + ONYX_II, 0, lambda m, at: onyx(m, at, 4), (0.0, 7.0, 0.0), False),
            (1, CASCADE + ONYX_II, 0, lambda m, at: onyx(m, at, 4), near, False)]:
        m = Match(data)
        m.g.ranks(own, RANKS)
        at = m.player(1, team, start, skills)
        make(m, at)
        m.g.emu.mem_write(at + 0x43C, struct.pack('<fff', *far))
        assert lands(m.g) != unhurt, (team, skills, own, start)
    stamina = 0x6C0   # a player's stamina: its maximum, +6Ch the current
    for team, skills, kind, start, filled in [
            (0, CASCADE + LARKSPUR_II, LIFEBONE_ACTIVE_, near, True),
            (0, CASCADE, LIFEBONE_ACTIVE_, near, False),
            (0, LARKSPUR_II, LIFEBONE_ACTIVE_, near, False),
            (0, RESONANCE + LARKSPUR_II, LIFEBONE_ACTIVE_, near, False),
            (0, CASCADE + LARKSPUR_II, SPRING_ACTIVE, near, False),
            (0, CASCADE + LARKSPUR_II, LIFEBONE_ACTIVE_, (0.0, 7.0, 0.0), False),
            (1, CASCADE + LARKSPUR_II, LIFEBONE_ACTIVE_, near, False)]:
        m = Match(data)
        g = m.g
        g.ranks(LARKSPUR_II if not skills & LARKSPUR_II else 0, RANKS)
        at = m.player(1, team, start, skills)
        distant = m.player(2, 0, far)
        for who in (PLAYER, at, distant):
            g.word(who + stamina, bits(100.0))
            g.word(who + stamina + 0x6C, bits(10.0))
        m.artefact(at, kind, 4)
        close(g.float(PLAYER + stamina + 0x6C), 100.0 if filled else 10.0)
        close(g.float(at + stamina + 0x6C), 100.0 if skills & LARKSPUR_II and kind == LIFEBONE_ACTIVE_ else 10.0)
        close(g.float(distant + stamina + 0x6C), 10.0)
    print("Cascade, Onyx II and Larkspur II: a teammate an Onyx's activation reached lands unhurt while it is "
          "active, wherever the carrier goes, and one a Larkspur's reached has its stamina filled, by the "
          "carrier's skill; not without it (the recipient's own alone), without Cascade, for a passive copy, "
          "another kind, a teammate out of reach then, or an enemy: PASS")


def check_wear(data):
    m = Match(data)
    g = m.g
    item = m.spring(PLAYER, 3)
    # Install the stub for the engine's byte writer. The outer writer normally
    # supplies the state byte immediately after our optional prefix.
    save(m, item)
    writer = g.block(0x20)
    for uses in range(1, 36):
        power = .8 ** (uses - 1)
        g.call(0x313300, (1, 1000 * uses), ecx=item)
        assert g.read(item + 0x280) == 4
        assert int.from_bytes(g.emu.mem_read(item + 0x286, 2), 'little') == uses
        g.call(0x313300, (0, 1000 * uses), ecx=item)
        g.call(0x313300, (1, 1000 * uses + 1), ecx=item)
        assert int.from_bytes(g.emu.mem_read(item + 0x286, 2), 'little') == uses
        remaining = power * .8
        close(m.getter(4), 1 + .05 * remaining + .1 * power)
        # Native writer's state local, then the loader's dispatch and a second save.
        for state in (4, 3, 5, 6):
            m.saved.clear()
            g.step(0x3136a3, 5, eax=state, esi=item, edi=writer)
            wire = bytes(m.saved) + bytes(g.emu.mem_read(STACK - 0x100 + 0x1f, 1))
            assert wire == (bytes([(uses << 3) | state]) if uses < 32 else b'\xff' + uses.to_bytes(2, 'little') + bytes([state]))
            restored, reader, tail = g.block(0x400), g.block(12), g.block(4)
            g.emu.mem_write(tail, wire[1:] + b'\x00')
            for off, value in ((0, tail), (4, tail), (8, len(wire) - 1)):
                g.word(reader + off, value)
            g.step(0x3137a0, 6, eax=wire[0], ebx=restored, edi=reader)
            assert g.read(restored + 0x280) == state
            assert int.from_bytes(g.emu.mem_read(restored + 0x286, 2), 'little') == uses
            assert g.read(reader + 4) == tail + len(wire) - 1
        g.call(0x311970, ecx=item)
        g.word(item + 0x280, 3)
        g.word(item + 0x28c, 500)
        g.call(0x313300, (1, 1000 * uses + 10), ecx=item)
        assert int.from_bytes(g.emu.mem_read(item + 0x286, 2), 'little') == uses
        g.word(item + 0x28c, 0)
        close(m.getter(4), 1 + .05 * remaining)
    g.step(0x3134c0, 7, eax=item)
    assert g.emu.mem_read(item + 0x286, 2) == bytes(2)
    # A very worn copy and a fresh sibling both fire and each advances independently.
    g.emu.mem_write(item + 0x286, (255).to_bytes(2, 'little'))
    fresh = m.spring(PLAYER, 3)
    g.word(fresh, g.read(item))
    g.call(ACTION, (1, 40000), ecx=item)
    assert g.read(fresh + 0x280) == 4 and g.emu.mem_read(fresh + 0x286, 2) == bytes([1, 0])
    assert g.read(item + 0x280) == 4 and g.emu.mem_read(item + 0x286, 2) == bytes([0, 1])
    # A worn Onyx scales the benefit (damage prevented), including its absorb cap.
    for uses in range(1, 12):
        m = Match(data)
        stone = onyx(m, PLAYER, 3)
        full = native_protect(m, stone, 4, 7, 100.0, .4)
        m.g.emu.mem_write(stone + 0x286, uses.to_bytes(2, 'little'))
        have = native_protect(m, stone, 4, 7, 100.0, .4)
        for before, after, actual in zip((100.0, .4), full, have):
            close(actual, before + (after - before) * .8 ** (uses - 1))
    # Both the holder and a Cascade recipient regain the same fraction of each pool's deficit.
    m = Match(data)
    g = m.g
    ally = m.player(1, 0, (1., 0., 0.))
    g.word(DM, g.read(PLAYER + 0x2E0))
    g.ranks(1 << 20, 43)
    bone = m.artefact(PLAYER, LIFEBONE_ACTIVE, 3)
    g.emu.mem_write(bone + 0x286, bytes([8, 0]))
    for at in (PLAYER, ally):
        for pool in g.pools[at].values():
            g.word(pool + 0xa0, bits(g.float(pool + 0x9c) / 2))
    g.call(ACTION, (1, 1234), ecx=bone)
    for at in (PLAYER, ally):
        for pool in g.pools[at].values():
            close(g.float(pool + 0xa0), g.float(pool + 0x9c) * (.5 + .5 * .8 ** 8))
    # A Rattle (patch 59's object under the vtable every Rattle has: its enable_active, tick and
    # end are the arena's) wears as the others: each press through artefact_base::action spends a
    # use, a press while it is active or cooling none.
    m = Match(data)
    g = m.g
    rattle = m.artefact(PLAYER, None, 3, vtable=RATTLE_VT)
    g.word(rattle + 0x360, 10000)                              # its active's ms (rattle_026g.c duration_ms)
    spent_of = lambda: int.from_bytes(g.emu.mem_read(rattle + 0x286, 2), 'little')
    for spent in range(1, 4):
        g.call(ACTION, (1, 50000 * spent), ecx=rattle)
        assert g.read(rattle + 0x280) == 4 and g.read(rattle + 0x364) == 10000
        assert spent_of() == spent, (spent, spent_of())
        g.call(ACTION, (1, 50000 * spent + 1), ecx=rattle)
        assert spent_of() == spent
        g.word(rattle + 0x280, 3)
        g.word(rattle + 0x28C, 500)
        g.call(ACTION, (1, 50000 * spent + 2), ecx=rattle)
        assert spent_of() == spent
        g.word(rattle + 0x28C, 0)
    print('35 real Spring activations, progressive passive and active strength, ignored presses, spawn and compact/extended codec; '
          'a Rattle spends a use at each activation as they do: PASS')


ARMOUR_MADE = (0x33EAA0, 0x33EAAA)   # armor::armor's entry and patch 229's span there
ADD_MODIFIERS = 0x33F3A0             # armor::add_modifiers (EDI the piece)
RESTORE, MASTER_MARK = 'srp_artefact_restore_modifier', 'srp_artefact_wear_modifier'


def pilgrim(m, player, parameters):
    """An armour piece made from a config of `parameters` (patch 229 reads its srp modifiers at
    armor::armor's entry), in `player`'s inventory, its (no) nodes linked by the game's
    add_modifiers into the player's current kit."""
    g = m.g
    item, config = g.block(0x1000), g.block(0x400)
    g.emu.mem_write(config, config_bytes({'parameters': parameters}, config))
    g.step(ARMOUR_MADE[0], ARMOUR_MADE[1] - ARMOUR_MADE[0], stack=(STOP, item, config))
    g.word(item + 0x250, m.inventory(player))
    g.word(item + 0x838, g.block(0x10))
    g.word(item + 0x83C, 0)
    g.call(ADD_MODIFIERS, edi=item)
    return item


def uses(m, item):
    return int.from_bytes(m.g.emu.mem_read(item + 0x286, 2), 'little')


def check_restore(data):
    def match(parameters, alive=True):
        m = Match(data)
        m.g.emu.mem_write(PLAYER + 0x33C, bytes([int(alive)]))
        if parameters:
            pilgrim(m, PLAYER, parameters)
        return m

    def worn(m, item, count):
        m.g.emu.mem_write(item + 0x286, count.to_bytes(2, 'little'))

    def run(m, start, steps):
        """Ticks from `start` of each length in `steps`: (time, whether animations reselected)."""
        now, out = start, []
        for step in steps:
            now += step
            out.append((now, tick(m, PLAYER, now, step)))
        return out

    # A full set adds kind 10, 30 half-percent steps, via kit modifier 37.
    # Changing the kit scales the current power without changing the copy.
    m = match({RESTORE: 0.0008})
    spring = m.spring(PLAYER, 3)
    packed = m.g.read(PLAYER + 0x6B8) + 0xF4 + 37 * 4
    m.g.word(packed, bits((10 << 8) | 30))
    close(m.getter(4), 1 + .05 * 1.15)
    worn(m, spring, 1)
    close(m.getter(4), 1 + .05 * .92)
    m.g.word(packed, bits(0))
    close(m.getter(4), 1 + .05 * .8)
    assert uses(m, spring) == 1

    # 0.08 % of full power per second: full from nothing in 1250 s, the step from 80 % to full 250 s
    # (P). A Spring worn twice (64 %) comes back to 80 % at a multiple of 250 s (80 % is 1000 s of
    # the line, 0 past one) and to full 250 s later, its movement node with it, the animations
    # selected again at each.
    m = match({RESTORE: 0.0008})
    spring = m.spring(PLAYER, 3)
    worn(m, spring, 2)
    close(m.getter(4), 1 + .05 * .8 ** 2)
    seen = run(m, 249_900, [50, 50, 50, 249_850, 50, 50])
    reselected = [time for time, again in seen if again]
    assert reselected == [250_000, 500_000], reselected
    assert uses(m, spring) == 0
    close(m.getter(4), 1 + .05)
    # Three spent (51.2 %, 640 s of the line): back to 64 % 50 s past a multiple of 250 s, to 80 %
    # 200 s later (the step's 16 %), the same for any split: 33 ms ticks and one of 7 across it.
    m = match({RESTORE: 0.0008})
    stone = onyx(m, PLAYER, 3)
    worn(m, stone, 3)
    end = run(m, 49_000, [33] * 30 + [7] + [33] * 30)[-1][0]
    assert uses(m, stone) == 2, uses(m, stone)
    run(m, end, [249_000 - end])
    assert uses(m, stone) == 2
    run(m, 249_000, [1_000])
    assert uses(m, stone) == 1, uses(m, stone)
    # An Onyx restored asks for no new selection; an active copy keeps its wear, a fresh one stays fresh.
    m = match({RESTORE: 0.0008})
    stone, active, fresh = onyx(m, PLAYER, 3), m.spring(PLAYER, 4), m.spring(PLAYER, 3)
    worn(m, stone, 1)
    worn(m, active, 2)
    assert run(m, 249_950, [50]) == [(250_000, False)]
    assert (uses(m, stone), uses(m, active), uses(m, fresh)) == (0, 2, 0)
    # Back in its passive, the copy that was active gets its use at the next multiple.
    m.g.word(active + 0x280, 3)
    run(m, 499_950, [50])
    assert uses(m, active) == 1
    # Twice the share (full in 625 s): five spent come back at 6 s, 70 s and 150 s (the next at 250 s).
    m = match({RESTORE: 0.0016})
    spring = m.spring(PLAYER, 3)
    worn(m, spring, 5)
    run(m, 0, [1_000] * 249)
    assert uses(m, spring) == 2, uses(m, spring)
    # At the Artifact-master's rate (90 %, P 125 s): three spent (72.9 %, 911.25 s of the line) come
    # back to 81 % 12.5 s past a multiple of 125 s, the power 0.9 ** uses.
    m = match({RESTORE: 0.0008, MASTER_MARK: 1.0})
    spring = m.spring(PLAYER, 3)
    worn(m, spring, 3)
    run(m, 12_450, [50])
    assert uses(m, spring) == 2, uses(m, spring)
    close(m.getter(4), 1 + .05 * .9 ** 2)
    # A Rattle is restored as the others: one spent (80 %) is back at a multiple of 250 s.
    m = match({RESTORE: 0.0008})
    rattle = m.artefact(PLAYER, None, 3, vtable=RATTLE_VT)
    worn(m, rattle, 1)
    assert run(m, 249_950, [50]) == [(250_000, False)]
    assert uses(m, rattle) == 0
    # A recovered Sponge keeps its own 70% steps under either holder rate.
    for master in (0., 1.):
        m = match({RESTORE: 0.0008, MASTER_MARK: master})
        ready, armed = [m.artefact(PLAYER, None, state, vtable=SPONGE_VT) for state in (3, 7)]
        worn(m, ready, 2)
        worn(m, armed, 2)
        run(m, 124_950, [49])
        assert uses(m, ready) == 2
        run(m, 124_999, [1])
        assert (uses(m, ready), uses(m, armed)) == (1, 2)
        run(m, 125_000, [374_999])
        assert uses(m, ready) == 1
        run(m, 499_999, [1])
        assert (uses(m, ready), uses(m, armed)) == (0, 2)
    print("Sponge II: Pilgrim restores 49% to 70% to full for the current holder, including with Artifact-master, "
          "and never changes an armed throw: PASS")
    # No restoration without the container, for a dead holder, or with the key at 0.
    for parameters, alive in [(None, True), ({RESTORE: 0.0008}, False), ({RESTORE: 0.0}, True)]:
        m = match(parameters, alive)
        spring = m.spring(PLAYER, 3)
        worn(m, spring, 2)
        run(m, 249_950, [50, 250_000])
        assert uses(m, spring) == 2, (parameters, alive)
    print("Restoration (the Pilgrim container): a kit given srp_artefact_restore_modifier by an armour piece "
          "(made at armor::armor, linked by add_modifiers) brings each worn copy in its passive back at its share "
          "of full power per second of game time, a use at a time, at the player's tick (0.08 %: 64 % -> 80 % at "
          "a multiple of 250 s, full 250 s later; 51.2 % -> 64 % 50 s past one, 80 % 200 s later; 0.16 %: twice "
          "as fast), the same for any split of the ticks; a restored Spring's movement node follows and its "
          "animations are selected again, an Onyx's not; a Rattle as they; an active copy, a dead holder, no container or the key "
          "at 0: none; at the Artifact-master's rate its own steps (125 s from 90 %) and power 0.9 ** uses: PASS")


def check_modifier_filter(data):
    """The list address survives either path through the native sort. EAX need not."""
    m = Match(data)
    g = m.g
    site = 0x2D5C46
    entry = (site + 5 + g.read(site + 1)) & 0xFFFFFFFF
    save = entry + hooks_026g.save_call(bytes(g.emu.mem_read(entry, 128)))
    saves = []

    def saved(emu, *_):
        saves.append(emu.reg_read(UC_X86_REG_EDI))

    g.emu.hook_add(UC_HOOK_CODE, saved, begin=save, end=save)
    for kit in range(3):
        container = KITS + 0xF4 + kit * 0x704
        for index in range(68):
            address = container + 0x110 + index * 0x14
            g.emu.reg_write(UC_X86_REG_XMM3, 0)
            g.emu.reg_write(UC_X86_REG_EFLAGS, 0xAD7)
            g.step(site, 6, eax=0x5A5A5A5A, edi=address, ebx=container)
            assert g.emu.reg_read(UC_X86_REG_EAX) == g.read(address + 4)
            assert g.emu.reg_read(UC_X86_REG_EFLAGS) == 0xAD7
            assert g.emu.reg_read(UC_X86_REG_XMM2) == 0
            assert g.emu.reg_read(UC_X86_REG_ESP) == STACK - 0x100
            assert g.emu.reg_read(UC_X86_REG_EBX) == container and g.emu.reg_read(UC_X86_REG_EDI) == address
        # An index outside the bitset must restore the scratch register
        # and replay normally, even if its low bits match a Spring.
        g.step(site, 6, eax=0x5A5A5A5A, edi=container + 0x110 + 260 * 0x14, ebx=container)
        assert g.emu.reg_read(UC_X86_REG_ESP) == STACK - 0x100
        assert saves == [container + 0x110 + index * 0x14 for index in sorted(SPRING_LISTS)]
        saves.clear()
    print("Three kits, 204 lists, 18 FPU saves with an unrelated EAX, flags and replay intact: PASS")


def check_pool_walk(data):
    """Visit the actual native pool loop. Test at a hole in the roster, then change kit in place."""
    m = Match(data)
    g = m.g
    model = g.read(PLAYER + 0x2E0)
    body = g.pools[PLAYER]["body"]
    other = m.player(15, 0, (1.0, 0.0, 0.0))
    lifebone(m, other, 3, {"body": (0.1, 1.0, 0.0, 1.0, 1.0, 1.0)})
    gate = base.arena().symbols["artefact_skills_gate_Pools"]
    visits = []

    def visit(emu, *_):
        visits.append(emu.mem_read(gate, 1)[0])

    g.emu.hook_add(UC_HOOK_CODE, visit, begin=REGENERATE_JOIN, end=REGENERATE_JOIN)
    now = 200000

    def reset(rate):
        g.word(body + 0xA0, bits(0.1))
        g.word(body + 0xA4, bits(rate))
        g.word(body + 0xA8, bits(0.5))
        g.word(body + 0xB0, 0)

    def walk(wanted, *, rate=0.0, empty=False, check=True):
        nonlocal now
        visits.clear()
        now += 1
        reset(rate)
        g.word(model + 0x110, 0 if empty else body)
        g.call(0x2E5040, (model, now), esi=now)
        assert g.emu.reg_read(UC_X86_REG_EIP) == STOP
        assert g.emu.reg_read(UC_X86_REG_ESP) == STACK - 0x100
        assert g.read(model + 0x328) == now and g.emu.mem_read(gate, 1)[0] == 1
        assert visits == ([] if empty else [int(check)] * len(g.pools[PLAYER])), visits
        close(g.float(body + 0xA0), wanted)

    walk(0.1, check=False)
    walk(0.5, rate=0.03, check=False)
    walk(0.1, empty=True)
    on_kit(m, other, 1, RESONANCE)
    walk(1.0)     # zero rate is eligible for a Lifebone
    profile = g.read(other + 0x6B8)
    g.word(profile + 0x45EC, 1)
    walk(0.1, check=False)
    g.word(profile + 0x45EC, 0)
    g.word(g.core + 0x18FD8, 1)
    walk(0.1, check=False)
    g.word(g.core + 0x18FD8, 1 | (1 << 15))
    g.emu.mem_write(other + 0x33C, bytes([0]))
    walk(0.1)     # eligibility is only a hint, life is read at the pool
    g.emu.mem_write(other + 0x33C, bytes([1]))
    walk(1.0)
    g.word(profile + 0xF4 + 0x704 + RANKS * 4, bits(CASCADE))
    walk(0.1, check=False)
    # A standalone call after a walk with no candidates uses the live roster.
    g.word(profile + 0xF4 + 0x704 + RANKS * 4, bits(RESONANCE))
    reset(0.0)
    g.call(0x32A4B0, (now, now), edi=body)
    close(g.float(body + 0xA0), 1.0)
    print("Full damage model, empty walk, kit/team/roster changes, life and standalone regeneration: PASS")


def registry(m, items):
    """The core world's registered artefacts (+18940h begin, +18944h end), as the map's anomalies
    register theirs (register_artefacts 0x31B8E0): `items`."""
    g = m.g
    table = g.block(4 * max(1, len(items)))
    for i, item in enumerate(items):
        g.word(table + 4 * i, item)
    g.word(g.core + 0x18940, table)
    g.word(g.core + 0x18944, table + 4 * len(items))


def coil(m, player, uses, state=4):
    """A Coil in `player`'s next container as the cook makes one (coil_construct: Rattle's object
    with the Coil's vtable; its reach 10 m at +368h, its Interference's reach 10 m at +36Ch and
    share 0.1 at +370h; in its active its duration 10000 ms at +364h once its enable_active ran),
    `uses` uses spent (an activation's among them, 0x31331C); not yet through the activation's
    hook."""
    g = m.g
    item = m.artefact(player, None, state, size=0x400, activate=False, vtable=COIL_VT)
    g.word(item + 0x364, 10000 if state == 4 else 0)
    for at, value in ((0x368, 10.0), (0x36C, 10.0), (0x370, 0.1)):
        g.word(item + at, bits(value))
    g.emu.mem_write(item + 0x286, struct.pack('<H', uses))
    return item


def endable(m, item, cooldown_ms):
    """What artefact_base::end_active (0x313530) reads of a copy: its uses FFFFh (never used up),
    its item's params (+25Ch, not a stack) and its cooldown (+274h)."""
    g = m.g
    g.emu.mem_write(item + 0x27C, struct.pack('<H', 0xFFFF))
    g.word(item + 0x25C, g.block(0x240))
    g.word(item + 0x274, cooldown_ms)


def check_cascade_rattle(data):
    """Run the actual activation and sound entry, then restore the reached places into a new game."""
    steps = base.arena().symbols['rt_steps']
    pending = base.arena().symbols['rt_g']

    def quiet(m):
        m.g.call(steps, (PLAYER,))
        return m.g.read(pending) & 0xFFFF

    m = Match(data)
    g = m.g
    carrier = m.player(1, 0, (6, 0, 0), CASCADE)
    m.player(2, 0, (12.01, 0, 0))                  # just outside
    m.player(3, 1, (6, 0, 0))                      # enemy
    m.player(4, 0, (6, 0, 0), alive=False)
    m.player(5, 0, (6, 0, 1))
    item = m.artefact(carrier, None, 4, activate=False, vtable=RATTLE_VT)
    g.word(item + 0x290, g.effect_resource())
    g.word(item + 0x364, 12000)
    g.emu.mem_write(item + 0x286, struct.pack('<H', 2))
    m.activate(item)
    mask = save(m, item)
    assert mask == struct.pack('<I', 1 | (1 << 5)), mask.hex()
    assert g.effects == [PLAYER, g.read(g.places + 5 * 0x30)]
    assert len(g.emitted) == 2 and all(g.float(e + 0x24) == 12 for e in g.emitted)
    assert quiet(m) == 52428                       # 80% of 65535 on the second use
    g.emu.mem_write(carrier + 0x43C, struct.pack('<fff', 30, 0, 0))
    assert quiet(m) == 52428
    g.emu.mem_write(carrier + 0x33C, b'\x00')
    assert quiet(m) == 0
    g.emu.mem_write(carrier + 0x33C, b'\x01')
    m.activate(item)                               # same copy, now out of range
    assert save(m, item) == bytes(4)
    g.emu.mem_write(carrier + 0x43C, bytes(12))
    assert quiet(m) == 0                           # coming closer cannot start a share

    late = Match(data)
    carrier = late.player(1, 0, (30, 0, 0), CASCADE)
    item = late.artefact(carrier, None, 4, activate=False, vtable=RATTLE_VT)
    assert quiet(late) == 0
    assert load(late, item, mask) == 4 and save(late, item) == mask
    assert quiet(late) == 65535
    assert load(late, item, bytes(4)) == 4 and quiet(late) == 0
    assert load(late, item, mask) == 4
    for _ in range(3):
        late.artefact(PLAYER, None, 3, vtable=RATTLE_VT)
    assert quiet(late) == 65535
    late.artefact(PLAYER, None, 3, vtable=RATTLE_VT)
    assert quiet(late) == 0                        # four local copies fill the room
    for skills in (0, RESONANCE):
        m = Match(data)
        carrier = m.player(1, 0, (1, 0, 0), skills)
        item = m.artefact(carrier, None, 4, vtable=RATTLE_VT)
        assert save(m, item) == bytes(4) and quiet(m) == 0
    # A pulse hitting the carrier alone also stops the borrowed silence.
    m = Match(data)
    carrier = m.player(1, 0, (5, 0, 0), CASCADE)
    item = m.artefact(carrier, None, 4, vtable=RATTLE_VT)
    endable(m, item, 40000)
    pulse = coil(m, m.player(2, 1, (15, 0, 0)), uses=1)
    registry(m, [item, pulse])
    # The carrier, exactly 10 m from the Coil, already feels Interference.
    # The Coil has spent this use, so it takes 80% of 10% off the shared silence.
    assert quiet(m) == round(65535 * (1 - 0.1 * 0.8))
    m.activate(pulse)
    assert save(m, pulse) == struct.pack('<I', 6) and quiet(m) == 0
    assert m.g.read(item + 0x280) == 3 and m.g.read(item + 0x28C) == 50000
    print("Cascade Rattle recipients, glow, power, death, movement, reactivation, late load, cap and Coil cutoff: PASS")


def check_cascade_coil(data):
    """Cascade supplies centres once. The single pulse still hits both teams and the holder."""
    for skills, extended in [(0, False), (RESONANCE, False), (CASCADE, True), (CASCADE | COIL_II, True)]:
        m = Match(data)
        g = m.g
        carrier = m.player(1, 1, (16, 0, 0), skills)
        m.player(2, 1, (10, 0, 0))                 # at 6 m, PLAYER exactly 10 m farther
        m.player(3, 1, (11, 0, 0))                 # second overlapping centre
        m.player(4, 1, (6, 0, 0), CASCADE)         # hit, too far to relay
        m.player(5, 0, (-0.01, 0, 0))              # beyond the extended edge
        m.player(6, 0, (22, 0, 0))                 # enemy, cannot extend
        m.player(7, 1, (22, 0, 0), alive=False)    # dead ally, cannot extend
        m.player(8, 1, (22.01, 0, 0))              # ally just outside 6 m
        m.player(9, 0, (29, 0, 0))                 # none of 6, 7 or 8 can reach it
        m.player(10, 1, (16, 0, 6))                # separate centre off the first axis
        m.player(11, 1, (16, 0, 16))               # ally hit by centre 10 only
        stone = onyx(m, PLAYER, 4)
        g.word(stone + 0xF14, 3000)
        endable(m, stone, 60000)
        c = coil(m, carrier, uses=2)
        registry(m, [stone, c])
        m.activate(c, time=20000)
        expected = [1, 2, 3, 4, 6, 8, 10] + ([0, 11] if extended else [])
        mask = struct.pack('<I', sum(1 << place for place in expected))
        assert save(m, c) == mask, (skills, save(m, c).hex(), mask.hex())
        assert g.read(c + 0x364) == 8000
        assert g.read(stone + 0x280) == (3 if extended else 4)
        assert g.read(stone + 0x28C) == (68000 if extended else 0)
        assert load(m, c, bytes(4)) == 4 and save(m, c) == bytes(4)
        assert load(m, c, mask) == 4 and save(m, c) == mask
        g.emu.mem_write(PLAYER + 0x43C, struct.pack('<fff', -40, 0, 0))
        m.spring(PLAYER, 3)
        close(m.getter(4), 1.0 if extended else 1 + SPRING_PASSIVE[4])
    print("Cascade Coil single pulse, both radii, team and life, no relays, duration and restored targets: PASS")


def check_coil(data):
    """The Coil (docs/notes/coil.md). Its activation (artefact_base::action's hook 0x313333, after its
    enable_active) takes the places of every living player within its reach (10 m), its holder's
    too, and while it is active every artefact of theirs gives nothing (a passive Spring's nodes
    through the game's getters) and fires nothing (patch 54's press of a ready Spring through the
    real action 0x313300); an active one (an Onyx) ends at once through the game's end_active and
    its cooldown starts when the disabling ends (60000 + 8000 ms), a cooling one keeps its cooldown;
    its time is its power's share (two uses: 80 %); a player past the reach keeps its artefacts;
    once it ends they give and fire again. Its Interference (carried): another player's Spring
    within 10 m of a carrier works at 90 % for one Coil, 80 % for two, the share a worn Coil's power's
    (two uses: 6.4 %), times a worn Spring's own (80 % x 90 % = 72 %); 10.5 m away, or the carrier's
    own, at its own power."""
    near, far = (3.0, 0.0, 0.0), (0.0, 0.0, 10.5)
    passive = 1 + SPRING_PASSIVE[4]
    m = Match(data)
    g = m.g
    spring = m.spring(PLAYER, 3)
    stone = onyx(m, PLAYER, 4)
    g.word(stone + 0xF14, 3000)
    endable(m, stone, 60000)
    cooling = onyx(m, PLAYER, 3)
    g.word(cooling + 0x28C, 5000)
    activator = m.player(1, 1, near)
    c = coil(m, activator, uses=2)
    registry(m, [spring, stone, cooling, c])
    # Before the press its holder's Coil weakens PLAYER (its Interference, worn twice: 6.4 %).
    weak = 1 + SPRING_PASSIVE[4] * (1 - 0.1 * 0.64)
    close(m.getter(4), weak)
    m.activate(c, time=20000)
    close(m.getter(4), 1.0)
    assert g.read(c + 0x364) == 8000 and g.read(c + 0x280) == 4, g.read(c + 0x364)
    assert g.read(stone + 0x280) == 3 and g.read(stone + 0x28C) == 60000 + 8000, (g.read(stone + 0x280), g.read(stone + 0x28C))
    assert g.read(cooling + 0x280) == 3 and g.read(cooling + 0x28C) == 5000, g.read(cooling + 0x28C)
    uses = g.read(spring + 0x286) & 0xFFFF
    g.call(ACTION, (1, 21000), ecx=spring)
    assert g.read(spring + 0x280) == 3 and g.read(spring + 0x286) & 0xFFFF == uses, (g.read(spring + 0x280),)
    g.word(c + 0x280, 3)
    close(m.getter(4), weak)
    g.call(ACTION, (1, 22000), ecx=spring)
    assert g.read(spring + 0x280) == 4, g.read(spring + 0x280)
    # Its holder's own too: PLAYER fires it; its Spring gives nothing, its active Onyx ends with its
    # cooldown after the disabling, its key fires nothing; the Coil itself goes on.
    m = Match(data)
    g = m.g
    spring = m.spring(PLAYER, 3)
    stone = onyx(m, PLAYER, 4)
    g.word(stone + 0xF14, 3000)
    endable(m, stone, 60000)
    c = coil(m, PLAYER, uses=1)
    registry(m, [spring, stone, c])
    m.activate(c, time=20000)
    close(m.getter(4), 1.0)
    assert g.read(c + 0x280) == 4 and g.read(c + 0x364) == 10000, (g.read(c + 0x280), g.read(c + 0x364))
    assert g.read(stone + 0x280) == 3 and g.read(stone + 0x28C) == 70000, g.read(stone + 0x28C)
    g.call(ACTION, (1, 21000), ecx=stone)
    assert g.read(stone + 0x280) == 3, g.read(stone + 0x280)
    # A player past the reach (10.5 m) keeps its artefacts.
    m = Match(data)
    spring = m.spring(PLAYER, 3)
    activator = m.player(1, 1, far)
    c = coil(m, activator, uses=1)
    registry(m, [spring, c])
    m.activate(c, time=20000)
    close(m.getter(4), passive)
    # Interference: Coils another player carries (their passive), 9.5 m and 10.5 m away.
    def weakened(at, coils, uses=0, own_uses=0, mine=False, team=1, skills=0):
        m = Match(data)
        spring = m.spring(PLAYER, 3)
        m.g.emu.mem_write(spring + 0x286, struct.pack('<H', own_uses))
        carrier = PLAYER if mine else m.player(1, team, at, skills)
        items = [spring] + [coil(m, carrier, uses, state=3) for _ in range(coils)]
        registry(m, items)
        return m.getter(4)
    close(weakened((9.5, 0.0, 0.0), 1), 1 + SPRING_PASSIVE[4] * 0.9)
    close(weakened((0.0, 9.5, 0.0), 2), 1 + SPRING_PASSIVE[4] * 0.8)
    close(weakened((0.0, 0.0, 9.5), 5), 1 + SPRING_PASSIVE[4] * 0.6)
    close(weakened((10.5, 0.0, 0.0), 1), passive)
    close(weakened(None, 2, mine=True), passive)
    close(weakened((9.5, 0.0, 0.0), 1, uses=2), 1 + SPRING_PASSIVE[4] * (1 - 0.1 * 0.64))
    close(weakened((9.5, 0.0, 0.0), 1, own_uses=1), 1 + SPRING_PASSIVE[4] * 0.8 * 0.9)
    # Coil II (535, modifier 40 bit 15): its holder's Coils weaken enemies alone. PLAYER is team 0:
    # an enemy carrier with it at 9 m weakens it, a teammate with it does not, one without it does.
    close(weakened((9.0, 0.0, 0.0), 1, team=1, skills=COIL_II), 1 + SPRING_PASSIVE[4] * 0.9)
    close(weakened((9.0, 0.0, 0.0), 1, team=0, skills=COIL_II), passive)
    close(weakened((9.0, 0.0, 0.0), 1, team=0), 1 + SPRING_PASSIVE[4] * 0.9)
    # Coils never weaken a Coil (the owner: "passive coil never weakens coil"): two carriers 5 m
    # apart; PLAYER's Spring at 90 % (the other's Coil), PLAYER's own Coil at its own power, its press
    # lasting its whole 10000 ms.
    m = Match(data)
    g = m.g
    spring = m.spring(PLAYER, 3)
    mine = coil(m, PLAYER, uses=1)
    other = coil(m, m.player(1, 1, (5.0, 0.0, 0.0)), uses=0, state=3)
    registry(m, [spring, mine, other])
    g.word(mine + 0x280, 3)
    close(m.getter(4), 1 + SPRING_PASSIVE[4] * 0.9)
    g.word(mine + 0x280, 4)
    m.activate(mine, time=20000)
    assert g.read(mine + 0x364) == 10000, g.read(mine + 0x364)
    print("Coil: its activation disables every artefact within 10 m, its holder's too, to its active's end (a "
          "Spring's nodes left out of the game's getters, a press fires nothing; an active Onyx ended by the game's "
          "end_active with its cooldown starting when the disabling ends, a cooling one's cooldown going on; the Coil "
          "itself goes on), for its power's share of its time (two uses: 8000 ms); a player at 10.5 m keeps its own; "
          "at its end they give and fire again. Its Interference: another player's Spring within 10 m of a carrier at "
          "90 % for one Coil, 80 % for two, 60 % for five (four count), 93.6 % for a Coil worn twice, 72 % for a Spring "
          "worn once; 10.5 m away or the carrier's own at its own power; a Coil never weakened by another (two carriers "
          "5 m apart: the press's whole 10000 ms, their Springs at 90 %); a carrier with Coil II weakens an enemy at 9 m, "
          "not a teammate (one without it weakens both): PASS")


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    assert check_resistance(patched, 0) == check_resistance(patched, 2)
    assert check_onyx(patched, 0) == check_onyx(patched, 2)
    assert check_larkspur(patched, 0) == check_larkspur(patched, 2)
    check_wear(patched)
    check_restore(patched)
    check_spring(patched)
    print('Artefact skills: identical outcomes on two kits: PASS')
    check_resonance_springs(patched)
    check_resonance_movement(patched)
    check_resonance_onyx(patched)
    check_resonance_lifebone(patched)
    check_modifier_filter(patched)
    check_pool_walk(patched)
    check_share_matrix(patched)
    check_cascade_activation(patched)
    check_cascade_seconds(patched)
    check_cascade_rattle(patched)
    check_cascade_coil(patched)
    check_own_cap(patched)
    check_active_cap(patched)
    check_coil(patched)


if __name__ == '__main__':
    main()
