#!/usr/bin/env python3
"""Patch 180 (the technical tree, docs/notes/technical-skills.md) in Unicorn on the built exe.

Each skill's hook runs at its site of the patched exe, on a constructed player (the medical
fixture's: its profile, kits and damage model) whose current kit carries the packed ranks in
modifier 47, with and without the skill, the oxygen tank on, off or absent, on two kits:

- Deep Breaths: a second of sprinting's cost, after Numb Legs: x0.8/0.7/0.6 with the
  tank on, else as it was.
- Steady Breath: breath_vibration_calculator::tick (0x31D6E0), whole: both sway offsets x0.9/0.8
  with the tank on; how far a shot goes from its sight the same.
- Oxygen Rush: the tank's tick (0x33E5D0), which spends some air:
  the tank's use (+292h, u16) counts the air; a tick that ends 20 s of use without a break, or runs
  the tank out, fills its holder's stamina and saves the boost's end (+294h, the stamina clock +
  20 s); a start while a boost runs moves its end to now + 20 s (x1.1 once, never stacked); the
  clips' speed (movement_speed 0x2DBB50, whole) x1.1 while it lasts (its end is the crate's OxygenRush test); a
  tick short of 20 s, or no skill: no boost. The tank's key (0x33E3A0): switched on, the use
  counts from 0; switched off, it is left (the tick no longer runs). A tank saved (0x33E790) and
  loaded into another (0x33E7F0): the same boost and use.
- Dexterous Hands: the take expression's stored scale (0x338B61) x1.1/1.2/1.3 for the taker; the ms
  passed at an ammo crate (update_use, 0x2F8147) x (10 + rank) / 10 for its user.
- Sapper: a trap's use_execute (0x304F30), whole: its defuse ms x 20 / (20 + 3 x rank).
- Rearm: a bullet's hit on a plain trap of a skilled owner (0x305540): disarmed, no state timer,
  the action time = the bullet's ms + 30 s (rank 2: 20 s); an explosive trap or an owner without the
  skill: as without it. A tick (0x304DB0) at the action time: armed again and in the physics world,
  and never the delayed action for a plain trap.
- Blast Drill, in whole hits (a_hit_026g.py): a grenade's blast (a grenade set's vtable, kind 3)
  from the victim itself x0.75/0.5; a trap's set, a bullet, another kind: as it was.
- Bear Trap, in whole hits: the new health of a leg hit by a trap set of a skilled owner is 0;
  another part, another item or an owner without the skill: as it was.

- The tank's own player modifiers (an oxygen pack's weight limit and energy cost bonuses): its 68
  floats (+108h) that are not 0 become nodes when it is made (the constructor's epilogue 0x33E293),
  linked into its holder's current kit at a spawn (its vtable +38h, 0x33E590) and at a world load
  (deserialize, 0x33E7F0), freed at its destructor (0x33E2C0). In both exes over the same tank (+3 kg
  on modifier 5, -10 % on 19): player_stamina::is_overburdened (0x329C60) at 31.5 kg and at 33 kg
  and the getter (0x2D5AE0) of modifier 19, after a spawn, a respawn (the lists emptied, linked
  again: counted once), a world load, the tank destroyed and another made at its address with no
  bonus. The original counts none of it (overburdened from 30 kg).

A constructed player, not a played match. Tank Pocket/Depth (the lobby's apply_kit_parameter, its
item configs), Scavenger and Trophy Trap are checked by the crates' tests and in a game, not here.
Usage: python check_technical_skills_026g.py ORIGINAL_EXE
"""
import math
import struct
import sys
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0, UC_X86_REG_XMM1
import check_traps_026g as trapper
import gun_user_026g as gun_user
import patch_026g as base
from a_hit_026g import SLASH, Victim
from check_artefacts_026g import PLAYER, STACK, KITS
from check_medical_skills_026g import DESIRED, MedicalGame, bits, clips_speed, close

RANKS = 47                    # spot_enemy_traps: the packed technical ranks
TANK_VTABLE = 0xA1C874        # oxygen_tank's
HOLDER_TABLE = 0xA10B04       # a player's, as an inventory's holder
GRENADE_SET_VTABLE = 0xA0B56C
INFLICTOR_VTABLE = 0xA13FB8   # a grenade as what hits: no bullet
TRAP_SET_VTABLE = 0xA044D4
WALK = (6, 0, 1, 0)           # a walk ahead, for clips_speed


# Modifier 47 is a mixed-radix number, a digit per skill (technical_skills::FIELDS: id, ranks).
FIELDS = [(401, 3), (402, 3), (403, 2), (404, 2), (411, 3), (412, 1), (413, 2), (414, 2), (422, 1), (423, 1),
          (431, 3), (432, 1), (433, 2), (441, 3), (442, 1), (443, 1), (444, 1)]
WEIGHTS = {}
_weight = 1
for _skill, _ranks in FIELDS[:-1]:
    WEIGHTS[_skill] = _weight
    _weight *= _ranks + 1
WEIGHTS[444] = -_weight  # the last digit counts down: values within -LOW..LOW (technical_skills::LOW)


def rank(skill, value):
    return value * WEIGHTS[skill]


def fixture(data, kit, ranks, tank=None):
    """The medical fixture's player on `kit` with `ranks` in modifier 47 and, if given, an oxygen tank
    (on or off) in its inventory's slot 3 (the back)."""
    g = MedicalGame(data)
    g.emu.mem_write(PLAYER + 0x115, bytes([kit]))
    g.word(KITS + 0xF4 + kit * 0x704 + RANKS * 4, bits(ranks))
    inventory = g.read(PLAYER + 0x10C)
    if not inventory:
        inventory = g.block(0x200)
        g.word(PLAYER + 0x10C, inventory)
    g.word(inventory + 0x174, PLAYER + 0x108)
    g.word(PLAYER + 0x108, HOLDER_TABLE)
    item = None
    if tank is not None:
        item = g.block(0x300)
        g.word(item, TANK_VTABLE)
        g.word(item + 0x250, inventory)
        g.emu.mem_write(item + 0x268, bytes([int(tank)]))
        g.word(inventory + 0x10C + 3 * 4, item)
        g.word(item + 0x248, g.core)
        g.word(item + 0x25C, g.block(0x230))
        g.word(item + 0x260, bits(1.0))
        g.word(item + 0x270, 60_000)
        g.emu.mem_write(item + 0x288, b'\x06' if tank else b'\xFF')
        g.emu.mem_write(PLAYER + 0x33C, b'\1')
    return g, item


def load_tank(g, tank, saved):
    """Its world's bytes: a tank of the player's kit, off, a second of air, what it `saved` of ours."""
    kit = g.emu.mem_read(PLAYER + 0x115, 1)[0]
    text, reader = g.block(0x20), g.block(12)
    g.word(g.places + kit * 4, PLAYER)
    packed = struct.pack('<f3BBI', 1.0, 0, kit, 3, 0, 1000) + saved
    g.emu.mem_write(text, packed)
    g.emu.mem_write(reader, struct.pack('<3I', text, text, len(packed)))
    g.call(0x33E7F0, (reader, 0, 0), ecx=tank)
    assert g.read(reader + 4) == text + len(packed)


def check_deep_breaths(data, kit):
    for ranks, tank, want in [(0, True, 1.0), (rank(431, 1), True, 0.8), (rank(431, 2), True, 0.7), (rank(431, 3), True, 0.6),
                              (rank(431, 3), False, 1.0), (rank(431, 3), None, 1.0), (0.5, True, 1.0)]:
        g, _ = fixture(data, kit, ranks, tank)
        have = g.sprint(2.0)
        close(have, 2.0 * want)
    print(f'Deep Breaths kit {kit}: the sprint\'s stamina cost x0.8/0.7/0.6 with the oxygen tank on (after Numb Legs); off, absent, no skill or a refused payload: as it was: PASS')


def gun(g):
    """A gun at its shooter's eye, a moment after it came there: (who has it, where its breath's sway is)."""
    weapon, tables = g.block(0x620), g.block(0x80)
    breath, spread = weapon + 0x288, weapon + 0x3F8

    def floats(at, *values):
        g.emu.mem_write(at, struct.pack(f"<{len(values)}f", *values))

    g.emu.mem_write(weapon + 0x5E8, b"\1")
    floats(weapon + 0x27C, 0.02, 0.01, 3)
    floats(tables, *[1] * 28)
    for at, value in ((0, weapon), (4, tables), (8, tables + 0x40)):
        g.word(spread + at, value)
    user = gun_user.User(g.emu, weapon, PLAYER, g.block(gun_user.ROOM))
    user.breathes()
    floats(breath + 0x40, 0.1)
    floats(spread + 0xC, 1.5)
    floats(spread + 0x20, 0.5)
    floats(weapon + 0x3D8, 0.4, 0.5, 1, 6, 5, 4, 1.5, 0.8)
    g.word(weapon + 0x5BC, 4711)
    floats(weapon + 0x5C0, 0, 2 * math.pi)
    return user, breath + 0x44


def check_steady_breath(data, kit):
    def of(ranks, tank):
        """Both offsets of a tick, and how far from its sight a shot goes."""
        g, _ = fixture(data, kit, ranks, tank)
        user, sway = gun(g)
        g.call(gun_user.TICK, (50,), ecx=user.weapon)
        user.is_loaded()
        (x, y, z), = user.shoots(lambda at, registers, *arguments: g.call(at, arguments, ecx=registers[UC_X86_REG_ECX]), 50)
        return g.float(sway), g.float(sway + 4), math.hypot(x, y) / z

    plain = of(0, None)
    assert all(abs(value) > 1e-3 for value in plain), plain
    for ranks, tank, want in [(0, True, 1.0), (rank(403, 1), True, 0.9), (rank(403, 2), True, 0.8),
                              (rank(403, 2), False, 1.0), (rank(403, 2), None, 1.0)]:
        for have, whole in zip(of(ranks, tank), plain):
            assert abs(have / whole - want) < 1e-3, (have, whole, want)
    print(f'Steady Breath kit {kit}: both sway offsets and a shot\'s dispersion x0.9/0.8 with the oxygen tank on, else as they were: PASS')


def check_oxygen_rush(data, kit):
    skill = rank(442, 1)

    def walks(g):
        g.emu.mem_write(PLAYER + 0x15C, struct.pack('<13f', *DESIRED))
        return clips_speed(g, WALK)

    plain = walks(fixture(data, kit, 0, True)[0])
    # (ranks, use before, left, spent, the boost's word before, the word after, use after): the
    # stamina clock is 50 000.
    for ranks, used, left, spent, before, after, used_after in [
            (skill, 19_984, 50_000, 16, 0, 70_000, 0),           # 20 s of use without a break
            (skill, 19_990, 50_000, 16, 0, 70_000, 6),           # passed within the tick: the rest kept
            (skill, 5_000, 50_000, 16, 0, 0, 5_016),             # short of 20 s
            (skill, 5_000, 0, 16, 0, 70_000, 0),                 # runs out between marks
            (skill, 19_984, 0, 16, 0, 70_000, 0),                # runs out at a mark: one start
            (skill, 19_984, 50_000, 16, 55_000, 70_000, 0),      # a mark while a boost runs: its end moves
            (skill, 5_000, 0, 16, 60_000, 70_000, 0),            # runs out while a boost runs: its end moves
            (0, 19_984, 50_000, 16, 0, 0, 0)]:                   # no skill: counted, no boost
        g, tank = fixture(data, kit, ranks, True)
        g.emu.mem_write(tank + 0x292, struct.pack('<H', used))
        g.word(tank + 0x294, before)
        stamina = PLAYER + 0x6C0
        g.word(stamina, bits(100.0))
        g.word(stamina + 0x6C, bits(12.0))
        g.word(stamina + 0x70, 50_000)
        g.emu.mem_write(PLAYER + 0x33E, b'\0')
        g.word(tank + 0x26C, left + spent)
        g.call(0x33E5D0, (spent, 5000, 1), ecx=tank)
        assert g.read(tank + 0x26C) == left
        have = (g.read(tank + 0x294), struct.unpack('<H', g.emu.mem_read(tank + 0x292, 2))[0])
        assert have == (after, used_after), (ranks, used, left, before, have)
        started = after != before
        close(g.float(stamina + 0x6C), 100.0 if started else 12.0)
        assert g.emu.mem_read(PLAYER + 0x33E, 1)[0] == int(started)
        # The speed while it lasts, x1.1 once whatever started it again. (Its end at the tick is
        # technical_skills::OxygenRush's test.)
        assert abs(walks(g) / plain - (1.1 if after else 1)) < 1e-5
    # Its key: on counts from 0, off leaves the use.
    for active, want in [(1, 0), (0, 12_345)]:
        g, tank = fixture(data, kit, skill, not active)
        g.word(tank + 0x26C, 1000)
        g.emu.mem_write(tank + 0x292, struct.pack('<H', 12_345))
        g.call(0x33E3A0, (1, 5000), ecx=tank)
        assert struct.unpack('<H', g.emu.mem_read(tank + 0x292, 2))[0] == want, (active, want)
        assert g.emu.mem_read(tank + 0x268, 1)[0] == active
    # A world: what one saves another loads; one that ends after the native fields has neither.
    g, tank = fixture(data, kit, skill, False)
    g.emu.mem_write(tank + 0x292, struct.pack('<HI', 12_345, 70_000))
    saved, packet, writer = g.block(0x40), g.block(0x10), g.block(0x20)
    g.emu.mem_write(packet, struct.pack('<4I', 0, saved, 0x40, 0))
    g.word(writer + 0x14, packet)
    g.call(0x33E790, (writer, 0), ecx=tank)
    assert g.read(packet + 12) == 12 + 6
    ours = bytes(g.emu.mem_read(saved + 12, 6))
    for bytes_of_ours, want in [(ours, (12_345, 70_000)), (b'', (0, 0))]:
        g.emu.mem_write(tank + 0x292, struct.pack('<HI', 1, 1))
        load_tank(g, tank, bytes_of_ours)
        assert struct.unpack('<HI', g.emu.mem_read(tank + 0x292, 6)) == want
    print(f'Oxygen Rush kit {kit}: 20 s of tank use without a break, or the tank running out, fills its holder\'s stamina '
          'and saves the boost until the stamina clock + 20 s (x1.1 movement, once), a running one\'s end moved; short of '
          '20 s or no skill: no boost; switching on counts the use from 0; a world keeps both: PASS')


def check_dexterous_hands(data, kit):
    for ranks, want in [(0, 1.0), (rank(401, 1), 1.1), (rank(401, 2), 1.2), (rank(401, 3), 1.3)]:
        g, _ = fixture(data, kit, ranks)
        battery, state = g.block(0x200), g.block(0x200)
        g.word(battery + 8, PLAYER)
        g.word(state + 0x1C, battery)
        stack = [bits(2.0)] + [0] * 8
        g.step(0x338B61, 6, stack=stack, esi=state, eax=0)
        # The replay pushed four dwords: the scale is now at ESP+16.
        close(g.float(g.emu.reg_read(UC_X86_REG_ESP) + 16), 2.0 * want)
    for ranks, want in [(0, 2500), (rank(401, 1), 2750), (rank(401, 2), 3000), (rank(401, 3), 3250)]:
        g, _ = fixture(data, kit, ranks)
        zone = g.block(0x80)
        g.word(zone + 0x50, 3000)
        g.step(0x2F8147, 5, eax=2500, ecx=zone, edi=PLAYER)
        assert g.emu.reg_read(UC_X86_REG_EAX) == want, (ranks, g.emu.reg_read(UC_X86_REG_EAX))
    print(f'Dexterous Hands kit {kit}: the take animation\'s scale x1.1/1.2/1.3 for a skilled taker; 2500 ms at an ammo crate '
          'count as 2750/3000/3250: PASS')


def check_sapper(data, kit):
    for ranks, want in [(0, 5000), (rank(411, 1), 4347), (rank(411, 2), 3846), (rank(411, 3), 3448)]:
        g, _ = fixture(data, kit, ranks)
        core = trap(g, False, 1)
        user = PLAYER + trapper.USER
        for at, value in ((0, PLAYER), (4, core + trapper.USABLE), (8, 1000)):
            g.word(user + at, value)
        g.word(PLAYER + trapper.ACTIONS, trapper.PRESSES_USE)
        g.call(trapper.USE, (user, 2000, core + trapper.USABLE), ecx=core + trapper.USABLE)
        assert g.emu.reg_read(UC_X86_REG_EAX) & 0xFF == 1
        close(g.float(user + 0x24), 1000 / want)
    print(f'Sapper kit {kit}: the 5 s disarm 4347/3846/3448 ms for a skilled disarmer: PASS')


def trap(g, explosive, state):
    """A trap of the fixture player's set: its set's inventory is the player's, the set's
    disarmed life 8 s, defuse_by_hit `ranged` (0) and disarmed by hand in 5 s."""
    inventory = g.read(PLAYER + 0x10C)
    trap_set = g.block(0x300)
    g.word(trap_set, TRAP_SET_VTABLE)
    g.word(trap_set + 0x250, inventory)
    g.word(trap_set + 0x288, 0)
    g.word(trap_set + 0x290, 8000)
    g.word(trap_set + 0x294, 5000)
    g.word(trap_set + 0x298, 0)
    core = g.block(0x300)
    vtable, explode = g.block(0x80), g.block(8)
    g.emu.mem_write(explode, b'\xC2\x04\x00')   # explode (vtable +40h): ret 4
    g.word(vtable + 0x40, explode)
    g.word(core, vtable)
    g.word(core + 0x194, trap_set)
    g.emu.mem_write(core + 0x198, bytes([state]))
    g.emu.mem_write(core + 0x220, bytes([int(explosive)]))
    g.word(core + 0x260, 0xFFFFFFFF)
    g.word(core + 4, g.block(0x40))             # its body, and the physics world it lies in
    g.word(core + 0x23C, g.block(0x40))
    return core


def check_rearm(data, kit):
    # The shot: a plain trap of a skilled owner, not yet placed (state 0: no armed leave-taking).
    for ranks, explosive, kept in [(rank(433, 1), False, 150_000), (rank(433, 2), False, 140_000), (0, False, None),
                                   (rank(433, 2), True, None)]:
        g, _ = fixture(data, kit, ranks)
        core = trap(g, explosive, 0)
        g.call(trapper.HIT, (120_000, *[0] * 9), ecx=core)
        if kept:
            assert g.emu.mem_read(core + 0x198, 1)[0] == 3
            assert (g.read(core + 0x268), g.read(core + 0x260)) == (0, kept)
        else:
            assert g.read(core + 0x260) == 0xFFFFFFFF
    # The reopening: a disarmed plain trap at its action time is armed again, collisions inserted.
    inserted = []
    g, _ = fixture(data, kit, rank(433, 2))
    # the physics world is not built: a sensor, what is used and a body come into it, and the sensor asks who is there
    for at, takes in ((0x3080B0, 8), (0x2F8300, 8), (0x0758B0, 12), (0x3078D0, 8)):
        g.emu.mem_write(at, struct.pack('<BH', 0xC2, takes))
        g.emu.hook_add(UC_HOOK_CODE, lambda emu, a, s, _: inserted.append((a, g.read(emu.reg_read(UC_X86_REG_ESP) + 4))), begin=at, end=at)
    core = trap(g, False, 3)
    g.word(core + 0x260, 140_000)
    g.call(trapper.TICK, (50, 140_000, 1), ecx=core)
    assert g.emu.mem_read(core + 0x198, 1)[0] == 1 and g.read(core + 0x260) == 0xFFFFFFFF
    assert inserted == [(0x3080B0, core + trapper.SENSOR), (0x2F8300, core + trapper.USABLE), (0x0758B0, g.read(core + 4)), (0x3078D0, 50)], inserted
    print(f'Rearm kit {kit}: a shot plain trap of a skilled owner stays disarmed (no timer) until the bullet\'s ms + 30 s (rank 1) or 20 s (rank 2), '
          'then is armed again with its collisions; explosive or no skill: the game\'s path: PASS')


def check_blast_drill(data, kit):
    for ranks, item_vtable, kind, want in [(rank(404, 1), GRENADE_SET_VTABLE, 3, 0.75), (rank(404, 2), GRENADE_SET_VTABLE, 3, 0.5),
                                           (0, GRENADE_SET_VTABLE, 3, 1.0),
                                           (rank(404, 2), TRAP_SET_VTABLE, 3, 1.0), (rank(404, 2), GRENADE_SET_VTABLE, 0, 1.0)]:
        g, _ = fixture(data, kit, ranks)
        item = g.block(0x300)
        g.word(item, item_vtable)
        g.word(item + 0x250, g.read(PLAYER + 0x10C))
        victim = Victim(g.emu, PLAYER, STACK - 0x100, g.pools[PLAYER])
        inflictor = g.block(0x20)
        g.word(inflictor, INFLICTOR_VTABLE)
        close(victim.hit('body', kind, 0.8, by=inflictor, of=item, attacker=0), 0.8 * want)   # its own place
    print(f'Blast Drill kit {kit}: its own grenade\'s blast x0.75/0.5 for a skilled victim; a trap, a bullet or no skill: as it was: PASS')


def check_bear_trap(data, kit):
    for ranks, name, item_vtable, want in [(rank(444, 1), 'left_leg', TRAP_SET_VTABLE, 0.0), (rank(444, 1), 'right_leg', TRAP_SET_VTABLE, 0.0),
                                           (0, 'left_leg', TRAP_SET_VTABLE, 0.2), (rank(444, 1), 'body', TRAP_SET_VTABLE, 0.2),
                                           (rank(444, 1), 'left_leg', GRENADE_SET_VTABLE, 0.2), (rank(444, 1), 'left_leg', None, 0.2)]:
        g, _ = fixture(data, kit, ranks)
        victim = Victim(g.emu, PLAYER, STACK - 0x100, g.pools[PLAYER])
        pool, item, inflictor = g.pools[PLAYER][name], 0, 0
        g.word(pool + 0xA0, bits(0.5))
        if item_vtable is not None:
            # The set's inventory is the fixture player's: the trap's owner.
            item = g.block(0x300)
            g.word(item, item_vtable)
            g.word(item + 0x250, g.read(PLAYER + 0x10C))
        if item_vtable == GRENADE_SET_VTABLE:
            inflictor = g.block(0x20)
            g.word(inflictor, INFLICTOR_VTABLE)
        close(victim.hit(name, SLASH, 0.3, by=inflictor, of=item, attacker=0), 0.3)
        close(g.float(pool + 0xA0), want)
    print(f'Bear Trap kit {kit}: a leg caught by a skilled owner\'s trap is left with no health; another pool, a grenade, '
          'no item or no skill: as it was: PASS')


TANK_MADE, TANK_REFILL, TANK_UNMADE = (0x33E293, 5), 0x33E590, (0x33E2C0, 6)
GETTER = 0x2D5AE0


def check_tank_modifiers(original, patched, kit):
    def lists_emptied(g):
        # What the game's emptying loops write: 68 headers {count, first, last, 0, sorted 1}.
        for index in range(68):
            g.emu.mem_write(KITS + 0xF4 + kit * 0x704 + 0x110 + index * 0x14, struct.pack('<IIIII', 0, 0, 0, 0, 1))

    def made(g, tank, values):
        g.emu.mem_write(tank + 0x108, bytes(68 * 4))
        for index, value in values.items():
            g.word(tank + 0x108 + index * 4, bits(value))
        g.step(*TANK_MADE, ebp=tank)

    def state(g):
        def of_kit(index, value):
            g.call(GETTER, (bits(value), bits(1.0)), eax=KITS + 0xF4 + kit * 0x704, esi=index)
            return struct.unpack('<f', (g.emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF).to_bytes(4, 'little'))[0]
        # who carries more than the most is overburdened
        most = of_kit(5, 30.0)
        return tuple(int(weight >= most) for weight in (31.5, 33.0)), round(of_kit(19, 1.0), 4)

    bonus = {5: 3.0, 19: -0.1}
    for data, name in ((original, 'original'), (patched, 'build')):
        g, tank = fixture(data, kit, 0, False)
        lists_emptied(g)
        made(g, tank, bonus)
        with_bonus = ((0, 1), 0.9) if name == 'build' else ((1, 1), 1.0)
        assert state(g) == ((1, 1), 1.0), (name, 'made, not linked', state(g))
        g.call(TANK_REFILL, ecx=tank)
        assert state(g) == with_bonus, (name, 'spawn', state(g))
        lists_emptied(g)
        g.call(TANK_REFILL, ecx=tank)
        assert state(g) == with_bonus, (name, 'respawn', state(g))
        lists_emptied(g)
        load_tank(g, tank, b'')
        assert state(g) == with_bonus, (name, 'world load', state(g))
        g.step(*TANK_UNMADE, ecx=tank)
        made(g, tank, {})
        lists_emptied(g)
        g.call(TANK_REFILL, ecx=tank)
        assert state(g) == ((1, 1), 1.0), (name, 'a new tank without bonuses', state(g))
    print(f'Tank modifiers kit {kit}: a pack\'s +3 kg weight limit and -10 % energy cost count for its holder\'s kit from '
          'its spawn and world load, once a life, none after it is destroyed (31.5 kg not overburdened, 33 kg is); '
          'the original counts none: PASS')


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    for kit in (0, 2):
        check_tank_modifiers(original, patched, kit)
        check_deep_breaths(patched, kit)
        check_steady_breath(patched, kit)
        check_oxygen_rush(patched, kit)
        check_dexterous_hands(patched, kit)
        check_sapper(patched, kit)
        check_rearm(patched, kit)
        check_blast_drill(patched, kit)
        check_bear_trap(patched, kit)


if __name__ == '__main__':
    main()
