#!/usr/bin/env python3
"""Patch 626 (mission_hands): the work of a mission man's hands, and his gun out of the picture
(docs/notes/client_patch.md), with patches 606 and 608, which it goes by.

    python check_mission_hands_026g.py <original survarium.exe>

Requires Python `unicorn`. The man and the match are check_calm_walk_026g.py's and check_calm_hold_026g.py's; the
renderer is check_artefact_carry_026g.py's.

1. A man who was given a job plays its motion, calm or not; one who crouches in place or stands does, one who walks
   does not. A job's motion is played whichever way it was made for: a player unties a man from where he holds him.
2. Under a motion with the gun out of the picture both his hands and their fingers leave it, though he is not calm,
   and no clip's word calls them to it. They go back when the job is over.
3. A man whose gun is put away has it out of the scene while he lives, and has it again when told.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX

import check_artefact_carry_026g as carry
import check_calm_hold_026g as hold
import check_calm_walk_026g as walk
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

GUN_AWAY = 16
STANDS, SQUATS, PUTS_AWAY = range(3)
# A held motion of a standing man, one of a crouched man, and one with the gun away.
ROWS = b"".join(struct.pack("<3BH3B4x", what, slot, 0xFF, 0, 0xFF, 0, 0)
                for what, slot in ((4, walk.SIT), (4 | walk.OF_A_CROUCHED_MAN, walk.SQUAT), (4 | GUN_AWAY, walk.SIT)))
MISSION = rule.mission(1, 1, motions=ROWS)
# What each place was given to do (the row, since when) and whose guns are put away are near the end of the rule's state.
JOB = 5                                  # the bytes of one place's job
WEAPON_SITE, DRAWN, SKIPPED = 0x2477C8, 0x2477CE, 0x2477DF
RENDERER = 0x41000000
RENDERS = (0x21CD0, 0x21F40, 0x22280)             # the scene's add, remove and update of a model


def with_job(state, motion):
    """The rule's `state` with the man given that motion to play."""
    at = len(state) - rule.NIGHT - rule.LIGHT - rule.DIRECTED - rule.EASES - rule.KEPT - rule.MUSIC - rule.STOWED - rule.JOBS + JOB * walk.PLACE
    return state[:at] + struct.pack("<BI", motion + 1, walk.TOLD_AT) + state[at + JOB:]


def stowed(state, place):
    """The rule's `state` with the gun of the man at `place` put away."""
    at = len(state) - rule.NIGHT - rule.LIGHT - rule.DIRECTED - rule.EASES - rule.KEPT - rule.MUSIC - rule.STOWED
    return state[:at] + (1 << place).to_bytes(rule.STOWED, "little") + state[at + rule.STOWED:]


def the_jobs(stock, games):
    plays = (walk.MOTIONS, walk.SIT, 0, 1.0, 0)
    for calmness in ("tense", "calm"):
        stands, squats = games[calmness, STANDS], games[calmness, SQUATS]
        stands.plays(walk.STOOD)
        held = stands.picks(False, time=60_000)[1]
        assert set(held) == {"motion 3 eye", "motion 3 body"}, (calmness, held)
        assert stands.is_asked_again(False, 60_000), calmness
        stands.plays(plays)
        assert not stands.is_asked_again(False, 60_000), calmness
        squats.plays(walk.SAT_LOW)
        held = squats.picks(False, time=60_000, crouched=True)[1]
        assert set(held) == {"motion crouched 0 eye", "motion crouched 0 body"}, (calmness, held)
    stock.plays(walk.STOOD)
    games["tense", STANDS].plays(walk.STOOD)
    assert games["tense", STANDS].picks(True) == stock.picks(True)
    games["tense", SQUATS].plays(walk.STOOD)
    held = games["tense", SQUATS].picks(False, time=60_000)[1]
    assert set(held) == {"motion crouched 0 eye", "motion crouched 0 body"}, held
    print("ok: a man plays the motion of the job that he was given, calm or not, in place; one who walks does not")


def the_hands(tense, busy):
    plays, leaving = ((walk.MOTIONS, walk.SIT, 0, 1.0, event) for event in (0, walk.ENDS))
    both = lambda game, target, previous, end: all(
        game.ways(hand) == ((target[0], previous[0], end), (target[1], previous[1], end)) for hand in (hold.LEFT, hold.RIGHT))
    aiming, free = (hold.AIMING, hold.AIMING), (hold.FREE, hold.FINGERS_FREE)
    for hand in (hold.LEFT, hold.RIGHT):
        busy.is_at(hand, hold.AIMING)
    busy.tick((plays,))
    assert both(busy, free, aiming, 5000 + hold.LONG), [busy.ways(hand) for hand in (0, 1)]
    for hand in (hold.LEFT, hold.RIGHT):
        busy.hears(hold.SAYS_AIMING, hand)
    assert both(busy, free, aiming, 5000 + hold.LONG), [busy.ways(hand) for hand in (0, 1)]
    for hand in (hold.LEFT, hold.RIGHT):
        tense.is_at(hand, hold.FREE, hold.AIMING)
        tense.fingers_are_at(hand, hold.FINGERS_FREE, hold.AIMING)
    tense.tick((leaving, walk.RAN))
    assert both(tense, aiming, free, 5000 + hold.LONG), [tense.ways(hand) for hand in (0, 1)]
    print("ok: under a motion with the gun out of the picture both hands leave it and hear no clip, and go back after it")


class Scene(carry.Run):
    """The man's gun in a scene, on check_artefact_carry_026g.py's renderer."""

    def __init__(self, game):
        self.game, self.emu, self.rendered = game, game.emu, []
        self.emu.mem_map(RENDERER, 0x201000, UC_PROT_ALL)
        free = iter(range(walk.MAN + 0xD0000, walk.MAN + 0x100000, 0x6000))
        world, client, model = next(free), next(free), next(free)
        self.instance = next(free)
        for at, value in ((walk.PLAYER + 0xF474, world), (world + 0x9C, client), (client + 0x5360, RENDERER),
                          (RENDERER + 0x200064, next(free)), (walk.GUN + 0x1810, model), (walk.GUN + 0x180C, world),
                          (model + 0x108, self.instance)):
            game.word(at, value)
        self.emu.mem_write(walk.GUN + 0x660, struct.pack("<16f", *carry.IDENTITY))
        self.emu.mem_write(self.instance + 0x10D, b"\1")
        self.read = game.read
        for at in RENDERS:
            self.emu.hook_add(UC_HOOK_CODE, self.fixture, begin=at, end=at)

    def draws(self):
        """The man's draw up to his gun; whether the game draws it, and whether it is in the scene."""
        sp = hide.STACK + 0x9000
        frame, matrix = hide.STACK + 0x6000, hide.STACK + 0x7000
        self.emu.mem_write(matrix, struct.pack("<16f", *carry.IDENTITY))
        self.game.run(WEAPON_SITE, (DRAWN, SKIPPED), sp, {**hide.GAME, UC_X86_REG_EBX: walk.PLAYER,
                                                          UC_X86_REG_EAX: matrix, UC_X86_REG_EBP: frame})
        assert self.game.stopped in (DRAWN, SKIPPED), hex(self.game.stopped or 0)
        return self.game.stopped == DRAWN, self.emu.mem_read(self.instance + 0x10D, 1) == b"\1"


def the_gun(game, told_to_stow, told_to_take, another):
    scene = Scene(game)
    assert scene.draws() == (True, True)
    for state, seen in ((told_to_stow, False), (another, True), (told_to_stow, False), (told_to_take, True)):
        game.load(state)
        assert scene.draws() == (seen, seen), (scene.draws(), seen)
    print("ok: a man's gun that is put away is out of the scene, and back in it when told; another's stays")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    stock = walk.Game(original)
    plain = stock.serialize()
    states = {"tense": walk.IS_TENSE, "calm": walk.IS_CALM}
    games = {(calmness, motion): walk.Game(exe, *MISSION, world=plain + with_job(state, motion))
             for calmness, state in states.items() for motion in (STANDS, SQUATS)}
    the_jobs(stock, games)
    tense, busy = (hold.Game(exe, *MISSION, world=plain + state)
                   for state in (walk.IS_TENSE, with_job(walk.IS_TENSE, PUTS_AWAY)))
    the_hands(tense, busy)
    game = walk.Game(exe, *MISSION, world=plain + walk.IS_TENSE)
    the_gun(game, plain + stowed(walk.IS_TENSE, walk.PLACE), plain + walk.IS_TENSE,
            plain + stowed(walk.IS_TENSE, walk.PLACE + 1))


if __name__ == "__main__":
    main()
