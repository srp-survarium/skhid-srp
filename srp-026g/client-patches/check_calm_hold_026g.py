#!/usr/bin/env python3
"""Patch 608 (calm_hold): how a calm man of a mission holds his weapon (docs/notes/client_patch.md).

    python check_calm_hold_026g.py <original survarium.exe>

Requires Python `unicorn`. The man and the match are check_calm_walk_026g.py's; here his gun has its
hand solver and its finger corrector too. His tick (0x2DAAD3) and the two words of a clip about a hand
(0x392D90, 0x390AC0, each through the handler by which the game calls it) run in the original and in the build, with the
game's own changes of a target.

1. A calm man who plays a calm clip has his left hand sent to the lobby's place over the game's 300 ms,
   its fingers too, and that place is the hold of his gun, on the bone of its aiming place, a hand's
   joints each. His right hand stays; its fingers go to the lobby's set, which gets the row's forefinger
   and the others as for aiming. Every other place stays.
2. The clip's "aiming place" is not heard while the hand is there; its "reload" is, and nothing is
   heard otherwise by the right hand; the right fingers do as the left hand.
3. The hand goes back over 300 ms when he is calm no more, aims, crouches or his gun is at work. One
   that a reload has at a third place is not called back.
4. The place is written again in every step while the hand is at it or on its way back, for the game
   fills it anew when it loads a world.
5. In the original's state stay a gun without a hold, a man who is not calm, and everyone in another match,
   where a hand at the lobby's place hears its clips.
6. Under a motion that has his left hand off the gun that hand and its fingers go where the clip has them, on a gun
   without a hold too, and no clip's "aiming place" is heard there. They go back to the calm place when the motion is
   over, and to the aiming one when he is calm no more, as long as his body is on its way out of the motion. A hand that
   any other clip has free is let be. Under a crouched man's motion whose row says when the hand leaves the gun
   and when it is back, it is at the gun's aiming place until then and from then on, and goes between in 300 ms.
7. The pose that is drawn: process_hands_ik runs from its hand IK to its end (0x295B00..0x295B21) on an arm
   of a small skeleton. In the original's pose the elbow is where the game's solver has it. In the build an
   AK-74U's is turned from there by its row's degrees about the line from shoulder to hand, by a share of
   them while the hand is on its way; shoulder, hand and the arm's lengths stay. The AK-74N's row has none.
8. A word to the hand of a thing that is no weapon (a battery, which a mission's case is, a medkit, a grenade: each has
   a hand solver) or of a map's animated object is the game's alone, as in the original: nothing is read of what lies
   on the heap before the thing, which here is what would be taken for a weapon's user and faults.
"""
import math
import re
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_ECX, UC_X86_REG_ESI

import check_calm_walk_026g as walk
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

# The clip events' handlers, thiscall(the object; the event, the hand), the event's time at +10h and word at +20h:
# (of the hand's solver, of the fingers' corrector). A held object's solver is at +200h, a weapon's corrector at +8D0h;
# a map's animated object (object_skeleton_visual) has them at +154h and +7D8h.
OF_HELD, OF_MAP_OBJECT = (0x2959A0, 0x298840), (0x292390, 0x2923C0)
HANDS_TABLE, PLAIN_TABLE = 0xA04C34, 0xA0B3C4
THING = walk.MAN + 0xE0000                        # a thing that is no weapon, and rubbish before it
EVENT = walk.MAN + 0xD0000
GUN, ENTRY, HELD = walk.GUN, walk.MAN + 0xA0000, walk.MAN + 0xB0000
SOLVER, CORRECTOR = GUN + 0x1A20, GUN + 0x20F0
PLACES, PLACE_SIZE, HAND_SIZE = 8, 0x64, 0x33C   # a hand's places: four for the first view, four for the third
SETS, SET_SIZE, FINGERS_SIZE = 4, 0x3C0, 0x130C
AIMING, RELOAD, LOBBY = 0, 1, 3
FREE, FINGERS_FREE = 5, 4                         # where the clip has the hand, its fingers
LEFT, RIGHT = 0, 1
SAYS_AIMING, SAYS_RELOAD = (4, 2), (6, 4)        # a clip's word to the solver, to the corrector
BONE = 7
LONG = 300
AK, SHORT_AK, NO_HOLD = 306, 13, 9999
FOREFINGER = slice(3, 6)                         # of a hand's fifteen joints
HANDS_PLACED, HANDS_DONE = 0x295B00, 0x295B21    # process_hands_ik from its hand IK to its last pop
ARM = walk.MAN + 0xC0000                         # the skeleton, the bones and the frame of the drawn pose
RELOADS = 4

SOURCE = Path(__file__).parent / "../crates/calm-hold/src/lib.rs"


def the_table():
    """The AK's row and the joints, as the source has them: ((turn, place), [(turn, place)] of the left fingers,
    [(turn, place)] of the right forefinger)."""
    text = SOURCE.read_text(encoding="utf-8")
    numbers = [[float(x) for x in row.split(",")] for row in re.findall(r"\[(-?\d[-\d., ]*)\]", text)]
    joints, forefinger = numbers[:15], numbers[15:18]
    row = [[float(x) for x in numbers_.split(",")] for numbers_ in
           re.findall(r"\[(-?\d[-\d., ]*)\]", text[text.index("// AK-74N"):])][1:21]
    return (row[0], row[1]), list(zip(row[2:17], joints)), list(zip(row[17:], forefinger))


def elbow_of(gun):
    """The degrees by which the row of `gun` turns the elbow, as the source has them."""
    row = re.split(rf"&\[{gun}(?:, \d+)*\],", SOURCE.read_text(encoding="utf-8"))[1]
    return float(re.search(r"^        (-?\d+\.\d+),$", row, re.M)[1])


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
        self.word(GUN + 8, walk.PLAYER)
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
        self.fingers_are_at(hand, target, previous, end)

    def fingers_are_at(self, hand, target, previous=None, end=0):
        previous = target if previous is None else previous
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

    def says(self, handler, thing, word, hand, time):
        """A clip's event to one of `thing`'s handlers."""
        self.emu.mem_write(EVENT, bytes(0x40))
        self.word(EVENT + 0x10, time)
        self.emu.mem_write(EVENT + 0x20, bytes([word]))
        sp = hide.STACK + 0x9000
        self.emu.mem_write(sp, struct.pack("<3I", rule.respawn.RETURN, EVENT, hand))
        self.run(handler, (rule.respawn.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: thing})
        assert self.stopped == rule.respawn.RETURN, hex(self.stopped or 0)

    def hears(self, words, hand=LEFT, time=5010):
        """A clip's word to the hand and to its fingers."""
        for handler, word in zip(OF_HELD, words):
            self.says(handler, GUN + 0x1820, word, hand, time)


    def draws(self, way, time=5000, right=None, arm=LEFT):
        """The drawn pose of the arm `arm` when the left hand has the way (target, previous, end) and the right one's
        fingers have the way `right`: [upper arm, forearm, hand], each where it stands in the man."""
        names = ("object_movement", "Root", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand")
        parents = (None, 0, 1, 2, 3, 1, 5, 6)
        skeleton, bones, gun_bones, frame = (ARM + 0x1000 * at for at in range(4))
        self.word(skeleton + 0x108, len(names))
        for at, (name, parent) in enumerate(zip(names, parents)):
            text = skeleton + 0x800 + 0x20 * at
            self.emu.mem_write(text, name.encode() + b"\0")
            record = skeleton + 0x110 + 0x1C * at
            children = [skeleton + 0x110 + 0x1C * child for child, of in enumerate(parents) if of == at]
            self.emu.mem_write(record, struct.pack("<3I", text, 0 if parent is None else skeleton + 0x110 + 0x1C * parent,
                                                   children[0] if children else 0))
        quarter = lambda x, y, z: [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, x, y, z, 1]
        shift = lambda x, y, z: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]
        clip = [shift(0, 1, 0), quarter(0.2, 0.4, 0.1), quarter(0.3, 0, 0), shift(0.25, 0, 0),
                shift(-0.2, 0.4, 0), quarter(0.3, 0, 0), shift(0.25, 0, 0)]
        for at, matrix_ in enumerate(clip):
            self.emu.mem_write(bones + 64 * at, struct.pack("<16f", *matrix_))
            self.emu.mem_write(gun_bones + 64 * at, struct.pack("<16f", *shift(0, 0, 0)))
        self.word(SOLVER + 0x678, 1)
        self.word(SOLVER + 0x67C, skeleton)
        for hand, bone in ((LEFT, 4), (RIGHT, 7)):
            self.is_at(hand, 5)
            self.word(SOLVER + HAND_SIZE * hand + 0x324, bone)
            self.word(SOLVER + HAND_SIZE * hand + 0x328, bone - 1)
            for place in range(PLACES):               # near the clip's hand, a turn of its own
                self.emu.mem_write(SOLVER + HAND_SIZE * hand + PLACE_SIZE * place + 0x20,
                                   struct.pack("<16f2H", *quarter(-0.05, 0.62 + 0.01 * (place % 4), 0.3), 0, 0))
        self.is_at(LEFT, *way)
        if right is not None:
            self.fingers_are_at(RIGHT, *right)
        reference = frame + 0x800
        self.word(reference, skeleton)
        sp, base_ = frame + 0x100, frame + 0x400
        self.emu.mem_write(sp, struct.pack("<8I", 0, 0, 0, 0, GUN + 0x1820, 0, GUN, 0))
        self.emu.mem_write(base_, struct.pack("<6I", 0, rule.respawn.RETURN, time, bones, gun_bones, reference))
        self.run(HANDS_PLACED, (HANDS_DONE,), sp, {**hide.GAME, UC_X86_REG_ESI: GUN + 0x1820, UC_X86_REG_EBP: base_})
        assert self.stopped == HANDS_DONE, hex(self.stopped or 0)
        first = 1 if arm == LEFT else 4                 # the bones leave object_movement out: Root is the first
        local = [struct.unpack("<16f", self.emu.mem_read(bones + 64 * at, 64)) for at in (0, first, first + 1, first + 2)]
        stands = [local[0]]
        for matrix_ in local[1:]:
            stands.append(times(matrix_, stands[-1]))
        return stands[1:]


def times(a, b):
    """The product of two row-vector 4 x 4."""
    return [sum(a[4 * row + k] * b[4 * k + column] for k in range(4)) for row in range(4) for column in range(4)]


CALM_PLACE = {("place", LEFT, LOBBY), ("place", LEFT, LOBBY + 4), ("fingers", LEFT, LOBBY)}
ALONG = {("fingers", RIGHT, LOBBY)}
CALM_TREE, OWN_TREE = (walk.STANDS_CALMLY,), (walk.STOOD,)


def the_right_hand(game, fingers):
    """His right hand is where it is for aiming, its fingers on the way `fingers`."""
    assert game.ways(RIGHT) == ((AIMING, AIMING, 0), fingers), game.ways(RIGHT)


def the_way_there(calm):
    calm.tick(CALM_TREE)
    assert calm.goes() == (LOBBY, AIMING, 5000 + LONG), calm.goes()
    the_right_hand(calm, (LOBBY, AIMING, 5000 + LONG))
    assert calm.changed() == CALM_PLACE | ALONG, calm.changed()
    (turn, place), fingers, forefinger = the_table()
    near = lambda got, want: all(abs(a - b) < 2e-5 for a, b in zip(got, want, strict=True))
    for view in (0, 4):
        *_, bone, _ = record = struct.unpack("<8I16f2H", calm.places()["place", LEFT, LOBBY + view])
        assert near(record[8:24], matrix(turn, place)) and bone == BONE, record
    joints = struct.unpack("<240f", calm.places()["fingers", LEFT, LOBBY])
    for nth, joint in enumerate(fingers):
        assert near(joints[16 * nth:16 * nth + 16], matrix(*joint)), (nth, joints[16 * nth:16 * nth + 16])
    got, aiming = ([struct.unpack("<240f", places["fingers", RIGHT, which])[16 * at:16 * at + 16] for at in range(15)]
                   for places, which in ((calm.places(), LOBBY), (calm.filled, AIMING)))
    assert got[:3] == aiming[:3] and got[6:] == aiming[6:], "the right fingers"
    for joint, want in zip(got[FOREFINGER], forefinger, strict=True):
        assert near(joint, matrix(*want)), (joint, want)
    calm.tick(CALM_TREE, 5050)
    assert calm.goes() == (LOBBY, AIMING, 5000 + LONG), calm.goes()
    print("ok: a calm man's left hand and its fingers go to his gun's calm hold, on the bone of its aiming place, "
          "in 300 ms; his right forefinger lies along the gun as its row has it, the other fingers stay as for aiming")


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
    calm.fingers_are_at(RIGHT, LOBBY)
    calm.hears(SAYS_AIMING, RIGHT)
    the_right_hand(calm, (LOBBY, LOBBY, 0))
    calm.is_at(RIGHT, AIMING)
    print("ok: at the calm hold a clip's \"aiming place\" is not heard, its \"reload\" is; the right hand hears all, its fingers do as "
          "the left hand")


def the_way_back(calm, tense):
    for what, game, tree, more in (("he is calm no more", tense, CALM_TREE, {}), ("he plays his own clip", calm, OWN_TREE, {}),
                                   ("he aims", calm, CALM_TREE, {"aimed": True}),
                                   ("he crouches", calm, CALM_TREE, {"crouched": True}),
                                   ("his gun is at work", calm, CALM_TREE, {"state": RELOADS})):
        game.is_at(LEFT, LOBBY)
        game.fingers_are_at(RIGHT, LOBBY)
        game.tick(tree, 6000, **more)
        assert game.goes() == (AIMING, LOBBY, 6000 + LONG), (what, game.goes())
        the_right_hand(game, (AIMING, LOBBY, 6000 + LONG))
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
    calm.is_at(RIGHT, AIMING)
    for what, at, time, written in (("there, between two ticks", (LOBBY,), 5020, CALM_PLACE),
                                    ("on its way back", (AIMING, LOBBY, 5300), 5020, CALM_PLACE),
                                    ("back", (AIMING, LOBBY, 5010), 5020, set())):
        calm.fills()
        calm.is_at(LEFT, *at)
        before = calm.goes()
        calm.tick(OWN_TREE, time)
        assert calm.goes() == before and calm.changed() == written, (what, calm.goes(), calm.changed())
        calm.fills()
        calm.is_at(LEFT, AIMING)
        calm.fingers_are_at(RIGHT, *at)
        calm.tick(OWN_TREE, time)
        assert calm.changed() == (written and ALONG), (what, calm.changed())
        calm.is_at(RIGHT, AIMING)
    print("ok: what the game fills anew is the calm hold again in the next step, as long as the hand has to do with it")


def the_free_hand(waves, waves_no_hold, tense, calm, stock):
    waving, leaving = ((walk.MOTIONS, walk.SIT, 0, 1.0, event) for event in (0, walk.ENDS))
    free = lambda previous, end: ((FREE, previous, end), (FINGERS_FREE, previous, end))
    for what, game in (("his gun has a hold", waves), ("it has none", waves_no_hold)):
        game.is_at(LEFT, AIMING)
        game.tick((waving,))
        assert game.ways() == free(AIMING, 5000 + LONG), (what, game.ways())
        game.hears(SAYS_AIMING)
        assert game.ways() == free(AIMING, 5000 + LONG), (what, game.ways())
    for what, game, tree, goes_to in (
            ("the motion is over", calm, (walk.STANDS_CALMLY, leaving), LOBBY),
            ("he is calm no more", tense, (waving,), AIMING),
            ("his body is still on its way out", tense, (leaving, walk.RAN), AIMING),
            ("his gun has no hold, and he sets off", waves_no_hold, (leaving, walk.STARTS), AIMING)):
        game.is_at(LEFT, FREE)
        game.fingers_are_at(LEFT, FINGERS_FREE)
        game.tick(tree)
        assert game.ways() == ((goes_to, FREE, 5000 + LONG), (goes_to, FINGERS_FREE, 5000 + LONG)), (what, game.ways())
    for game in (tense, stock):
        game.is_at(LEFT, FREE)
        game.fingers_are_at(LEFT, FINGERS_FREE)
        game.tick(OWN_TREE)
        assert game.ways() == ((FREE, FREE, 0), (FINGERS_FREE, FINGERS_FREE, 0)), game.ways()
        game.hears(SAYS_AIMING)
        assert game.ways() == ((AIMING, FREE, 5010 + LONG), (AIMING, FINGERS_FREE, 5010 + LONG)), game.ways()
    print("ok: under a motion with a free left hand it goes where the clip has it, on any gun, and then back; one that another "
          "clip has free is let be and hears its clips")


# A crouched man's squat, his left hand free: three clips, the hand off the gun 1000 ms into the way in and on it again
# 1200 ms into the way out of 2000 ms (mission-rule, motions.rs).
SQUAT_INTO, SQUAT_OUT = walk.SQUAT + 1, walk.SQUAT + 2
SQUAT_ROWS = struct.pack("<3BHBH2Hx", 4 | walk.LEFT_FREE | walk.OF_A_CROUCHED_MAN, walk.SQUAT, SQUAT_INTO, 3000,
                         SQUAT_OUT, 2000, 1000, 1200)
SQUATS = rule.mission(1, 1, motions=SQUAT_ROWS)
ENDS_IT = 0x80                           # beside the row's number: he was told to end it


def the_hands_times(squats, ending):
    for what, game, clip, times, off in (("on the way in", squats, SQUAT_INTO, (4500, 4950, 5000), (False, False, True)),
                                         ("on the way out", ending, SQUAT_OUT, (4500, 4850, 4900), (True, True, False))):
        for time, free in zip(times, off, strict=True):
            was, fingers = (AIMING, AIMING) if free else (FREE, FINGERS_FREE)
            game.is_at(LEFT, was)
            game.fingers_are_at(LEFT, fingers)
            game.tick(((walk.MOTIONS, clip, 0, 1.0, 0),), time, crouched=True)
            goes, its = (FREE, FINGERS_FREE) if free else (AIMING, AIMING)
            assert game.ways() == ((goes, was, time + LONG), (its, fingers, time + LONG)), (what, time, game.ways())
    squats.is_at(LEFT, LOBBY)
    squats.tick(((walk.MOTIONS, SQUAT_INTO, 0, 1.0, 0),), 4500, crouched=True)
    assert squats.goes() == (AIMING, LOBBY, 4500 + LONG), squats.goes()
    print("ok: under a crouched man's squat the free hand leaves the gun and is back at the row's times, and is at its "
          "aiming place outside them, from the calm one too")


def the_motion_on_the_gun(halts, squats):
    for what, game, clip, goes_to, more in (("he stands", halts, walk.HALT, LOBBY, {}),
                                            ("he squats", squats, walk.SQUAT, AIMING, {"crouched": True})):
        previous = AIMING if goes_to == LOBBY else LOBBY
        game.is_at(LEFT, previous)
        game.tick(((walk.MOTIONS, clip, 0, 1.0, 0),), **more)
        assert game.goes() == (goes_to, previous, 5000 + LONG), (what, game.goes())
    print("ok: under a motion with the hand on the gun it is at the calm place of a standing man, at the aiming one of a crouched")


def the_others(calm_other_gun, tense, other, stock):
    for what, game in (("a gun without a hold", calm_other_gun), ("a man who is not calm", tense), ("another match", other),
                       ("the original", stock)):
        game.fills()
        for hand in (LEFT, RIGHT):
            game.is_at(hand, AIMING)
        game.tick(CALM_TREE)
        the_right_hand(game, (AIMING, AIMING, 0))
        assert game.goes() == (AIMING, AIMING, 0) and not game.changed(), (what, game.goes(), game.changed())
        game.is_at(LEFT, LOBBY)
        game.hears(SAYS_AIMING)
        assert game.goes() == (AIMING, LOBBY, 5010 + LONG), (what, game.goes())
    print("ok: a gun without a hold, a man who is not calm and another match: the original's hands, places and words")


def turned_by(before, after):
    """The degrees by which the elbow has gone round the line from shoulder to hand, which both have."""
    near = lambda a, b: all(abs(x - y) < 2e-5 for x, y in zip(a, b, strict=True))
    (shoulder, elbow, hand), (shoulder_now, elbow_now, hand_now) = before, after
    assert near(shoulder[12:15], shoulder_now[12:15]) and near(hand, hand_now), (before, after)
    minus = lambda a, b: [x - y for x, y in zip(a, b)]
    dot = lambda a, b: sum(x * y for x, y in zip(a, b))
    cross = lambda a, b: [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    line = minus(hand[12:15], shoulder[12:15])
    line = [x / math.sqrt(dot(line, line)) for x in line]
    out = []
    for at in (elbow, elbow_now):
        way = minus(at[12:15], shoulder[12:15])
        along = dot(way, line)
        out.append([x - along * y for x, y in zip(way, line)])
    assert abs(math.sqrt(dot(*[out[0]] * 2)) - math.sqrt(dot(*[out[1]] * 2))) < 2e-5, out
    return math.degrees(math.atan2(dot(line, cross(*out)), dot(*out)))


def the_other_things(calm, stock):
    """Words to what is no weapon. Before the thing lies what a weapon's solver would have 1A20h before it: a user of 1."""
    for what, handler, table, to_solver, of_target in (
            ("a held thing's hand", OF_HELD[0], PLAIN_TABLE, 0x200, 0x330),
            ("a map object's hand", OF_MAP_OBJECT[0], PLAIN_TABLE, 0x154, 0x330),
            ("a map object's fingers", OF_MAP_OBJECT[1], PLAIN_TABLE, 0x7D8, 0x1304)):
        size, part = (FINGERS_SIZE, 1) if of_target == 0x1304 else (HAND_SIZE, 0)
        wrote = False
        for hand, word in ((hand, word) for hand in (LEFT, RIGHT) for word in (SAYS_AIMING, SAYS_RELOAD)):
            after = []
            for game in (stock, calm):
                game.emu.mem_write(THING - 0x2400, struct.pack("<I", 1) * 0x900)
                game.emu.mem_write(THING, bytes(0x3200))
                game.word(THING, table)
                game.says(handler, THING, word[part], hand, 5010)
                after.append(bytes(game.emu.mem_read(THING + to_solver + size * hand, size)))
            assert after[0] == after[1], (what, hand, word, after)
            wrote = wrote or any(after[1])
        assert wrote, what   # or nothing was compared: a word that names another place than the one at rest leaves a mark
    print("ok: a word to the hand of a thing that is no weapon, or of a map's object, is the game's alone, whatever lies "
          "before it on the heap")


def the_drawn_arm(stock, calm, short, short_elsewhere):
    whole, there, on_its_way = elbow_of(SHORT_AK), (LOBBY,), (LOBBY, AIMING, 5000 + LONG)
    turn = lambda game, way, time=5000: turned_by(stock.draws(way, time), game.draws(way, time))
    assert elbow_of(AK) == 0 and abs(whole) > 1, whole
    for what, game, way, want in (("there", short, there, whole), ("aiming", short, (AIMING,), 0), ("the AK-74N", calm, there, 0),
                                  ("another match", short_elsewhere, there, 0), ("sets off", short, on_its_way, 0),
                                  ("back", short, (AIMING, LOBBY, 5000), 0), ("turned round", short, (LOBBY, LOBBY, 5100), whole)):
        assert abs(turn(game, way) - want) < 0.01, (what, turn(game, way), want)
    shares = [turn(short, on_its_way, 5000 + 50 * step) / whole for step in range(7)]
    back = [turn(short, (AIMING, LOBBY, 5000 + LONG), 5000 + 50 * step) / whole for step in range(7)]
    assert shares == sorted(shares) and 0.2 < shares[3] < 0.8, shares
    assert all(abs(there_ + back_ - 1) < 0.01 for there_, back_ in zip(shares, back)), (shares, back)
    print(f"ok: drawn at the calm hold, an AK-74U's left elbow is turned by {whole} degrees from the original's place, smoothly as "
          "the hand goes; shoulder, hand and lengths stay; an AK-74N's, an aiming hand's and another match's as the original")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    stock, other = Game(original), Game(exe)
    plain = stock.serialize()
    tense, calm = (Game(exe, *rule.MISSION, world=plain + rules) for rules in (walk.IS_TENSE, walk.IS_CALM))
    no_hold, short = (Game(exe, *rule.MISSION, world=plain + walk.IS_CALM, gun=gun) for gun in (NO_HOLD, SHORT_AK))
    the_way_there(calm)
    the_words(calm, stock)
    the_way_back(calm, tense)
    the_place_again(calm)
    waves, waves_no_hold = (Game(exe, *walk.MISSION, world=plain + walk.told(walk.WAVES), gun=gun) for gun in (AK, NO_HOLD))
    the_free_hand(waves, waves_no_hold, tense, calm, stock)
    squats, ending = (Game(exe, *SQUATS, world=plain + walk.told(row)) for row in (0, ENDS_IT))
    the_hands_times(squats, ending)
    halts, held_down = (Game(exe, *walk.MISSION, world=plain + walk.told(motion)) for motion in (walk.HALTS, walk.SQUATS))
    the_motion_on_the_gun(halts, held_down)
    the_others(no_hold, tense, other, stock)
    the_other_things(calm, stock)
    the_drawn_arm(stock, calm, short, Game(exe, gun=SHORT_AK))


if __name__ == "__main__":
    main()
