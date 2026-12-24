#!/usr/bin/env python3
"""Patches 481 and 482 (the Rust spread and breath over crates/game-core) and what patch 274 (recoil) saves: a gun's numbers
in its shooter's hands, of the original exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_gun_numbers_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a gun and its shooter, both with numbers of their own, and a kit that changes them; and of these the gun's spread
from the time it is taken up, as they stand, crouch, run, jump, aim, tire, break arms and shoot, with where the shots and
the pellets go; or its sway at the eye, as they hold their breath, let it go and run out of it, with the sound it makes and
the stamina it takes; or something that goes from one value to another, as a zoom does; or a recoil. Each is saved and loaded
by another gun. Compared are every answer, what is kept, what a world is given, and the gun's random numbers."""
import math
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program
from check_player_numbers_026g import KIT, MAKE as MAKE_STAMINA, SETTINGS, START as START_STAMINA, STAMINA, STAMINA_SIZE, \
    make_kit, node

LINK = 0x2D5A90
#: a gun's tick, and its way to the eye and down: they alone go on with its numbers
GUN_TICK, AIM, LOWER = 0x2E09E0, 0x2E1B50, 0x2E1BF0
EASED_TICK, EASED_SAVE, EASED_LOAD = 0x32FE40, 0x32FEE0, 0x32FF70
START, FIRE, BASE, SAVE, TICK, SHOT, PELLET = 0x331050, 0x331150, 0x331220, 0x3312F0, 0x331330, 0x2E1D50, 0x2E2120
BREATH_TICK, BREATH_START, BREATH_SAVE, BREATH_LOAD = 0x31D6E0, 0x31D970, 0x31DA30, 0x31DB00
RECOIL_SAVE, RECOIL_LOAD, RECOIL_RESET = 0x331FF0, 0x3320B0, 0x332140

PLAYER, WEAPON, KIT_STRIDE, FIRST_KIT = 0x760, 0x630, 0x704, 0xF4
# a player's
WOUNDED, KIT_BYTE, INVENTORY, LUNGS, MODEL, ACTIONS, ALIVE, PROFILE, TIRED = \
    0x108, 0x115, 0x10C, 0x268, 0x2E0, 0x330, 0x33C, 0x6B8, STAMINA + 0x78
#: what gives a player's wounds, and of those how many legs and arms are broken
WOUNDS_OF, BROKEN, MODEL_SIZE = 0xA10B04, 0x388, 0x390
# a gun's
USER, CLIPS, SWAY, BREATH, DISPERSION, SPREAD, RECOIL, AMMO, LAST_TICK, CHOSEN_AT, RANDOM, AIMED, TIME_TO_AIM, PROGRESS = \
    0x8, 0x278, 0x27C, 0x288, 0x3D8, 0x3F8, 0x468, 0x538, 0x5A4, 0x5A8, 0x5BC, 0x5E8, 0x5F8, 0x5FC
#: how its user stands and moves
POSTURE, KIND, MOTION = 0x20, 0x20, 0x24
#: how many keep an item
KEPT = 0xD0
#: a spread, of it an eased value; a breath from its state on; a recoil
SPREAD_SIZE, EASED, BREATH_FROM, BREATH_SIZE, RECOIL_SIZE = 0x38, 0x14, 0x40, 0x20, 0x48
#: the states of a breath: the methods, the predicates of the ways between them, and the tables of what binds those
NORMAL, HOLDING, SHORT = 0xA16F64, 0xA16FAC, 0xA16F88
CAN_HOLD, LETS_GO, INSUFFICIENT, ALWAYS = 0x31D3B0, 0x31D400, 0x31D430, 0x372420
OF_THE_BREATH, OF_NOBODY = 0xA16F58, 0xA13CAC
HOLDS = 0x100080
#: the time that has none
NEVER = 0xFFFFFFFF


#: what hears that a breath is held, and no more: counts in its own memory
EXTRA = """
    dd 0, heard
thread: mov eax, 1
    ret
heard: mov eax, [esp + 4]
    imul ecx, [eax], 3
    movzx edx, byte [esp + 8]
    lea ecx, [ecx + edx + 1]
    mov [eax], ecx
    ret
align 0x40
"""


def floats(*values):
    return struct.pack(f"<{len(values)}f", *values)


def patched(made, *places):
    """`made` with other bytes at some places."""
    made = bytearray(made)
    for at, what in places:
        made[at:at + len(what)] = what
    return bytes(made)


def word(value):
    return struct.pack("<I", value & 0xFFFFFFFF)


class Hands:
    """A gun and who has it."""

    def __init__(self, rng, program):
        self.rng, self.program = rng, program
        small = {kind: rng.choice((0.0, 0.0, rng.uniform(-0.5, 0.5))) for kind in range(68)}
        self.kit = make_kit(rng, program, small if rng.random() < 0.8 else None)
        for _ in range(rng.choice((0, 0, 1, 3))):
            program.call(LINK, ecx=node(rng, program, rng.choice((23, 56, 57, 58, 59, 60, 61, rng.randrange(68)))), edx=self.kit)
        kit = rng.randrange(3)
        lungs = floats(rng.uniform(0.2, 8), rng.uniform(0.1, 2), rng.uniform(0.1, 3), rng.uniform(-0.5, 0.5), rng.uniform(0.1, 2),
                       rng.uniform(0.1, 4), rng.uniform(0, 0.5), rng.uniform(0, 0.15), rng.uniform(0, 0.5))
        self.wounds = program.put(bytes(MODEL_SIZE))
        self.player = program.put(patched(
            bytes(PLAYER), (KIT_BYTE, bytes((kit,))), (INVENTORY, word(program.put(bytes(0x190)))), (LUNGS, lungs),
            (WOUNDED, word(WOUNDS_OF)), (MODEL, word(self.wounds)), (ALIVE, b"\1"),
            (PROFILE, word(self.kit - FIRST_KIT - kit * KIT_STRIDE))))
        self.posture = program.put(bytes(0x30))
        self.clips = program.put(patched(bytes(0x50), (POSTURE, word(self.posture)), (0x4C, word(self.player))))
        self.weapon, self.now = self.gun(), 0
        self.heard = breathes(self, self.weapon)
        settings = program.put(floats(*SETTINGS))
        program.gives(program.call(MAKE_STAMINA, self.kit, eax=self.player + STAMINA, ecx=settings), "a stamina")
        program.call(START_STAMINA, eax=self.player + STAMINA, ecx=rng.randrange(1 << 20))

    def gun(self):
        rng, program = self.rng, self.program
        character = [rng.uniform(0, 6) for _ in range(12)] + [rng.uniform(0, 5), rng.uniform(1, 3), rng.uniform(1, 3)]
        influence = [rng.choice((0.0, 1.0, rng.uniform(0, 1))) for _ in range(13)]
        numbers = [rng.uniform(0.01, 3), rng.uniform(0, 2), rng.uniform(0, 3), rng.uniform(0.5, 20), rng.uniform(0.5, 20),
                   rng.uniform(0.5, 6), rng.uniform(0.5, 3), rng.uniform(0.1, 1.5)]
        at = program.put(patched(
            bytes(WEAPON), (USER, word(self.player)), (SWAY, floats(rng.uniform(0, 0.05), rng.uniform(0, 0.05), rng.uniform(0.5, 6))),
            (DISPERSION, floats(*numbers)), (AMMO, word(self.ammunition() if rng.random() < 0.9 else 0)),
            (SPREAD + 4, word(program.put(floats(*character))) + word(program.put(floats(*influence)))),
            (RANDOM, word(rng.randrange(1, 0x7FFFFFFF)) + floats(0.0, 2 * math.pi)),
            (CLIPS, word(self.clips)), (AIMED, bytes((rng.choice((0, 1)), self.both()))), (CHOSEN_AT, word(NEVER)),
            (TIME_TO_AIM, floats(rng.uniform(0.1, 0.6))), (PROGRESS, floats(rng.choice((0.0, 1.0, 1.0, rng.random())))),
            (RECOIL + 8, word(NEVER))))
        program.write(at + SPREAD, at)
        program.write(at + RECOIL, at)
        return at

    def both(self):
        """Whether the gun takes both hands."""
        self.double = self.rng.choice((0, 1))
        return self.double

    def ammunition(self):
        """An item, kept by its gun."""
        apart = self.rng.choice((0.0, 3.0, self.rng.uniform(0.1, 9)))
        return self.program.put(patched(bytes(0x2B0), (KEPT, word(1)), (0x26C, floats(self.rng.uniform(0.3, 3))), (0x2A8, floats(apart))))

    def aims(self, at):
        self.program.write(at + AIMED, self.rng.choice((0, 1)) | self.double << 8)
        self.program.write(at + PROGRESS, struct.unpack("<I", floats(self.rng.choice((0.0, 1.0, 1.0, 0.999, self.rng.random()))))[0])

    def stands(self):
        """Another way to stand, more wounds or fewer, and tired or not."""
        rng, program = self.rng, self.program
        for at, value in zip((KIND, MOTION), stands(rng)):
            program.write(self.posture + at, value)
        program.write(self.wounds + BROKEN, rng.randrange(3) << 8)
        if rng.random() < 0.6:
            program.write(self.player + STAMINA + 0x6C, struct.unpack("<I", floats(rng.uniform(0, SETTINGS[5])))[0])
            program.write(self.player + TIRED, rng.choice((0, 1)))

    def tick(self, later):
        self.now += later
        self.program.call(GUN_TICK, self.now, ecx=self.weapon)

    def saved(self, size):
        """Room for what a world is given, and its writer."""
        room = self.program.put(b"", size)
        packet = self.program.put(struct.pack("<4I", 0, room, size, 0))
        return room, packet, self.program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))

    def reader(self, of, size):
        return self.program.put(struct.pack("<3I", of, of, size))


def stands(rng):
    """How somebody stands and moves. Nobody crouch walks who does not crouch: the original's table has no place for it."""
    return rng.choice(((1, rng.randrange(5)), (rng.choice((0, 0, 2)), rng.choice((0, 2, 3, 4)))))


def later(rng, now):
    return max(now + rng.choice((50, 50, 50, 0, 7, 200, 1000, -20, rng.randrange(5000))), 0)


def direction(rng):
    while True:
        one = [rng.uniform(-1, 1) for _ in range(3)]
        length = math.sqrt(sum(v * v for v in one))
        if 0.1 < length <= 1:
            return [v / length for v in one]


def eyes(rng):
    """The matrix of somebody's eyes."""
    forward = rng.choice((direction(rng), [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]))
    side = direction(rng)
    along = sum(a * b for a, b in zip(side, forward))
    side = [a - along * b for a, b in zip(side, forward)]
    length = math.sqrt(sum(v * v for v in side)) or 1.0
    side = [v / length for v in side]
    up = [forward[1] * side[2] - forward[2] * side[1], forward[2] * side[0] - forward[0] * side[2],
          forward[0] * side[1] - forward[1] * side[0]]
    return floats(*side, 0, *up, 0, *forward, 0, 1, 2, 3, 1)


def of_a_spread(rng):
    program = Program("a spread")
    hands = Hands(rng, program)
    weapon, now = hands.weapon, rng.choice((0, 50, rng.randrange(1 << 23)))
    program.write(weapon + RANDOM, rng.randrange(1, 0x7FFFFFFF))
    spread = weapon + SPREAD
    # a yes or a no is a byte: the rest of its word is whatever it was
    stance, moves = stands(rng)
    program.call(START, spread, stance, moves, rng.choice((0.0, 0.0, rng.random())), now,
                 ecx=0xAB00 | rng.randrange(3), eax=0xCD00 | hands.double)
    program.dump("spread", "a spread at its start", SPREAD_SIZE, esi=spread)
    hands.now = now
    for _ in range(rng.choice((3, 6, 9))):
        what = rng.random()
        if what < 0.25:
            hands.aims(weapon)
        elif what < 0.7:
            hands.stands()
            hands.tick(later(rng, hands.now) - hands.now)
        else:
            program.call(FIRE, hands.now, edi=spread)
        program.dump("spread", "a spread", SPREAD_SIZE, esi=spread)
    program.gives_float(program.call(BASE, ecx=spread), "a gun's own")
    shot, pellet, sees = program.put(b"", 16), program.put(b"", 16), program.put(eyes(rng))
    program.gives(program.call(SHOT, weapon, shot, sees), "a shot")
    program.write(weapon + AMMO, hands.ammunition())
    program.gives(program.call(PELLET, pellet, shot, eax=weapon), "a pellet")
    # one along the axes too: it takes another way to find a side
    small = lambda: rng.choice((0.0, 1e-6, -1e-6))
    along = rng.choice(([small(), 1.0, small()], [small(), small(), -1.0], [small(), small(), 0.7], [small(), 0.6, 0.8], direction(rng)))
    other = program.put(b"", 16)
    program.gives(program.call(PELLET, other, program.put(floats(*along)), eax=weapon), "a pellet")
    program.dump("way", "where another pellet goes", 12, esi=other)
    program.dump("way", "where a shot goes", 12, esi=shot)
    program.dump("way", "where a pellet goes", 12, esi=pellet)
    program.dump("random", "the gun's random numbers", 4, esi=weapon + RANDOM)
    room, packet, writer = hands.saved(0x30)
    program.call(SAVE, spread, eax=writer)
    program.dump("saved", "a saved spread", 0x30, esi=room)
    program.dump("saved", "how long it is", 4, esi=packet + 12)
    return program


def of_an_eased(rng):
    program = Program("an eased value")
    now = rng.choice((0, 50, rng.randrange(1 << 23)))
    began = rng.choice((NEVER, now, max(now - rng.randrange(500), 0)))
    a, b = (rng.choice((0.0, 1.0, rng.uniform(-5, 5))) for _ in range(2))
    hands = Hands(rng, program)
    # a dead user's gun does nothing else
    program.write(hands.player + ALIVE, 0)
    at = hands.weapon + PROGRESS
    for k, value in enumerate(struct.unpack("<5I", floats(a, a, b, rng.choice((0.0, 0.2, rng.uniform(0, 2)))) + word(began))):
        program.write(at + 4 * k, value)
    for _ in range(8):
        now = later(rng, now)
        program.call(GUN_TICK, now, ecx=hands.weapon)
        program.dump("there", "whether it is there", 4, esi=hands.player + ALIVE)
        program.dump("eased", "an eased value", EASED, esi=at)
    room, other = program.put(b"", 0x20), program.put(b"", 0x20)
    packet = program.put(struct.pack("<4I", 0, room, 0x20, 0))
    program.call(EASED_SAVE, edi=at, esi=program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)))
    program.dump("saved", "a saved one", 0x20, esi=room)
    program.dump("saved", "how long it is", 4, esi=packet + 12)
    reader = program.put(struct.pack("<3I", room, room, EASED))
    program.call(EASED_LOAD, ecx=other, eax=reader)
    program.dump("eased", "a loaded one", EASED, esi=other)
    program.dump("saved", "how much it reads", 4, esi=reader + 4)
    return program


def breathes(hands, weapon):
    """The machine of the breath of `hands`' gun, as initialize_logic (0x31D450) makes it. Gives where its sound's count is."""
    program, at = hands.program, weapon + BREATH
    states = [program.put(bytes(0x50)) for _ in range(3)]
    normal, holding, short = states
    heard = program.put(word(0), 16)

    def way(predicate, of, table, to, following=0):
        return program.put(patched(bytes(0x28), (0, word(table | 1)), (8, word(predicate) + word(of)), (0x20, word(to) + word(following))))

    ways = {normal: (way(CAN_HOLD, at, OF_THE_BREATH, holding),), short: (way(ALWAYS, 0, OF_NOBODY, normal),)}
    out = way(INSUFFICIENT, at, OF_THE_BREATH, short)
    ways[holding] = way(LETS_GO, at, OF_THE_BREATH, normal, out), out
    speed, penalty, reserve, delay = at + 0x54, at + 0x58, at + 0x50, at + 0x5C
    for state, table, following, held in ((normal, NORMAL, holding, {0x24: speed, 0x28: penalty}),
                                          (holding, HOLDING, short, {0x24: reserve, 0x48: speed, 0x4C: delay}),
                                          (short, SHORT, 0, {0x24: speed, 0x28: penalty})):
        words = {0: table, 4: following, 8: len(ways[state]), 0x10: ways[state][0], 0x14: ways[state][-1], 0x18: weapon,
                 0x1C: hands.player, 0x20: weapon + SWAY, **held}
        if state == holding and hands.rng.random() < 0.8:
            words |= {0x28: calls.EXTRA, 0x30: heard}
        offset = state - calls.FRAME - calls.THINGS
        program.things = patched(program.things, *((offset + k, word(value)) for k, value in words.items()))
    offset = at - calls.FRAME - calls.THINGS
    program.things = patched(program.things, (offset, word(3)), (offset + 8, word(normal) + word(short) + word(normal)), (offset + 0x38, word(weapon) + word(hands.player)))
    return heard


def of_a_breath(rng):
    program = Program("a breath")
    hands = Hands(rng, program)
    weapon, player = hands.weapon, hands.player
    if rng.random() < 0.2:
        program.write(player + STAMINA + 0x6C, struct.unpack("<I", floats(rng.choice((0.0, 1e-7, -1.0, 0.3))))[0])
    heard, breath = hands.heard, weapon + BREATH
    program.call(START, weapon + SPREAD, *stands(rng), 0.0, 0, ecx=0, eax=hands.double)
    program.call(AIM, ecx=weapon)
    program.dump("breath", "a breath at its start", BREATH_SIZE, esi=breath + BREATH_FROM)
    usual = rng.random() < 0.6                                             # the key is down, and the gun at the eye
    for n in range(rng.choice((4, 8, 12))):
        if usual and n == 0:
            program.write(player + ACTIONS, HOLDS)
        elif rng.random() < 0.3:
            what = rng.random()
            if what < 0.6:
                program.write(player + ACTIONS, rng.choice((HOLDS, 0x80, 0x100000, 0, HOLDS | 0x21)))
            elif what < 0.8:
                program.call(LOWER, ecx=weapon)
                program.dump("breath", "a breath of a gun taken down", BREATH_SIZE, esi=breath + BREATH_FROM)
                if rng.random() < 0.7:
                    program.call(AIM, ecx=weapon)
            else:
                program.write(player + TIRED, rng.choice((0, 0, 1)))
        hands.tick(rng.choice((50, 50, 0, 300, 1000, 3000, rng.randrange(6000))))
        if n % 3 == 0:
            program.dump("breath", "a breath", BREATH_SIZE, esi=breath + BREATH_FROM)
    program.dump("breath", "a breath", BREATH_SIZE, esi=breath + BREATH_FROM)
    program.dump("state", "how one breathes", 4, esi=breath + 0x10)
    program.dump("heard", "what was heard of it", 4, esi=heard)
    program.dump("stamina", "the shooter's stamina", STAMINA_SIZE, esi=player + STAMINA)
    program.dump("kit", "the shooter's kit", KIT, esi=hands.kit)
    room, packet, writer = hands.saved(0x30)
    program.call(BREATH_SAVE, 0, ecx=breath, eax=writer)
    program.dump("saved breath", "a saved breath", 0x30, esi=room)
    program.dump("saved", "how long it is", 4, esi=packet + 12)
    program.call(AIM, ecx=weapon)
    reader = hands.reader(room, 33)
    program.call(BREATH_LOAD, 0, 0, ecx=breath, eax=reader)
    program.dump("breath", "a loaded breath", BREATH_SIZE, esi=breath + BREATH_FROM)
    program.dump("state", "how it goes on", 4, esi=breath + 0x10)
    program.dump("saved", "how much it reads", 4, esi=reader + 4)
    return program


def of_a_recoil(rng):
    program = Program("a recoil")
    hands = Hands(rng, program)
    fired = rng.random() < 0.7
    made = word(rng.randrange(1 << 32)) + word(rng.randrange(1 << 24) if fired else NEVER) \
        + floats(*(rng.uniform(-3, 3) for _ in range(15)))
    at = program.put(word(hands.weapon) + made, RECOIL_SIZE)
    other = program.put(word(hands.weapon) + floats(*(rng.uniform(-3, 3) for _ in range(17))), RECOIL_SIZE)
    room, _, writer = hands.saved(0x40)
    program.call(RECOIL_SAVE, edi=at, esi=writer)
    # patch 274's byte, where in its run the gun is, follows a shot's
    program.dump("saved", "a saved recoil", 0x38 if fired else 8, esi=room)
    program.write(room + 0x38, 0)
    program.call(RECOIL_LOAD, eax=other, ecx=hands.reader(room, 0x39 if fired else 8))
    program.dump("recoil", "a loaded recoil", RECOIL_SIZE, esi=other)
    program.call(RECOIL_RESET, eax=at)
    program.dump("recoil", "a recoil put back", RECOIL_SIZE, esi=at)
    return program


CHECK = Check(
    kinds=((of_a_spread, 0.45), (of_an_eased, 0.1), (of_a_breath, 0.4), (of_a_recoil, 0.05)),
    own={},
    ported=((EASED_TICK, 0x32FED6), (EASED_SAVE, 0x32FF62), (EASED_LOAD, 0x32FFEB), (START, 0x33114D), (FIRE, 0x331215),
            (BASE, 0x3312EC), (SAVE, 0x33132E), (TICK, 0x331480), (0x331480, 0x331540), (0x331560, 0x3317A4), (0x3317C0, 0x33182C),
            (SHOT, 0x2E1FAF), (0x2E1FB0, 0x2E2113), (PELLET, 0x2E2396), (0x2E4850, 0x2E48EA), (0x2E49F0, 0x2E4A6D),
            (0x31D040, 0x31D0ED), (0x31D140, 0x31D181), (0x31D190, 0x31D1FA), (0x31D200, 0x31D2B7), (CAN_HOLD, 0x31D3F7),
            (LETS_GO, 0x31D427), (INSUFFICIENT, 0x31D442), (BREATH_TICK, 0x31D968), (BREATH_START, 0x31DA2F),
            (BREATH_SAVE, 0x31DAFC), (BREATH_LOAD, 0x31DBF6), (RECOIL_SAVE, 0x3320B0), (RECOIL_LOAD, 0x33213A),
            (RECOIL_RESET, 0x3321D9)),
    entry=GUN_TICK,
    told=1.0,
    untold=frozenset((
        0x3312A6,                                                          # who keeps the ammunition is counted, never nobody
        0x2E48E0, 0x2E49FD, 0x2E4A4B,                                      # about 0, from 0
        0x2E4A41, 0x31D16B, 0x31D16D, 0x31D27A, 0x31D737,                  # a whole number over 2^31
        0x31D173,                                                          # the hold's first tick writes over it
        0x31D87D,                                                          # times 0
        0x31D900, 0x31D90C, 0x31D918, 0x31D937,                            # written, and written over before anybody reads it
        0x31D98B, 0x31DA1A, 0x31DA28, 0x31DBE2, 0x31DBEC,                  # a word of the three states that nobody reads
    )),
    # the sway of one wholly out of breath: 1 less a sine that is 1 to its last bits
    faint=(("breath", 4), ("breath", 8), ("saved breath", 4), ("saved breath", 8)),
    # Windows' name of the thread, which our own locks ask
    setup="    mov dword [0x870118], thread\n",
    extra=EXTRA,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 482, "the built exe's spread, breath and saved recoil are the original's")
