#!/usr/bin/env python3
"""Patch 571 (finger_ik, the fingers around a gun over crates/animation), of the original exe and of the built one, on this
machine's CPU (calls_026g.py, held_guns_026g.py):

    python check_finger_ik_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A row is a fingers_to_weapon_corrector's life: made (0x390210), given its user (0x390470) and its gun's model (0x390620), told by
clips and by its user what the fingers do (0x390AC0, 0x390B50), asked for a body's fingers at some moments (0x390900; of a
player, who may be seen from their own eyes one time and not the next, 0x298630), saved and loaded (0x390C30, 0x390D20).
Compared are what is kept of the fingers after each step, the sets made of the model, the model's references, every bone's
matrix after each question, and the registers.

Of the game's own data: the skeleton's names, who hangs on whom, and a gun's places for its hands and a finger of each
(held_guns_026g.py). Made up: the other joints' places on the gun and on the hand, and when what is told.

The matrices are only for the picture. A set's are within SET_NEAR of the original's (it inverts any matrix, ours transposes a
turn), and a bone's between two sets within NEAR; a bone at a set is that set. What a row can be:

- its times are a match's, from its start on: the clock's end is 49 days away;
- no clip has a mark 9, a quick turn to the lobby's set, which the original takes its time for (the marks of the game's 2,613
  clips are 0 to 4, 6 and 8);
- a model has all sixteen places of a grip or none, and has the idle ones, as all 2,249 models of the game's with any: for one
  that is missing the original takes the one it asked for before it;
- fingers told to turn back on their way (0x390B8F..0x390BFB) are there at another time in ours (the plan's Differences, A7: the
  original's jump there), so nobody asks for them before both are, and the time is not compared;
- the bytes saved are not compared: ours has the length of a change too, which the original loses. What is loaded is."""
import struct

import calls_026g as calls
import held_guns_026g as held
from calls_026g import Program
from held_guns_026g import BONES, GRIPS, JOINTS, MATRIX, Change, Shown

MADE, USER, GUN, GOES, TOLD, PLACE, CORRECT = 0x390210, 0x390470, 0x390620, 0x390B50, 0x390AC0, 0x390900, 0x298630
SAVE, LOAD = 0x390C30, 0x390D20
#: is_first_view, asked of a player: here a word of theirs
FIRST_VIEW = 0x1F3BD0
CORRECTOR, HAND, KEPT, SET, MODEL = 0x8D0, 0x130C, 0x12FC, 0x3C0, 0x2618
SIDES = ("Left", "Right")
NEAR, SET_NEAR = 2e-5, 2e-6
OWN = 4


def model(rng, program, number):
    """The instance of a gun's model with the places of its grips."""
    places = rng.choice(held.GUNS)
    grips = {side: ["idle", *rng.sample(GRIPS[1:], rng.choice((0, 0, 1, 2 - number)))] for side in SIDES}
    groups = []
    for side in SIDES:
        for grip in grips[side]:
            place, turn = places.get(f"{side}Hand_{grip}", places[f"{side}Hand_idle"])
            group = [(f"{side}Hand_{grip}", place, turn)]
            to, finger = held.FINGERS[side]
            for joint in JOINTS:
                group.append((f"{side}{joint}_{grip}", held.near(rng, [a + b for a, b in zip(place, to)], 0.05),
                              held.near(rng, [a + b for a, b in zip(turn, finger)], 1.5)))
            rng.shuffle(group)
            groups.append(group)
    rng.shuffle(groups)
    all_of_them = [one for group in groups for one in group]
    for name in ("aim", "RightIndex4_idle", "LeftHand", "LeftThumb1_idle", "RightHand_idle", "LeftPinky3_lobb"):
        if rng.random() < 0.3:
            all_of_them.append((name, held.near(rng, (0, 0, 0), 0.2), held.near(rng, (0, 0, 0), 3)))
    return held.model(rng, program, [held.locator(rng, name, 1, place, turn) for name, place, turn in all_of_them], number)


def of_a_corrector(rng):
    program = Program("the fingers of who has a gun")
    user = held.skeleton(program, held.PARENTS)
    player = program.put(struct.pack("<I", rng.randrange(2)))
    clips = program.put(b"", CORRECTOR + 0x2620)
    program.write(clips + 0x1F8, player)
    corrector = clips + CORRECTOR
    for at in (MODEL, MODEL + 4):                                          # who makes a corrector makes these nought (0x291A49)
        program.write(corrector + at, 0)
    for side in range(2):
        program.gives(program.call(MADE, ecx=corrector + side * HAND), "a hand's constructor")
    instances = [model(rng, program, number) for number in range(rng.choice((1, 1, 1, 2)))]
    for instance in instances:
        program.call(GUN, corrector, program.put(struct.pack("<I", instance)), rng.choice((0, 1, 0x100, 0xFF)))
    program.call(USER, corrector, user)
    now = rng.choice((rng.randrange(1, 2000), rng.randrange(10_000, (1 << 31) - 1)))
    hands = [Change(0, OWN), Change(0, OWN)]

    def keep(side):
        at = corrector + side * HAND + KEPT
        if not hands[side].turned_back:
            program.dump(calls.WORD, f"when the {SIDES[side].lower()} fingers are there", 4, esi=at)
        program.dump(calls.WORD, f"what the {SIDES[side].lower()} fingers do", 12, esi=at + 4)

    def goes(side):
        nonlocal now
        to, quick = rng.choice((0, 1, 2, 3, OWN)), rng.randrange(2)
        if rng.random() < 0.35:
            to = hands[side].before
        mark = 2 * (0 if to == OWN else to + 1) + quick
        if rng.random() < 0.5 or mark == 9:
            program.call(GOES, corrector, rng.choice((1, 0xFF) if quick else (0, 0x100)), to, eax=side, edi=now)
        else:
            program.call(TOLD, corrector, side, now, eax=mark)
        hands[side].goes(to, quick, now)
        keep(side)
        if hands[side].turned_back:
            now += 400

    def ask():
        out = program.put(held.body(rng))
        if rng.random() < 0.5:
            program.call(PLACE, corrector, now, out)
        else:
            program.write(player, rng.randrange(2))
            program.call(CORRECT, now, out, ecx=clips)
        program.keep("bones", "a bone", out, MATRIX * (len(BONES) - 1))

    for _ in range(rng.choice((1, 2, 2))):
        goes(rng.randrange(2))
        now += rng.choice((0, 1, 40, 99, 100, 150, 299, 300, rng.randrange(400)))
        ask()
    room = program.put(b"", 32)
    packet = program.put(struct.pack("<4I", 0, room, 32, 0))
    program.call(SAVE, edi=corrector, esi=program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)))
    turned_back = [hand.turned_back for hand in hands]
    goes(rng.randrange(2))
    program.call(LOAD, ecx=corrector, eax=program.put(struct.pack("<3I", room, room, 32)))
    for side in range(2):
        at = corrector + side * HAND
        if not turned_back[side]:
            program.dump(calls.WORD, f"when the {SIDES[side].lower()} fingers did", 4, esi=at + KEPT)
        program.dump(calls.WORD, f"what the {SIDES[side].lower()} fingers did", 8, esi=at + KEPT + 8)
        program.keep(calls.WORD, f"which bones the {SIDES[side].lower()} fingers are", at + 4 * SET + SET, 4 * len(JOINTS))
        program.keep("a set", f"a joint of the {SIDES[side].lower()} fingers' sets", at, 4 * SET)
    program.keep(calls.WORD, "the corrector's model", corrector + MODEL, 4)
    for instance in instances:
        program.dump(calls.WORD, "a model's references", 4, esi=instance + held.REFERENCES)
    now += 400
    ask()
    return program


CHECK = Shown(
    kinds=((of_a_corrector, 1.0),),
    own={},
    ported=((0x298630, 0x29867E), (0x390210, 0x390231), (0x390240, 0x39046D), (0x390470, 0x39055B), (0x390560, 0x39061D),
            (0x390620, 0x390816), (0x390820, 0x390881), (0x390890, 0x3908FD), (0x390900, 0x390A4C), (0x390A50, 0x390AC0),
            (0x390AC0, 0x390B20), (0x390B50, 0x390C27), (0x390C30, 0x390D1F), (0x390D20, 0x390D8D)),
    entry=PLACE,
    told=1.0,
    untold=frozenset((
        0x29864F,                                                          # the sets made again for another view are the same
        # both turns are brought to length 1, which they have as they are made of a matrix (0x404E20): nobody comes further
        0x3902FB, 0x390322, 0x390332, 0x390339, 0x390348, 0x390357, 0x39035D,
        0x3903C8, 0x3903F0, 0x390400, 0x390407, 0x390416, 0x390425, 0x39042B,
        0x390A02,                                                          # a change from the clips' to the clips'
        0x390A69, 0x390A8E, 0x390BC3,                                      # as if a time past 2^31 ms were a negative number
        0x390BA3, 0x390BA7, 0x390BD2, 0x390BDD,                            # when fingers that turned back are there
    )),
    near={"bones": NEAR, "a set": SET_NEAR},
    both=(held.PRINT, (FIRST_VIEW, b"\x8B\x01\xC3")),                     # mov eax, [ecx] / ret
    extra=held.PRINTS,
    room=2 * held.INSTANCE,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 571, f"the built exe's fingers are the original's, their matrices within {NEAR}, the rest", cases=10_000)
