#!/usr/bin/env python3
"""Patch 572 (leg_ik, no legs_ik_solver any more), of the original exe and of the built one, on this machine's CPU
(calls_026g.py):

    python check_leg_ik_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

The solver ran only with the console's `ik_on_legs` on, which every game's startup.cfg turns off, and the built exe does with it
on what it does with it off. So a row has it off in the original, and off or on in the built one, and goes through the places
that asked for it: what a gun is to who holds it made (portable_interactive_object_core's constructor 0x2FEBC0), told of a heel
or a toe (0x2FED40), saved (weapon_controller_core::serialize 0x2FF930, portable_interactive_object::serialize 0x295B30) and
loaded (weapon_controller_core::deserialize 0x2FF970). What else those do has stand-ins that write down who was asked for what:
it has checks of its own (posture, hand-ik). Compared are who was asked, the object but for what was the solver's, what the
clips are answered, the bytes of the world, and how much of one is read.

The fifth place, update_bones_matrices with it on (0x2FF781..0x2FF8A5), is cut off as the others are and has no row: with it off
nobody comes there, in either."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_bullet_flight_026g import Thing

MADE, TOLD, SAVE, SAVE_BOTH, LOAD = 0x2FEBC0, 0x2FED40, 0x2FF930, 0x295B30, 0x2FF970
SWITCH, CUT = 0x1F1D9EF, 0x2FEBE3
OBJECT, SOLVER, USER, WORLD = 0x200, range(0x160, 0x1F8, 4), 0x1F8, 0x100
CHANNELS = (b"Left heel", b"Left toe", b"Right heel", b"Right toe", b"Left", b"right_hand_ik")
#: who is asked, and what they take off the stack: the machine of how a player moves made and saved, the hits' clips made and
#: saved, the hands saved
ASKED = ((0x2FAB70, 0), (0x2FBBB0, 4), (0x330360, 0), (0x3309B0, 0), (0x393AF0, 0))
SWITCHES, LOG = calls.EXTRA, calls.EXTRA + 0x400


def of_an_object(rng):
    program = Program("what a gun is to who holds it")
    program.call(SWITCHES, rng.randrange(2))
    program.write(LOG, 0)
    thing = program.put(b"", OBJECT)
    program.gives(program.call(MADE, thing, eax=rng.randrange(1 << 32)), "its constructor")
    user = program.put(bytes(16))
    program.write(thing + USER, user)
    names = [program.put(name + b"\0") for name in CHANNELS]
    room = program.put(b"", WORLD)
    packet = program.put(struct.pack("<4I", 0, room, WORLD, 0))
    writer = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))
    reader = program.put(struct.pack("<3I", room, room, WORLD))
    for _ in range(rng.choice((2, 4, 6))):
        what = rng.random()
        if what < 0.6:
            event = program.put(Thing(0x28, _0=rng.choice((user, user, user, 0x1234)), _C=rng.choice(names),
                                      _20=rng.choice((0, 0xFF)), _24=rng.randrange(256)))
            program.gives(program.call(TOLD, event, ecx=thing), "who hears of a foot")
            program.keep("an event", "what a clip is told", event, 0x28)
        elif what < 0.8:
            program.call(rng.choice((SAVE, SAVE_BOTH)), writer, writer, ecx=thing)
        else:
            program.call(LOAD, reader, 0, 0, ecx=thing)
    program.keep("the object", "the object", thing, OBJECT)
    program.keep("a world", "the bytes of a world", room, WORLD)
    program.keep("a world", "how many there are", packet, 16)
    program.keep("a world", "how many are read", reader, 12)
    program.dump("asked", "who was asked, and for whom", 0x60, esi=LOG)
    return program


def stand_ins():
    out = "".join(f"""
who_{n}:                                ; {at:#x}
    push dword {at:#x}
    call written
    ret {pops}
""" for n, (at, pops) in enumerate(ASKED))
    return "\n".join(f"    mov byte [{at:#x}], 0xE9\n    mov dword [{at + 1:#x}], who_{n} - {at + 5:#x}" for n, (at, _) in enumerate(ASKED)), out


SETS, ASKS = stand_ins()
CHECK = Check(
    kinds=((of_an_object, 1.0),),
    own={"the object": {*SOLVER}},
    # what is left of the original is its question of the console's switch, a branch in each
    ported=((SAVE, 0x2FF96B), (SAVE_BOTH, 0x295B78), (LOAD, 0x2FF990)),
    entry=TOLD,
    told=1.0,
    # the rest of a load is another patch's (posture.load): here it ends where that begins
    setup=f"{SETS}\n    mov dword [0x2FF990], 0x5B5D5E5F\n    mov dword [0x2FF994], 0x90000CC2\n",
    extra=f"""
    ; (whether it is on): in the built exe; in the original it is off
    mov eax, [esp + 4]
    cmp byte [{CUT:#x}], 0xE9
    je .built
    xor eax, eax
.built:
    mov [{SWITCH:#x}], al
    ret 4
written:                                ; who is asked goes in the log, with whom it is about
    mov edx, [{LOG:#x}]
    cmp edx, 0x5C
    jae .full
    add dword [{LOG:#x}], 4
    push ecx
    mov ecx, [esp + 8]
    mov [{LOG:#x} + 4 + edx], ecx
    pop ecx
.full:
    ret 4
{ASKS}
""",
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 572, "with the legs' switch on the built exe does what the original does with it off", cases=2_000)
