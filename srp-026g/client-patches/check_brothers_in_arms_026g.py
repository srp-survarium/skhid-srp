#!/usr/bin/env python3
"""Brothers in Arms (342, patch 94; docs/notes/medical-skills.md) on the game's own hit path, in
Unicorn on the built exe.

    python check_brothers_in_arms_026g.py <original survarium.exe>

A hit enters a player as the game deals it: base_player::hit, the hit receiver's vtable +24h (a
bullet's from try_pierce 0x32DA3A, a blast's from explode 0x33988C) or +20h (a trap's from
hit_victim 0x304B66, a damage zone's, the Sponge's cloud), with the arguments those callers give.
The game builds the hit (hit_info::hit_info 0x32B9F0: the attacker's place at +44h, the initiator
at +20h), runs hit_impl 0x2D9B90 and damage_model::hit_body_part 0x2E5080 with the patches' chain
at 0x2E50C7, and the damage hit_by_type 0x329FF0 is handed is read at its entry. The victim (place
0) has the skill; its teammate is at place 1, an enemy at place 3.

- A teammate's bullet late in a match (its id, the manager's count of bullets fired, 4321): half.
- An enemy's bullet whose id is the teammate's place (1): whole.
- A teammate's grenade (grenade_core's inflictor, id FFFFFFFFh): half.
- A teammate's trap (no initiator): half.
- Free for All (each player's team 4 + place): a bullet and a grenade of another player, whole.

A constructed match (the medical fixture's players, damage models and roster), not a played one.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP

import patch_026g as base
from check_artefacts_026g import PLAYER, KITS
from check_medical_skills_026g import MedicalGame, bits, close

HIT_BULLET = 0x2D9A60          # base_player::hit, vtable +24h: thiscall (time, attacker, bone, kind, damage,
                               # piercing, initiator, &position, _, item), `ret 28h`
HIT_OTHER = 0x2D9AE0           # base_player::hit, vtable +20h: thiscall (time, attacker, part, kind, damage,
                               # piercing, initiator, item), `ret 20h`
HIT_BY_TYPE = 0x329FF0         # body_part_parameters::hit_by_type (pool, id, hit, &damage, &piercing)
BULLET_VTABLE = 0xA19160       # survarium::bullet: slot 0 returns this
INFLICTOR_VTABLE = 0xA13FB8    # grenade_core's hit_inflictor: slot 0 0x300040, no bullet
GRENADE_SET_VTABLE = 0xA0B56C
TRAP_SET_VTABLE = 0xA044D4
RANGED, SLASH, EXPLOSIVE = 0, 2, 3
BROTHERS = 1 << 21             # modifier 43, its three bits at 21
TIME = 600_000                 # ten minutes in
DAMAGE = 0.8


class Match:
    def __init__(self, data, teams):
        """The victim at place 0 with the skill, players at places 1 and 3; `teams` theirs."""
        self.g = g = MedicalGame(data)
        g.ranks(BROTHERS)
        g.word(KITS + 0x45EC, teams[0])
        self.players = {0: PLAYER, 1: g.player(1, teams[1], (1, 0, 0)), 3: g.player(3, teams[3], (2, 0, 0))}
        g.word(g.read(PLAYER + 0x2E0) + 0x32C, 0xFFFFFFFF)   # no spawn invulnerability
        # The hit model's bones (+120h, 6Ch each), bone 0's hit part named at +4Ch.
        hit_model, bones, name = g.block(0x200), g.block(0x6C), g.block(16)
        g.emu.mem_write(name, b'body\0')
        g.word(bones + 0x4C, name)
        g.word(hit_model + 0x120, bones)
        g.word(PLAYER + 0x498, hit_model)
        self.bone, self.part, self.position = 0, bones, g.block(12)
        self.handed = None
        g.emu.hook_add(UC_HOOK_CODE, self.hit_by_type, begin=HIT_BY_TYPE, end=HIT_BY_TYPE)

    def hit_by_type(self, emu, address, size, _):
        esp = emu.reg_read(UC_X86_REG_ESP)
        self.handed = (self.g.read(esp + 8), self.g.float(self.g.read(esp + 0x10)))
        emu.emu_stop()

    def owner(self, place):
        """A player's bullet owner, a hit's attacker (player +110h: +4 its place)."""
        return self.players[place] + 0x110

    def deal(self, va, args):
        self.handed = None
        self.g.call(va, args, ecx=PLAYER + 0x118)
        assert self.handed is not None, 'the hit never reached hit_by_type'
        return self.handed

    def bullet(self, place, id):
        """try_pierce's hit (0x32DA00..0x32DA3A): the bullet is its initiator, its shooter the attacker."""
        g = self.g
        bullet = g.block(0x90)
        g.word(bullet, BULLET_VTABLE)
        g.word(bullet + 4, id)
        g.word(bullet + 8, self.owner(place))
        g.word(bullet + 0x60, TIME)
        return self.deal(HIT_BULLET, (TIME, g.read(bullet + 8), self.bone, RANGED, bits(DAMAGE), bits(0.3),
                                      bullet, self.position, 0, 0))

    def grenade(self, place):
        """explode's hit (0x339853..0x33988C): grenade_core's inflictor is its initiator, its instigator
        (+8) the attacker, its set (+0Ch) the item; the piercing 1.0."""
        g = self.g
        inflictor, grenades = g.block(0x20), g.block(0x300)
        g.word(grenades, GRENADE_SET_VTABLE)
        g.word(inflictor, INFLICTOR_VTABLE)
        g.word(inflictor + 4, 0xFFFFFFFF)
        g.word(inflictor + 8, self.owner(place))
        g.word(inflictor + 0xC, grenades)
        return self.deal(HIT_BULLET, (TIME, g.read(inflictor + 8), self.bone, EXPLOSIVE, bits(DAMAGE), bits(1.0),
                                      inflictor, self.position, 0, g.read(inflictor + 0xC)))

    def trap(self, place):
        """hit_victim's hit (0x304B2E..0x304B66): its owner's bullet owner the attacker (on_enter
        0x304C87), no initiator, the set the item."""
        g = self.g
        traps = g.block(0x300)
        g.word(traps, TRAP_SET_VTABLE)
        return self.deal(HIT_OTHER, (TIME, self.owner(place), self.part, SLASH, bits(DAMAGE), bits(0.3), 0, traps))


def check(data):
    team = Match(data, {0: 0, 1: 0, 3: 1})
    late = 4321
    assert team.bullet(1, late)[0] == late, 'the bullet is its own hit id'
    close(team.bullet(1, late)[1], DAMAGE / 2)
    print(f'  ok a teammate\'s bullet number {late}: half')
    close(team.bullet(3, 1)[1], DAMAGE)
    print('  ok an enemy\'s bullet number 1 (the teammate\'s place): whole')
    id, damage = team.grenade(1)
    assert id == 0xFFFFFFFF, hex(id)
    close(damage, DAMAGE / 2)
    print('  ok a teammate\'s grenade: half')
    close(team.trap(1)[1], DAMAGE / 2)
    print('  ok a teammate\'s trap: half')

    ffa = Match(data, {0: 4, 1: 5, 3: 7})
    close(ffa.bullet(1, 1)[1], DAMAGE)
    close(ffa.grenade(1)[1], DAMAGE)
    print('  ok Free for All, another player\'s bullet and grenade: whole')


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    print('Brothers in Arms (patched exe, base_player::hit to hit_by_type)')
    check(patched)


if __name__ == '__main__':
    main()
