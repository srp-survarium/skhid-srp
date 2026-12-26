#!/usr/bin/env python3
"""Patch 621 (mission_own_fire): a mission's rule counts what each player's fire takes off the men of his own side
(docs/notes/client_patch.md).

    python check_mission_own_fire_026g.py <original survarium.exe>

Requires Python `unicorn`. The two players of check_mission_squad_026g.py and a friend of theirs, a body. The game's own
generate_hit_event (0x2D9F40) runs whole, as for every hit that took health; the rule's sums are read from the bytes
that the game saves.

1. A player's bullet on the friend adds its pain to what struck him, in ten-thousandths of a pool, by body and player;
   a hit with no bullet (a grenade, a trap) to what burst near him.
2. Nothing is added for a hit on the other team, on a player, by a body, or in another match.
3. A game that loads the world has the same sums.
"""
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_ECX

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import patch_026g as base

HIT_EVENT = 0x2D9F40                     # ecx the victim; 7 arguments; ret 1Ch
FRIEND = 5
# The rule's bytes end with these sums (mission_rule::Layout): each place, each ranked player, struck and burst.
RANKED, SUM = 4, struct.Struct("<2H")
FRIENDLY = rule.PLACES * RANKED * SUM.size
BY_BULLET, BY_BURST = 0, 1


class Game(squad.Squad):
    def __init__(self, exe, entries=squad.MISSION):
        super().__init__(exe, *entries)
        self.word(self.at(FRIEND, 0x118), squad.TRANSFORM)
        self.word(self.at(FRIEND, squad.CORE_OF), respawn.CORE)

    def hit(self, victim, by, bullet=True, pain=0.25):
        """A hit of the player of `by` that took `pain` pools off the man at `victim`."""
        sp = hide.STACK + 0x9000
        number = lambda value: struct.unpack("<I", struct.pack("<f", value))[0]
        arguments = (5000, by, victim, number(0.5), number(pain), squad.BULLET_AT if bullet else 0, 1)
        self.emu.mem_write(sp, struct.pack("<8I", respawn.RETURN, *arguments))
        self.run(HIT_EVENT, (respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: self.at(victim, 0)})
        assert self.stopped == respawn.RETURN, hex(self.stopped or 0)

    def sums(self):
        """What is not zero of the rule's sums: (the body, the player's rank, how) -> units."""
        behind = rule.WORN + rule.SPOKEN + rule.JOBS + rule.STOWED + rule.MUSIC + rule.KEPT + rule.EASES + rule.DIRECTED + rule.LIGHT + rule.NIGHT
        state = self.serialize()[-FRIENDLY - behind:-behind]
        found = {}
        for place in range(rule.PLACES):
            for rank in range(RANKED):
                pair = SUM.unpack_from(state, (place * RANKED + rank) * SUM.size)
                found.update({(place, rank, how): units for how, units in enumerate(pair) if units})
        return found


def counts(exe):
    game = Game(exe)
    assert game.sums() == {}
    second = 1                                       # the mate's rank: the players are at places 0 and 3
    game.hit(FRIEND, squad.MATE)
    assert game.sums() == {(FRIEND, second, BY_BULLET): 2500}, game.sums()
    game.hit(FRIEND, squad.MATE)
    game.hit(FRIEND, squad.MATE, bullet=False, pain=0.5)
    game.hit(FRIEND, squad.FALLEN, pain=0.1)
    said = {(FRIEND, second, BY_BULLET): 5000, (FRIEND, second, BY_BURST): 5000, (FRIEND, 0, BY_BULLET): 1000}
    assert game.sums() == said, game.sums()
    print("ok: a player's fire on a friend is counted by body and player, a bullet apart from a burst")

    game.hit(squad.FOE, squad.MATE)                  # the other team
    game.hit(squad.FALLEN, squad.MATE)               # a player
    game.hit(squad.MATE, squad.MATE)                 # himself
    game.hit(squad.FALLEN, FRIEND)                   # by a body
    assert game.sums() == said, game.sums()
    print("ok: nothing is counted of a hit on the other team or on a player, or by a body")

    other = Game(exe)
    other.load(game.serialize())
    assert other.sums() == said, other.sums()
    print("ok: a game that loads the world has the sums")


def in_another_match(exe):
    game = Game(exe, entries=())
    before = game.serialize()
    game.hit(FRIEND, squad.MATE)
    assert game.serialize() == before
    print("ok: in another match nothing is counted")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    counts(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
