#!/usr/bin/env python3
"""Patch 490 (the Rust body over crates/game-core): the parts of a player's body between hits, of the original exe and of the
built one, on this machine's CPU (calls_026g.py):

    python check_body_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit and a body of some parts, each with a config, wounds and affects of its own: a life begins, its
parts heal in ticks and by medicines, their affects end or are cured, limbs break; or it is saved and loaded by another.
Compared are the player, the kit, the body with its parts, and all that was told on the way: who listens to affects and to
full health, whose artefact changes a regeneration, which effects are asked for, the locks."""
import struct

import calls_026g as calls
from calls_026g import FRAME, LEFT, Check, Program
from check_player_numbers_026g import KIT, LIST, LISTS, make_kit

TICK, FIND, START, FORGET, LIMB = 0x2E5040, 0x2E58B0, 0x2E5290, 0x2E5340, 0x2E5370
SAVE, LOAD, HEAL, CURE = 0x2E53B0, 0x2E5480, 0x32A420, 0x32A6A0
#: a player as far as the parts of a body know them: the kit in use, the profile, the effects they play and the body
PLAYER, KIT_IN_USE, WORLD, PROFILE, EFFECTS, FIRST_EFFECT, BODY_OF = 0x6C0, 0x115, 0x120, 0x6B8, 0x358, 0x384, 0x2E0
KIT_SIZE, MODIFIERS = 0x704, 0xF4
#: a damage model: its parts, who listens to affects and to hits, its clocks, its owner and what protects them
BODY, PARTS, AFFECTED, HURT, TICKED, BROKEN, DURATIONS, OWNER, PROTECTOR = 0x520, 0x108, 0x118, 0x2C8, 0x328, 0x388, 0x38C, 0x3B0, 0x3B8
AFFECTS, LISTENERS = 9, 0x30
#: a part
PART, HIT_KINDS, THRESHOLDS, AILMENTS, MODEL, NAME, NUMBERS = 0x310, 0x18, 0x28, 0x30, 0x7C, 0x80, 0x9C
HIT_TIME, PROTECTORS, SLOWDOWN, HITS, REGENERATION, LISTENER, EFFECT = 0xB0, 0xBC, 0xCC, 0xDC, 0x2E8, 0x2F4, 0x304
MOVEMENT, HEALTH_REGENERATION = 4, 2
#: the kinds our own skills keep their ranks in, and the two the regeneration booster reads: nothing of the original does
OURS = dict.fromkeys((9, 10, 37, 40, 43, 45, 47), 0.0)
NONE = 0xFFFFFFFF
#: the registry of resources, and a place in it
REGISTRY, REGISTERED = 0xAA2E54, 3
#: where all that is told is written down
LOG, LOG_SIZE = calls.ROOM + 0x60000, 0x800
#: who hears of affects, limbs and full health, and what changes a regeneration: their functors' tables
HEARD = "affected", "limb", "adjusted", "healed"
TOLD_AFFECT, TOLD_LIMB, ADJUSTS, TOLD_HEALED = (calls.EXTRA + 8 * n | 1 for n in range(len(HEARD)))
#: what of the game's is done by a stand-in, by where it is
INSTEAD = {0x32A7A0: "play"}


def empty_log(size=LOG_SIZE):
    return f"""
    mov edi, {LOG}
    mov [logged], edi
    mov ecx, {size // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
"""


def logs(size=LOG_SIZE):
    """`log` writes words down, and keeps every register."""
    return f"""
%macro log 1-*
  %rep %0
    push dword %1
    call log_it
  %rotate 1
  %endrep
%endmacro
logged: dd 0
log_it:                                 ; (a word)
    push eax
    push ecx
    mov ecx, [logged]
    mov eax, [esp + 12]
    cmp ecx, {LOG + size}
    jae .full
    mov [ecx], eax
    add dword [logged], 4
.full:
    pop ecx
    pop eax
    ret 4
"""


def setup(instead=INSTEAD, size=LOG_SIZE):
    """An empty log, the locks and the stand-ins."""
    return empty_log(size) + f"""
    mov dword [0x870114], try_enter
    mov dword [0x8700CC], leave_it
    mov dword [0x870118], this_thread
""" + "".join(f"    mov byte [{at}], 0xE9\n    mov dword [{at + 1}], {by} - {at + 5}\n" for at, by in instead.items())


def extra(heard=HEARD, size=LOG_SIZE, more=""):
    """Those tables, then all that is called."""
    return "dd " + ", ".join(f"0, {by}" for by in heard) + logs(size) + f"""
affected:                               ; (who, part, affect, change, time)
    mov edx, esp
    log 1, [edx + 4], [edx + 8], [edx + 12], [edx + 16], [edx + 20]
    ret
limb:                                   ; the same, of a body that counts its broken limbs itself
    mov edx, esp
    log 2, [edx + 12], [edx + 16]
    mov eax, [edx + 4]
    mov ecx, [eax]
    push dword [edx + 16]
    push dword [edx + 12]
    push dword [edx + 8]
    mov eax, {LIMB}
    call eax
    ret
adjusted:                               ; (who: times what the speed, how much later, times what the limit; part, numbers)
    mov edx, esp
    mov eax, [edx + 12]
    log 3, [edx + 8], [eax], [eax + 4], [eax + 8]
    mov edx, [edx + 4]
    movss xmm0, [eax]
    mulss xmm0, [edx]
    movss [eax], xmm0
    mov ecx, [edx + 4]
    add [eax + 4], ecx
    movss xmm0, [eax + 8]
    mulss xmm0, [edx + 8]
    movss [eax + 8], xmm0
    ret
healed:                                 ; (who, time, part)
    mov edx, esp
    log 4, [edx + 4], [edx + 8], [edx + 12]
    ret
play:                                   ; (part, time)
    mov edx, esp
    log 5, [edx + 4], [edx + 8]
    ret 8
try_enter:                              ; (lock)
    mov edx, esp
    log 6, [edx + 4]
    mov eax, 1
    ret 4
this_thread:
    mov eax, 1
    ret
leave_it:
    mov edx, esp
    log 7, [edx + 4]
    ret 4
""" + more


def words(*values):
    return b"".join(struct.pack("<f" if isinstance(value, float) else "<I", value) for value in values)


def functor(table, *held):
    return words(table, calls.UNTOUCHED, *held).ljust(0x20, b"\xAB")


class Body:
    """A player with a body, in a program's memory."""

    def __init__(self, rng, program, names, given=None, effects=False, size=PLAYER):
        self.rng, self.program, self.names = rng, program, names
        self.start = FRAME + calls.THINGS + len(program.things)
        kit = rng.randrange(3)
        self.player = program.put(bytes(size))
        self.kit = make_kit(rng, program, OURS | (given or {}))
        for kind in OURS:                                                  # who asks for one sorts it
            self.poke(self.kit + LISTS + kind * LIST + 16, 1)
        self.model = program.put(bytes(BODY))
        self.program.fill(self.player + KIT_IN_USE, bytes((kit,)))
        self.poke(self.player + PROFILE, self.kit - MODIFIERS - kit * KIT_SIZE)
        self.poke(self.player + BODY_OF, self.model)
        self.poke(self.model + TICKED, rng.randrange(5000), rng.choice((NONE, 1000, 6000)), rng.choice((0, 500)))
        self.poke(self.model + DURATIONS, *(rng.choice((1, 10, 100, rng.randrange(1000))) for _ in range(AFFECTS)))
        self.poke(self.model + OWNER, self.player)
        self.poke(self.model + PROTECTOR, self.model)
        self.parts = [program.put(bytes(PART)) for _ in names]
        self.poke(self.model + PARTS, len(names), calls.UNTOUCHED, self.parts[0], self.parts[-1])
        self.resources = [self.resource(index) for index in (NONE, REGISTERED)] if effects else []
        if effects:
            self.poke(self.player + FIRST_EFFECT, self.played())
        for n, name in enumerate(names):
            self.make_part(self.parts[n], self.parts[n + 1] if n + 1 < len(names) else 0, name)
        for affect in range(AFFECTS):
            self.listen(affect)

    def poke(self, at, *values):
        self.program.fill(at, words(*values))

    def make_part(self, at, after, name):
        rng = self.rng
        most = rng.choice((100.0, 50.0, rng.uniform(1, 300)))
        now = rng.choice((most, 0.0, most * rng.random(), most * rng.random(), most / 2))
        self.poke(at, after)
        self.poke(at + AILMENTS, at + 0x3C, at + 0x3C, at + 0x7C)
        self.poke(at + MODEL, self.model, at + 0x8C)
        self.program.fill(at + 0x8C, name.encode() + b"\0")
        speed, limit = rng.choice((0.0, 1.0, rng.uniform(0, 60))), rng.choice((0.0, 0.5, 1.0, rng.uniform(0, 1.3)))
        self.poke(at + NUMBERS, most, now, speed, limit, rng.choice((0, 0, 1000, rng.randrange(8000))), 0, now)
        self.poke(at + SLOWDOWN, 0, 0, MOVEMENT, rng.choice((0.0, -0.1)))
        self.poke(at + HITS, at + 0xE8, at + 0xE8, at + 0x2E8)
        self.poke(at + EFFECT, *self.reference())
        kinds = 0
        for _ in range(rng.choice((0, 1, 2)) if self.resources else 0):
            kinds = self.program.put(words(kinds, 0, 0.0, 0, 0, 0, *self.reference()))
        self.poke(at + HIT_KINDS, kinds)
        before = 0
        for _ in range(rng.choice((0, 1, 2, 3))):
            affects = [rng.choice((3, 4, rng.randrange(AFFECTS))) for _ in range(rng.choice((0, 1, 2)))]
            share = rng.choice((0.0, 0.25, 0.5, 1.0, rng.random()))
            before = self.program.put(words(before, share, rng.choice((0.0, -0.1, rng.uniform(-0.6, 0.2))), len(affects), 0,
                                            self.playing(), 0, NONE, calls.UNTOUCHED, calls.UNTOUCHED, *affects))
        self.poke(at + THRESHOLDS, before)

    def resource(self, index):
        """An effect's resource, whose place in the registry a world keeps, or its address."""
        at = self.program.put(bytes(0x120))
        self.poke(at + 0xD0, 1000)
        self.poke(at + 0x118, index)
        return at

    def played(self):
        """The effects the player plays, some of them with parts of their own."""
        def effect(resource):
            return self.program.put(words(0, self.program.put(words(calls.UNTOUCHED, 1000)), 0, 0, resource, 0))
        node = 0
        for _ in range(self.rng.choice((1, 2, 3))):
            whole = effect(self.rng.choice(self.resources))
            children = self.program.put(words(*(effect(0) for _ in range(2))))
            node = self.program.put(words(whole, 0, 0, children).ljust(0x4C, b"\0") + words(node))
        return node

    def reference(self):
        """A part's reference to what it plays: {its weak cell, its resource, which part of it}."""
        if not self.resources or self.rng.random() < 0.4:
            return self.playing(), 0, NONE
        return self.playing(), self.rng.choice(self.resources), self.rng.choice((NONE, 0, 1))

    def playing(self):
        """A reference to an effect that others hold too, or none."""
        return self.program.put(words(calls.UNTOUCHED, 1000)) if self.rng.random() < 0.3 else 0

    def linked(self, node, after, count):
        """A list of nodes like `node()`, each with the next one's place at `after`: the first."""
        before = 0
        for _ in range(count):
            before = self.program.put(node() + words(before))
            assert len(node()) == after
        return before

    def listen(self, affect):
        """Who listens to an affect; a body does to its broken limbs."""
        rng, first = self.rng, 0
        if affect in (3, 4) and rng.random() < 0.8:
            first = self.program.put(functor(TOLD_LIMB, self.model) + words(0))
        if rng.random() < 0.3:
            first = self.program.put(functor(TOLD_AFFECT, affect) + words(first))
        self.poke(self.model + AFFECTED + affect * LISTENERS + 0x24, first)

    def is_worn(self, part):
        """Artefacts change its regeneration, and someone waits for its full health."""
        rng = self.rng
        adjust = lambda: functor(ADJUSTS, rng.choice((1.0, 2.0, 0.0)), rng.choice((0, 500, -300 & NONE)), rng.choice((1.0, 0.7, 2.0)))
        self.program.write(part + REGENERATION + 4, self.linked(adjust, 0x20, rng.choice((0, 0, 1, 2))))
        hears = lambda: functor(0) + functor(rng.choice((0, TOLD_HEALED, TOLD_HEALED)), rng.randrange(9))
        self.program.write(part + LISTENER + 4, self.linked(hears, 0x40, rng.choice((0, 0, 1, 2))))

    def ails(self, part, now):
        """It has been hit: its health, when, and what is wrong with it. A part has each affect once."""
        rng, program = self.rng, self.program
        program.write(part + NUMBERS + 4, words_to_int(rng.choice((0.0, 1.0, rng.uniform(0, 100)))))
        program.write(part + HIT_TIME, max(now - rng.choice((0, 1000, rng.randrange(9000))), 0))
        affects = rng.sample(range(AFFECTS), rng.choice((0, 1, 2)))
        for n, affect in enumerate(affects):
            program.write(part + 0x3C + 8 * n, affect)
            program.write(part + 0x40 + 8 * n, now + rng.choice((0, 50, -20, rng.randrange(20000))) & NONE)
        program.write(part + AILMENTS + 4, part + 0x3C + 8 * len(affects))

    def struck(self, part, hits):
        for n in range(hits):
            self.program.fill(part + 0xE8 + 8 * n, words(self.rng.randrange(1 << 16), self.rng.uniform(0, 90)))
        self.program.write(part + HITS + 4, part + 0xE8 + 8 * hits)

    def let_go(self):
        """What a world's load does to a kit and a body first."""
        program = self.program
        for word, value in ((0, 0), (4, 0), (8, 0), (16, 1)):
            program.write(self.kit + LISTS + MOVEMENT * LIST + word, value)
        program.call(FORGET, eax=self.model)

    def dump(self):
        self.program.dump("log", "all that is told", LOG_SIZE, esi=LOG)
        self.program.dump("body", "the player, their kit, their body, its parts and all of them", self.end - self.start, esi=self.start)

    @property
    def end(self):
        return FRAME + calls.THINGS + len(self.program.things)


def words_to_int(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


def some_names(rng, count):
    others = ["head", "body", "body2", "bod", "left_hand", "left_leg", "right_leg"]
    return rng.sample(["infection", "pain"] + rng.sample(others, count), count + 2)


def life(rng, program, body, now, steps):
    """What happens to a body between hits."""
    for _ in range(steps):
        part, what = rng.choice(body.parts), rng.random()
        if what < 0.45:
            elapsed = rng.choice((50, 50, 50, 1000, rng.randrange(20000)))
            now += elapsed
            program.call(TICK, body.model, elapsed, esi=now)
        elif what < 0.6:
            program.call(HEAL, now, rng.choice((0.0, 1000.0, rng.uniform(-20, 60))), esi=part)
        elif what < 0.75:
            program.call(CURE, part, now, rng.randrange(AFFECTS))
        elif what < 0.85:
            name = rng.choice(body.names + ["nothing", "body", "bode"])
            at = program.put(name.encode() + b"\0")
            program.gives(program.call(FIND, eax=body.model + PARTS, ecx=program.put(words(at))), "a part of a name")
        else:
            body.ails(part, now)
    return now


def of_a_body(rng):
    program = Program("a body")
    body = Body(rng, program, some_names(rng, rng.choice((0, 1, 2))), {HEALTH_REGENERATION: rng.uniform(-0.5, 1)})
    now = rng.randrange(10000, 1 << 23)
    if rng.random() < 0.8:
        for part in body.parts:                                            # in the life before
            body.is_worn(part)
        program.call(START, now, edi=body.model)
        body.ails(rng.choice(body.parts), now)
    else:
        for part in body.parts[:2]:
            body.ails(part, now)
    for part in body.parts:
        if rng.random() < 0.7:
            body.is_worn(part)
    life(rng, program, body, now, rng.choice((3, 6, 12)))
    body.dump()
    return program


def of_a_saved_body(rng):
    program = Program("a saved body")
    body = Body(rng, program, some_names(rng, rng.choice((0, 1))), effects=True)
    program.write(REGISTRY + 4 * REGISTERED, body.resources[1])
    now = rng.randrange(10000, 1 << 23)
    program.call(START, now, edi=body.model)
    program.write(body.model + PROTECTOR + 4, rng.choice((0, 0, 1)))
    program.write(body.model + PROTECTOR + 8, rng.randrange(now))
    for part in body.parts:
        body.ails(part, now)
        body.struck(part, rng.choice((0, 1, 3)))
        for n in range(3):
            program.write(part + EFFECT + 4 * n, body.reference()[n])
    now = life(rng, program, body, now, rng.choice((0, 1)))
    room = lambda size: program.put(b"", size)
    saves = [(room(size), size) for size in (0x100, 0x100)]
    packets = [program.put(words(0, at, size, 0)) for at, size in saves]
    writers = [program.put(words(0, 0, 0, 0, 0, packet)) for packet in packets]
    readers = [program.put(words(at, at, size)) for at, size in saves]
    with_effects = rng.random() < 0.7
    program.call(SAVE, writers[1] if with_effects else 0, eax=body.model, esi=writers[0])
    body.ails(rng.choice(body.parts), now)
    body.let_go()
    program.call(LOAD, body.model, readers[1] if with_effects else 0, calls.UNTOUCHED, eax=readers[0])
    life(rng, program, body, now, rng.choice((0, 2)))
    body.dump()
    return program


#: the rooms of the functions that two of a body's protectors are, past what they hold: whatever was on the stack
LEFT_OVER = [PROTECTOR + at + 4 * n for at in (0x28, 0x108) for n in range(4)]
ROOMS = [PLAYER + KIT + at for at in LEFT_OVER]

CHECK = Check(
    kinds=((of_a_body, 0.6), (of_a_saved_body, 0.4)),
    own={"body": ROOMS},
    ported=((0x2E5040, 0x2E5076), (0x2E5290, 0x2E5340), (0x2E5340, 0x2E5369), (0x2E5370, 0x2E53A9), (0x2E53B0, 0x2E5474),
            (0x2E5480, 0x2E5547), (0x2E58B0, 0x2E58FA), (0x2E5900, 0x2E5948), (0x2E5990, 0x2E5A0A), (0x32A420, 0x32A4A3), (0x32A4B0, 0x32A5F6), (0x32A600, 0x32A693), (0x32A6A0, 0x32A736),
            (0x32A9C0, 0x32AA8D), (0x32AC90, 0x32ADF6), (0x32AE00, 0x32AFD3), (0x32AFE0, 0x32B4B1), (0x32B720, 0x32B79A),
            (0x32B7A0, 0x32B7EE), (0x32B920, 0x32B99D)),
    entry=TICK,
    told=1.0,
    untold=frozenset((
        0x32A592,                                                    # a tick of more than 2^31 ms
        0x32AD96, 0x32B244,                                          # what follows a node that joined last
        0x32B045, 0x32B09F, 0x32B0A6,                                # an assertion: more affects than a part has room for
        0x32ADCB, 0x32ADD0, 0x32B2C0, 0x32B2C6, 0x32B401, 0x32B407,  # the game's heap, which takes an effect's last cell
    )),
    setup=setup(),
    extra=extra(),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 490, "the built exe's bodies between hits are the original's")
