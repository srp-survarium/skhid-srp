#!/usr/bin/env python3
"""Patch 570 (hand_ik, the hands on a gun over crates/animation), of the original exe and of the built one, on this machine's
CPU (calls_026g.py, held_guns_026g.py):

    python check_hand_ik_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A row is a hand_to_weapon_ik_solver's life: made (0x392860), given its user (0x3928B0), its gun (0x392910) and the places on it
(0x392AE0), told by clips and by its user where its hands go (0x392D90, 0x392CE0), asked for a body's hands at some moments
(0x3930B0), saved and loaded (0x393AF0, 0x393C20). Compared are the solver's words, how much is written and read, the bytes
saved, every bone's matrix after each question, and the registers.

Of the game's own data: the skeleton's names and who hangs on whom, where the bones hang, five moments of five clips and three
guns' places for the hands (held_guns_026g.py). Made up: how far the joints are from those moments, the gun's bones, where
its clips lead its hands, what else its model has, and when what is told.

The matrices are only for the picture, and ours are worked out another way (the plan's Decisions, A7): without an angle, and by
transposes where the original inverts any matrix. Each of their numbers may be NEAR from the original's. What a row can be:

- its times are a match's, from its start on: the clock's end is 49 days away;
- a gun's skeleton has the two bones that lead hands, as all 73 of the game's have;
- a hand goes to a place its gun's model has: all 2,249 models with one place for it have an idle one;
- records 4 to 7 of a hand, for the third view, are 0 to 3 again, as set_weapon_locators makes them (0x392C26): ours has four;
- a hand that is told to turn back on its way (0x392D17..0x392D5F) is there at another time in ours, WAY_BACK at most, so nobody
  asks for it before both are there;
- where the original divides by nothing (a hand on its own shoulder, a straight arm), ours must have an answer, any."""
import struct

import calls_026g as calls
import held_guns_026g as held
from calls_026g import Program
from held_guns_026g import BONES, MATRIX, Change, Shown

MADE, USER, GUN, LOCATORS, GOES, TOLD, PLACE = 0x392860, 0x3928B0, 0x392910, 0x392AE0, 0x392CE0, 0x392D90, 0x3930B0
SAVE, LOAD = 0x393AF0, 0x393C20
HAND, SOLVER, SAVED = 0x33C, 0x684, 20
SIDES = ("Left", "Right")
#: how far a matrix's numbers may be from the original's: a turn's in parts of one, a place's in metres
NEAR = 1.5e-3
#: how far apart the two are when a hand that turned back is there, in milliseconds
WAY_BACK = 60
#: what a hand can do but be on one of its gun's four places: follow a bone of the gun's, or do as the clips say
LED, OWN = 4, 5


def gun(rng, program):
    """A gun's skeleton, its bones' matrices and its model's instance."""
    names = ["offset", "zatvor", "left_hand_cont", "right_hand_cont", "magazin", "nab"]
    rng.shuffle(names)
    parents = {"object_movement": None, **dict.fromkeys(names, "object_movement")}
    places = rng.choice(held.GUNS)
    bones = b""
    for name in names:
        turn, place = (0, 0, 0), held.near(rng, (0, 0, 0), 0.03)
        if name.endswith("cont"):
            place, turn = places[f"{'Left' if name.startswith('left') else 'Right'}Hand_idle"]
            place, turn = held.near(rng, place, 0.15), held.near(rng, turn, 0.5)
        bones += held.matrix(held.turned(held.near(rng, turn, rng.choice((0, 0.1)))), place)
    locators = []
    for name, (place, turn) in places.items():
        spread = rng.choice((0, 0.02, 0.02, 0.3))
        locators.append((name, held.near(rng, place, spread), held.near(rng, turn, spread * 4)))
    without = rng.choice(("LeftHand_idle", "RightHand_idle", *(None,) * 10))
    locators = [one for one in locators if one[0] != without]
    for name in ("aim", "LeftThumb1_idle", "RightHand", "LeftHand_idle2", "RightHand_reload_pivo", "LeftHand_lobby"):
        if rng.random() < 0.3:
            locators.insert(rng.randrange(len(locators) + 1), (name, held.near(rng, (0, 0, 0), 0.2), held.near(rng, (0, 0, 0), 3)))
    made = [held.locator(rng, name, rng.randrange(len(names)), *at) for name, *at in locators]
    return held.skeleton(program, parents), program.put(bones), held.model(rng, program, made), {name for name, *_ in locators}


def of_a_solver(rng):
    program = Program("the hands of who has a gun")
    user, (skeleton, bones, instance, has) = held.skeleton(program, held.PARENTS), gun(rng, program)
    solvers = [program.put(b"", SOLVER) for _ in range(2)]
    now = rng.choice((rng.randrange(1, 2000), rng.randrange(10_000, 1 << 31 - 1)))
    for solver in solvers:
        for side in range(2):
            program.gives(program.call(MADE, ecx=solver + side * HAND), "a hand's constructor")
        program.call(USER, edi=solver, eax=user)
        program.call(GUN, skeleton, edi=solver)
        program.call(LOCATORS, solver, instance)
    solver = solvers[0]
    hands = [Change(LED, OWN), Change(LED, OWN)]
    can = [[*(range(4) if f"{side}Hand_idle" in has else ()), LED, OWN] for side in SIDES]

    def is_there(solver, side):
        program.dump("back" if hands[side].turned_back else calls.WORD, f"when the {SIDES[side].lower()} hand is there", 4,
                     esi=solver + side * HAND + 0x320)

    def goes(side):
        nonlocal now
        to, quick = rng.choice(can[side]), rng.randrange(2)
        if rng.random() < 0.35:
            to = hands[side].before
        hands[side].goes(to, quick, now)
        if rng.random() < 0.5:
            program.call(GOES, rng.choice((1, 0xFF) if quick else (0, 0x100)), to, eax=side, ecx=solver, edi=now)
        else:
            mark = 2 * {OWN: 0, LED: 1}.get(to, to + 2) + quick
            program.call(TOLD, solver, side, now, eax=mark)
        is_there(solver, side)
        if hands[side].turned_back:
            now += 400

    def ask(solver):
        out = program.put(held.body(rng))
        program.call(PLACE, now, bones, rng.choice((0, 1)), out, esi=solver)
        program.keep("bones", "a bone", out, MATRIX * (len(BONES) - 1))

    for side in rng.sample((0, 1), 2):
        goes(side)
    for _ in range(rng.choice((1, 2, 3))):
        now += rng.choice((0, 1, 40, 99, 100, 150, 299, 300, rng.randrange(400)))
        ask(solver)
        if rng.random() < 0.6:
            goes(rng.randrange(2))
    room, packet, writer = saved(program, SAVED)
    program.call(SAVE, edi=solver, esi=writer)
    program.dump("saved", "how much it saves", 4, esi=packet + 12)
    reader = program.put(struct.pack("<3I", room, room, SAVED))
    program.call(LOAD, ecx=solvers[1], eax=reader)
    program.dump("saved", "how much it reads", 4, esi=reader + 4)
    for side in range(2):
        is_there(solvers[1], side)
    ask(solvers[1])
    for one in solvers:
        for side in range(2):
            program.keep("a hand", f"{SIDES[side].lower()} hand of {'the solver' if one == solver else 'the one it was loaded in'}",
                         one + side * HAND, HAND)
        program.keep("a solver", "a solver's end", one + 2 * HAND, SOLVER - 2 * HAND)
    return program


def saved(program, size):
    """Room for what a world is given, and its writer."""
    room = program.put(b"", size)
    packet = program.put(struct.pack("<4I", 0, room, size, 0))
    return room, packet, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))


CHECK = Shown(
    kinds=((of_a_solver, 1.0),),
    # the records of the third view, a hand's place among the pose's matrices, which ours takes from its number, and when it is
    # there, which each step says
    own={"a hand": {*range(4 * held.LOCATOR, 8 * held.LOCATOR, 4), 0x328, 0x320}},
    ported=((0x390090, 0x3900E4), (0x3900F0, 0x390210), (0x397B40, 0x397BCB), (0x397BD0, 0x397C1A), (0x392860, 0x3928AD),
            (0x3928B0, 0x392902), (0x392910, 0x392AD3), (0x392AE0, 0x392CDD), (0x392CE0, 0x392D8A), (0x392D90, 0x392E00),
            (0x392E30, 0x3930A4), (0x3930B0, 0x3931A0), (0x3931A0, 0x393A78), (0x393A80, 0x393AF0),
            (0x393AF0, 0x393C1F), (0x393C20, 0x393CAF)),
    entry=PLACE,
    told=1.0,
    untold=frozenset((
        # what is added to a time past 2^31 ms that is taken for a negative number: no change is that long
        0x392D45, 0x393A99, 0x393ABE,
        0x392D4E,                                                          # half a millisecond of WAY_BACK
        0x3937C7, 0x39380F, 0x39384F,                                      # the place of a turn, which has none: nought
    )),
    near={"bones": NEAR},
    about={"back": WAY_BACK},
    both=(held.PRINT,),
    extra=held.PRINTS,
    room=held.INSTANCE,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 570, f"the built exe's hands are the original's, their matrices within {NEAR}, the rest", cases=10_000)
