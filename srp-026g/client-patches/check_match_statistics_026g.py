#!/usr/bin/env python3
"""Patches 505 and 509 (the Rust statistics of a match over crates/game-core): what a match counts and what it scores, by the
original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_match_statistics_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match of up to twenty places with statistics somewhere in it, and what the game then tells their handler: kills
of every sort, hits, shots, damage, traps, artefacts, what is done with batteries anywhere between two containers; a match
that starts or ends; statistics made and cleared; or a world's section saved, and loaded over others. Compared are the
handler with all its statistics, what a world has of them, and, in their order, what the hud hears of the points, with the
record as it stands then.

Two things the built exe does otherwise, each stated word for word (`nobody_in`, `made_as`): who is in the match is nobody
once statistics are made and once a match starts, where the original leaves the word as its memory was; and the function
that counted a battery's events is not bound, where the original's constructor binds it."""
import struct

import calls_026g as calls
from calls_026g import Check, Program

MAKE, CLEAR, START, FINISH = 0x2F4B40, 0x26D880, 0x26D8D0, 0x26D9C0
KILLED, HIT, FIRED, VICTORY_ITEM, ARTEFACT, FORGET = 0x26DA00, 0x26DA50, 0x26DA80, 0x26DAA0, 0x26DAC0, 0x26DAE0
DAMAGE, TRAP, SAVE, LOAD, SCORE, COUNTED = 0x26DAF0, 0x26DB20, 0x26DB40, 0x26DB60, 0x26DB80, 0x2F5A90
PLACES, KITS, EVENTS, NOBODY = 20, 3, 28, 0xFF

# the handler: its shared statistics, and in them a place's record, the batteries' and the match's own
HANDLER, SHARED, RECORD, MANAGER, HANDLER_SIZE = calls.FRAME + calls.THINGS, 8, 0x1F8, 0x2760, 0x3244
SHARED_SIZE = 0x31E4
RULE, LISTENER, TAIL, SCORES, HUD, CORE_OF = 0x3198, 0x31A0, 0x31C0, 0x31F0, 0x3218, 0x3238
ACTIVE, WINNER = 0x31C4, 0x31DC

# what the check lays out past the room: a core, its places and rules, the options, the players with their bodies, a log, a
# world's bytes
CORE = calls.BEYOND
OPTIONS, OPTIONS_SIZE = CORE + 0x19000, 0x57830
ROSTER = OPTIONS + OPTIONS_SIZE
RULES, RULE_SIZE, MOST_RULES = ROSTER + 0x400, 0x140, 3
GRENADES, LOG = RULES + 0x400, RULES + 0x410
LOG_SIZE, SAVED_SIZE = 0xC00, 0x3000
SAVED = LOG + LOG_SIZE
PLAYERS, PLAYER = SAVED + SAVED_SIZE, 0xC00
# the batteries and the teams' containers, the lists of them, and where the lists end
BATTERIES, BATTERY, MOST_BATTERIES = PLAYERS + PLACES * PLAYER, 0x10, 10
CONTAINERS, CONTAINER = BATTERIES + MOST_BATTERIES * BATTERY, 0x170
ITEMS = CONTAINERS + 3 * CONTAINER
STANDING, ENDS = ITEMS + 0x28, ITEMS + 0x38
# where a container stands: it is something to use, whose first shape says so (usable_object::get_transform 0x2F8440: its
# geometries at +38h, a geometry's ghost and the ghost's Bullet object at +18h each, the object's transform at +10h)
SHAPES, SHAPE = ENDS + 8, 0xA0
GEOMETRY, GHOST, OBJECT, GEOMETRY_TABLES, USABLE_PLACE = 0x10, 0x34, 0x50, (0xA13428, 0xA13454), 0x2F8440
LAID_SIZE = 0xA0 + 3 * CONTAINER + 0x40 + 3 * SHAPE
MINE = BATTERIES + LAID_SIZE - CORE
# in the statistics: a battery's record, and what follows the ten
BATTERY_RECORD, FIRST_BATTERY, CONTAINERS_AT = 0x100, MANAGER + 0x20, MANAGER + 0xA20

#: what stands at EXTRA, each a jump long
SAVED_LIFE, LOADED_LIFE, METHODS, MOVES, LAY, SUM, SPOIL, PUSH, HEARS, WHO, NOBODY_IN, MADE_AS = (
    calls.EXTRA + 8 * n for n in range(12))
#: the function that counted a battery's events in the original, and the table of its kind: what its constructor binds
COUNTER_TABLE = 0xA12F68 | 1
#: a battery's and a container's method that says where it is: +24h and +44h of their tables. The container's is the game's
#: own, of all that is used
BATTERY_METHODS, CONTAINER_METHODS = METHODS - 0x24, METHODS + 4 - 0x44

#: the exe's import of GetCurrentThreadId, which the weapons' tables ask
THREAD_ID = 0x870118
EXTRA = f"""
%macro entry 1
    jmp near %1
    align 8, db 0CCh
%endmacro
    entry saved_life
    entry loaded_life
    dd battery_at, {USABLE_PLACE:#x}
    entry moves
    entry lay
    entry sum
    entry spoil
    entry pushes
    dd 0, hears
    entry who
    entry nobody_in
    entry made_as

%macro log 1                             ; a word more
    push eax
    push ecx
    mov eax, %1
    mov ecx, [{LOG:#x}]
    mov [{LOG:#x} + 4 + ecx * 4], eax
    inc dword [{LOG:#x}]
    pop ecx
    pop eax
%endmacro

who:                                     ; the one thread there is
    mov eax, 1
    ret
; Who is in the match, which a world has: the original's constructor and its start of a match leave the word as it was, ours
; make it nobody (docs/PLAN-RUST-ENGINE.md, Differences). Each exe must have its own, and then both have ours.
nobody_in:                               ; (where the word is, what it was before)
    mov eax, [esp + 4]
    mov ecx, [eax]
    cmp byte [{MAKE:#x}], 0xE9
    je .ours
    cmp ecx, [esp + 8]
    jne .wrong
    mov dword [eax], 0
    ret
.ours:
    test ecx, ecx
    jnz .wrong
    ret
.wrong:
    ud2
; What else a constructor leaves otherwise: the original binds the function that counts a battery's events (its table, the
; function, the statistics, and four words of its stack), ours has no such function and leaves the six words as they were.
made_as:                                 ; (the statistics, the six words as they were)
    push esi
    push edi
    mov edi, [esp + 12]
    add edi, {MANAGER}
    mov esi, [esp + 16]
    cmp byte [{MAKE:#x}], 0xE9
    je .ours
    cmp dword [edi], {COUNTER_TABLE:#x}
    jne .wrong
    cmp dword [edi + 8], {COUNTED:#x}
    jne .wrong
    mov eax, [esp + 12]
    cmp [edi + 12], eax
    jne .wrong
    mov dword [edi], 0
    add edi, 8
    mov ecx, 6
    rep movsd
    pop edi
    pop esi
    ret
.ours:
    cmp dword [edi], 0
    jne .wrong
    add edi, 8
    mov ecx, 6
    repe cmpsd
    jne .wrong
    pop edi
    pop esi
    ret
.wrong:
    ud2
battery_at:                              ; (a transform): where it is
    mov eax, [esp + 4]
    movq xmm0, [ecx + 4]
    movq [eax + 0x30], xmm0
    mov edx, [ecx + 12]
    mov [eax + 0x38], edx
    ret 4
moves:                                   ; (a battery, x, y, z)
    mov eax, [esp + 4]
    movq xmm0, [esp + 8]
    movq [eax + 4], xmm0
    mov edx, [esp + 16]
    mov [eax + 12], edx
    ret
; Patch 92's life of a battery follows its record: nobody carries one here, so it is a new one, two bytes of no way and no
; steps with a bit that says the last taker comes next.
saved_life:                              ; at 0x334F66, which it does then: esi a record, edi the writer
    mov byte [word_of], 0
    call .write
    call .write
    mov byte [word_of], 0x80
    call .write
    mov al, [esi + 0xFD]
    mov [word_of], al
    call .write
    mov eax, [esp + 0x24]
    mov eax, [eax + 0xA38]
    push dword 0x334F70
    ret
.write:
    push name
    push name
    push 0
    push name
    push edi
    mov eax, word_of
    mov ecx, 0x1F3DE0
    call ecx
    ret
loaded_life:                             ; at 0x3350D0: esi a record, edx the reader, ebp the manager
    mov eax, [edx + 4]
    mov cl, [eax + 3]
    mov [esi + 0xFD], cl
    add dword [edx + 4], 4
    mov eax, [ebp + 0xA38]
    push dword 0x3350D6
    ret
name: db "a battery", 0
align 4
word_of: dd 0

hears:                                   ; who hears of points: (what it is of, a place, its points)
    movzx edx, byte [esp + 8]
    imul ecx, edx, {RECORD}
    shl edx, 16
    mov dx, [esp + 12]
    log edx
    lea ecx, [ecx + {HANDLER + SHARED:#x}]
    push dword {RECORD}
    push ecx
    call sum
    add esp, 8
    log eax
    ret

sum:                                     ; (bytes, how many)
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    mov eax, 0x811C9DC5
.byte:
    test edi, edi
    jz .done
    movzx ecx, byte [esi]
    xor eax, ecx
    imul eax, eax, 0x01000193
    inc esi
    dec edi
    jmp .byte
.done:
    pop edi
    pop esi
    ret

spoil:                                   ; (words, how many)
    push edi
    mov edi, [esp + 8]
    mov ecx, [esp + 12]
    mov eax, 0x11111111
    rep stosd
    pop edi
    ret

pushes:                                  ; (arguments, how many, the function): more than a call has here
    push esi
    mov esi, [esp + 8]
    mov edx, [esp + 12]
    mov eax, [esp + 16]
.next:
    dec edx
    js .go
    push dword [esi + edx * 4]
    jmp .next
.go:
    call eax
    pop esi
    ret

%define of(n) dword [esi + ecx * 4 + n * {4 * PLACES}]
lay:                                     ; (a match as Match.table has it)
    pushad
    mov esi, [esp + 36]
    xor ecx, ecx
.place:
    imul edi, ecx, 0x45FC
    mov eax, of(0)
    mov [edi + {OPTIONS + 0x45EC:#x}], eax
    mov eax, of(1)
    mov [edi + {OPTIONS + 0x45F4:#x}], al
    imul edx, ecx, {PLAYER}
    add edx, {PLAYERS:#x}
    imul edi, ecx, 0x30
    xor eax, eax
    mov [edi + {ROSTER:#x}], eax
    mov [edi + {ROSTER + 4:#x}], eax
    mov [edi + {ROSTER + 8:#x}], eax
    mov ebx, of(2)                       ; the kit whose player there is, 3 for no player
    and ebx, 3
    mov [edi + {ROSTER + 0xC:#x}], ebx
    cmp ebx, 3
    je .nobody
    lea edi, [edi + ebx * 4]
    mov [edi + {ROSTER:#x}], edx
    jmp .there
.nobody:
    mov byte [edi + {ROSTER + 0xC:#x}], 0
.there:
    mov eax, of(3)
    mov [edx + 0x33C], al
    mov dword [edx + 0xD0], 5
    mov dword [edx + 0x108], 0xA10B04     ; its second face, which gives its body
    lea eax, [edx + 0x700]
    mov [edx + 0x2E0], eax                ; the body: its parts are +8 of +108h
    lea edi, [edx + 0xA00]
    mov [eax + 0x110], edi
    mov dword [edi + 0x80], head
    mov dword [edi + 0xA0], 0
    mov dword [edi + 0x9C], 0x3F800000
    lea eax, [edi + 0x100]
    mov [edi], eax
    mov dword [eax], 0
    mov dword [eax + 0x80], pain
    mov edi, of(4)
    mov [eax + 0xA0], edi
    mov edi, of(5)
    mov [eax + 0x9C], edi
    inc ecx
    cmp ecx, {PLACES}
    jb .place
    add esi, {6 * 4 * PLACES}
    mov ecx, {EVENTS}
    mov edi, {OPTIONS + 0x577BC:#x}
    rep movsd
    lodsd                                ; the match's places
    mov [{OPTIONS + 0x577B5:#x}], al
    lodsd                                ; the places a core has
    imul eax, eax, 0x30
    mov dword [{CORE + 0x18458:#x}], {ROSTER:#x}
    add eax, {ROSTER:#x}
    mov [{CORE + 0x1845C:#x}], eax
    lodsd                                ; those in the world
    mov [{CORE + 0x18FD8:#x}], eax
    lodsd                                ; whose match it was
    mov [{CORE + 0x18FA8:#x}], eax
    lodsd                                ; how a grenade is called
    mov [{GRENADES:#x}], eax
    mov dword [0x1F1DA1C], {GRENADES:#x}
    lodsd                                ; the rules
    mov dword [{CORE + 0x18824:#x}], {RULES:#x}
    lea eax, [eax * 4 + {RULES:#x}]
    mov [{CORE + 0x18828:#x}], eax
    xor ecx, ecx
.rule:
    imul edi, ecx, {RULE_SIZE}
    add edi, {RULES + 0x10:#x}
    mov [ecx * 4 + {RULES:#x}], edi
    lodsd
    mov [edi + 0x10C], eax
    inc ecx
    cmp ecx, {MOST_RULES}
    jb .rule
    mov edi, {BATTERIES:#x}
    mov ecx, {LAID_SIZE // 4}
    rep movsd
    xor ecx, ecx
.with_batteries:
    imul edi, ecx, {RULE_SIZE}
    add edi, {RULES + 0x10:#x}
    mov dword [edi + 0x110], {ITEMS:#x}
    mov eax, [{ENDS:#x}]
    mov [edi + 0x114], eax
    mov dword [edi + 0x130], {STANDING:#x}
    mov eax, [{ENDS + 4:#x}]
    mov [edi + 0x134], eax
    inc ecx
    cmp ecx, {MOST_RULES}
    jb .with_batteries
    mov edi, {LOG:#x}
    mov ecx, {(LOG_SIZE + SAVED_SIZE) // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
    mov dword [{LOG:#x}], 0
    popad
    ret
head: db "head", 0
pain: db "pain", 0
"""


def damage(rng):
    return rng.choice((0.0, 0.1, 1e-8, -3.0, rng.uniform(0, 1), rng.uniform(0, 60), rng.uniform(0, 60)))


class Match:
    """A match somewhere in it, and the handler of its statistics."""

    def __init__(self, rng, what):
        self.rng, self.program = rng, Program(what)
        self.places = rng.choice((1, 2, 6, 10, 16, 20, 20, rng.randrange(PLACES + 1)))
        self.now = rng.choice((0, 900, 5_000, rng.randrange(1 << 21)))
        # two teams, a few in modes with more, or everyone alone
        teams = rng.choice((2, 2, 2, 1, 3, 20))
        self.teams = [rng.randrange(teams) if teams < 20 else place for place in range(PLACES)]
        self.winner = rng.choice((0, 1, 2, 3))
        self.batteries = rng.random() < 0.6
        self.many = rng.choice((1, 2, 3, 5, MOST_BATTERIES))
        # the containers' distance is what everything is measured by; on one spot there is none
        far = 0.0 if rng.random() < 0.01 else 60.0
        self.sides = [[rng.uniform(-far, far) for _ in range(3)] for _ in range(2)]
        self.put_handler()

    def cell(self):
        """A place, mostly of the match, and a kit."""
        return self.place(), self.rng.randrange(KITS)

    def place(self):
        most = self.places if self.places and self.rng.random() < 0.97 else PLACES
        return self.rng.randrange(most)

    def on_the_way(self):
        """Somewhere about the way between the containers, or at one of them."""
        rng = self.rng
        part = rng.choice((0.0, 1.0, rng.uniform(-0.2, 1.2), rng.random(), rng.random()))
        off = rng.choice((0.0, 0.0, 3.0))
        return [a + (b - a) * part + rng.uniform(-off, off) for a, b in zip(*self.sides)]

    def battery_record(self):
        """What is remembered of a battery: who brought it how far, and whose it was."""
        rng = self.rng
        carried = [0.0] * (PLACES * KITS)
        for _ in range(rng.choice((0, 0, 1, 2, 4, 9))):
            carried[self.place() * KITS + rng.randrange(KITS)] = rng.choice((rng.random(), rng.random() / 8, 1e-3, 0.5))
        nobody_or = lambda: rng.choice((NOBODY, self.place(), self.place()))
        return struct.pack("<60f2fIBBH", *carried, rng.choice((0.0, rng.random())), rng.choice((1.0, rng.random())),
                           rng.choice((3, 3, 0, 1)), nobody_or(), nobody_or(), 0x7777)

    def things(self):
        """The batteries and the containers, as they lie at BATTERIES."""
        rng = self.rng
        batteries = b"".join(struct.pack("<I3f", BATTERY_METHODS, *self.on_the_way()) for _ in range(MOST_BATTERIES))
        teams = rng.choice(((0, 1), (1, 0), (2, 1, 0), (0, 2, 1)))
        containers = b"".join(
            struct.pack("<I52x2I", CONTAINER_METHODS, SHAPES + SHAPE * n, 1).ljust(0x158, b"\0") + struct.pack("<I20x", team)
            for n, team in enumerate(teams)).ljust(3 * CONTAINER, b"\0")
        shapes = b"".join(self.shape(SHAPES + SHAPE * n, self.sides[team] if team < 2 else (7.0, 8.0, 9.0))
                          for n, team in enumerate(teams)).ljust(3 * SHAPE, b"\0")
        self.items = [BATTERIES + BATTERY * battery for battery in rng.sample(range(MOST_BATTERIES), MOST_BATTERIES)]
        lists = struct.pack("<10I", *self.items) + struct.pack("<4I", *(CONTAINERS + CONTAINER * n for n in range(4)))
        ends = struct.pack("<2I", ITEMS + 4 * self.many, STANDING + 4 * len(teams))
        return batteries + containers + lists + ends + shapes

    @staticmethod
    def shape(at, place):
        """A shape that stands somewhere, with no turn: the list of it, its geometry, its ghost and the ghost's Bullet object,
        whose space has the game's z the other way round."""
        x, y, z = place
        stands = struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, -z, 0)
        return (struct.pack("<I", at + GEOMETRY).ljust(GEOMETRY, b"\0")
                + (struct.pack("<2I", *GEOMETRY_TABLES).ljust(0x18, b"\0") + struct.pack("<I", at + GHOST)).ljust(GHOST - GEOMETRY, b"\0")
                + struct.pack("<24xI", at + OBJECT).ljust(OBJECT - GHOST, b"\0")
                + (bytes(0x10) + stands).ljust(SHAPE - OBJECT, b"\0"))

    def time(self):
        """About when the last things were."""
        rng = self.rng
        return max(self.now - rng.choice((0, 1999, 2000, 2001, rng.randrange(6000), rng.randrange(1 << 20))), 0)

    def record(self):
        rng = self.rng
        events = [0] * (EVENTS * KITS)
        for _ in range(rng.choice((0, 3, 12))):
            events[rng.randrange(len(events))] = rng.choice((1, 2, 255, 256, 0xFFFF, rng.randrange(40), rng.randrange(1 << 16)))
        received, hits = [0.0] * (PLACES * KITS), [0] * PLACES
        for _ in range(rng.choice((0, 0, 2, 9))):
            received[self.place() * KITS + rng.randrange(KITS)] = damage(rng)
        if rng.random() < 0.005:
            received[self.place() * KITS] = float("nan")
        for _ in range(rng.choice((0, 0, 1, 2, 5))):
            hits[self.place()] = self.time()
        there = [place for place in range(PLACES) if hits[place]]
        last_hit = rng.choice(there) if there else NOBODY if rng.random() < 0.9 else self.place()
        killstreak = rng.choice((0, 0, 1, 5, 254, 255, 256, 0xFFFF))
        return struct.pack(f"<{EVENTS * KITS}H{PLACES * KITS}f{PLACES}IIBBHf2H", *events, *received, *hits,
                           rng.choice((0, self.time())), last_hit, 0x77, killstreak,
                           rng.choice((0.0, -5.0, 5.0, 4.5, -4.5, float(rng.randrange(-5, 6)), rng.uniform(-5, 5))),
                           0, rng.choice((killstreak, 0, 3, 0xFFFF)))

    def put_handler(self):
        """The handler as the match has it."""
        rng = self.rng
        image = bytearray(HANDLER_SIZE)

        def word(at, *values):
            struct.pack_into(f"<{len(values)}I", image, at, *values)

        word(0, 0xA0755C)
        for place in range(PLACES):
            at = SHARED + place * RECORD
            image[at:at + RECORD] = self.record()
        # who counts the batteries' events, what they were told, where the containers are, the rule and the options
        word(SHARED + MANAGER, 0xA12F69, 0, COUNTED, HANDLER + SHARED)
        for battery in range(MOST_BATTERIES):
            at = SHARED + FIRST_BATTERY + BATTERY_RECORD * battery
            image[at:at + BATTERY_RECORD] = self.battery_record()
        struct.pack_into("<6f", image, SHARED + CONTAINERS_AT, *self.sides[0], *self.sides[1])
        word(SHARED + RULE, RULES + 0x10 if self.batteries else 0, OPTIONS)
        word(SHARED + LISTENER, 0xA07551, 0, 0x26DEA0, 0, HANDLER)
        self.there = there = rng.getrandbits(PLACES)
        word(SHARED + TAIL, rng.getrandbits(PLACES), there, OPTIONS, rng.getrandbits(32), 0, 0, rng.getrandbits(16), self.winner,
             self.places)
        struct.pack_into(f"<{PLACES}H", image, SCORES, *(rng.choice((0, rng.randrange(400), 0xFFFF)) for _ in range(PLACES)))
        if rng.random() < 0.85:
            word(HUD, HEARS | 1)
        word(CORE_OF, CORE, OPTIONS, rng.choice((PLACES, PLACES, self.places)))
        assert self.program.put(bytes(image)) == HANDLER

    def table(self):
        """What `lay` lays out."""
        rng = self.rng
        weight = lambda: rng.choice((0.0, 1.0, 5.0, 25.0, -10.0, 0.5, rng.uniform(-3, 60)))
        rules = [rng.choice((1, 2, 3, 5)) for _ in range(MOST_RULES)]
        # how much of the pain they bear they have, half of it too
        most = [rng.choice((100.0, 80.0, 0.5)) for _ in range(PLACES)]
        has = [of * rng.choice((0.0, 0.5, 0.499, 1.0, rng.random())) for of in most]
        each = [self.teams, [rng.choice((0, 0, 1, 9)) for _ in range(PLACES)], [rng.choice((0, 1, 2, 2, 1, 3)) for _ in range(PLACES)],
                [rng.random() < 0.7 for _ in range(PLACES)], has, most]
        made = b"".join(struct.pack("<f" if isinstance(value, float) else "<I", value) for column in each for value in column)
        self.category = rng.randrange(1, 30)
        return made + struct.pack(f"<{EVENTS}f", *(weight() for _ in range(EVENTS))) + struct.pack(
            f"<6I{MOST_RULES}I", self.places, max(self.places, rng.randrange(PLACES + 1)), rng.getrandbits(PLACES) | rng.getrandbits(PLACES),
            HANDLER, self.category, rng.randrange(MOST_RULES + 1), *rules) + self.things()

    def lay(self):
        self.program.call(LAY, self.program.put(self.table()))

    def ends(self):
        """What is compared of it."""
        self.program.keep("handler", "the statistics", HANDLER, HANDLER_SIZE)
        self.program.dump("log", "what others hear", LOG_SIZE, esi=LOG)
        self.program.dump("core", "whose match it is", 4, esi=CORE + 0x18FA8)
        return self.program

    # what the game tells them

    def yes(self):
        """A yes or a no is a byte: the rest of its word is whatever it was."""
        return 0xABCD00 | self.rng.choice((0, 0, 1, 0xFF))

    def by(self):
        """Who did it: a place in one of its kits, or nobody."""
        place, kit = self.cell()
        return (0xEE00 | NOBODY, 0xEE00) if self.rng.random() < 0.1 else (0xEE00 | place, 0xEE00 | kit)

    def killed(self):
        rng = self.rng
        self.now += rng.choice((0, 50, 1950, 2000, 2050, rng.randrange(9_000)))
        by, by_kit = self.by()
        of, of_kit = self.cell()
        category = self.category if rng.random() < 0.3 else rng.randrange(30)
        # where the two stand, as generate_killed_event tells it: each a float3 of its own (0x2DA278..0x2DA2B4, 0x2DA438),
        # the killer's all zeros when nobody did it (0x2DA28E)
        where = lambda: self.program.put(struct.pack("<3f", *(rng.uniform(-200, 200) for _ in range(3))))
        by_at = self.program.put(bytes(12)) if by & 0xFF == NOBODY else where()
        told = [self.now, by, 0, rng.randrange(500), 0xCC00 | category, by_at, 0, by_kit, 0xCC00 | of, where(), 0, of_kit, 0,
                self.yes(), self.yes(), self.yes(), 0]
        self.program.call(PUSH, self.program.put(struct.pack("<17I", *told)), len(told), KILLED, ecx=HANDLER)

    def hit(self):
        by, by_kit = self.by()
        told = [self.now, by, by_kit, 0, self.place(), 0, 0, self.yes(), 0, self.yes()]
        self.program.call(PUSH, self.program.put(struct.pack("<10I", *told)), len(told), HIT, ecx=HANDLER)

    def fired(self):
        place, kit = self.cell()
        self.program.call(FIRED, place, kit, 0, 0, self.rng.choice((1, 8, 0xFFFF, 0xAB0001)), ecx=HANDLER)

    def victory_item(self):
        place, kit = self.cell()
        if self.batteries and self.teams[place] < 2:
            battery = self.rng.choice(self.items[:self.many][:2])
            if self.rng.random() < 0.8:
                self.program.call(MOVES, battery, *struct.unpack("<3I", struct.pack("<3f", *self.on_the_way())))
            event = self.rng.choice((0, 0, 0, 1, 1, 2, 3, 4, 4))
            self.program.call(VICTORY_ITEM, 0xDD00 | place, 0xDD00 | kit, event, battery, ecx=HANDLER)

    def artefact(self):
        self.program.call(ARTEFACT, *self.cell(), ecx=HANDLER)

    def forget(self):
        self.program.call(FORGET, self.place(), ecx=HANDLER)

    def damage(self):
        self.program.call(DAMAGE, *self.by(), self.place(), damage(self.rng), ecx=HANDLER)

    def trap(self):
        self.program.call(TRAP, self.now, *self.cell(), self.place(), ecx=HANDLER)

    def score(self):
        rng = self.rng
        self.program.call(SCORE, self.place(), rng.randrange(EVENTS), rng.choice((1, 100, 0xFFFF, rng.randrange(1 << 16))),
                          ecx=HANDLER)

    TELLS = ((killed, 8), (hit, 2), (fired, 1), (victory_item, 6), (artefact, 1), (forget, 1), (damage, 5), (trap, 4), (score, 1))

    def goes_on(self, many):
        tells, shares = zip(*self.TELLS)
        for tell in self.rng.choices(tells, shares, k=many):
            tell(self)


def of_a_match(rng):
    match = Match(rng, "a match's events")
    match.lay()
    match.goes_on(rng.choice((1, 1, 4, 12)))
    return match.ends()


def of_a_start(rng):
    match = Match(rng, "a match that starts")
    match.lay()
    match.program.call(START, CORE, OPTIONS, ecx=HANDLER)
    match.program.call(NOBODY_IN, HANDLER + SHARED + ACTIVE, match.there)
    match.goes_on(rng.choice((0, 2)))
    return match.ends()


def of_an_end(rng):
    match = Match(rng, "a match that ends")
    match.lay()
    match.program.call(FINISH, ecx=HANDLER)
    return match.ends()


def of_new_ones(rng):
    """Another handler than the matches', a step on: the weapons' tables follow the statistics made or cleared last."""
    program = Program("statistics made or cleared")
    program.put(bytes(16))
    image = b"".join(struct.pack("<I", rng.getrandbits(32) | 1) for _ in range(HANDLER_SIZE // 4))
    if rng.random() < 0.5:
        at = program.put(image[:SHARED_SIZE])
        program.gives(program.call(MAKE, edi=at), "the statistics made")
        program.call(NOBODY_IN, at + ACTIVE, struct.unpack_from("<I", image, ACTIVE)[0])
        program.call(MADE_AS, at, program.put(image[MANAGER + 8:MANAGER + 0x20]))
        program.keep("made", "statistics made", at, SHARED_SIZE)
    else:
        at = program.put(image)
        program.call(CLEAR, esi=at)
        program.keep("cleared", "statistics cleared", at, HANDLER_SIZE)
    return program


def of_a_world(rng):
    match = Match(rng, "a world")
    program = match.program
    match.lay()
    match.goes_on(rng.choice((0, 1)))
    packet = program.put(struct.pack("<4I", 0, SAVED, SAVED_SIZE, 0))
    program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), ecx=HANDLER)
    program.gives(program.call(SUM, SAVED, SAVED_SIZE), "a saved world")
    program.dump("saved", "how long a saved world is", 4, esi=packet + 12)
    program.dump("saved", "a saved world's start", 0x300, esi=SAVED)
    # over others: all but what points where
    program.call(SPOIL, HANDLER + SHARED, MANAGER // 4)
    for battery in range(match.many if match.batteries else 0):
        program.call(SPOIL, HANDLER + SHARED + FIRST_BATTERY + BATTERY_RECORD * battery, BATTERY_RECORD // 4)
    program.call(SPOIL, HANDLER + SHARED + ACTIVE, 1)
    program.call(SPOIL, HANDLER + SHARED + ACTIVE + 8, 3)
    program.call(SPOIL, HANDLER + SHARED + WINNER - 4, 2)
    if rng.random() < 0.8:
        program.call(SPOIL, HANDLER + SCORES, PLACES // 2)
    reader = program.put(struct.pack("<3I", SAVED, SAVED, SAVED_SIZE))
    program.call(LOAD, reader, 0, ecx=HANDLER)
    if rng.random() < 0.5:
        match.goes_on(2)
    return match.ends()


def goes(va, at, was):
    """The original's bytes there are a jump to EXTRA."""
    was = bytes.fromhex(was)
    return va, was, b"\xE9" + struct.pack("<i", at - va - 5) + b"\x90" * (len(was) - 5)


CHECK = Check(
    kinds=((of_a_match, 0.6), (of_a_start, 0.08), (of_an_end, 0.1), (of_new_ones, 0.04), (of_a_world, 0.18)),
    own={},
    ported=((0x26D880, 0x26D8CC), (0x26D8D0, 0x26D9B8), (0x26DA00, 0x26DA48), (0x26DA50, 0x26DA77), (0x26DA80, 0x26DA99),
            (0x26DAA0, 0x26DABE), (0x26DAC0, 0x26DAD4), (0x26DAE0, 0x26DAF0), (0x26DAF0, 0x26DB11), (0x26DB20, 0x26DB3E),
            (0x26DB40, 0x26DB51), (0x26DB60, 0x26DB7A), (0x26DB80, 0x26DC2A), (0x26DC30, 0x26DDBB), (0x2F4B40, 0x2F4C12),
            (0x2F4C20, 0x2F4CE2), (0x2F4CF0, 0x2F4EA8), (0x2F4EB0, 0x2F5448), (0x2F5450, 0x2F54F5), (0x2F5500, 0x2F556B),
            (0x2F5570, 0x2F55EB), (0x2F55F0, 0x2F5652), (0x2F5660, 0x2F56A0), (0x2F56A0, 0x2F58D3), (0x2F58E0, 0x2F5936),
            (0x2F5940, 0x2F59DB), (0x2F59E0, 0x2F5A90), (0x2F5A90, 0x2F5AB5), (0x2F5AC0, 0x2F5BD6), (0x2F5BE0, 0x2F5C8C),
            (0x2F5C90, 0x2F5D38), (0x335340, 0x3353B8), (0x3353C0, 0x3355E9), (0x3355F0, 0x3356FE), (0x335700, 0x335746),
            (0x335750, 0x3358A7), (0x3358B0, 0x335981),
            (0x334810, 0x334896), (0x3348A0, 0x3348F7), (0x334900, 0x334AB6), (0x334AC0, 0x334CF8), (0x334D00, 0x334DB1),
            (0x334DC0, 0x334FA7), (0x334FB0, 0x33510B), (0x335110, 0x335249), (0x335250, 0x33533A)),
    entry=KILLED,
    told=1.0,
    # the end of the constructor's boost::function, which is small: nothing is to be freed; and a kill or a death in the count
    # of a battery's events, which has neither
    untold=frozenset((0x2F4B9D, 0x2F4BA1, 0x2F4BAA, 0x2F5CA3, 0x2F5CC4, 0x2F5CDF)),
    extra=EXTRA,
    room=MINE,
    both=((THREAD_ID, struct.pack("<I", WHO)),),
    # a battery's life after its record; every place has points and is saved, whatever the match's number
    patched=(goes(0x334F66, SAVED_LIFE, "8b4424248b80380a0000"), goes(0x3350D0, LOADED_LIFE, "8b85380a0000"),
             (0x26D8F3, bytes.fromhex("8a82b5770500"), b"\xB0\x14" + b"\x90" * 4),
             *((va, bytes((was, 0x9E, 0xE0, 0x31, 0, 0)), b"\x80\xFB\x14" + b"\x90" * 3)
               for va, was in ((0x2F5ACF, 0x38), (0x2F5AF4, 0x3A), (0x2F5BE6, 0x38), (0x2F5C03, 0x3A)))),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 505, "the built exe's statistics and scores are the original's")
