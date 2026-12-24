#!/usr/bin/env python3
"""Patch 608 (calm_hold): where a calm man of a mission has his left hand (docs/notes/client_patch.md).

    python check_calm_hold_026g.py <original survarium.exe>

Requires Python `unicorn`. The man and the match are check_calm_walk_026g.py's; here his gun has its
hand solver and its finger corrector too. His tick (0x2DAAD3) and the two words of a clip about a hand
(0x392D90, 0x390AC0) run in the original and in the build, with the game's own changes of a target.

1. A calm man who plays a calm clip has his left hand sent to the lobby's place over the game's 300 ms,
   its fingers too, and that place is the hold of his gun, on the bone of its aiming place, a hand's
   joints each. His right hand and every other place stay.
2. The clip's "aiming place" is not heard while the hand is there; its "reload" is, and nothing is
   heard otherwise by the right hand.
3. The hand goes back over 300 ms when he is calm no more, aims, crouches or his gun is at work. One
   that a reload has at a third place is not called back.
4. The place is written again in every step while the hand is at it or on its way back, for the game
   fills it anew when it loads a world.
5. In the original's state stay a gun without a hold, a man who is not calm, and everyone in another
   match, where a hand at the lobby's place hears its clips.
"""
import re
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_EAX

import check_calm_walk_026g as walk
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

HAND_WORD, FINGERS_WORD = 0x392D90, 0x390AC0     # (the solver or the corrector, the hand, now); EAX the clip's word
HANDS_TABLE = 0xA04C34
GUN, ENTRY, HELD = walk.GUN, walk.MAN + 0xA0000, walk.MAN + 0xB0000
SOLVER, CORRECTOR = GUN + 0x1A20, GUN + 0x20F0
PLACES, PLACE_SIZE, HAND_SIZE = 8, 0x64, 0x33C   # a hand's places: four for the first view, four for the third
SETS, SET_SIZE, FINGERS_SIZE = 4, 0x3C0, 0x130C
AIMING, RELOAD, LOBBY = 0, 1, 3
LEFT, RIGHT = 0, 1
SAYS_AIMING, SAYS_RELOAD = (4, 2), (6, 4)        # a clip's word to the solver, to the corrector
BONE = 7
LONG = 300
AK, NO_HOLD = 306, 9999
RELOADS = 4

SOURCE = Path(__file__).parent / "rust/patches/src/calm_hold/holds.rs"


def the_table():
    """The AK's row and the joints, as the source has them: ((turn, place), [(turn, place)] of the fingers)."""
    text = SOURCE.read_text(encoding="utf-8")
    numbers = [[float(x) for x in row.split(",")] for row in re.findall(r"\[(-?\d[-\d., ]*)\]", text)]
    joints = numbers[:15]
    row = [[float(x) for x in numbers_.split(",")] for numbers_ in
           re.findall(r"\[(-?\d[-\d., ]*)\]", text[text.index("// AK-74N"):])][1:18]
    return (row[0], row[1]), list(zip(row[2:], joints))


def turned(turn, vector):
    """`vector` by the unit quaternion, w first."""
    w, *axis = turn
    cross = lambda a, b: [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    twice = [2 * x for x in cross(axis, vector)]
    return [v + w * t + c for v, t, c in zip(vector, twice, cross(axis, twice))]


def matrix(turn, place):
    rows = [turned(turn, axis) for axis in ((1, 0, 0), (0, 1, 0), (0, 0, 1))]
    return [x for row in rows for x in (*row, 0)] + [*place, 1]


class Game(walk.Game):
    """The match with the man; his gun of the item `gun` has places for his hands."""

    def __init__(self, exe, *entries, gun=AK, **more):
        super().__init__(exe, *entries, **more)
        # what check_calm_walk has inside the gun goes elsewhere, for the hands are there
        old = [self.read(GUN + 0x278), self.posture, self.read(GUN + 0x330)]
        new = [HELD + 0x1000 * at for at in range(3)]
        for was, now in zip(old, new):
            self.emu.mem_write(now, bytes(self.emu.mem_read(was, 0x200)))
        self.word(GUN + 0x278, new[0])
        self.word(new[0] + 0x20, new[1])
        self.word(GUN + 0x330, new[2])
        self.posture, self.gun_state = new[1:]
        self.word(GUN + 0x1820, HANDS_TABLE)
        self.word(GUN + 0x10 + 0x25C, ENTRY)
        self.emu.mem_write(ENTRY, struct.pack("<H", gun))
        self.fills()
        for hand in (LEFT, RIGHT):
            self.is_at(hand, AIMING)

    def fills(self):
        """The game fills the places from the gun's model: each another here."""
        for hand in (LEFT, RIGHT):
            for place in range(PLACES):
                at = SOLVER + HAND_SIZE * hand + PLACE_SIZE * place
                self.emu.mem_write(at, struct.pack("<8I16f2H", *[0x11] * 8, *[hand * 100 + place + x / 16 for x in range(16)],
                                                   BONE + hand, 0))
            for fingers in range(SETS):
                self.emu.mem_write(CORRECTOR + FINGERS_SIZE * hand + SET_SIZE * fingers,
                                   struct.pack("<240f", *[hand * 1000 + fingers * 300 + x for x in range(240)]))
        self.filled = self.places()

    def places(self):
        """Every place and set of fingers, by (what, hand, its number)."""
        out = {}
        for hand in (LEFT, RIGHT):
            for place in range(PLACES):
                out["place", hand, place] = bytes(self.emu.mem_read(SOLVER + HAND_SIZE * hand + PLACE_SIZE * place, PLACE_SIZE))
            for fingers in range(SETS):
                out["fingers", hand, fingers] = bytes(
                    self.emu.mem_read(CORRECTOR + FINGERS_SIZE * hand + SET_SIZE * fingers, SET_SIZE))
        return out

    def changed(self):
        return {name for name, value in self.places().items() if value != self.filled[name]}

    def is_at(self, hand, target, previous=None, end=0):
        previous = target if previous is None else previous
        at = SOLVER + HAND_SIZE * hand
        for field, value in ((0x320, end), (0x330, target), (0x334, previous), (0x338, LONG)):
            self.word(at + field, value)
        at = CORRECTOR + FINGERS_SIZE * hand
        for field, value in ((0x12FC, end), (0x1300, LONG), (0x1304, target), (0x1308, previous)):
            self.word(at + field, value)

    def ways(self, hand=LEFT):
        """(its target, the one before, when the way ends) of the hand and of its fingers."""
        return (tuple(self.read(SOLVER + HAND_SIZE * hand + field) for field in (0x330, 0x334, 0x320)),
                tuple(self.read(CORRECTOR + FINGERS_SIZE * hand + field) for field in (0x1304, 0x1308, 0x12FC)))

    def goes(self, hand=LEFT):
        """The way of the hand, which its fingers have too."""
        of_hand, fingers = self.ways(hand)
        assert of_hand == fingers, (of_hand, fingers)
        return of_hand

    def tick(self, tree, time=5000, state=walk.IDLE, **more):
        self.plays(*tree)
        self.word(self.gun_state + 0x124, state)
        self.is_asked_again(False, time, **more)

    def hears(self, words, hand=LEFT, time=5010):
        """A clip's word to the hand and to its fingers."""
        for at, of, word in ((HAND_WORD, SOLVER, words[0]), (FINGERS_WORD, CORRECTOR, words[1])):
            sp = hide.STACK + 0x9000
            self.emu.mem_write(sp, struct.pack("<4I", rule.respawn.RETURN, of, hand, time))
            self.run(at, (rule.respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_EAX: word})
            assert self.stopped == rule.respawn.RETURN, hex(self.stopped or 0)


CALM_PLACE = {("place", LEFT, LOBBY), ("place", LEFT, LOBBY + 4), ("fingers", LEFT, LOBBY)}
CALM_TREE, OWN_TREE = (walk.STANDS_CALMLY,), (walk.STOOD,)


def the_way_there(calm):
    calm.tick(CALM_TREE)
    assert calm.goes() == (LOBBY, AIMING, 5000 + LONG), calm.goes()
    assert calm.goes(RIGHT) == (AIMING, AIMING, 0), calm.goes(RIGHT)
    assert calm.changed() == CALM_PLACE, calm.changed()
    (turn, place), fingers = the_table()
    near = lambda got, want: all(abs(a - b) < 2e-5 for a, b in zip(got, want, strict=True))
    for view in (0, 4):
        *_, bone, _ = record = struct.unpack("<8I16f2H", calm.places()["place", LEFT, LOBBY + view])
        assert near(record[8:24], matrix(turn, place)) and bone == BONE, record
    joints = struct.unpack("<240f", calm.places()["fingers", LEFT, LOBBY])
    for nth, joint in enumerate(fingers):
        assert near(joints[16 * nth:16 * nth + 16], matrix(*joint)), (nth, joints[16 * nth:16 * nth + 16])
    calm.tick(CALM_TREE, 5050)
    assert calm.goes() == (LOBBY, AIMING, 5000 + LONG), calm.goes()
    print("ok: a calm man's left hand and its fingers go to his gun's calm hold, on the bone of its aiming place, in 300 ms")


def the_words(calm, stock):
    calm.hears(SAYS_AIMING)
    assert calm.goes() == (LOBBY, AIMING, 5000 + LONG), calm.goes()
    for hand in (LEFT, RIGHT):
        for game in (calm, stock):
            game.is_at(hand, RELOAD if hand == RIGHT else LOBBY)
            game.hears(SAYS_AIMING if hand == RIGHT else SAYS_RELOAD, hand)
    assert calm.goes(RIGHT) == stock.goes(RIGHT) == (AIMING, RELOAD, 5010 + LONG), calm.goes(RIGHT)
    assert calm.goes() == stock.goes() == (RELOAD, LOBBY, 5010 + LONG), calm.goes()
    calm.is_at(RIGHT, AIMING)
    print("ok: at the calm hold a clip's \"aiming place\" is not heard, its \"reload\" is; the right hand hears all")


def the_way_back(calm, tense):
    for what, game, tree, more in (("he is calm no more", tense, CALM_TREE, {}), ("he plays his own clip", calm, OWN_TREE, {}),
                                   ("he aims", calm, CALM_TREE, {"aimed": True}),
                                   ("he crouches", calm, CALM_TREE, {"crouched": True}),
                                   ("his gun is at work", calm, CALM_TREE, {"state": RELOADS})):
        game.is_at(LEFT, LOBBY)
        game.tick(tree, 6000, **more)
        assert game.goes() == (AIMING, LOBBY, 6000 + LONG), (what, game.goes())
        game.is_at(LEFT, RELOAD)
        game.tick(tree, 6000, **more)
        assert game.goes() == (RELOAD, RELOAD, 0), (what, game.goes())
    calm.is_at(LEFT, AIMING, LOBBY, 6300)
    calm.tick(CALM_TREE, 6100)
    for target, previous, end in calm.ways():        # the game reckons the rest of a way, the two each in its own manner
        assert (target, previous) == (LOBBY, AIMING) and 6100 < end < 6100 + LONG, ("turned round", calm.ways())
    print("ok: it goes back in 300 ms when he is calm no more, plays another clip, aims, crouches or his gun is at work; "
          "a reload's hand is let be; turned round on its way it needs less")


def the_place_again(calm):
    for what, at, time, written in (("there, between two ticks", (LOBBY,), 5020, CALM_PLACE),
                                    ("on its way back", (AIMING, LOBBY, 5300), 5020, CALM_PLACE),
                                    ("back", (AIMING, LOBBY, 5010), 5020, set())):
        calm.fills()
        calm.is_at(LEFT, *at)
        before = calm.goes()
        calm.tick(OWN_TREE, time)
        assert calm.goes() == before and calm.changed() == written, (what, calm.goes(), calm.changed())
    print("ok: what the game fills anew is the calm hold again in the next step, as long as the hand has to do with it")


def the_others(calm_other_gun, tense, other, stock):
    for what, game in (("a gun without a hold", calm_other_gun), ("a man who is not calm", tense), ("another match", other),
                       ("the original", stock)):
        game.fills()
        game.is_at(LEFT, AIMING)
        game.tick(CALM_TREE)
        assert game.goes() == (AIMING, AIMING, 0) and not game.changed(), (what, game.goes(), game.changed())
        game.is_at(LEFT, LOBBY)
        game.hears(SAYS_AIMING)
        assert game.goes() == (AIMING, LOBBY, 5010 + LONG), (what, game.goes())
    print("ok: a gun without a hold, a man who is not calm and another match: the original's hands, places and words")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    stock, other = Game(original), Game(exe)
    plain = stock.serialize()
    tense, calm = (Game(exe, *rule.MISSION, world=plain + told) for told in (walk.IS_TENSE, walk.IS_CALM))
    no_hold = Game(exe, *rule.MISSION, world=plain + walk.IS_CALM, gun=NO_HOLD)
    the_way_there(calm)
    the_words(calm, stock)
    the_way_back(calm, tense)
    the_place_again(calm)
    the_others(no_hold, tense, other, stock)


if __name__ == "__main__":
    main()
