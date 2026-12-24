#!/usr/bin/env python3
"""Patch 483 (the Rust gun over crates/game-core): a gun in its user's hands, of the original exe and of the built one, on
this machine's CPU (calls_026g.py):

    python check_gun_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a gun of some make, put together of what it can do as the game does it, with ammunition of some kinds; and its
user, who for a few seconds presses and lets go of keys, stands, runs, jumps, breaks arms, tires, dies, and takes another
thing in hand. The game's own movement asks the gun what they may do, brings it to the eye and takes it down. What the gun
does are stand-ins that count when they are begun, gone on with and left. Compared are all of the gun after every tick, what
was begun and left in which order, the ammunition, and all else the gun writes of its user's."""
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program
from check_gun_numbers_026g import ALIVE, ACTIONS, AIMED, BREATH, BROKEN, CLIPS, EXTRA, INVENTORY, \
    KEPT, NEVER, POSTURE, STAMINA, TIRED, WEAPON, Hands, floats, patched, stands, word

BUILD, GUN_TICK, UPDATE, CAN_SPRINT, CAN_JUMP, CAN_AIM, AIM, LOWER, FILL, EMPTY, PUSH = \
    0x2DF780, 0x2E09E0, 0x2E0BA0, 0x2E3A10, 0x2E3A70, 0x2E3AA0, 0x2E1B50, 0x2E1BF0, 0x2E17D0, 0x2E18E0, 0x2E1A00
# the game's own, which the case has stand-ins for: its memory, a type's name, and whether a body is on the ground
MALLOC, TYPE_NAME, ON_GROUND = 0xE4F90, 0x420789, 0x7EF90
#: a gun's methods, and a set of grenades'
OF_A_GUN, OF_GRENADES = 0xA11094, 0xA14824
THROW_IS_READY = 0x33A650
# a player's
HELD, WANTED, SPEED, CONTROLLER, STUNNED, HOLDS_NOTHING = 0x128, 0x12C, 0x300, 0x494, 0x738, 0x17
# an inventory's, and an item's
SLOTS, GRENADE_SLOT, WEIGHT, WEIGHT_DIRTY, ITEM_OF, ENTRY, COUNT, STACKS = 0x10C, 0x17C, 0x180, 0x184, 0x250, 0x25C, 0x260, 0x22A
# a gun's
KEPT_STATES, MACHINE, DOES, AMMO_SLOTS, KINDS, ROUNDS, AT_HAND, CHAMBER, LOADS_ITSELF, HASH = \
    0x2F0, 0x320, 0x330, 0x5AC, 0x5B0, 0x5E4, 0x5EC, 0x5F0, 0x5F4, 0x62C
#: when another kind of ammunition was asked for
CHOSEN_AT = 0x5A8
CALLBACK = 0x338
# what a gun does: its number, whose gun it is, whether it is done, and of a throw its middle part and which it throws;
# its methods here, those of how one stands, and a throw's
OF_A_STATE, OF_A_POSTURE, OF_A_THROW = calls.EXTRA + 0x40, calls.EXTRA + 0x60, calls.EXTRA + 0x80
ID, OF_GUN, IS_AWAY, DONE, MIDDLE, INDEX, LASTS, STATE = 0x124, 0x120, 0x12C, 0x12D, 0x150, 0x180, 0x18C, 0x190
SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE = range(1, 9)
KEYS = {"jump": 0x10, "fire": 0x20, "reload": 0x40, "aim": 0x80, "crouch": 0x100, "sprint": 0x201, "way to fire": 0x400,
        "ammunition": 0x800, "breath": 0x100000, "strike": 1 << 27}


class Whole(Hands):
    """A gun with all it does, and somebody who does everything."""

    def __init__(self, rng, program):
        super().__init__(rng, program)
        self.body()
        self.make()

    def body(self):
        """What the game's movement asks of a player."""
        rng, program = self.rng, self.program
        #: in the air, on the ground
        self.controller = program.put(patched(bytes(0x210), (0x202, bytes((rng.choice((0, 1, 1, 1)),))), (0x204, b"\1")))
        self.inventory = program.put(patched(bytes(0x190), (GRENADE_SLOT, word(HOLDS_NOTHING)), (WEIGHT, floats(rng.uniform(0, 60)))))
        for at, value in ((INVENTORY, self.inventory), (HELD, self.weapon), (WANTED, self.weapon),
                          (CONTROLLER, program.put(word(self.controller)))):
            program.write(self.player + at, value)
        self.postures = [program.put(patched(bytes(0x30), (0, word(OF_A_POSTURE)))) for _ in range(4)]
        for one in self.postures:
            kind, motion = stands(rng)
            offset = one - calls.FRAME - calls.THINGS
            program.things = patched(program.things, (offset + 0x20, word(kind) + word(motion)),
                                     (offset + 0x2B, bytes((rng.choice((0, 1, 1, 1)), rng.choice((0, 0, 1))))))
        offset = self.clips - calls.FRAME - calls.THINGS
        program.things = patched(program.things, (offset + 0x10, word(1) + word(0) + word(self.postures[0]) * 3))

    def item(self, table, count, stacks, more=()):
        program = self.program
        entry = self.entries + (0 if stacks else 4)
        made = patched(bytes(0x2B0), (0, word(table)), (KEPT, word(9)), (ITEM_OF, word(self.inventory)), (ENTRY, word(entry)),
                       (COUNT, struct.pack("<H", count)), (0x26C, floats(1.0)), *more)
        return program.put(made)

    def make(self):
        rng, program, weapon = self.rng, self.program, self.weapon
        # two entries of the items' dictionary in one: a stack's, and one thing's
        self.entries = program.put(patched(bytes(0x230), (STACKS, b"\1")))
        self.kinds = rng.choice((1, 1, 2, 3))
        items = [self.item(0, rng.choice((0, 0, 1, 3, 30, 200)), rng.random() < 0.9) for _ in range(self.kinds)]
        now, chamber = rng.randrange(self.kinds), rng.random() < 0.7
        have = [n == now or rng.random() < 0.8 for n in range(self.kinds)]
        slots = [0] * 23
        self.items, self.had = items, [n for n in range(self.kinds) if have[n]]
        for n, item in enumerate(items):
            slots[2 + n] = item if have[n] else 0
        if rng.random() < 0.5:
            grenade = program.put(patched(bytes(0x160), (0xF0, word(9)), (0x14C, word(rng.choice((NEVER, NEVER, 5))))))
            slots[8] = self.item(OF_GRENADES, rng.choice((0, 1, 2)), rng.random() < 0.7, ((0x268, word(program.put(word(grenade) * 2))),))
            program.write(self.inventory + GRENADE_SLOT, 8)
        capacity = rng.choice((1, 2, 5, 30))
        self.capacity, self.queues = capacity, rng.choice((1, 2, 3))
        offset = weapon - calls.FRAME - calls.THINGS
        kept = weapon + KEPT_STATES
        self.has_ammunition = rng.random() < 0.97 or self.kinds > 1
        rounds, places = rng.choice((0, capacity, capacity - 1, capacity - 1)), program.put(struct.pack("<3I", 2, 3, 4))
        program.things = patched(
            program.things,
            (offset, word(OF_A_GUN)), (offset + 0x10 + ITEM_OF, word(self.inventory)), (offset + kept - weapon, word(kept + 12) * 2 + word(kept + 44)),
            (offset + AMMO_SLOTS, word(places)), (offset + KINDS, bytes((self.kinds, now, now))),
            (offset + 0x538, word(items[now] if self.has_ammunition else 0)),
            (offset + ROUNDS, bytes((capacity, rounds, 0, self.queues, 0, self.double, rng.choice((0, 1, 1, 1))))),
            (offset + AT_HAND, word(6)), (offset + CHAMBER, bytes((0, rng.choice((0, 1)), rng.choice((0, 0, 1)), rng.choice((0, 1)), 0, 0))),
            (self.inventory + SLOTS - calls.FRAME - calls.THINGS, struct.pack("<23I", *slots)))
        self.does(chamber)

    def does(self, chamber):
        """What it can do, and the gun put together of it."""
        rng, program = self.rng, self.program
        middle = program.put(patched(bytes(0x140), (0, word(OF_A_POSTURE)), (0x13C, bytes((rng.choice((0, 1, 1)),)))))
        self.states = {}
        for what in range(1, 9):
            self.states[what] = program.put(patched(
                bytes(STATE), (0, word(OF_A_THROW if what == THROW else OF_A_STATE)), (0xE8, word(1)), (OF_GUN, word(self.weapon)),
                (ID, word(what)), (IS_AWAY, bytes((what % 2,))), (MIDDLE, word(middle) if what == THROW else b""), (INDEX, b"\xFF" if what == THROW else b""),
                (LASTS, word(rng.choice((0, 1, 1, 2, 4))))))
        lacks = {CHAMBERS: not chamber, THROW: rng.random() < 0.3, STRIKE: rng.random() < 0.3}
        cells = program.put(struct.pack("<8I", *(0 if lacks.get(what) else self.states[what] for what in range(1, 9))))
        handles = [cells + 4 * (what - 1) for what in (SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE)]
        program.call(BUILD, self.weapon, *handles)
        can = [what for what in self.states if not lacks.get(what)]
        program.write(self.weapon + DOES, self.states[rng.choice((SHOW, IDLE, IDLE, rng.choice(can)))])

    def changes(self):
        """Something else goes on."""
        rng, program = self.rng, self.program
        what = rng.random()
        if what < 0.45:
            keys = rng.choice((rng.sample(sorted(KEYS), rng.choice((0, 1, 1, 2, 3))), ("reload", rng.choice(("reload", "jump", "sprint")))))
            program.write(self.player + ACTIONS, sum({KEYS[key] for key in keys}))
        elif what < 0.6:
            program.write(self.clips + POSTURE, rng.choice(self.postures))
        elif what < 0.68:
            program.write(self.wounds + BROKEN, rng.choice((0, 0, 1)) | rng.randrange(3) << 8)
        elif what < 0.7:
            program.write(self.player + TIRED, rng.choice((0, 1, 1)))
        elif what < 0.76:
            program.write(self.player + WANTED, rng.choice((self.weapon, self.weapon, self.player)))
        elif what < 0.82:
            at_hand = rng.choice((6, 6, 6, 2, 2))
            program.write(self.weapon + AT_HAND, at_hand)
            if at_hand != 6 and rng.random() < 0.7:
                program.write(self.player + ACTIONS, KEYS["fire"])           # not at hand it does not shoot, and loads only when empty
        elif what < 0.86:
            program.write(self.controller + 0x204, rng.choice((0, 1)))
        elif what < 0.89:
            program.write(self.player + ALIVE, rng.choice((0, 1)))
        elif what < 0.93:
            program.write(self.items[rng.randrange(self.kinds)] + COUNT, rng.choice((0, 0, 1, 40)))
        elif what < 0.96:
            program.write(self.player + rng.choice((SPEED, STUNNED)), rng.choice((0, 0, 0x3F800000)))
        else:
            rounds = rng.choice((0, 0, self.capacity, self.capacity - 1, self.capacity - 1))
            program.write(self.weapon + ROUNDS, self.capacity | rounds << 8 | rng.randrange(self.queues) << 16 | self.queues << 24)

    def runs_out(self):
        """Nothing is left of any ammunition, and another kind is asked for."""
        if not self.has_ammunition or len(self.had) < 2:
            return
        program, (now, following) = self.program, self.rng.sample(self.had, 2)
        for item in self.items:
            program.write(item + COUNT, 0)
        for at, value in ((0x538, self.items[now]), (KINDS, self.kinds | now << 8 | following << 16), (CHOSEN_AT, 0),
                          (ROUNDS, self.capacity | self.queues << 24)):
            program.write(self.weapon + at, value)

    def is_kept(self):
        """All that may have changed since."""
        program = self.program
        program.dump("gun", "the gun", WEAPON, esi=self.weapon)
        program.dump("user", "its user", 4, esi=self.player + ALIVE)


def of_a_gun(rng):
    program = Program("a gun")
    hands = Whole(rng, program)
    weapon = hands.weapon
    hands.now = rng.choice((0, 50, rng.randrange(1 << 23)))
    hands.spreads()
    program.write(hands.player + STAMINA + 0x6C, struct.unpack("<I", floats(rng.uniform(0, 30)))[0])
    for _ in range(9):
        for _ in range(rng.choice((1, 2, 3))):
            hands.changes()
        if rng.random() < 0.05:
            hands.runs_out()
        hands.tick(rng.choice((50, 50, 50, 300, 1000)))
        program.call(UPDATE, ecx=weapon)
        what = rng.random()
        if what < 0.3:
            name, ask = rng.choice((("sprint", CAN_SPRINT), ("jump", CAN_JUMP), ("aim", CAN_AIM)))
            program.gives(program.call(ask, ecx=weapon), f"whether one may {name}", BYTE)
        elif what < 0.55:
            # nobody loads a gun from nothing
            of, held = rng.choice(((FILL, "esi"), (PUSH, "edi"), (EMPTY, "eax"))[0 if hands.has_ammunition else 2:])
            program.call(of, **{held: weapon})
        program.dump("does", "what it does", 4, esi=weapon + DOES)
        program.dump("did", "what was begun and left", 4, esi=weapon + HASH)
        program.dump("numbers", "its numbers", 0x6C, esi=weapon + 0x5A4)
    hands.is_kept()
    for item in hands.items:
        program.dump("item", "its ammunition", 4, esi=item + COUNT)
        program.dump("item", "how often its ammunition is kept", 4, esi=item + KEPT)
    for posture in hands.postures:
        program.dump("posture", "how often they moved", 4, esi=posture + 0x1C)
    program.dump("inventory", "what its user has", 0x190, esi=hands.inventory)
    for what, state in hands.states.items():
        program.dump("state", f"the state {what}", STATE, esi=state)
    return program


#: what stands in for a gun's states: their methods, in the order of the game's
STATES = EXTRA + """
%macro methods 1
    dd nothing, begins, goes_on, ends, nothing, nothing, %1, nothing
%endmacro
    methods yes                         ; what a gun does
    dd nothing, nothing, stands_on, nothing, nothing, nothing, yes, nothing ; how one stands
    methods {ready:#x}                  ; a throw
yes: mov al, 1
    ret
stands_on: inc dword [ecx + 0x1C]       ; how often their user's movement was asked
    ret
begins: mov byte [ecx + {done:#x}], 0
    mov dword [ecx + {lasts:#x} - 4], 0
    mov eax, 1
    jmp noted
goes_on: mov eax, [ecx + {lasts:#x} - 4]
    inc eax
    mov [ecx + {lasts:#x} - 4], eax
    cmp eax, [ecx + {lasts:#x}]
    jbe .on
    mov byte [ecx + {done:#x}], 1
.on: mov eax, 2
    jmp noted
ends: mov eax, 3
noted: mov edx, [ecx + {gun:#x}]        ; its gun's word: 31 * the last, and what was done to which
    imul edx, [edx + {hash:#x}], 31
    add edx, eax
    mov eax, [ecx + {id:#x}]
    lea edx, [edx + eax * 4]
    mov eax, [ecx + {gun:#x}]
    mov [eax + {hash:#x}], edx
    ret
malloc: push eax                        ; eax bytes; its caller's word is taken off
    push eax
    call take
    add esp, 8
    ret 4
on_ground: mov al, [eax + 0x204]
    ret
""".format(ready=THROW_IS_READY, done=DONE, lasts=LASTS, gun=OF_GUN, hash=HASH, id=ID)


#: where the game's builder asks what a gun is for the ways between its states: the rest of it there puts functions away
CHOICES = 0x2DFAFF, 0x2DFC9F, 0x2DFEB9, 0x2E0066, 0x2E0071, 0x2E0215, 0x2E0355, 0x2E0361, 0x2E0683, 0x2E068E


def stands_in(at, label):
    return f"    mov byte [{at:#x}], 0xE9\n    mov dword [{at + 1:#x}], {label} - {at + 5:#x}\n"


CHECK = Check(
    kinds=((of_a_gun, 1.0),),
    # what the original's machine tells of a change to, a function of its own; and its ways from a state to others
    own={"gun": frozenset(range(CALLBACK, CALLBACK + 0x20, 4)), "state": frozenset((8, 0x10, 0x14))},
    ported=((BUILD, 0x2DF9C5), *((at, at + 6) for at in CHOICES), (GUN_TICK, 0x2E0B94), (UPDATE, 0x2E0C92), (0x2E0CA0, 0x2E0D00), (0x2E0DE0, 0x2E0F60),
            (0x2E1730, 0x2E17C5), (FILL, 0x2E18DA), (EMPTY, 0x2E19FF), (PUSH, 0x2E1B48), (AIM, 0x2E1BE3), (LOWER, 0x2E1C7F),
            (0x2E2650, 0x2E26B0), (0x2E39D0, 0x2E3A0B), (CAN_SPRINT, 0x2E3A6D), (CAN_JUMP, 0x2E3A94),
            (CAN_AIM, 0x2E3AF6), (0x2E3B00, 0x2E41C0)),
    entry=UPDATE,
    told=1.0,
    faint=(("gun", BREATH + 0x44),),                                      # where a breath has swung back to
    untold=frozenset((
        0x2DF7D5,                                                          # it is put together once: it had no idle state before
        0x2E3D78,                                                          # of a gun shown or fired: an empty one is loaded anyway
    )),
    setup="    mov dword [0x870118], thread\n" + stands_in(MALLOC, "malloc") + stands_in(TYPE_NAME, "yes") + stands_in(ON_GROUND, "on_ground"),
    extra=STATES,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 483, "the built exe's gun is the original's")
