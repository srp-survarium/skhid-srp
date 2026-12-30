#!/usr/bin/env python3
"""Brothers in Arms (342, patch 94; docs/notes/medical-skills.md) on the game's own hit path, in
Unicorn on the built exe.

    python check_brothers_in_arms_026g.py <original survarium.exe>

A hit enters a player as the game deals it: base_player::hit, the hit receiver's vtable +24h (a
bullet's from try_pierce 0x32DA3A, a blast's from explode 0x33988C) or +20h (a trap's from
hit_victim 0x304B66, a damage zone's, the Sponge's cloud), with the arguments those callers give.
What the hit does to the part, and the id it is counted by, are read after it (a_hit_026g.py). The
victim (place 0) has the skill; its teammate is at place 1, an enemy at place 3.

- A teammate's bullet late in a match (its id, the manager's count of bullets fired, 4321): half.
- An enemy's bullet whose id is the teammate's place (1): whole.
- A teammate's grenade (grenade_core's inflictor, id FFFFFFFFh): half.
- A teammate's trap (no initiator): half.
- Free for All (each player's team 4 + place): a bullet and a grenade of another player, whole.

A constructed match (the medical fixture's players, damage models and roster), not a played one.
"""
import struct
import sys

import patch_026g as base
from a_hit_026g import EXPLOSIVE, HIT_BONE, HIT_PART, RANGED, SLASH, Victim
from check_artefacts_026g import PLAYER, KITS, STACK
from check_medical_skills_026g import MedicalGame, bits, close

BULLET_VTABLE = 0xA19160       # survarium::bullet: slot 0 returns this
INFLICTOR_VTABLE = 0xA13FB8    # grenade_core's hit_inflictor: slot 0 0x300040, no bullet
GRENADE_SET_VTABLE = 0xA0B56C
TRAP_SET_VTABLE = 0xA044D4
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
        self.victim = Victim(g.emu, PLAYER, STACK - 0x100, g.pools[PLAYER])
        for place, player in self.players.items():
            self.victim.match.plays(place, player)
        # The hit model's bones (+120h, 6Ch each), bone 0's hit part named at +4Ch.
        hit_model, bones, name = g.block(0x200), g.block(0x6C), g.block(16)
        g.emu.mem_write(name, b'body\0')
        g.word(bones + 0x4C, name)
        g.word(hit_model + 0x120, bones)
        g.word(PLAYER + 0x498, hit_model)
        self.bone, self.part, self.position = 0, bones, g.block(12)

    def owner(self, place):
        """A player's bullet owner, a hit's attacker (player +110h: +4 its place)."""
        return self.players[place] + 0x110

    def deal(self, va, args):
        """The ids a part has counted hits by, and what this one did to it."""
        damage, part = self.victim.deal(va, 'body', *args), self.victim.parts['body']
        assert damage is not None, 'the hit never reached the part'
        return [self.g.read(at) for at in range(self.g.read(part + 0xDC), self.g.read(part + 0xE0), 8)], damage

    def bullet(self, place, id):
        """try_pierce's hit (0x32DA00..0x32DA3A): the bullet is its initiator, its shooter the attacker."""
        g, match = self.g, self.victim.match
        bullet = match.bullet(match.item())
        g.word(bullet, BULLET_VTABLE)
        g.word(bullet + 4, id)
        g.word(bullet + 8, self.owner(place))
        g.word(bullet + 0x60, TIME)
        return self.deal(HIT_BONE, (TIME, g.read(bullet + 8), self.bone, RANGED, bits(DAMAGE), bits(0.3),
                                      bullet, self.position, 0, 0))

    def grenade(self, place):
        """explode's hit (0x339853..0x33988C): grenade_core's inflictor is its initiator, its instigator
        (+8) the attacker, its set (+0Ch) the item; the piercing 1.0."""
        g = self.g
        inflictor, grenades = g.block(0x20), g.block(0x300)
        g.word(grenades, GRENADE_SET_VTABLE)
        g.word(grenades + 0x250, g.read(self.players[place] + 0x10C))
        g.word(inflictor, INFLICTOR_VTABLE)
        g.word(inflictor + 4, 0xFFFFFFFF)
        g.word(inflictor + 8, self.owner(place))
        g.word(inflictor + 0xC, grenades)
        return self.deal(HIT_BONE, (TIME, g.read(inflictor + 8), self.bone, EXPLOSIVE, bits(DAMAGE), bits(1.0),
                                      inflictor, self.position, 0, g.read(inflictor + 0xC)))

    def trap(self, place):
        """hit_victim's hit (0x304B2E..0x304B66): its owner's bullet owner the attacker (on_enter
        0x304C87), no initiator, the set the item."""
        g = self.g
        traps = g.block(0x300)
        g.word(traps, TRAP_SET_VTABLE)
        return self.deal(HIT_PART, (TIME, self.owner(place), self.part, SLASH, bits(DAMAGE), bits(0.3), 0, traps))


def check(data):
    team = Match(data, {0: 0, 1: 0, 3: 1})
    late = 4321
    ids, damage = team.bullet(1, late)
    assert ids == [late], 'the bullet is its own hit id'
    close(damage, DAMAGE / 2)
    print(f'  ok a teammate\'s bullet number {late}: half')
    close(team.bullet(3, 1)[1], DAMAGE)
    print('  ok an enemy\'s bullet number 1 (the teammate\'s place): whole')
    ids, damage = team.grenade(1)
    assert ids == [late, 1], 'a grenade is not counted'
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
    print('Brothers in Arms (patched exe, whole hits)')
    check(patched)


if __name__ == '__main__':
    main()
