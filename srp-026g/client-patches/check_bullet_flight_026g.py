#!/usr/bin/env python3
"""Patch 495 (bullet_flight, the Rust bullet over crates/game-core): bullets of the original exe, with what we ship in it, and
of the built one, on this machine's CPU (calls_026g.py), each shot, ticked, kept and loaded by its match (patch 496):

    python check_bullet_flight_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match's guns, rounds, players and materials of random numbers, and a bullet of theirs, shot, or a blow with the
gun. Either its world is kept, written as a world's bytes, changed there to a bullet somewhere on its way, read as another
game's world and loaded, and compared are the bytes before and after and what the bullet does in a tick then; or it is ticked,
for a few ticks and at times for the same ones again from a state its world kept, in a world that lets it meet what the case
says, and compared are the world's bytes, all the bullet asked of the world and told those it met, what it had shown, in their
order, and which marks are known.

WHAT IS COMPARED, AND WHY NOT THE BULLET'S OWN MEMORY

A match's bullets are rows of the match's state in the built exe (docs/PLAN-RUST-ENGINE.md, "The match's state in Rust:
how"): it has no pool, no list and no bullet at an address of the original's. So nothing of an exe's own memory of a bullet is
compared, and no row writes into one. Compared is what either exe gives of a bullet to who is outside it:

- the bytes its world is written as (game_state_history_item::serialize 0x324BE0, of a state the world was kept in): a
  bullet's 69 bytes there are all a world holds of it;
- the record that who is called with a bullet is handed (the ray test that asks for it, who takes a hit, its trail): every
  field of its 8Ch bytes, as one word beside the bullet's id (`record`), at every such call, in the calls' order;
- which bullets have a tracer (a bit each, by the id's low byte): not when a tracer was made. The built exe keeps a bullet's
  tracer over a load where the original took every one away and made it again (the plan's Differences).

A bullet is put somewhere on its way through a world's bytes, as another game's world brings it: the one way there is to
make a bullet that was not shot here. So no row has what a world cannot say: a bullet whose ignored player is not its
shooter's (a gun hands both of its one user, +594h and +598h at 0x2E24ED..0x2E24FE; the format's check refuses another,
srp_validate::world::bullets), or a number that is none. A round's drag is its round's, not the bullet's to change.

THE MATCH AROUND THEM

The bullets' manager is in a world (check_world_026g.py's, with nobody in it, no rule and no thing): a state is kept by the
world's own save (0x2D2570) and loaded by its load (0x2D2770). The built exe's state of the match begins where a match is
made and its bullets are (the sites match_core.made 0x2D5603 and bullets.made 0x322739, each called alone: both exes return
right behind them), in the room the check hands it for the process's (VirtualAlloc). A world of another game is read where
the game reads one (world_load.read, 0x2D0B70's start alone, with the match's respawn rule named for the read), then the
state is read of its bytes by the game's own reader (0x324D80) and loaded. What a match did is not counted in a kept state
here (the world has its statistics only while no state is kept or loaded): that is check_match_statistics_026g.py's."""
import math
import os
import re
import struct

import calls_026g as calls
import check_world_026g as world
from calls_026g import Check, Program

EMIT, TICK = 0x322830, 0x321D10
#: the manager's own save and load, which the world's call: the original's code, gone from the built exe
LOAD, SAVE = 0x321C50, 0x321B90
#: a manager, and the pool in it; its list and the rooms for bullets come after it here
MANAGER, POOL, BULLET = 0xC0, 0x40, 0x8C
#: a record: what comes before its bullets, and each of them; and in a bullet its life, how far it flew, its ricochets and
#: turns, the most it did, its shooter with whom it does not hit, its round's ordinal and what it struck
HEAD, RECORD = 16, 69
LIFE, FLOWN, RICOCHETS, TURNS, DEALT, SHOOTER, SPARED, ORDINAL_AT, STRUCK = 40, 44, 56, 57, 58, 63, 64, 66, 67
#: the most bullets a match has room for (the game's pool), and the most a kept state's own room holds as bytes (2400h less
#: its first word: 16 + 69 a bullet)
ROOMS, KEPT_MOST = 192, 133
#: a world's bytes: its time, who is in it, then the length of its bullets and the bullets
BODY = 4 + 4 + 2
#: who fires, whom the others are, and a place nobody has
PLACES = (0, 1)
OWNER, IGNORED = 0x110, 0x118
#: a gun, to the last of what is read of one; and a round's drag that is none: the air takes nothing of it in any time a
#: match has, and every speed of it is a number still (a drag of nothing has no speed for its damage to fall at)
GUN, NO_AIR = 0x620, 1e-30
#: the materials: too large for a case's things, their table is in the memory of the check, and names the case's first thing
TABLE = calls.ROOM + calls.ROOM_SIZE - 0x10400
MATERIALS, MATERIAL = 6, 0x68
#: what two materials show of a bullet: after the materials; none for some, and the default material's for others
PAIRS, PAIR = calls.FRAME + calls.THINGS + (MATERIALS * MATERIAL + 15 & ~15), 0x90
DEFAULT, IDS = 5, (0, 1, 2, 3, 4, 5, 11)
WITHOUT = {(1, 3), (2, 2), (1, DEFAULT), (2, DEFAULT), (3, 1)}
#: all that a bullet asks and does, in words
SAID, SAYS = TABLE - 0x1000, 0x200
#: which bullets have a tracer: a bit for each id's low byte
TRACERS = SAID - 0x40
#: what stands behind the world's own (check_world_026g.py's tables and stand-ins, at EXTRA)
OURS = calls.EXTRA + 0xA00
ORDINAL, ENGINE, OWNED, CLAMP, WORLD, OBJECT, USER, BODY_OF, BEGIN, AGAIN, COUNTS, KNOWN = (OURS + 0x80 * n for n in range(12))
#: the match's stage: a match is made with its bullets; the world is kept in a state, becomes one, and reads one of another
#: game's bytes
OPENS, KEEPS, BECOMES, READS = (OURS + 0x600 + 0x40 * n for n in range(4))
#: the sites where the built exe's state of a match begins and its bullets', each with a return behind it in both exes;
#: where a world of another game is read, which returns behind its first instructions; the game's reader and writer of a
#: state's bytes; the room the process hands for the match's state, and the import that asks for it
MADE_MATCH, MADE_BULLETS, READ_WORLD, READ_STATE, WRITE_STATE = 0x2D5603, 0x322739, 0x2D0B70, 0x324D80, 0x324BE0
#: where the world's clear (0x2D0550: a match's start, a world read, an unload) writes the bullets' time, the manager in
#: ECX and the time in EAX, with a return behind that one instruction in both exes
CLEARED = 0x2D078C
RETURNS = ((MADE_MATCH + 6, b"\xC3"), (MADE_BULLETS + 6, b"\xC3"), (READ_WORLD + 6, bytes.fromhex("89EC5DC21000")),
           (CLEARED + 6, b"\xC3"))
HOST, HOST_ROOM, VIRTUAL_ALLOC = world.CORE + (world.ROOM + 0xFFFF & ~0xFFFF), 0xE80000, 0x87015C
RESPAWN_RULE = 0xA16084
#: where a state has the physics world's part: 4000h of room, then what says how much of it is taken
PHYSICS_PART = 0xBBF08
#: the game's setting of how many seconds of its way a bullet's trail shows (bullet_tracer_exposition)
EXPOSITION = 0xA70838
#: whether the log has filters, the game's own chance, and where marks are known of
FILTERED, CHANCE, MARKS, MARKS_SIZE = 0x1F1D60C, 0xAA32F8, 0xA2AE3B8, 0x14F8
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
    "    mov dword [0x42A390], 0424448Bh\n    mov byte [0x42A394], 0C3h\n",
    # the world's own stand-ins, and the room of the match's state in place of the process's
    world.SETUP, f"    mov dword [{VIRTUAL_ALLOC:#x}], host_room\n"))
#: the match's stage: each of its calls takes what it is given from the stack and leaves it there
STAGE = f"""
host_room:                              ; VirtualAlloc(where, how much, how, for what): the check's room, which is nothing yet
    cmp dword [esp + 8], {HOST_ROOM:#x}
    ja never
    mov eax, {HOST:#x}
    ret 16
stands {OPENS}                          ; (the bullets' manager): a match is made, and its bullets; nothing was said yet
    push esi
    push edi
    push ebp
    xor eax, eax
    mov edi, {TRACERS}
    mov ecx, SAYS + 16
    rep stosd
    call {MADE_MATCH:#x}
    mov esi, [esp + 16]
    call {MADE_BULLETS:#x}
    pop ebp
    pop edi
    pop esi
    ret
stands {KEEPS}                          ; (a state): the world is kept in it; what the match did is nobody's to keep here
    push dword [{world.STATISTICS_AT:#x}]
    mov dword [{world.STATISTICS_AT:#x}], 0
    push dword [esp + 8]
    push {world.CORE:#x}
    call {world.SAVE:#x}
    pop dword [{world.STATISTICS_AT:#x}]
    ret
stands {BECOMES}                        ; (a state, a word): the world becomes what the state is
    push dword [{world.STATISTICS_AT:#x}]
    mov dword [{world.STATISTICS_AT:#x}], 0
    push dword [esp + 12]
    push dword [esp + 12]
    push {world.CORE:#x}
    call {world.LOAD:#x}
    pop dword [{world.STATISTICS_AT:#x}]
    ret
stands {READS}                          ; (a state, a reader at a world's time): another game's world is read into the state
    mov dword [{world.RULES_AT:#x}], respawn_rules
    mov dword [{world.RULES_AT + 4:#x}], respawn_rules + 4
    push 0
    push 0
    push dword [esp + 16]
    push {world.CORE:#x}
    call {READ_WORLD:#x}                ; where the game reads one: the built exe reads what is its own of it there
    mov dword [{world.RULES_AT:#x}], no_rules
    mov dword [{world.RULES_AT + 4:#x}], no_rules
    push dword [esp + 8]
    push dword [esp + 8]
    call {READ_STATE:#x}
    ret
align 4
no_rules: dd 0
respawn_rules: dd respawn_rule          ; the rule a match is told by (the check of a world knows a match by it): no point
respawn_rule: dd {RESPAWN_RULE:#x}
    times 0x1A0 / 4 dd 0
"""
#: the world's stand-ins, whose line of its own log is not the bullets' line of a text
WORLD_EXTRA = re.sub(r"\bline\b", "world_line", world.EXTRA)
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
    # what a log's line is asked by, copied or not; and, where two materials have no pair (process_collision 0x32EC98: the
    # bullet's way ends there whichever way this goes), whether what the line was asked by is let go before the return
    0x32E5DC, 0x32E5EF, 0x32E836, 0x32E849, 0x32EA5C, 0x32EA6F, 0x32ECDB, 0x32ECEE, 0x32ED58,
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
    """What a bullet needs of a match: a world with its bullets' manager, and who shoots what. `drag`: the first round's,
    if a case needs one."""

    def __init__(self, rng, program, drag=None, sane=False):
        self.program = program
        self.materials = program.put(b"".join(self.material(rng, id) for id in range(MATERIALS)))
        assert program.put(b"".join(self.pair(rng) for _ in range(4))) == PAIRS
        self.names = program.put(b"flesh\0\0\0")
        program.things = program.things.replace(struct.pack("<I", 0xBAADF00D), struct.pack("<I", self.names))
        kit = [rng.uniform(-0.5, 0.5) if rng.random() < 0.3 else 0.0 for _ in range(68)]
        kit = f32(*kit) + b"".join(struct.pack("<5I", 0, 0, 0, 0, 1) for _ in kit)
        profile = program.put(Thing(0xF4) + kit)
        self.slot, self.count = rng.choice((7, 10)), rng.choice((1, 2))
        rounds = [self.round(rng, kind, drag if kind == 0 else None, sane) for kind in range(self.count)]
        self.reach = struct.unpack_from("<f", rounds[0], 0x268)[0]
        self.rounds = [program.put(round) for round in rounds]
        inventory = Thing(0x168)
        self.gun = program.put(bytes(GUN))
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
        self.core = world.CORE
        self.manager = self.bullets(rng)
        posture = program.put(struct.pack("<10I", *(0,) * 8, rng.choice((0, 1)), rng.choice((0, 3))))
        animations = program.put(struct.pack("<9I", *(0,) * 8, posture))
        # a gun hands a shot its one user twice: as the shooter and as whom the bullet does not hit
        gun = Thing(GUN, _0=WEAPON_TABLE, _8=self.players[0], _260=self.inventory, _264=self.slot, _278=animations,
                    _51C=rng.uniform(10, 120), _520=rng.uniform(0.2, 3), _52C=rng.uniform(0, 1.5), _530=rng.uniform(0.5, 2),
                    _534=rng.uniform(0.1, 1), _53C=self.data(rng, blow=True, sane=sane), _5AC=program.put(struct.pack(f"<{self.count}I", *slots)),
                    _5B0=self.count, _5E8=rng.choice((0, 1)))
        program.things = replaced(program.things, self.gun, gun)
        self.now = rng.getrandbits(24)
        self.stage(rng)

    def stage(self, rng):
        """The world around the manager (check_world_026g.py's, with nobody in it, no rule and nothing of the map), and the
        match made: the built exe's state of it begins here."""
        program, put, words = self.program, self.program.put, world.words
        program.op(calls.CALL, world.LAY, eax=world.STATES_MOST)
        pour = lambda at, made: program.op(calls.COPY, ecx=len(made) // 4, esi=put(made), edi=at)
        for side in range(2):
            program.call(world.SET_BOARD, world.BOARD, put(words(rng.randrange(2))), eax=side)
        # every place has the kit it plays, and is out of the world: a bullet's gun is named by its shooter's kit
        self.kits = [rng.randrange(world.KITS) for _ in range(world.PLACES)]
        pour(world.PLACE_AT, b"".join(
            words(0, 0, 0) + bytes((kit, kit, 0, 0)) + words(0x10000 + place, world.CALLED, 0, 0, 0) + bytes((0xFF, 0, 0, 0))
            + words(world.CORE) + bytes((place, 0, 0, 0)) for place, kit in enumerate(self.kits)))
        none = put(words(0))
        shows = put(words(0, put(words(world.OF["shows"])), 7, 0))
        self.counts = put(words(COUNTS))
        pour(world.PLACES_AT, words(world.PLACE_AT, world.PLACE_AT + world.PLACES * world.PLACE))
        pour(world.RULES_AT, words(none, none))
        pour(world.BULLETS_AT, words(self.manager))
        pour(world.PHYSICS_AT, words(put(words(world.OF["physics"])), self.counts))
        pour(world.EFFECTS + world.SHOWN_BY, words(shows + 4))
        pour(world.START, words(put(words(world.OF["start"])), shows))
        pour(world.FIRST, words(world.STEP, self.now, self.now, 0x7777))
        # who was in the world when: nobody, ever
        entry = world.ENTRIES
        pour(entry, words(0, 0, 0, 0))
        pour(world.PRESENCE, words(1, entry, entry))
        pour(world.FREE, words(0, 1, 1))
        # a kept state's own room for its bullets' bytes is the game's (2400h, less a word), not the world check's; and the
        # game's reader of a state's bytes reads a part the world check has no use for, the physics world's (nothing)
        for n in range(world.STATES_MOST):
            part = world.STATES + n * world.STATE + world.PARTS["bullets"][0]
            program.write(part + 4, part - 0x23FC)
            program.write(part + 8, 0x23FC)
            physics = world.STATES + n * world.STATE + PHYSICS_PART
            pour(physics, words(0, physics - 0x3FFC, 0x3FFC, 0))
            program.write(physics + 0x24, physics)
        # the setting is what the exe has until a game reads startup.cfg, and other numbers; a match has the one it is made with
        program.write(EXPOSITION, real(rng.choice((0.5, 0.5, 0.04, 0.2, 1.5, rng.uniform(0, 2)))))
        program.call(OPENS, self.manager)
        self.kept = {}

    def keep(self, state):
        """The world is kept in a state, as at a step's end."""
        self.program.write(world.NOW, self.now)
        self.program.call(KEEPS, world.STATES + state * world.STATE)
        self.kept[state] = self.now

    def become(self, state, word=0x77):
        """The world becomes a state it kept, or one read of a world's bytes."""
        self.program.call(BECOMES, world.STATES + state * world.STATE, word)
        self.now = self.kept[state]

    def bytes_of(self, state, bullets=1):
        """Where a kept state is written as a world's bytes, and how long they are: its time, then what another game is
        sent. Room for so many bullets."""
        program = self.program
        room = BODY + HEAD + RECORD * bullets + 0x60 + 3 & ~3
        written = program.put(struct.pack("<I", self.kept[state]), room)
        packet = program.put(struct.pack("<4I", 0, written, room, 4))
        program.call(WRITE_STATE, world.STATES + state * world.STATE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), 0)
        return written, packet + 12

    def compare(self, written, length, bullets, what):
        """The bullets of a world's bytes, with all that is before them, and how long the whole world is."""
        size = BODY + HEAD + RECORD * bullets + 3 & ~3
        self.program.dump("saved", what, size, esi=written)
        self.program.dump("saved", f"how long {what} is", 4, esi=length)

    def read(self, state, written, length):
        """A world's bytes are read as another game's into a state, which the world becomes."""
        program = self.program
        reader = program.put(struct.pack("<3I", written, written, 0))
        program.op(calls.COPY, ecx=1, esi=length, edi=reader + 8)
        program.call(READS, world.STATES + state * world.STATE, reader)
        self.kept[state] = self.now
        self.become(state)

    def bullets(self, rng, count=ROOMS):
        """A manager with none in the air, and the room a match has."""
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
        battery = put(Thing(0x18, _0=USER, _C=put(struct.pack("<2I", put(struct.pack("<I", BODY_OF)), 0)) - 0x2A8))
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

    def data(self, rng, blow=False, drag=None, sane=False):
        """ammo_data: a round's, or a blow's with the gun. `sane`: with air, so that every number of its bullets is one (a
        round without drag has no speed for its damage to fall at)."""
        nearer, farther = sorted((rng.uniform(0, 200), rng.uniform(0, 400)))
        if drag is None:
            drag = rng.choice((0.0, 0.1, rng.uniform(0, 3), rng.uniform(0, 1), rng.uniform(0, 1), rng.uniform(-1, 0.1)))
            if sane:
                drag = rng.choice((0.1, rng.uniform(0.05, 3), rng.uniform(0.05, 1)))
        return Thing(0x50, _0=1.7 if blow else rng.uniform(20, 900), _8=rng.uniform(0.2, 2), _14=0.01, _18=nearer, _1C=farther,
                     _20=rng.uniform(0.1, 1), _24=rng.uniform(0, 5), _28=drag, _2C=rng.uniform(0.05, 1.8),
                     _30=rng.choice((0.0, rng.uniform(0, 0.6))), _34=rng.choice((0.0, rng.uniform(0, 0.6))), _38=rng.uniform(0, 1.2), _44=rng.choice((1, 8)),
                     _46=struct.pack("<H", rng.choice((1, 2, 40, 0xFFFF))), _4C=1 if blow else 0)

    def round(self, rng, kind, drag=None, sane=False):
        """An item of ammunition: its data, and its entry in the dictionary, by whose id its kind is known."""
        entry = self.program.put(struct.pack("<I", 0x300 + kind))
        return Thing(0x2B8, _D0=5, _25C=entry, _268=self.data(rng, drag=drag, sane=sane))

    def shoot(self, rng, velocity=None, data=None, moving=False, start=None):
        """A bullet of the gun's, or a blow with it. `moving`: not one that stands still, whose speeds are no numbers."""
        program = self.program
        blow = data is None and rng.random() < 0.2
        velocity = velocity or rng.choice((vector(rng, 900), vector(rng, 900), vector(rng, 100), vector(rng, 1.7),
                                           [0.0, rng.uniform(-300, 300), 0.0], [1e-4, 300.0, 1e-3],
                                           vector(rng, 300) if moving else [0.0, 0.0, 0.0], [200.0, 5.0, -200.0]))
        data = data or (self.gun + 0x53C if blow else rng.choice(self.rounds) + 0x268)
        # a gun's shot is its one user's, as the shooter and as whom the bullet does not hit
        shooter = rng.choice(self.players)
        self.quiet = rng.choice((0, 1))
        # a yes or a no is a byte: the rest of its word is whatever it was
        program.call(EMIT, self.manager, program.put(f32(*(start or vector(rng, 200)))), program.put(f32(*velocity)), data, self.now,
                     shooter + OWNER, shooter + IGNORED, 0xAB00 | self.quiet, edi=self.gun)

    def clear(self, now=50):
        """The world is cleared to its first time, as at a match's start: it writes the bullets' time, whoever is in the air."""
        self.program.call(CLEARED, ecx=self.manager, eax=now)

    def tick(self, ms, moves=1):
        """The bullets fly on."""
        self.now = self.now + ms & 0xFFFFFFFF
        self.program.call(TICK, ms & 0xFFFFFFFF, self.now, 0xAB00 | moves, ecx=self.manager)


def replaced(things, at, by):
    at -= calls.FRAME + calls.THINGS
    return things[:at] + bytes(by) + things[at + len(by):]


def real(value):
    return struct.unpack("<I", f32(value))[0]


def of_a_record(rng):
    program = Program("a bullet and its world's bytes")
    match = Match(rng, program, sane=True)
    match.shoot(rng, moving=True)
    match.keep(0)
    written, length = match.bytes_of(0)
    match.compare(written, length, 1, "a world's bytes of a bullet shot")
    # somewhere on its way: a byte is written with the ones behind it, which are written after it
    bullet = written + BODY + HEAD
    dealt = real(rng.uniform(0, 100))
    program.write(bullet + LIFE, real(rng.choice((0.0, rng.uniform(0, 1), rng.uniform(0, 10)))))
    program.write(bullet + FLOWN, real(rng.uniform(0, 500)))
    program.write(bullet + RICOCHETS, rng.randrange(3) | rng.randrange(31) << 8)
    program.write(bullet + DEALT, dealt)
    if rng.random() < 0.4:                                             # another of the match shot it, with another round or a blow
        shooter, ordinal = rng.choice(PLACES), rng.randrange(5)
        program.write(bullet + SHOOTER, shooter | shooter << 8 | match.slot << 16 | ordinal << 24)
        program.write(bullet + SPARED, shooter | match.slot << 8 | ordinal << 16 | rng.choice((0, 3, 90)) << 24)
    elif rng.random() < 0.5:                                           # it struck something; behind it the pellet's number, and
        program.write(bullet + STRUCK, rng.randrange(1, MATERIALS) | match.quiet << 8)  # no length of what nobody counted
    match.read(1, written, length)
    match.keep(2)
    again, length = match.bytes_of(2)
    match.compare(again, length, 1, "a world's bytes of a bullet read of a world's")
    # what it is then shows in what it does: all it asks of the world, with its record wherever it is handed
    program.call(BEGIN, match.way(rng))
    match.tick(rng.choice((50, 50, 0, rng.randrange(1, 60))))
    match.keep(3)
    after, length = match.bytes_of(3)
    match.compare(after, length, 1, "a world's bytes of it a tick later")
    program.dump("said", "how much was asked and shown, and all of it", 8, esi=SAID - 8)
    program.dump("tracers", "which bullets have a tracer", 32, esi=TRACERS)
    program.dump("chance", "the match's chance, its next bullet's id and its time", 8, esi=match.manager)
    program.dump("chance", "the bullets' time", 4, esi=match.manager + 0xB4)
    program.dump("said", "what was asked and shown", 4 * SAYS, esi=SAID)
    return program


def of_a_way(rng):
    program = Program("a bullet's ticks")
    ticks = [rng.choice((50, 50, 0, rng.randrange(1, 60), rng.randrange(1500))) for _ in range(rng.choice((1, 2, 2, 3, 4)))]
    velocity, drag, data = None, None, None
    how = rng.choices(("any", "falls", "stands still", "at its reach", "not shot yet"), (26, 1, 3, 9, 1))[0]
    # a bullet is changed on its way only as a world's bytes can say it
    turned = rng.random() < 0.1
    if how == "falls":                                                 # its trail is longer than its way
        velocity, ticks[0], drag = [0.0, rng.uniform(-3, -1.1), 0.0], rng.randrange(550, 950), NO_AIR
    elif how == "stands still":                                        # for a moment, at the top of its way
        velocity, ticks[0], drag = [rng.uniform(0, 4e-3), 4.905 + rng.choice((0, rng.uniform(0, 4e-3))), rng.uniform(0, 4e-3)], 500, NO_AIR
    elif how == "at its reach":                                        # without the air, or as if
        velocity, ticks[0], drag = vector(rng, rng.choice((300, 30, 30))), rng.randrange(20, 1000), -rng.uniform(0, 1)
    elif how == "not shot yet":
        ticks = [-rng.randrange(1, 1 << 31)]
    reads = turned or how in ("at its reach", "not shot yet")
    match = Match(rng, program, drag=drag, sane=reads)
    if drag is not None:
        data = match.rounds[0] + 0x268
    match.shoot(rng, velocity, data, moving=reads)
    if reads:
        match.keep(0)
        written, length = match.bytes_of(0)
        bullet = written + BODY + HEAD
        if how == "not shot yet":                                      # the weeks since then by the clock's wrap, all flown
            single = lambda value: struct.unpack("<f", f32(value))[0]
            program.write(bullet + LIFE, real(single((1 << 32) + ticks[0]) * single(0.001)))
        elif how == "at its reach":
            time = ticks[0] / 1000
            way = math.hypot(*(v * time + g * time * time / 2 for v, g in zip(velocity, match.gravity)))
            program.write(bullet + FLOWN, real(match.reach - way * rng.choice((rng.uniform(0.9, 1.1), rng.uniform(0.99, 1.01)))))
        if turned:                                                     # the last of its stretches, and of its ricochets
            program.write(bullet + RICOCHETS, rng.randrange(3) | rng.choice((1, 28, 29, 30)) << 8)
            program.write(bullet + DEALT, 0)
        match.read(1, written, length)
    program.write(FILTERED, rng.choice((0, 0x100)))
    program.write(CHANCE, rng.getrandbits(32))
    if rng.random() < 0.05:
        program.write(MARKS + rng.randrange(4) * MARKS_SIZE + 0x14F0, rng.choice((0, 2)))
    way = match.way(rng) if how == "any" or rng.random() < 0.3 else program.put(struct.pack("<I", 0xFFFFFFFF))
    again = rng.random() < 0.3
    if again:
        match.keep(2)
    program.call(BEGIN, way)
    for turn in range(1 + again):
        for tick in ticks:
            match.tick(tick)
        match.keep(3 + turn)
        written, length = match.bytes_of(3 + turn)
        match.compare(written, length, 1, "a world's bytes of a ticked bullet")
        if again and turn == 0:                                        # the match goes back, and the same ticks come again
            match.become(2)
            program.call(AGAIN, way)
    for kind, name in enumerate(("stay", "glance off", "go out", "go in")):
        for place in PLACES:
            known = program.call(KNOWN, MARKS + kind * MARKS_SIZE, place)
            program.gives(known, f"the marks known of bullets of {place} that {name}")
    program.dump("said", "how much was asked and shown, and all of it", 8, esi=SAID - 8)
    program.dump("tracers", "which bullets have a tracer", 32, esi=TRACERS)
    program.dump("chance", "the game's chance", 4, esi=CHANCE)
    program.dump("chance", "the match's chance and its next bullet's id", 8, esi=match.manager)
    program.dump("chance", "the bullets' time", 4, esi=match.manager + 0xB4)
    program.dump("said", "what was asked and shown", 4 * SAYS, esi=SAID)
    return program


#: SRP_CHECK_RECORDS=1 says every word of a record in place of one word of them all: to find which field differs
RECORDS = bool(os.environ.get("SRP_CHECK_RECORDS"))
#: a record's fields: its words to 80h, then whether it is quiet, its turns, its ricochets and its tracer's number; the
#: bytes between those are nobody's
FIELDS = (*(f"dword [esi + {at:#x}]" for at in range(0, 0x80, 4)), "byte [esi + 0x80]", "dword [esi + 0x84]", "byte [esi + 0x88]",
          "word [esi + 0x8A]")
RECORD_SAID = "".join(
    f"    {'mov' if field.startswith('dword') else 'movzx'} eax, {field}\n" + ("    call say\n" if RECORDS else "    rol edx, 5\n    xor edx, eax\n    imul edx, 01000193h\n")
    for field in FIELDS)
RECORD_SAID = RECORD_SAID if RECORDS else "    xor edx, edx\n" + RECORD_SAID + "    mov eax, edx\n    call say\n"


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
#: how what was told is said, for a check whose things are where the original has them (check_blast_026g.py): with what
#: the thing of the case is after each call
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
#: the same for a match's bullets, which are not at an address of the original's: a bullet is said by its id and the record
#: that who is called with it is handed
HANDED = f"""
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
.a_bullet:                              ; its id, and the record whoever is called with it is handed
    mov eax, [esi + 4]
    call say
    call record
    jmp .next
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
.end:
    popad
    ret
record:                                 ; esi: a bullet's record: every field of it, as one word{" (or each, to find one)" if RECORDS else ""}
    pushad
{RECORD_SAID}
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
    # the world's stand-ins first (their tables are where check_world_026g.py has them), then the match's stage, then:
    # an ordinal past the gun's rounds is its blow's; whose player a place's is; whose a hit is
    extra=WORLD_EXTRA + WORDS + f"""
stands {ORDINAL}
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
stands {BODY_OF}
    times 8 dd 0
    dd pushed
stands {BEGIN}
    push edi
    mov ecx, SAYS + 2
    xor eax, eax
    mov edi, SAID - 8
    rep stosd
    pop edi
    jmp {AGAIN}
stands {AGAIN}
    mov eax, [esp + 4]
    mov [next], eax
    ret
stands {COUNTS}
    times 9 dd 0
    dd over
traced:                                 ; its number is its id's; which bullets have one is kept, not when each got it
    mov eax, [esp + 4]
    mov edx, [eax + 4]
    mov [eax + 8Ah], dl
    mov byte [eax + 8Bh], 0
    movzx edx, dl
    bts [{TRACERS}], edx
    ret 4
untraced:                               ; and it has none then, as the game writes it (0x25B7D1)
    mov eax, [esp + 4]
    movzx edx, byte [eax + 4]
    btr [{TRACERS}], edx
    mov word [eax + 8Ah], 0FFFFh
    ret 4
over: says 4, "Ob"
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
{STAGE}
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
trail: says 20, "Lwbvvw"
heading: says 28, "H-----sw"
passes:
    xor eax, eax
    says 0, "Fsw"
pushed: says 8, "Ucvh"
hit:                                    ; who takes a hit writes one number of the bullet it is handed: the most its hits did
    mov eax, [esp + 28]                 ; (hit_impl 0x2D9C84, hit_body_part 0x2E50EC); nothing of the game writes another
    mov edx, [esp + 20]
    mov [eax + 54h], edx
    says 40, "Bcwwwwwwbhww"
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
.what: db "R-vvwwwbw."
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
""" + HANDED,
    # patches 173 and 175: a bullet's piercing does not fall with the way it flew, and every wall costs it something, 1 - q^3 (2 - q) of
    # it, q the wall's armour over it; patch 420: a player costs it no less than nothing.
    # patch 85's record: its quiet byte always, and no ordinal past the gun's rounds
    room=HOST - world.CORE + HOST_ROOM,
    both=RETURNS,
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
