#!/usr/bin/env python3
"""Patch 495 (bullet_flight, the Rust bullet over crates/game-core): bullets of the original exe, with what we ship in it, and
of the built one, on this machine's CPU (calls_026g.py), each shot, ticked, saved and loaded by its manager (patch 496):

    python check_bullet_flight_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match's guns, rounds, players and materials of random numbers, and a bullet of theirs, shot, or a blow with the
gun. Either it is put somewhere on its way, saved, and made again from its record, and compared are the bullets, the record and
how much of it is read; or it is ticked, for a few ticks and at times for the same ones again, in a world that lets it meet
what the case says, and compared are the bullet, all it asked of the world and told those it met, what it had shown, in their
order, and which marks are known."""
import math
import struct

import calls_026g as calls
from calls_026g import Check, Program

EMIT, LOAD, SAVE, TICK = 0x322830, 0x321C50, 0x321B90, 0x321D10
#: a manager, and the pool in it; its list and the rooms for bullets come after it here
MANAGER, POOL, BULLET = 0xC0, 0x40, 0x8C
#: a record: what comes before its bullets, and each of them; and in the first one the word of whom it does not hit, its gun's
#: slot, its round's ordinal and what it struck
HEAD, RECORD = 16, 69
NAMES = HEAD + 64
#: where a world has the match's statistics
STATISTICS = 0x18FA8
#: who fires, whom the others are, and a place nobody has
PLACES, NOBODY = (0, 1), 7
OWNER, IGNORED = 0x110, 0x118
#: the materials: too large for a case's things, their table is in the memory of the check, and names the case's first thing
TABLE = calls.ROOM + calls.ROOM_SIZE - 0x10400
MATERIALS, MATERIAL = 6, 0x68
#: what two materials show of a bullet: after the materials; none for some, and the default material's for others
PAIRS, PAIR = calls.FRAME + calls.THINGS + (MATERIALS * MATERIAL + 15 & ~15), 0x90
DEFAULT, IDS = 5, (0, 1, 2, 3, 4, 5, 11)
WITHOUT = {(1, 3), (2, 2), (1, DEFAULT), (2, DEFAULT), (3, 1)}
#: all that a bullet asks and does, in words
SAID, SAYS = TABLE - 0x1000, 0x200
#: what stands at EXTRA
ORDINAL, ENGINE, OWNED, CLAMP, WORLD, OBJECT, USER, BODY, BEGIN, AGAIN, COUNTS, KNOWN = (calls.EXTRA + 0x80 * n for n in range(12))
#: whether the log has filters, the game's own chance, and where marks are known of
FILTERED, CHANCE, MARKS, MARKS_SIZE = 0x1F1D60C, 0xAA32F8, 0xA2AE3B8, 0x14F8
#: the game's setting of how much of its way a bullet's trail shows, s
EXPOSITION = 0xA70838
#: the game's functions that a bullet has something shown by, or the log, and what answers in their place
SHOWS = {0x321FA0: "decal", 0x3222F0: "sound", 0x3223E0: "sparks", 0x3225D0: "trail", 0x111C90: "heading", 0x111D10: "line",
         0x111860: "passes"}
SETUP = "".join((
    f"    mov dword [{TABLE + 0x10308:#x}], {calls.FRAME + calls.THINGS:#x}\n    mov word [{TABLE + 0x1030C:#x}], {DEFAULT}\n",
    *(f"    mov dword [{TABLE + 0x108 + 4 * id:#x}], {calls.FRAME + calls.THINGS + id * MATERIAL:#x}\n" for id in range(1, MATERIALS)),
    *(f"    mov dword [{TABLE + 0x308 + 4 * (one * 128 + other):#x}], {PAIRS + (one + other) % 4 * PAIR:#x}\n"
      for one in IDS for other in IDS if (one, other) not in WITHOUT),
    *(f"    mov byte [{at:#x}], 0E9h\n    mov dword [{at + 1:#x}], {name} - {at + 5:#x}\n" for at, name in SHOWS.items()),
    # atexit, for the marks' lists
    "    mov byte [0x421D91], 0C3h\n"
    # __RTCastToVoid, which asks Windows' thread: a bullet is not a part of anything
    "    mov dword [0x42A390], 0424448Bh\n    mov byte [0x42A394], 0C3h\n"))
WEAPON_TABLE = 0xA04174
UNTOLD = (
    # a bullet's damage falls by its speeds without gravity, whose nothing the game adds and multiplies
    0x32C7B0, 0x32C7B9, 0x32C7C2, 0x32C7ED, 0x32C80F, 0x32C813, 0x32C817,
    0x32C8B4, 0x32C8BD, 0x32C8C6, 0x32C8F1, 0x32C914, 0x32C918, 0x32C91C,
    # and is thrown aside about a line across it that is made with nothing for its height
    0x32DB05, 0x32DB18, 0x32DB25, 0x32DB32, 0x32DB8D, 0x32DC02, 0x32DC2C, 0x32DC72,
    0x32DFD4, 0x32DFE8, 0x32DFFD, 0x32E002, 0x32E053, 0x32E0C0, 0x32E0F7, 0x32E128,
    # a chance is below a million: never one of the numbers an x87 takes for less than nothing
    0x32DBB7, 0x32DC96, 0x32DF2E, 0x32E079,
    # what a log's line is asked by, copied or not
    0x32E5DC, 0x32E5EF, 0x32E836, 0x32E849, 0x32EA5C, 0x32EA6F, 0x32ECDB, 0x32ECEE,
    # what its pierce would fall to on its way, which patch 173 does not let it
    0x32F0FE, 0x32F11A, 0x32F131, 0x32F145, 0x32F152, 0x32F157, 0x32F160, 0x32F164, 0x32F168, 0x32F16F)


def f32(*values):
    return struct.pack(f"<{len(values)}f", *values)


class Thing(bytearray):
    """An object of the game: its size, and what stands where in it."""

    def __init__(self, size, **at):
        super().__init__(size)
        self.has(**at)

    def has(self, **at):
        for where, value in at.items():
            what = value if isinstance(value, (bytes, bytearray)) else f32(value) if isinstance(value, float) else struct.pack("<I", value)
            where = int(where[1:], 16)
            self[where:where + len(what)] = what


def vector(rng, size):
    return [rng.uniform(-size, size) for _ in range(3)]


class Match:
    """What a bullet needs of a match."""

    def __init__(self, rng, program, rooms=1):
        self.program = program
        self.materials = program.put(b"".join(self.material(rng, id) for id in range(MATERIALS)))
        assert program.put(b"".join(self.pair(rng) for _ in range(4))) == PAIRS
        self.names = program.put(b"flesh\0\0\0")
        program.things = program.things.replace(struct.pack("<I", 0xBAADF00D), struct.pack("<I", self.names))
        kit = [rng.uniform(-0.5, 0.5) if rng.random() < 0.3 else 0.0 for _ in range(68)]
        kit = f32(*kit) + b"".join(struct.pack("<5I", 0, 0, 0, 0, 1) for _ in kit)
        profile = program.put(Thing(0xF4) + kit)
        self.slot, self.count = rng.choice((7, 10)), rng.choice((1, 2))
        rounds = [self.round(rng) for _ in range(self.count)]
        self.reach = struct.unpack_from("<f", rounds[0], 0x268)[0]
        self.rounds = [program.put(round) for round in rounds]
        inventory = Thing(0x168)
        self.gun = program.put(bytes(0x5F0))
        slots = [2 + n for n in range(self.count)]
        for slot, at in zip(slots, self.rounds):
            inventory.has(**{f"_{0x10C + 4 * slot:X}": at})
        inventory.has(**{f"_{0x10C + 4 * self.slot:X}": self.gun + 0x10})
        self.inventory = program.put(inventory)
        self.players = [program.put(self.player(rng, place, profile)) for place in PLACES]
        self.engine = program.put(struct.pack("<9I", ENGINE, *(self.players + [0] * (8 - len(PLACES)))))
        self.gravity = [0.0, -9.81, 0.0] if rng.random() < 0.7 else vector(rng, 10)
        around = f32(*(-rng.uniform(100, 3000) for _ in range(3)), *(rng.uniform(100, 3000) for _ in range(3)))
        self.physics = program.put(Thing(0x60, _0=WORLD, _48=around))
        self.core = program.put(struct.pack("<I", program.put(struct.pack("<I", COUNTS)))) - STATISTICS
        self.manager = self.bullets(rng, rooms)
        posture = program.put(struct.pack("<10I", *(0,) * 8, rng.choice((0, 1)), rng.choice((0, 3))))
        animations = program.put(struct.pack("<9I", *(0,) * 8, posture))
        gun = Thing(0x5F0, _0=WEAPON_TABLE, _8=self.players[0], _260=self.inventory, _264=self.slot, _278=animations,
                    _51C=rng.uniform(10, 120), _520=rng.uniform(0.2, 3), _52C=rng.uniform(0, 1.5), _530=rng.uniform(0.5, 2),
                    _534=rng.uniform(0.1, 1), _53C=self.data(rng, blow=True), _5AC=program.put(struct.pack(f"<{self.count}I", *slots)),
                    _5B0=self.count, _5E8=rng.choice((0, 1)))
        program.things = replaced(program.things, self.gun, gun)

    def bullets(self, rng, count):
        """A manager with none in the air, and room for so many."""
        at = calls.FRAME + calls.THINGS + len(self.program.things)
        rooms = [at + MANAGER + 4 * count + BULLET * n for n in range(count)]
        manager = Thing(MANAGER, _0=rng.getrandbits(32), _4=rng.getrandbits(32), _8=at + MANAGER, _C=at + MANAGER, _10=rooms[0],
                        _14=f32(*self.gravity), _60=rooms[0], _74=count, _78=rooms[0], _80=at + POOL, _84=1, _90=self.engine,
                        _94=TABLE, _98=self.physics, _A0=count, _A4=64, _AC=1.0, _B0=0.1, _B4=0xFFFFFFFF, _B8=self.core)
        free = b"".join(struct.pack("<I", then).ljust(BULLET, b"\xAB") for then in (*rooms[1:], 0))
        assert self.program.put(manager + b"\xAB" * 4 * count + free) == at
        return at

    def material(self, rng, id):
        share = lambda most: rng.choice((0.0, 1.0, rng.uniform(0, most), rng.uniform(0, most)))
        return Thing(MATERIAL, _0=0xBAADF00D, _4C=rng.choice((0.0, 1.0, rng.uniform(0, 6))), _50=share(1), _54=share(2), _58=share(1.5),
                     _5C=share(1.5), _60=share(1.5), _64=struct.pack("<2H", id or 11, 0xFFFF))

    def pair(self, rng):
        pair = Thing(PAIR, _74=rng.choice((0, 1)), _84=rng.uniform(0.5, 3), _8C=rng.uniform(0, 0.6), _78=rng.uniform(0.01, 0.3),
                     _7C=rng.uniform(0.01, 0.3), _80=rng.uniform(0.01, 0.3), _88=rng.uniform(0.01, 0.3))
        for n in range(4):
            sparks = rng.randrange(4)
            pair.has(**{f"_{0x8 + 4 * n:X}": rng.choice((0, rng.getrandbits(31) | 1)), f"_{0x24 + 16 * n:X}": 0x30000000 + n * 64,
                        f"_{0x28 + 16 * n:X}": 0x30000000 + n * 64 + sparks * 4, f"_{0x64 + 4 * n:X}": rng.randrange(sparks + 1)})
        pair.has(**{f"_{at:X}": rng.choice((0, 0x31000000 + at)) for at in (0x18, 0x1C, 0x20)})
        return pair

    def way(self, rng):
        """What a bullet meets, one after the other."""
        put = self.program.put
        battery = put(Thing(0x18, _0=USER, _C=put(struct.pack("<2I", put(struct.pack("<I", BODY)), 0)) - 0x2A8))
        trap = put(Thing(0x18, _0=USER, _4=calls.FRAME + calls.THINGS + len(self.program.things)))
        somebody = put(Thing(0x18, _0=USER, _4=calls.FRAME + calls.THINGS + len(self.program.things), _8=self.players[1],
                             _14=rng.choice((0.0, 0.0, rng.uniform(1, 90)))))
        own = put(Thing(0x18, _0=USER, _4=rng.choice(self.players) + IGNORED))
        thing = lambda user: put(Thing(0x18, _0=OBJECT, _C=user, _10=struct.pack("<4H", *(rng.choice((1, 2, 3, 4, 5, 40, 0xFFFF)) for _ in range(4)))))
        things = {thing(put(Thing(0x18, _0=USER))): 8, thing(0): 1, thing(battery): 2, thing(trap): 2, thing(somebody): 3, thing(own): 1}
        way = b""
        for _ in range(rng.randrange(1, 13)):
            if rng.random() < 0.2:
                way += Thing(28)
                continue
            along = rng.choice((-rng.uniform(0, 0.3), -rng.uniform(0, 1), -rng.uniform(0, 1), rng.uniform(0, 1), rng.uniform(-1.2, 1.2),
                                rng.choice((0.0, -1.0, -1.2, 1.2))))
            aside, about = math.sqrt(max(1 - along * along, 0)), rng.uniform(0, math.tau)
            way += struct.pack("<I4f2I", rng.choices(*zip(*things.items()))[0], rng.choice((0.0, 1.0, *(rng.random() for _ in range(6)))),
                               along, aside * math.cos(about), aside * math.sin(about), rng.randrange(600), rng.choice((0, 0, 1)))
        return put(way + struct.pack("<I", 0xFFFFFFFF))

    def player(self, rng, place, profile):
        return Thing(0x6BC, _10C=self.inventory, _114=place, _118=OWNED, _33C=rng.choice((0, 1, 1)), _6B8=profile)

    def data(self, rng, blow=False):
        """ammo_data: a round's, or a blow's with the gun."""
        nearer, farther = sorted((rng.uniform(0, 200), rng.uniform(0, 400)))
        drag = rng.choice((0.0, 0.1, rng.uniform(0, 3), rng.uniform(0, 1), rng.uniform(0, 1), rng.uniform(-1, 0.1)))
        return Thing(0x50, _0=1.7 if blow else rng.uniform(20, 900), _8=rng.uniform(0.2, 2), _14=0.01, _18=nearer, _1C=farther,
                     _20=rng.uniform(0.1, 1), _24=rng.uniform(0, 5), _28=drag, _2C=rng.uniform(0.05, 1.8),
                     _30=rng.choice((0.0, rng.uniform(0, 0.6))), _34=rng.choice((0.0, rng.uniform(0, 0.6))), _38=rng.uniform(0, 1.2), _44=rng.choice((1, 8)),
                     _46=struct.pack("<H", rng.choice((1, 2, 40, 0xFFFF))), _4C=1 if blow else 0)

    def round(self, rng):
        return Thing(0x2B8, _D0=5, _268=self.data(rng))

    def shoot(self, rng, velocity=None):
        """A bullet of the gun's, the manager's first."""
        blow = rng.random() < 0.2
        velocity = velocity or rng.choice((vector(rng, 900), vector(rng, 900), vector(rng, 100), vector(rng, 1.7),
                                           [0.0, rng.uniform(-300, 300), 0.0], [1e-4, 300.0, 1e-3], [0.0, 0.0, 0.0], [200.0, 5.0, -200.0]))
        data = self.gun + 0x53C if blow else rng.choice(self.rounds) + 0x268
        shooter, ignored = rng.choice(self.players), rng.choice(self.players)
        bullet, program = self.manager + MANAGER + 4, self.program
        self.now = rng.getrandbits(24)
        # a yes or a no is a byte: the rest of its word is whatever it was
        program.call(EMIT, self.manager, program.put(f32(*vector(rng, 200))), program.put(f32(*velocity)), data, self.now,
                     shooter + OWNER, ignored + IGNORED, 0xAB00 | rng.choice((0, 1)), edi=self.gun)
        program.dump("bullet", "a bullet shot", BULLET, esi=bullet)
        return bullet


def replaced(things, at, by):
    at -= calls.FRAME + calls.THINGS
    return things[:at] + bytes(by) + things[at + len(by):]


def of_a_record(rng):
    program = Program("a bullet and its record")
    match = Match(rng, program)
    bullet = match.shoot(rng)
    # somewhere on its way
    program.write(bullet + 0x54, struct.unpack("<I", f32(rng.uniform(0, 100)))[0])
    program.write(bullet + 0x64, struct.unpack("<I", f32(rng.choice((0.0, rng.uniform(0, 1), rng.uniform(0, 10)))))[0])
    program.write(bullet + 0x68, struct.unpack("<I", f32(rng.uniform(0, 500)))[0])
    program.write(bullet + 0x84, rng.randrange(31))
    program.write(bullet + 0x88, 0xFFFFAB00 | rng.randrange(3))
    struck = rng.choice((0, *range(1, MATERIALS)))
    program.write(bullet + 0x4C, struck and match.materials + struck * MATERIAL)
    saved = program.put(b"", 0x60)                                     # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x60, 0))
    program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), edi=match.manager)
    program.dump("saved", "a record", 0x60, esi=saved)
    program.dump("saved", "how long a record is", 4, esi=packet + 12)
    if rng.random() < 0.4:                                             # another gun is in its slot now, or somebody left
        program.write(saved + NAMES, rng.choice((*PLACES, NOBODY)) | match.slot << 8 | rng.randrange(5) << 16 | rng.choice((0, 3, 90)) << 24)
    other = match.bullets(rng, 1)
    reader = program.put(struct.pack("<3I", saved, saved, HEAD + RECORD))
    program.call(LOAD, reader, eax=other)
    program.dump("bullet", "a bullet of a record", BULLET, esi=other + MANAGER + 4)
    program.dump("saved", "how much of a record is read", 4, esi=reader + 4)
    return program


def of_a_way(rng):
    program = Program("a bullet's ticks")
    match = Match(rng, program)
    ticks = [rng.choice((50, 50, 0, rng.randrange(1, 60), rng.randrange(1500))) for _ in range(rng.choice((1, 2, 2, 3, 4)))]
    velocity, real = None, lambda value: struct.unpack("<I", f32(value))[0]
    how = rng.choices(("any", "falls", "stands still", "at its reach", "not shot yet"), (26, 1, 3, 9, 1))[0]
    if how == "falls":                                                 # its trail is longer than its way
        velocity, ticks[0] = [0.0, rng.uniform(-3, -1.1), 0.0], rng.randrange(550, 950)
    elif how == "stands still":                                        # for a moment, at the top of its way
        velocity, ticks[0] = [rng.uniform(0, 4e-3), 4.905 + rng.choice((0, rng.uniform(0, 4e-3))), rng.uniform(0, 4e-3)], 500
    elif how == "at its reach":
        velocity, ticks[0] = vector(rng, rng.choice((300, 30, 30))), rng.randrange(20, 1000)
    elif how == "not shot yet":
        ticks = [-rng.randrange(1, 1 << 31)]
    # how many seconds of its way a trail shows is a setting, which the game reads each time (bullet_tracer_exposition): what
    # the exe has until a game reads startup.cfg, and other numbers
    program.write(EXPOSITION, real(rng.choice((0.5, 0.5, 0.04, 0.2, 1.5, rng.uniform(0, 2)))))
    bullet = match.shoot(rng, velocity)
    if how in ("falls", "stands still"):
        program.write(bullet + 0x6C, 0)
    elif how == "not shot yet":                                        # the weeks since then by the clock's wrap, all flown
        single = lambda value: struct.unpack("<f", f32(value))[0]
        program.write(bullet + 0x64, real(single((1 << 32) + ticks[0]) * single(0.001)))
    elif how == "at its reach":                                        # without the air, or as if
        program.write(bullet + 0x6C, real(-rng.uniform(0, 1)))
        time = ticks[0] / 1000
        way = math.hypot(*(v * time + g * time * time / 2 for v, g in zip(velocity, match.gravity)))
        program.write(bullet + 0x40, match.rounds[0] + 0x268)
        program.write(bullet + 0x68, real(match.reach - way * rng.choice((rng.uniform(0.9, 1.1), rng.uniform(0.99, 1.01)))))
    if rng.random() < 0.1:
        program.write(match.manager + 0x90, 0)
    if rng.random() < 0.1:                                             # the last of its stretches, and of its ricochets
        program.write(bullet + 0x84, rng.choice((1, 28, 29, 30)))
        program.write(bullet + 0x88, 0xFFFFAB00 | rng.randrange(3))
    program.write(FILTERED, rng.choice((0, 0x100)))
    program.write(CHANCE, rng.getrandbits(32))
    if rng.random() < 0.05:
        program.write(MARKS + rng.randrange(4) * MARKS_SIZE + 0x14F0, rng.choice((0, 2)))
    way = match.way(rng) if how == "any" or rng.random() < 0.3 else program.put(struct.pack("<I", 0xFFFFFFFF))
    again, whole = rng.random() < 0.3, MANAGER + 4 + BULLET
    if again:
        before = program.put(b"", whole)
        program.op(calls.COPY, ecx=whole // 4, esi=match.manager, edi=before)
    program.call(BEGIN, way, bullet)
    for _ in range(1 + again):
        now = match.now
        for tick in ticks:
            now += tick
            program.call(TICK, tick & 0xFFFFFFFF, now & 0xFFFFFFFF, 0xAB01, ecx=match.manager)
        program.dump("bullet", "a ticked bullet", BULLET, esi=bullet)
        if again:                                                      # the match goes back, and the same ticks come again
            program.op(calls.COPY, ecx=whole // 4, esi=before, edi=match.manager)
            program.call(AGAIN, way)
    for kind, name in enumerate(("stay", "glance off", "go out", "go in")):
        for place in PLACES:
            known = program.call(KNOWN, MARKS + kind * MARKS_SIZE, place)
            program.gives(known, f"the marks known of bullets of {place} that {name}")
    program.dump("said", "how much was asked and shown, and all of it", 8, esi=SAID - 8)
    program.dump("chance", "the game's chance", 4, esi=CHANCE)
    program.dump("chance", "the match's chance", 4, esi=match.manager)
    program.dump("said", "what was asked and shown", 4 * SAYS, esi=SAID)
    return program


def jump(at, to):
    return b"\xE9" + struct.pack("<i", to - at - 5)


#: how the check's own code tells what was asked: the macros, and what they call
WORDS = f"""
SAYS equ {SAYS}
SAID equ {SAID}
%macro stands 1                         ; what follows, there
    times (%1 - {calls.DATA}) - ($ - $$) db 0CCh
%endmacro
%macro says 2+                          ; what it was told, of which it takes so many bytes off
    push %%what
    call told
    add esp, 4
    ret %1
%%what: db %2, "."
%endmacro
"""
LOG = f"""
told:                                   ; (what each word is) of its caller's
    pushad
    mov ebx, [esp + 36]
    lea edi, [esp + 44]
    movzx eax, byte [ebx]
    call say
.next:
    inc ebx
    mov al, [ebx]
    cmp al, '.'
    je .end
    cmp al, 'a'
    je .eax
    cmp al, 'c'
    je .ecx
    cmp al, 'e'
    je .at_eax
    cmp al, 'm'
    je .in_air
    mov esi, [edi]
    add edi, 4
    cmp al, '-'
    je .next
    cmp al, 'v'
    je .vector
    cmp al, 'h'
    je .hit
    cmp al, 's'
    je .text
    cmp al, 'b'
    je .a_bullet
    mov eax, esi
    call say
    jmp .next
.eax:
    mov eax, [esp + 28]
    call say
    jmp .next
.ecx:
    mov eax, [esp + 24]
    call say
    jmp .next
.a_bullet:                              ; and its manager for .in_air
    mov eax, esi
    call say
    mov eax, [esi + 44h]
    mov [air], eax
    jmp .next
.in_air:                                ; how many bullets have their rooms, and which are listed
    mov edx, [air]
    mov eax, [edx + 70h]
    call say
    mov esi, [edx + 8]
.listed:
    cmp esi, [edx + 0Ch]
    je .next
    lodsd
    call say
    jmp .listed
.at_eax:
    mov esi, [esp + 28]
.vector:
    mov ecx, 3
    call words
    jmp .next
.hit:
    mov ecx, 9
    call words
    movzx eax, byte [esi]
    call say
    jmp .next
.text:
    call says_text
    jmp .next
.end:                                   ; and what the bullet is then
    mov esi, [whose]
    mov ecx, {BULLET // 4}
    xor edx, edx
.bullet:
    lodsd
    rol edx, 5
    xor edx, eax
    loop .bullet
    mov eax, edx
    call say
    popad
    ret
says_text:
    movzx eax, byte [esi]
    inc esi
    test al, al
    jz .end
    call say
    jmp says_text
.end:
    ret
words:
    lodsd
    call say
    loop words
    ret
say:
    push ecx
    mov ecx, [SAID - 8]
    cmp ecx, SAYS
    jnc .full
    mov [SAID + ecx * 4], eax
.full:
    inc dword [SAID - 8]
    mov ecx, [SAID - 4]
    rol ecx, 5
    xor ecx, eax
    imul ecx, 01000193h
    mov [SAID - 4], ecx
    pop ecx
    ret
align 4
next: dd 0
whose: dd 0
air: dd 0
"""
CHECK = Check(
    kinds=((of_a_record, 1.0), (of_a_way, 3.0)),
    own={},
    ported=((0x32BA60, 0x32BBB8), (0x32BBC0, 0x32BEBC), (0x32BEC0, 0x32C176), (0x32C180, 0x32C513), (0x32C520, 0x32C94F),
            (0x32C950, 0x32D4D8), (0x32D4E0, 0x32EE1A), (0x32EE20, 0x32F185)),
    entry=EMIT,
    told=1.0,
    untold=frozenset(UNTOLD),
    setup=SETUP,
    # an ordinal past the gun's rounds is its blow's; whose player a place's is; whose a hit is
    extra=WORDS + f"""
    mov eax, [edi + 0Ch]
    cmp cl, [eax - 10h + 5B0h]
    jbe known_ordinal
    mov cl, [eax - 10h + 5B0h]
known_ordinal:
    test eax, eax
    jmp 0x32BDBF
stands {ENGINE}
    times 6 dd 0
    dd traced, untraced, 0, player
player:
    movzx eax, byte [esp + 4]
    mov eax, [ecx + 4 + eax * 4]
    ret 4
stands {OWNED}
    dd 0, 0, owned, 0, 0, 0, 0, 0, 0, hit
owned:
    lea eax, [ecx - {IGNORED}]
    ret
stands {CLAMP}
    comiss xmm0, [one]
    jna .is
    comiss xmm0, [endless]
    jnc .is
    movss xmm0, [one]
.is:
    movss [esp + 78h], xmm0
    jmp 0x32DA6E
one: dd 1.0
endless: dd 7F800000h
stands {WORLD}
    times 18 dd 0
    dd ray, 0, 0, 0, 0, 0, 0, 0x728F0
stands {OBJECT}
    times 4 dd 0
    dd material
stands {USER}
    dd receiver, 0, is_player, 0, battery, 0, 0, 0, 0, hit
stands {BODY}
    times 8 dd 0
    dd pushed
stands {BEGIN}
    push edi
    mov ecx, SAYS + 2
    xor eax, eax
    mov edi, SAID - 8
    rep stosd
    pop edi
    mov eax, [esp + 8]
    mov [whose], eax
    jmp {AGAIN}
stands {AGAIN}
    mov eax, [esp + 4]
    mov [next], eax
    ret
stands {COUNTS}
    times 9 dd 0
    dd over
traced:                                 ; its number is its id's
    mov eax, [esp + 4]
    mov edx, [eax + 4]
    mov [eax + 8Ah], dl
    mov byte [eax + 8Bh], 0
    says 4, "Tbm"
untraced: says 4, "Ubm"
over: says 4, "Obm"
stands {KNOWN}
    push esi
    imul eax, [esp + 12], 10Ch
    add eax, [esp + 8]
    mov esi, [eax]
    mov ecx, [eax + 4]
    mov eax, [eax + 8]
    sub eax, ecx
.next:
    cmp esi, ecx
    jnc .end
    imul eax, 01000193h
    xor eax, [esi]
    imul eax, 01000193h
    movzx edx, word [esi + 4]
    xor eax, edx
    add esi, 8
    jmp .next
.end:
    pop esi
    ret
receiver:
    mov eax, [ecx + 4]
    ret
is_player:
    mov eax, [ecx + 8]
    ret
battery:
    mov eax, [ecx + 0Ch]
    ret
material:                               ; of a part and what kind it is of
    mov eax, [esp + 4]
    mov edx, [esp + 8]
    and eax, 1
    and edx, 1
    lea eax, [eax + edx * 2]
    movzx eax, word [ecx + 10h + eax * 2]
    or eax, 0ABCD0000h
    says 8, "Tw"
; what a bullet asks and does: words, vectors, hits and texts, in the order they are told
decal: says 32, "Eawwwvvvww"
sound: says 12, "Swwv"
sparks: says 20, "Pewwvvw"
trail: says 20, "Lwwvvw"
heading: says 28, "H-----sw"
passes:
    xor eax, eax
    says 0, "Fsw"
pushed: says 8, "Ucvh"
hit:
    mov eax, [esp + 28]
    mov edx, [esp + 20]
    mov [eax + 54h], edx                ; a player's keeps it
    mov edx, [ecx + 14h]
    test edx, edx
    jz .said
    mov [eax + 1Ch], edx
.said:
    says 40, "Bcwwwwwwwhww"
ray:
    push .what
    call told
    add esp, 4
    push ebx
    mov eax, [esp + 8]
    mov ebx, [next]
    mov edx, [ebx]
    cmp edx, -1
    je .nothing
    add dword [next], 28
    test edx, edx
    jz .nothing
    mov [eax + 1Ch], edx
    mov edx, [ebx + 20]
    mov [eax + 20h], edx
    mov edx, [ebx + 24]
    mov [eax + 24h], dl
    movss xmm0, [ebx + 4]
    movss [eax + 0Ch], xmm0
    mulss xmm0, [esp + 20]
    mov ecx, [esp + 12]
    mov edx, [esp + 16]
%assign n 0
%rep 3
    movss xmm1, [edx + n]
    mulss xmm1, xmm0
    addss xmm1, [ecx + n]
    movss [eax + n], xmm1
    movss xmm1, [edx + n]
    mulss xmm1, [ebx + 8]
    movss [eax + 10h + n], xmm1
%assign n n + 4
%endrep
%macro aside 4                          ; to one of the normal's, so much of one of the direction's
    movss xmm1, [edx + %3]
    mulss xmm1, [ebx + %4]
    movss xmm2, [eax + 10h + %1]
    %2 xmm2, xmm1
    movss [eax + 10h + %1], xmm2
%endmacro
    aside 0, addss, 4, 12
    aside 4, subss, 0, 12
    aside 4, addss, 8, 16
    aside 8, subss, 4, 16
    pop ebx
    ret 32
.nothing:
    mov dword [eax + 1Ch], 0
    pop ebx
    ret 32
.what: db "R-vvwwwww."
line:                                   ; the text it comes to
    pushad
    mov ebx, [esp + 36]
    mov edi, [esp + 40]
.next:
    movzx eax, byte [ebx]
    inc ebx
    test al, al
    jz .end
    cmp al, '%'
    je .text
    call say
    jmp .next
.text:
    inc ebx
    mov esi, [edi]
    add edi, 4
    call says_text
    jmp .next
.end:
    popad
    ret 8
""" + LOG,
    # patches 173 and 175: a bullet's piercing does not fall with the way it flew, and every wall costs it something, 1 - q^3 (2 - q) of
    # it, q the wall's armour over it; patch 420: a player costs it no less than nothing.
    # patch 85's record: its quiet byte always, and no ordinal past the gun's rounds
    patched=((0x32C14F, bytes.fromhex("7620"), bytes.fromhex("6690")), (0x32BE19, bytes.fromhex("760e"), bytes.fromhex("6690")),
             (0x32BDBA, bytes.fromhex("8b470c85c0"), jump(0x32BDBA, ORDINAL)),
             (0x32F174, bytes.fromhex("f30f114f74"), bytes.fromhex("0f1f440000")),
             (0x32D99E, bytes.fromhex("f6c4447b17f30f5ccaf30f5eca0f2fd972050f28cbeb080f2fc173030f28c80f28d0f30f5cd10f28caf30f59caf30f5cc1"),
              # q = A / P; past 1 it stops: 1 - q; no armour costs nothing
              bytes.fromhex("f6c4447b2cf30f5ed10f2fd0731d0f28c8f30f5ccaf30f58c8" + "f30f59ca" * 3 + "f30f5cc1eb06f30f5cc26690")),
             (0x32DA68, bytes.fromhex("f30f11442478"), jump(0x32DA68, CLAMP) + b"\x90")),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 495, "the built exe's bullets are the original's")
