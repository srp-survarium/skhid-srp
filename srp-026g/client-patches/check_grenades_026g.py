#!/usr/bin/env python3
"""Patch 498 (the Rust grenades over crates/game-core): the grenades of the original exe and of the built one, on this
machine's CPU (calls_026g.py):

    python check_grenades_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit and one or two sets of grenades, which come into a world. Pins go out, grenades fly, touch
things, land, go off by their fuse or by a touch, are laid out in the hand, chosen, lost by a death, taken back for a new
life; or they are saved, and another player's are loaded from that. Compared are the grenades, their bodies, the sets, the
inventory, the world's lists, and all that was told on the way: the physics world, the blasts, and what a grenade's own class
hears (it does with it what the game's does).

The fourth float of each axis of a place that a hand had is a zero of either sign (docs/PLAN-RUST-ENGINE.md, Differences):
where a grenade is shown, in a saved one, and in what a loaded one is thrown from.

How a pin is pulled and a grenade thrown is asked by a gun's states alone: check_gun_026g.py has that."""
import struct

import calls_026g as calls
from calls_026g import COPY, Check, Program
from check_body_026g import LOG, LOG_SIZE, empty_log, logs
from check_carried_026g import EXTRA as OF_A_PLAYER, TICKED, Player, thing
from check_gun_026g import stands_in

COME, TOUCH_OVER, TICK, ARM, FLY, LAND = 0x309EC0, 0x303A30, 0x303A60, 0x303B90, 0x303C10, 0x303D50
SAVE, LOAD, TOUCH, PRESS, DIED, CLEAR, HAND, BLAST = 0x303DA0, 0x303F80, 0x3041B0, 0x309DC0, 0x309E10, 0x309E70, 0x309F00, 0x30A4A0
#: the engine's: out of a list of ticks; where a player's bone is; a blast; and what a physics world does
LEAVES, BONE, SPLASH = 0x2D2DB0, 0x2DA540, 0x339630
UPDATES, ADDS, REMOVES, SUBSCRIBES, UNSUBSCRIBES = 0x0750F0, 0x0758B0, 0x075A60, 0x078310, 0x0783A0
#: a player's time, themselves as what hits and as what is hit, and where they are
TIME, INSTIGATOR, OBJECT, WHERE = 0x324, 0x110, 0x118, 0x40C
OBJECT_TABLE, BODY_TABLE = 0xA10B24, 0xA1F2F0
#: a world's: its physics, its bullets, its first step; the lists of what a touch sets off, and of what is saved
PHYSICS, BULLETS, FIRST_STEP, TOUCHED, SAVED = 0x18FA4, 0x18F58, 0x18FBC, 0x18840 + 4 * 0x10, 0x18910
#: a grenade
GRENADE, FLIES_IN, ENDS, WITHIN, SPENT, SENSITIVE, EARLY = 0x230, 0x148, 0x14C, 0x150, 0x154, 0x155, 0x156
FUSE, TOUCHES, WORLD_OF, BODY, PLACE = 0x158, 0x170, 0x188, 0x18C, 0x190
#: the Bullet body of one: where it is, how fast it goes and turns
FLESH, LIES, GOES, TURNS = 0x300, 0x10, 0x140, 0x150
#: a set, and the slot of an inventory with no grenade ready
SET, NO_SLOT = 0x2C0, 23

#: what a grenade's own class does, by the slot of its table; and the physics world's
OWN = {0x10: "arms", 0x14: "disarms", 0x18: "throws", 0x1C: "lands", 0x24: "goes_on", 0x28: "goes_off"}
WORLDS = {0x20: UPDATES, 0x2C: ADDS, 0x38: REMOVES, 0x70: SUBSCRIBES, 0x74: UNSUBSCRIBES}
table = lambda slots: "    dd " + ", ".join(str(slots.get(at, "nothing")) for at in range(0, max(slots) + 4, 4)) + "\n"
EXTRA = OF_A_PLAYER + f"""
align 0x100
own:
{table(OWN)}
times 0x40 - ($ - own) db 0
worlds:
{table(WORLDS)}
times 0xC0 - ($ - own) db 0
    jmp armed
align 16
    jmp thrown
align 16
    jmp touched
align 16
    jmp evens
align 16
bone_at: times 16 dd 0
{logs(LOG_SIZE)}
evens:                                  ; ecx: a saved grenade that flies: of the fourth column of where it is, a zero has no sign
    mov al, [ecx]
    test al, 1
    jz .done
    lea edx, [ecx + 1 + 12]
    test al, 2
    jz .rows
    add edx, 8
.rows:
    mov ecx, 3
.row:
    cmp dword [edx], 80000000h
    jne .next
    mov dword [edx], 0
.next:
    add edx, 16
    loop .row
.done:
    ret
rows:                                   ; ecx words at eax
    log [eax]
    add eax, 4
    loop rows
    ret
a_place:                                ; the place at eax, thrown from: one that was loaded may be one that a hand had, so
    push ebx                            ; of its fourth column a zero has no sign, as `evens` has it of the saved one
    push edx
    xor ebx, ebx
.float:
    mov edx, [eax + ebx * 4]
    mov ecx, ebx
    and ecx, 3
    cmp ecx, 3
    jne .told
    cmp ebx, 12
    jae .told
    cmp edx, 80000000h
    jne .told
    xor edx, edx
.told:
    log edx
    inc ebx
    cmp ebx, 16
    jb .float
    pop edx
    pop ebx
    ret
armed:                                  ; one whose pin is in: ecx
    cmp dword [ecx + {ENDS}], -1
    jne .not
    mov eax, [ecx]
    jmp [eax + 0x10]
.not: ret 16
thrown:                                 ; one that lies in a hand, and did not go off there
    cmp dword [ecx + {FLIES_IN}], 0
    jne .not
    cmp byte [ecx + {SPENT}], 0
    jne .not
    mov eax, [ecx]
    jmp [eax + 0x18]
.not: ret 8
touched:                                ; one that flies
    cmp dword [ecx + {FLIES_IN}], 0
    jne {TOUCH}
    ret 4
arms:
    log 1, ecx, [esp + 4], [esp + 8], [esp + 12], [esp + 16]
    jmp {ARM}
disarms:                                ; the game's own does it again itself
    log 2, ecx
    cmp dword [ecx + {ENDS}], -1
    je nothing
    push ecx
    push dword [ecx + {WORLD_OF}]
    lea ecx, [ecx + {FUSE}]
    call {LEAVES}
    pop ecx
    mov dword [ecx + {ENDS}], -1
    ret
throws:
    log 3, ecx
    push ecx
    mov eax, [esp + 8]
    call a_place
    mov eax, [esp + 12]
    mov ecx, 3
    call rows
    pop ecx
    jmp {FLY}
lands:
    log 4, ecx
    jmp {LAND}
goes_on:
    log 5, ecx, [esp + 4], [esp + 8]
    ret 8
goes_off:                               ; its blast, and it is out of the world
    log 6, ecx, [esp + 4]
    push esi
    mov esi, ecx
    lea eax, [esi + {PLACE}]
    push eax
    push esi
    mov eax, [esi + 0xC]
    call {BLAST}
    mov eax, [esi]
    mov ecx, esi
    call [eax + 0x1C]
    mov eax, [esi]
    mov ecx, esi
    call [eax + 0x14]
    mov byte [esi + {SPENT}], 1
    pop esi
    ret 4
bone:                                   ; edi: a player; (where to, a name)
    mov edx, [esp + 8]
    log 7, edi, [edx], [edx + 4]
    push esi
    push edi
    mov edi, [esp + 12]
    mov eax, edi
    mov esi, bone_at
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    ret 8
splashes:                               ; esi: a blast; (whose bullets, where, when)
    log 8, [esp + 4], [esp + 12]
    push ecx
    mov eax, esi
    mov ecx, 16
    call rows
    mov eax, [esp + 12]
    mov ecx, 3
    call rows
    pop ecx
    ret 12
updates: log 9, ecx, [esp + 4]
    ret 4
adds: log 10, ecx, [esp + 4], [esp + 8], [esp + 12]
    ret 12
removes: log 11, ecx, [esp + 4], [esp + 8]
    ret 8
subscribes: mov edx, 12
    jmp listens
unsubscribes: mov edx, 13
listens: log edx, ecx, [esp + 4]
    mov eax, [esp + 8]
    log [eax], [eax + 8], [eax + 12], [eax + 16]
    ret 8
"""
AT = calls.EXTRA + 0x100
TABLE, WORLD_TABLE, ARMED, THROWN, TOUCHED_IT, EVENS, BONE_AT = AT, AT + 0x40, *(AT + 0xC0 + 0x10 * n for n in range(5))
STANDS_IN = {BONE: "bone", SPLASH: "splashes", UPDATES: "updates", ADDS: "adds", REMOVES: "removes", SUBSCRIBES: "subscribes",
             UNSUBSCRIBES: "unsubscribes"}


def numbers(rng, count, size=3.0):
    return struct.pack(f"<{count}f", *(rng.choice((0.0, -0.0, rng.uniform(-size, size), rng.uniform(-size, size))) for _ in range(count)))


def place(rng):
    """A 4x4: three axes and a place."""
    return b"".join(numbers(rng, 3, 1.0 if row < 3 else 300.0) + struct.pack("<f", 1.0 if row == 3 else 0.0) for row in range(4))


class Thrower(Player):
    """A player in a match with physics and bullets."""

    def __init__(self, rng, program):
        super().__init__(rng, program)
        self.rng, self.now = rng, 50 * rng.randrange(1, 1 << 20)
        put = program.put
        self.physics = put(struct.pack("<I", WORLD_TABLE))
        self.bullets = put(struct.pack("<2I", 0, rng.randrange(1 << 31)))
        for at, value in ((self.at + INSTIGATOR, put(b"\0" * 16)), (self.at + OBJECT, OBJECT_TABLE), (self.world + PHYSICS, self.physics),
                          (self.world + BULLETS, self.bullets), (self.world + FIRST_STEP, 50)):
            program.fill(at, struct.pack("<I", value))
        program.fill(self.at + WHERE, place(rng))
        self.lies_in(place(rng))

    def lies_in(self, bone):
        self.copy(self.program.put(bone), BONE_AT, 16)

    def copy(self, from_, to, words):
        self.program.op(COPY, ecx=words, esi=from_, edi=to)

    def passes(self, passed):
        self.now += passed
        self.program.write(self.at + TIME, self.now)

    def dump(self):
        super().dump()
        program = self.program
        program.dump("inventory", "which grenade is ready", 4, esi=self.inventory + 0x17C)
        for at, what in ((TOUCHED, "touched"), (SAVED, "saved")):
            program.dump(f"list of {what}", f"the world's list of what is {what}", 0x10, esi=self.world + at)
        program.dump("told", "all that is told", LOG_SIZE, esi=LOG)


class Set:
    """Grenades of a kind, and the item they are."""

    def __init__(self, thrower, slot, has=None):
        rng, program = thrower.rng, thrower.program
        self.thrower, self.program, self.slot = thrower, program, slot
        count = has or rng.choice((1, 2, 3))
        stacks = rng.random() < 0.8
        self.fuse = rng.choice((0, 50, 120, 200, 3000))
        left = struct.pack("<H", rng.randrange(count + 1)) if stacks else struct.pack("<f", rng.choice((1.0, 0.0, 0.3)))
        entry = program.put(thing(0x120, {0x22A: bytes([stacks])}, 0x110)) - 0x110
        self.at = thrower.large((0x200, SET - 0x200))
        within, sensitive = rng.choice((0, 50, 100, 5000)), rng.choice((0, 1, 1))
        self.grenades = [Grenade(self, within, sensitive) for _ in range(count)]
        first = program.put(b"".join(struct.pack("<I", one.at) for one in self.grenades))
        thrower.fill(self.at, (0x200, SET - 0x200), {
            0x234: rng.choice((0.0, 0.1, 0.5)), 0x250: thrower.inventory, 0x254: slot, 0x25C: entry, 0x260: left,
            0x268: first, 0x26C: first + 4 * count, 0x278: struct.pack("<I", 0) + rng.randbytes(0x24) + numbers(rng, 6, 100.0),
            0x2B8: rng.uniform(1, 20), 0x2BC: struct.pack("<H", self.fuse)})
        program.call(COME, thrower.world, ecx=self.at)

    def dump(self):
        self.program.dump("set", "a set", 0x34, esi=self.at + 0x234)
        for one in self.grenades:
            one.dump()


class Grenade:
    """One as the constructor and its loading leave it, or one in flight."""

    def __init__(self, set_, within, sensitive):
        thrower, self.program = set_.thrower, set_.program
        rng, put, self.set, self.thrower = thrower.rng, set_.program.put, set_, thrower
        self.flesh = put(thing(FLESH, {LIES: place(rng), GOES: numbers(rng, 3, 20.0), TURNS: numbers(rng, 3)}))
        self.body = put(thing(0x20, {0: BODY_TABLE, 0x14: self.flesh}))
        self.at = put(bytes(GRENADE))
        node = lambda does: {0: self.at, 4: does, 0x10: 0xFFFFFFFF, 0x14: b"\xFF"}
        self.program.fill(self.at, thing(GRENADE, {
            0: TABLE, 4: 0xFFFFFFFF, 0xC: set_.at, ENDS: 0xFFFFFFFF, WITHIN: within, SENSITIVE: bytes([sensitive]), BODY: self.body,
            PLACE: place(rng), **{FUSE + at: value for at, value in node(TICK).items()},
            **{TOUCHES + at: value for at, value in node(TOUCH_OVER).items()}}))

    def arm(self, ends):
        thrower = self.thrower
        self.program.call(ARMED, ends, thrower.rng.getrandbits(31), thrower.at + INSTIGATOR, 0, ecx=self.at)

    def throw(self):
        rng, put = self.thrower.rng, self.program.put
        self.program.call(THROWN, put(place(rng)), put(numbers(rng, 3, 20.0)), ecx=self.at)

    def moves(self):
        """The physics world had it."""
        rng, thrower = self.thrower.rng, self.thrower
        thrower.copy(self.program.put(place(rng)), self.flesh + LIES, 16)
        thrower.copy(self.program.put(numbers(rng, 7, 9.0)), self.flesh + GOES, 7)

    def tick(self, passed):
        for node in (TOUCHES, FUSE):
            self.program.call(TICKED, passed, self.thrower.now, 1, eax=node, ecx=self.at)

    def dump(self):
        self.program.dump("grenade", "a grenade", GRENADE, esi=self.at)
        self.program.dump("body", "a grenade's body", 0x18, esi=self.body)
        self.program.dump("flesh", "a grenade's Bullet body", 0x160, esi=self.flesh)


def happens(thrower, sets, steps):
    """What a match does with them."""
    rng, program = thrower.rng, thrower.program
    every = [one for each in sets for one in each.grenades]
    hand = program.put(b"", 0x40)
    for _ in range(steps):
        one, each, what = rng.choice(every), rng.choice(sets), rng.random()
        if what < 0.25:
            one.arm(thrower.now + 50 * rng.choice((1, 2, 3, 5, 60)))
            if rng.random() < 0.7:
                one.throw()
        elif what < 0.35:
            one.throw()
        elif what < 0.5:
            program.call(TOUCHED_IT, 0, ecx=one.at)
        elif what < 0.58:
            program.call(PRESS, 0xAB00 | rng.choice((0, 1, 1)), thrower.now, ecx=each.at)
        elif what < 0.62:
            program.call(DIED, ecx=each.at)
        elif what < 0.66:
            program.call(CLEAR, ecx=each.at)
        elif what < 0.7:
            program.call(LAND, ecx=one.at)
        elif what < 0.76:
            thrower.lies_in(place(rng))
            program.gives(program.call(HAND, hand, eax=each.at), "where a hand has one")
            program.dump("hand", "how a hand has one", 0x40, esi=hand)
        else:
            if rng.random() < 0.5:
                one.moves()
            passed = rng.choice((50, 50, 50, 20))
            thrower.passes(passed)
            for grenade in every:
                grenade.tick(passed)


def sets_of(rng, thrower, count, **given):
    return [Set(thrower, slot, **given) for slot in rng.sample(range(13, 19), count)]


def of_grenades(rng):
    program = Program("grenades")
    thrower = Thrower(rng, program)
    sets = sets_of(rng, thrower, rng.choice((1, 1, 2)))
    thrower.passes(0)
    happens(thrower, sets, rng.choice((8, 12, 16)))
    for each in sets:
        each.dump()
    thrower.dump()
    return program


def of_a_saved_one(rng):
    """A grenade as another's world has it."""
    program = Program("a saved grenade")
    thrower = Thrower(rng, program)
    one, other = sets_of(rng, thrower, 2, has=1)
    thrower.passes(0)
    for each in (one, other):
        happens(thrower, [each], rng.choice((0, 2, 4)))
    saved = program.put(b"", 0x80)                                         # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x80, 0))
    program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), 0, ecx=one.grenades[0].at + 0x10)
    reader = program.put(struct.pack("<3I", saved, saved, 0x80))
    program.call(LOAD, reader, 0, 0, ecx=other.grenades[0].at + 0x10)
    program.call(EVENS, ecx=saved)
    program.dump("saved", "a saved grenade", 0x80, esi=saved)
    program.dump("saved", "how long a saved grenade is", 4, esi=packet + 12)
    program.dump("saved", "how much a grenade reads", 4, esi=reader + 4)
    happens(thrower, [other], rng.choice((0, 1, 3)))
    for each in (one, other):
        each.dump()
    thrower.dump()
    return program


CHECK = Check(
    kinds=((of_grenades, 0.6), (of_a_saved_one, 0.4)),
    own={"grenade": (0x13C,)},                                               # room of who is told of its touches
    ported=((0x303820, 0x303890), (TOUCH_OVER, 0x303A57), (TICK, 0x303B17), (ARM, 0x303C0A), (FLY, 0x303D08), (LAND, 0x303D94),
            (SAVE, 0x303F77), (LOAD, 0x3041A6), (TOUCH, 0x30421E), (PRESS, 0x309E0A), (DIED, 0x309E65), (CLEAR, 0x309EBB),
            (COME, 0x309EF6), (HAND, 0x30A087), (0x30A350, 0x30A492), (BLAST, 0x30A4FA)),
    entry=TICK,
    told=1.0,
    # a matrix's fourth column: a zero of either sign
    faint=tuple((of, at + 16 * row + 12) for of, at in (("hand", 0), ("grenade", PLACE), ("grenade", 0x1D0)) for row in range(3)),
    setup=empty_log(LOG_SIZE) + "".join(stands_in(at, by) for at, by in STANDS_IN.items()),
    extra=EXTRA,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 498, "the built exe's grenades are the original's")
