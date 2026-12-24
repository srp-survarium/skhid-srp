#!/usr/bin/env python3
"""Patch 495 (bullet_flight, the Rust bullet over crates/game-core): bullets of the original exe, with what we ship in it, and
of the built one, on this machine's CPU (calls_026g.py):

    python check_bullet_flight_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match's guns, rounds, players and materials of random numbers, and a bullet of theirs: shot, or a blow with the
gun, put somewhere on its way, saved, and made again from its record. Compared are the bullets, the record and how much of it
is read."""
import struct

import calls_026g as calls
from calls_026g import Check, Program

MAKE, LOAD, SAVE = 0x32BA60, 0x32BBC0, 0x32BEC0
BULLET, RECORD = 0x8C, 69
#: a record's word of whom it does not hit, its gun's slot, its round's ordinal and what it struck
NAMES = 64
#: who fires, whom the others are, and a place nobody has
PLACES, NOBODY = (0, 1), 7
OWNER, IGNORED = 0x110, 0x118
#: the materials: too large for a case's things, their table is in the memory of the check, and names the case's first thing
TABLE = calls.ROOM + calls.ROOM_SIZE - 0x10400
MATERIALS, MATERIAL = 6, 0x68
#: what stands at EXTRA
ORDINAL, ENGINE, OWNED = calls.EXTRA, calls.EXTRA + 0x40, calls.EXTRA + 0x80
SETUP = f"    mov dword [{TABLE + 0x10308:#x}], {calls.FRAME + calls.THINGS:#x}\n" + "".join(
    f"    mov dword [{TABLE + 0x108 + 4 * id:#x}], {calls.FRAME + calls.THINGS + id * MATERIAL:#x}\n" for id in range(1, MATERIALS))
WEAPON_TABLE = 0xA04174
#: a bullet's damage falls by its speeds without gravity, whose nothing the game adds and multiplies
WITHOUT_GRAVITY = (0x32C7B0, 0x32C7B9, 0x32C7C2, 0x32C7ED, 0x32C80F, 0x32C813, 0x32C817,
                   0x32C8B4, 0x32C8BD, 0x32C8C6, 0x32C8F1, 0x32C914, 0x32C918, 0x32C91C)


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

    def __init__(self, rng, program):
        self.program = program
        self.materials = program.put(b"".join(
            Thing(MATERIAL, _4C=rng.choice((0.0, 1.0, rng.uniform(0, 6))), _64=struct.pack("<H", id or 11)) for id in range(MATERIALS)))
        kit = [rng.uniform(-0.5, 0.5) if rng.random() < 0.3 else 0.0 for _ in range(68)]
        kit = f32(*kit) + b"".join(struct.pack("<5I", 0, 0, 0, 0, 1) for _ in kit)
        profile = program.put(Thing(0xF4) + kit)
        self.slot, self.count = rng.choice((7, 10)), rng.choice((1, 2))
        self.rounds = [program.put(self.round(rng)) for _ in range(self.count)]
        inventory = Thing(0x168)
        self.gun = program.put(bytes(0x5F0))
        slots = [2 + n for n in range(self.count)]
        for slot, at in zip(slots, self.rounds):
            inventory.has(**{f"_{0x10C + 4 * slot:X}": at})
        inventory.has(**{f"_{0x10C + 4 * self.slot:X}": self.gun + 0x10})
        self.inventory = program.put(inventory)
        self.players = [program.put(self.player(rng, place, profile)) for place in PLACES]
        self.engine = program.put(struct.pack("<9I", ENGINE, *(self.players + [0] * (8 - len(PLACES)))))
        gravity = f32(0.0, -9.81, 0.0) if rng.random() < 0.8 else f32(*vector(rng, 10))
        self.manager = program.put(Thing(0xB8, _0=rng.getrandbits(32), _14=gravity, _90=self.engine, _94=TABLE))
        posture = program.put(struct.pack("<10I", *(0,) * 8, rng.choice((0, 1)), rng.choice((0, 3))))
        animations = program.put(struct.pack("<9I", *(0,) * 8, posture))
        gun = Thing(0x5F0, _0=WEAPON_TABLE, _8=self.players[0], _260=self.inventory, _264=self.slot, _278=animations,
                    _51C=rng.uniform(10, 120), _520=rng.uniform(0.2, 3), _52C=rng.uniform(0, 1.5), _530=rng.uniform(0.5, 2),
                    _534=rng.uniform(0.1, 1), _53C=self.data(rng, blow=True), _5AC=program.put(struct.pack(f"<{self.count}I", *slots)),
                    _5B0=self.count, _5E8=rng.choice((0, 1)))
        program.things = replaced(program.things, self.gun, gun)

    def player(self, rng, place, profile):
        return Thing(0x6BC, _10C=self.inventory, _114=place, _118=OWNED, _33C=rng.choice((0, 1, 1)), _6B8=profile)

    def data(self, rng, blow=False):
        """ammo_data: a round's, or a blow's with the gun."""
        nearer, farther = sorted((rng.uniform(0, 200), rng.uniform(0, 400)))
        drag = rng.choice((0.0, 0.1, rng.uniform(0, 3), rng.uniform(0, 1), rng.uniform(0, 1), rng.uniform(-1, 0.1)))
        return Thing(0x50, _0=1.7 if blow else rng.uniform(20, 900), _8=rng.uniform(0.2, 2), _14=0.01, _18=nearer, _1C=farther,
                     _20=rng.uniform(0.1, 1), _24=rng.uniform(0, 5), _28=drag, _44=rng.choice((1, 8)),
                     _46=struct.pack("<H", rng.choice((1, 2, 40, 0xFFFF))), _4C=1 if blow else 0)

    def round(self, rng):
        return Thing(0x2B8, _D0=5, _268=self.data(rng))

    def shoot(self, rng):
        """A bullet of the gun's."""
        blow = rng.random() < 0.2
        velocity = rng.choice((vector(rng, 900), vector(rng, 900), vector(rng, 100), vector(rng, 1.7), [0.0, rng.uniform(-300, 300), 0.0],
                               [1e-4, 300.0, 1e-3], [0.0, 0.0, 0.0], [200.0, 5.0, -200.0]))
        data = self.gun + 0x53C if blow else rng.choice(self.rounds) + 0x268
        shooter, ignored = rng.choice(self.players), rng.choice(self.players)
        bullet, program = self.program.put(b"", BULLET), self.program
        # a yes or a no is a byte: the rest of its word is whatever it was
        made = program.call(MAKE, bullet, rng.getrandbits(32), self.manager, rng.getrandbits(24), data, shooter + OWNER, ignored + IGNORED,
                            0xAB00 | rng.choice((0, 1)), edi=self.gun, ecx=program.put(f32(*vector(rng, 200))), eax=program.put(f32(*velocity)))
        program.gives(made, "the shot")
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
    program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), esi=bullet)
    program.dump("saved", "a record", 0x60, esi=saved)
    program.dump("saved", "how long a record is", 4, esi=packet + 12)
    if rng.random() < 0.4:                                             # another gun is in its slot now, or somebody left
        program.write(saved + NAMES, rng.choice((*PLACES, NOBODY)) | match.slot << 8 | rng.randrange(5) << 16 | rng.choice((0, 3, 90)) << 24)
    again = program.put(b"", BULLET)
    reader = program.put(struct.pack("<3I", saved, saved, RECORD))
    made = program.call(LOAD, again, match.manager + 0x14, reader, eax=match.manager, ecx=rng.getrandbits(24))
    program.gives(made, "the bullet of a record")
    program.dump("bullet", "a bullet of a record", BULLET, esi=again)
    program.dump("saved", "how much of a record is read", 4, esi=reader + 4)
    return program


def jump(at, to):
    return b"\xE9" + struct.pack("<i", to - at - 5)


CHECK = Check(
    kinds=((of_a_record, 1.0),),
    own={},
    ported=((0x32BA60, 0x32BBB8), (0x32BBC0, 0x32BEBC), (0x32BEC0, 0x32C176), (0x32C520, 0x32C94F), (0x32C950, 0x32CDC8)),
    entry=MAKE,
    told=1.0,
    untold=frozenset(WITHOUT_GRAVITY),
    setup=SETUP,
    # an ordinal past the gun's rounds is its blow's; whose player a place's is; whose a hit is
    extra=f"""
    mov eax, [edi + 0Ch]
    cmp cl, [eax - 10h + 5B0h]
    jbe known
    mov cl, [eax - 10h + 5B0h]
known:
    test eax, eax
    jmp 0x32BDBF
times {ENGINE - ORDINAL} - ($ - $$ - {ORDINAL - calls.DATA}) db 0
    times 9 dd 0
    dd player
player:
    movzx eax, byte [esp + 4]
    mov eax, [ecx + 4 + eax * 4]
    ret 4
times {OWNED - ORDINAL} - ($ - $$ - {ORDINAL - calls.DATA}) db 0
    dd 0, 0, owned
owned:
    lea eax, [ecx - {IGNORED}]
    ret
""",
    # patch 85's record: its quiet byte always, and no ordinal past the gun's rounds
    patched=((0x32C14F, bytes.fromhex("7620"), bytes.fromhex("6690")), (0x32BE19, bytes.fromhex("760e"), bytes.fromhex("6690")),
             (0x32BDBA, bytes.fromhex("8b470c85c0"), jump(0x32BDBA, ORDINAL))),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 495, "the built exe's bullets are the original's")
