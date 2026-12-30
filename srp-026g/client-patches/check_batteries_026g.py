#!/usr/bin/env python3
"""Patch 508 (the Rust rules of the batteries over crates/game-core): where they lie or appear, and which team has them all, by
the original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_batteries_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match with one of the two rules, its batteries, containers and spawners, and what the game then tells the rule:
batteries put in and taken out, the choice of spawners, steps, a start and an end, the hud, whether the match is over; or
the rule's section of a world saved, and loaded over another. The batteries (check_battery_026g.py) and what the client says
of a new one answer here, each with a word of what it was given, and write and read a word of the world. The containers are
real ones whose shapes come into a real physics world, and each takes a battery of the world it is loaded from. Compared are
the rule, its lists, the batteries, containers and spawners, the match's statistics and those words in their order.

The original is run with what a patch of ours had made of it: an event after the match's end counts, and the containers
stay open (patch 9)."""
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import BYTE, Check, Program
from check_battery_026g import A_CONTAINER, IS_AT, ITS_RULE, ITS_TEAM, STORED, a_usable
from check_body_026g import LOG, empty_log, logs
from check_carried_026g import thing
from check_respawn_rule_026g import slow
from check_usables_026g import BY_GROUPS, Area

EVENT, CHOOSE, SAVE, LOAD, SET_CORE = 0x313A50, 0x313B40, 0x313CA0, 0x313DD0, 0x313F50
ANIMATIONS, READY, REMOVE, HUD, IS_OVER = 0x313FD0, 0x314000, 0x314070, 0x3140C0, 0x314230
TIMED_TICK, TIMED_SAVE, TIMED_LOAD, TIMED_SET_CORE = 0x3148A0, 0x3149B0, 0x314B90, 0x314CD0
TIMED_CHOOSE, TIMED_HUD = 0x315130, 0x315F70
PLACES, KITS, NEVER, NOBODY, AREAS = 20, 3, 0xFFFFFFFF, 0xFF, 5
MOVED, PLAYING = 2, 3
#: how many of them a case may have, and a hud's state has room for ten batteries
ITEMS, CONTAINERS, SPAWNERS, SHOWN = 12, 3, 64, 10

# what the check lays out past the physics world
CORE = calls.BEYOND + live.ROOM
RULE, RULE_SIZE = CORE + 0x19040, 0x200
LISTS = RULE + RULE_SIZE
ITEM_LIST, CONTAINER_LIST = LISTS, LISTS + 4 * ITEMS
SPAWNER_LIST = CONTAINER_LIST + 4 * CONTAINERS + 4
CHOSEN_LIST = SPAWNER_LIST + 4 * SPAWNERS
LISTS_SIZE = CHOSEN_LIST + 4 * SPAWNERS - LISTS
OBJECTS, OBJECTS_SIZE = LISTS + LISTS_SIZE, 0x60
COUNTER = OBJECTS + OBJECTS_SIZE
BEFORE = COUNTER + 0x10
STATISTICS, STATISTICS_SIZE = BEFORE + 0x40, 0x3200
TOLD, TOLD_SIZE = STATISTICS + 0x31C0, 0x30
THINGS, ITEM, SPAWNER = STATISTICS + STATISTICS_SIZE, 0x2D0, 0x64
SPAWNER_AT = THINGS + ITEMS * ITEM
THINGS_END = SPAWNER_AT + SPAWNERS * SPAWNER
# a player and a profile are the one word of each that the rules read
ENTRIES = THINGS_END
PLAYERS = ENTRIES + PLACES * 0x30
TEAMS = PLAYERS + PLACES * KITS * 0x10
SAVED, SAVED_SIZE = TEAMS + PLACES * 0x10, 0x200
END = SAVED + SAVED_SIZE
MINE = END - CORE
#: where a battery has its transform, and how much is told
TRANSFORM, LOG_SIZE = 0x40, 0x400

#: what stands at EXTRA, each a jump long; the methods of the batteries and the rule; and a container's as what is used
LAY, SUM, SAYS, THERE = (calls.EXTRA + 8 * n for n in range(4))
METHODS, CONTAINER_METHODS = calls.EXTRA + 0x40, calls.EXTRA + 0xE4
ANSWERS = {0x20: "register", 0x24: "transform", 0x44: "transform", 0x54: "appeared", 0x58: "save", 0x5C: "load",
           0x9C: "insert", 0xA0: "remove"}
EXTRA = f"""
%macro entry 1
    jmp near %1
    align 8, db 0CCh
%endmacro
lay_entry:
    entry lay
    entry sum
    entry says
    entry there
    times 0x40 - ($ - lay_entry) db 0
methods:
{chr(10).join("    dd " + ANSWERS.get(at, "stray") for at in range(0, 0xA4, 4))}
container_methods:
    times 0x44 / 4 dd stray
    dd {IS_AT}, puts_in
{logs(LOG_SIZE)}
{BY_GROUPS}
stray: ud2
says:                                   ; ecx: a list, whose words are told
    mov edx, [ecx]
.one:
    cmp edx, [ecx + 4]
    je .all
    log [edx]
    add edx, 4
    jmp .one
.all: ret
puts_in:                                ; a container: a battery. As its own does it, which has room here
    log 7, ecx, [esp + 4]
    mov edx, [esp + 4]
    mov eax, [ecx + {STORED + 4}]
    mov [eax], edx
    add dword [ecx + {STORED + 4}], 4
    ret 4
register:                                ; a battery: who is told of its animations
    log 1
    log ecx
    mov edx, [esp + 4]
    log edx
    ret 4
transform:                               ; a battery: where its transform goes
    push esi
    push edi
    mov edi, [esp + 12]
    lea esi, [ecx + {TRANSFORM:#x}]
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    mov eax, [esp + 4]
    ret 4
appeared:                                ; the rule, as it stands by then
    log 2
    log ecx
    log dword [ecx + 0x16C]
    log dword [ecx + 0x170]
    log dword [ecx + 0x140]
    ret
insert:                                  ; a battery: where
    log 3
    log ecx
    mov edx, [esp + 4]
    log edx
    mov byte [ecx + 0x2C8], 1
    ret 4
remove:                                  ; a battery
    log 4
    log ecx
    mov byte [ecx + 0x2C8], 0
    ret
save:                                    ; a battery: a writer, a word
    log 5
    mov edx, [esp + 8]
    log edx
    mov eax, [esp + 4]
    call puts
    ret 8
load:                                    ; a battery: a reader, a word, another
    log 6
    mov edx, [esp + 8]
    log edx
    mov edx, [esp + 12]
    log edx
    mov eax, [esp + 4]
    call gets
    ret 12
puts:                                    ; ecx's own word, to the writer eax
    log ecx
    push ebx
    mov eax, [eax + 0x14]
    mov edx, [eax + 12]
    mov ebx, [eax + 4]
    add dword [eax + 12], 4
    mov [ebx + edx], ecx
    pop ebx
    ret
gets:                                    ; a word for ecx, from the reader eax
    log ecx
    mov edx, [eax + 4]
    add dword [eax + 4], 4
    mov edx, [edx]
    log edx
    ret
sum:                                     ; (words, how many)
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    mov eax, 0x811C9DC5
.word:
    xor eax, [esi]
    imul eax, eax, 0x01000193
    ror eax, 5
    add esi, 4
    dec edi
    jnz .word
    pop edi
    pop esi
    ret
{live.MEMORY}
lay:                                     ; (a match as Match.lay has it)
    pushad
    mov edi, {RULE:#x}
    mov ecx, {(END - RULE) // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
    mov esi, [esp + 36]
    xor ebx, ebx                         ; each place: its team, its kit, and a player of each kit
.place:
    mov edx, ebx
    shl edx, 4
    lodsd
    mov [edx + {TEAMS:#x}], eax
    add edx, {TEAMS - 0x45EC:#x}
    imul ebp, ebx, 0x30
    lodsd
    mov [ebp + {ENTRIES + 0xC:#x}], eax
    xor ecx, ecx
.kit:
    imul edi, ebx, {KITS}
    add edi, ecx
    shl edi, 4
    mov dword [edi + {PLAYERS:#x}], {TEAMS - 0x45EC:#x} ; another place's, but for the kit the place has
    cmp cl, al
    jne .other
    mov [edi + {PLAYERS:#x}], edx
.other:
    add edi, {PLAYERS - 0x6B8:#x}
    mov [ebp + ecx * 4 + {ENTRIES:#x}], edi
    inc ecx
    cmp ecx, {KITS}
    jb .kit
    inc ebx
    cmp ebx, {PLACES}
    jb .place
.words:                                  ; then words: where, how many, they
    lodsd
    test eax, eax
    jz .laid
    mov edi, eax
    lodsd
    mov ecx, eax
    rep movsd
    jmp .words
.laid:
    popad
    ret
"""


def word(value):
    return struct.pack("<f" if isinstance(value, float) else "<I", value)


class Container:
    """A team's, which nobody uses, with some of the rule's batteries in it."""

    def __init__(self, match, team):
        rng, self.program = match.rng, match.program
        put, self.area = self.program.put, Area(rng, self.program, 1, (0x10, 1))
        self.at, slots = put(bytes(A_CONTAINER)), put(b"", 4 * ITEMS)
        has = [THINGS + ITEM * n for n in rng.sample(range(match.items), rng.randrange(match.items + 1))]
        self.program.fill(slots, b"".join(map(word, has)))
        self.program.fill(self.at, thing(A_CONTAINER, {
            **a_usable(self.at, CONTAINER_METHODS, self.area, put),
            STORED: struct.pack("<4I", slots, slots + 4 * len(has), 0, slots + 4 * ITEMS), ITS_RULE: RULE,
            ITS_TEAM: struct.pack("<2I", team if team < 2 or rng.random() < 0.5 else rng.choice((0, 1, NEVER)), live.WORLD)}))

    def dump(self):
        for of in (self.at + STORED, self.area.at + 0xC):                      # what is in it, and who listens to it
            self.program.call(SAYS, ecx=of)
        self.program.keep("container", "a container", self.at, A_CONTAINER)
        self.area.dump(THERE)


class Match:
    """A match somewhere in it, and its rule of the batteries."""

    def __init__(self, rng, what, timed=None):
        self.rng, self.program = rng, Program(what)
        self.timed = rng.random() < 0.5 if timed is None else timed
        self.now = rng.choice((0, 50, 60_000, rng.randrange(1 << 21), rng.randrange(1 << 21), rng.randrange(1 << 32)))
        self.items = rng.choice((0, 1, 2, 3, 6, 10, 10, 10, ITEMS))
        self.containers = [Container(self, n) for n in range(rng.choice((0, 1, 2, 2, 2, 2, CONTAINERS)))]
        #: which batteries are in nobody's hands
        self.free = [rng.random() < 0.7 for _ in range(ITEMS)]
        self.priorities, self.areas, self.taken = [], [], []
        #: the rule's own words, by where they are in it
        self.state = {}

    def garbage(self, value, size):
        """A smaller value, and whatever else its word has."""
        return self.rng.getrandbits(32) >> 8 * size << 8 * size | value

    def about(self, *times):
        """One of these times, or the step before or after it."""
        return self.rng.choice(times) + self.rng.choice((0, 0, 1, -1, 50, -50, self.rng.randrange(-5000, 5000))) & NEVER

    def near(self, count):
        """So many, or one more or less, as a byte."""
        return self.rng.choice((count, count, count - 1, count - 1, count + 1, 0, 0, 1, self.rng.randrange(256))) & 0xFF

    def spawners(self, count, priority=None, area=None, taken=None):
        rng = self.rng
        self.priorities = priority or [rng.getrandbits(32) for _ in range(count)]
        self.areas = area or [rng.randrange(AREAS) for _ in range(count)]
        self.taken = taken or [0] * count

    def pace(self):
        """How the batteries of a timed rule appear, near the moments that count."""
        rng = self.rng
        every = rng.choice((50, 1000, 30_000, 60_000, 60_000, rng.randrange(1, 1 << 20), rng.randrange(1, 1 << 32)))
        variation = rng.choice((0, 50, 5000, 10_000, every // 2, rng.getrandbits(32)))
        started = rng.choice((self.now, self.about(self.now), self.now + variation - every * rng.randrange(20) & NEVER,
                              self.now + variation - every * rng.randrange(20) & NEVER))
        out = self.out = min(rng.choice((0, 1, self.items - 1, self.items, rng.randrange(ITEMS + 1))) % (ITEMS + 1),
                             self.items)
        upcoming = rng.choice((self.now, self.about(self.now), self.about(self.now), rng.getrandbits(32)))
        return {0x168: started, 0x16C: upcoming, 0x170: out, 0x174: every, 0x178: variation,
                0x17C: self.garbage(rng.choice((0, 1, 1, 1)), 1)}

    def lay(self):
        """The match as it is, and its rule."""
        rng, program = self.rng, self.program
        words = [value for _ in range(PLACES) for value in (rng.choice((0, 0, 1, 1, 2)),
                                                            self.garbage(rng.randrange(KITS), 1))]
        count = len(self.priorities)
        stored = self.near(self.items) | self.near(self.items) << 8
        rule = {0: METHODS, 0x110: ITEM_LIST, 0x114: ITEM_LIST + 4 * self.items,
                0x120: CHOSEN_LIST, 0x124: CHOSEN_LIST + 4 * rng.choice((0, 0, rng.randrange(SPAWNERS + 1))),
                0x12C: CHOSEN_LIST + 4 * SPAWNERS, 0x130: CONTAINER_LIST, 0x134: CONTAINER_LIST + 4 * len(self.containers),
                0x140: rng.choice((0, 1, rng.getrandbits(32), rng.getrandbits(32))), 0x144: self.garbage(stored, 2),
                0x148: SPAWNER_LIST, 0x14C: SPAWNER_LIST + 4 * count, 0x154: SPAWNER_LIST + 4 * SPAWNERS, 0x158: CORE,
                0x15C: rng.choice((NEVER, NEVER, self.about(self.now))), 0x160: 1}
        if self.timed:
            rule |= self.pace()
            rule |= {0x180 + 4 * n: rng.uniform(-200, 200) for n in range(3 * AREAS)}
            rule |= {0x1BC: self.garbage(rng.randrange(AREAS + 1), 1), 0x1C4: RULE, 0x1C8: TIMED_TICK,
                     0x1CC: rng.getrandbits(32),
                     0x1D0: rng.getrandbits(32), 0x1D4: NEVER, 0x1D8: self.garbage(NOBODY, 1),
                     0x1DC: rng.getrandbits(32), 0x1E0: rng.getrandbits(32)}
        rule |= self.state
        joined = rng.choice((0, 1, rng.randrange(12), OBJECTS_SIZE // 4 - ITEMS))
        blocks = [(RULE + at, [value]) for at, value in rule.items()]
        blocks += [(CORE + 0x18458, [ENTRIES, ENTRIES + PLACES * 0x30]), (CORE + 0x18840, [0, 0, 0]),
                   (CORE + 0x18850, [0, 0, 0]),
                   (CORE + 0x18B4C, [OBJECTS, OBJECTS + 4 * joined, OBJECTS + OBJECTS_SIZE]),
                   (CORE + 0x18FA8, [rng.choice((0, STATISTICS, STATISTICS, STATISTICS))]), (CORE + 0x18FB0, [COUNTER]),
                   (CORE + 0x18FE4, [rng.choice((0, 1, 2, PLAYING, PLAYING, PLAYING, 4, rng.getrandbits(32)))]),
                   (COUNTER, [rng.getrandbits(32)]),
                   (ITEM_LIST, [THINGS + ITEM * n for n in range(ITEMS)]),
                   (CONTAINER_LIST, [container.at for container in self.containers] or [0]),
                   (SPAWNER_LIST, [SPAWNER_AT + SPAWNER * n for n in range(count)]),
                   (CHOSEN_LIST, [SPAWNER_AT + SPAWNER * rng.randrange(SPAWNERS) for _ in range(SPAWNERS)])]
        for n in range(ITEMS):
            at = THINGS + ITEM * n
            blocks += [(at, [METHODS]), (at + 8, [0 if self.free[n] else rng.getrandbits(32) | 1]),
                       (at + TRANSFORM + 0x30, [rng.uniform(-200, 200) for _ in range(3)]),
                       (at + 0x178, [rng.choice((0, 0, 0, 0x77))]), (at + 0x1A4,
                                                                     [rng.choice((0, 1, 2, 3, 3, rng.getrandbits(32)))]),
                       (at + 0x2C8, [self.garbage(rng.randrange(2), 1)])]
        for n, (priority, area, taken) in enumerate(zip(self.priorities, self.areas, self.taken)):
            blocks.append((SPAWNER_AT + SPAWNER * n + 0x58, [priority, area, self.garbage(taken, 1)]))
        for at, values in blocks:
            words += [at, len(values), *values]
        program.call(LAY, program.put(b"".join(map(word, (*words, 0)))))
        return self

    def ends(self):
        """What is compared of it."""
        program = self.program
        program.dump("rule", "the rule", RULE_SIZE, esi=RULE)
        program.dump("lists", "the rule's lists", LISTS_SIZE, esi=LISTS)
        program.dump("told", "the statistics' end", TOLD_SIZE, esi=TOLD)
        for container in self.containers:
            container.dump()
        program.dump("log", "what others hear", LOG_SIZE, esi=LOG)
        for what, at, size in (("the statistics", STATISTICS, STATISTICS_SIZE), ("the batteries", THINGS, ITEMS * ITEM),
                               ("the spawners", SPAWNER_AT, SPAWNERS * SPAWNER)):
            program.gives(program.call(SUM, at, size // 4), what)
        return program

    def later(self):
        self.now = self.rng.choice((self.now, self.now + 50 & NEVER, self.about(self.now)))
        return self.now

    # what a rule is told

    def one_is_moved(self):
        rng, program = self.rng, self.program
        what = MOVED if rng.random() < 0.9 else rng.choice((0, 1, 3, 0x102))
        moved = program.put(struct.pack("<2I", rng.randrange(2), rng.choice((0, 0, 0, 1, 1, 0x100, rng.getrandbits(32)))))
        program.call(EVENT, what, moved, self.later(), ecx=RULE)

    def all_are_in(self):
        self.program.gives(self.program.call(IS_OVER, self.later(), ecx=RULE), "whether a team has them all", BYTE)

    def shows(self):
        rng, program = self.rng, self.program
        state = program.put(word(self.garbage(rng.choice((NOBODY, rng.randrange(PLACES), rng.randrange(PLACES))), 1)), 0x210)
        program.call(TIMED_HUD if self.timed else HUD, state, self.later(), ecx=RULE)
        program.keep("hud", "the hud's state", state, 0x210)

    def steps(self):
        self.program.call(TIMED_TICK, self.rng.getrandbits(32), self.later(), 0x77, ecx=RULE)


def of_events(rng):
    match = Match(rng, "batteries put in and taken out").lay()
    for way in rng.choices((Match.one_is_moved, Match.all_are_in), (3, 1), k=rng.randrange(1, 7)):
        way(match)
    return match.ends()


def of_the_hud(rng):
    match = Match(rng, "a hud of the batteries")
    match.items = min(match.items, SHOWN)
    match.lay().shows()
    return match.ends()


def of_steps(rng):
    match = Match(rng, "batteries that appear", timed=True).lay()
    for _ in range(rng.randrange(1, 5)):
        match.steps()
    return match.ends()


def of_a_choice(rng):
    match = Match(rng, "a choice by priority", timed=False)
    if rng.random() < 0.25:
        count = rng.randrange(40, SPAWNERS + 1)
        match.spawners(count, [count - rank for rank in slow(rng, count)])
    else:
        count = rng.choice((1, 2, 3, 12, 16, 17, 20, rng.randrange(1, SPAWNERS + 1), rng.randrange(1, SPAWNERS + 1)))
        kinds = rng.choice((1, 2, 3, 6, 1 << 32))
        match.spawners(count, [rng.randrange(kinds) for _ in range(count)])
    chosen = rng.choice((0, 1, count, count, *(rng.randrange(count + 1) for _ in range(8))))
    match.lay().program.call(CHOOSE, chosen, ecx=RULE)
    return match.ends()


def of_a_balanced_choice(rng):
    match = Match(rng, "a choice by areas", timed=True)
    count = rng.choice((0, 1, 3, 12, 20, rng.randrange(SPAWNERS + 1), rng.randrange(SPAWNERS + 1)))
    favoured = rng.sample(range(AREAS), rng.randrange(1, AREAS + 1))
    taken = rng.choice((0.0, 0.0, 0.2))
    match.spawners(count, area=[rng.choice(favoured) for _ in range(count)],
                   taken=[rng.choice((1, 0xFF)) if rng.random() < taken else 0 for _ in range(count)])
    used = [rng.choice((0, 1, 1, 0xFF)) for _ in range(AREAS)]
    match.state = {0x1DC: struct.unpack("<I", bytes(used[:4]))[0], 0x1E0: match.garbage(used[4], 1)}
    # as many as can be: the area with the fewest is the first to have none left, and no other may have over two more
    free = [sum(area == n and not taken for area, taken in zip(match.areas, match.taken)) for n in range(AREAS)]
    fewest = min((have for have, use in zip(free, used) if use), default=0)
    most = sum(min(have, fewest + 2) if use else have for have, use in zip(free, used))
    chosen = rng.choice((0, 1, most, most, rng.randrange(most + 1), rng.randrange(most + 1)))
    match.lay().program.call(TIMED_CHOOSE, min(chosen, most), ecx=RULE)
    return match.ends()


def of_a_start(rng):
    """The core takes the rule in, after others or first, and the batteries come and go."""
    match = Match(rng, "a match's batteries taken in").lay()
    program = match.program
    before = [BEFORE, BEFORE + 0x20]
    for at in before:
        for n, value in enumerate((0, 0, 0x11, 0x22, rng.randrange(9), 1)):
            program.write(at + 4 * n, value)
    if rng.random() < 0.7:
        for at, value in zip((0, 4, 8), (2, *before)):
            program.write(CORE + 0x18840 + at, value)
    program.call(TIMED_SET_CORE if match.timed else SET_CORE, CORE, ecx=RULE)
    program.call(ANIMATIONS, rng.getrandbits(32), ecx=RULE)
    program.call(READY, rng.getrandbits(32), ecx=RULE)
    if rng.random() < 0.5:
        program.call(REMOVE, ecx=RULE)
    for what, at, size in (("who is asked at a step", CORE + 0x18840, 0x20), ("how many were taken in", COUNTER, 4),
                           ("who is asked before it", BEFORE, 0x40), ("the match's objects", CORE + 0x18B4C, 12),
                           ("the match's objects", OBJECTS, OBJECTS_SIZE)):
        program.dump("taken", what, size, esi=at)
    return match.ends()


def of_a_world(rng):
    match = Match(rng, "a world").lay()
    program = match.program
    save, load = (TIMED_SAVE, TIMED_LOAD) if match.timed else (SAVE, LOAD)
    packet = program.put(struct.pack("<4I", 0, SAVED, SAVED_SIZE, 0))
    program.call(save, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), ecx=RULE)
    program.dump("saved", "how long a saved world is", 4, esi=packet + 12)
    program.dump("saved", "a saved world", 0x100, esi=SAVED)
    # over others, and in part another world's: the batteries that lie somewhere
    for at in (0x140, 0x144, *((0x168, 0x16C, 0x170, 0x174, 0x178, 0x17C) if match.timed else ())):
        if rng.random() < 0.5:
            program.write(RULE + at, rng.getrandbits(32))
    if rng.random() < 0.4:                                                 # as many: what is behind them stays where it is
        out = match.out if match.timed else match.items
        mask = sum(1 << n for n in rng.sample(range(out), sum(match.free[:out])))
        program.write(SAVED + (8 if match.timed else 4), mask << 16 | (0 if match.timed else rng.getrandbits(16)))
    reader = program.put(struct.pack("<3I", SAVED, SAVED, SAVED_SIZE))
    program.call(load, reader, rng.getrandbits(32), ecx=RULE)
    program.keep("reader", "how far a world was read", reader, 12)
    return match.ends()


CHECK = Check(
    kinds=((of_events, 0.2), (of_the_hud, 0.12), (of_steps, 0.2), (of_a_choice, 0.18), (of_a_balanced_choice, 0.14),
           (of_a_start, 0.06), (of_a_world, 0.1)),
    own={},
    ported=((0x313A50, 0x313B3E), (0x313B40, 0x313C9C), (0x313CA0, 0x313DCB), (0x313DD0, 0x313E99), (0x313F50, 0x313FC7),
            (0x313FD0, 0x313FFE), (0x314000, 0x314070), (0x314070, 0x3140BB), (0x3140C0, 0x314227), (0x314230, 0x31424E),
            (0x314250, 0x314284), (0x314290, 0x314304), (0x314310, 0x3143CB), (0x3144D0, 0x314514), (0x314520, 0x314555),
            (0x314560, 0x3145C6), (0x3145D0, 0x31461F), (0x314620, 0x314662), (0x314670, 0x3146B2), (0x3146C0, 0x314713),
            (0x314720, 0x314794), (0x3148A0, 0x3149A9), (0x3149B0, 0x314B8E), (0x314B90, 0x314CC6), (0x314CD0, 0x314D44),
            (0x315090, 0x315127), (0x315130, 0x315245), (0x315F70, 0x315FE3), (0x31CE40, 0x31CED8), (0x31CEE0, 0x31CF80)),
    entry=EVENT,
    told=1.0,
    # a list's end cut off where nothing is behind it, which a move of no bytes does as well; and a heap's loop over what is
    # past its middle: the sort heaps all it has left, so there is nothing
    untold=frozenset((0x313BFC, 0x31425F, 0x315222, 0x315229, 0x314582, 0x31458E, 0x3145B0, 0x31CF26)),
    extra=EXTRA,
    room=live.ROOM + MINE,
    setup=live.SETUP + empty_log(LOG_SIZE),
    # an event after the match's end counts, and the containers stay open
    patched=((0x313A62, bytes.fromhex("0f85d3000000"), b"\x90" * 6),
             (0x313B34, bytes.fromhex("c6816001000000"), b"\x90" * 7)),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 508, "the built exe's rules of the batteries are the original's")
