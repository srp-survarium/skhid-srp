#!/usr/bin/env python3
"""Patch 491 (the Rust hit over crates/game-core): what hits do to a player, of the original exe and of the built one, on
this machine's CPU (calls_026g.py):

    python check_player_hit_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit, a stamina and a body as check_body_026g.py makes them, whose parts have armour, pass shares of
a hit on to each other and are protected by others, in a match with someone who hits them: by bullets on bones, by blasts,
anomalies and falls on parts, one bullet more than once, with ticks of the body between them. Compared are the player, the
kit, the body with its parts, the bullets, and all that was told on the way: to protectors, to who listens to hits, wounds
and affects, to anomalies and the rules, and which effects are played; and what the match was told, which is a check of its
own (check_player_events_026g.py): its statistics, its events and the mark on whose sight.

What our skills change of a hit is no part of it: nobody here has one, and nobody dies by another's gun stock (patch 108).
Those have checks of their own."""
import struct

import calls_026g as calls
import check_body_026g as body
import check_match_statistics_026g as statistics
import check_player_events_026g as events
from calls_026g import Check, Program
from check_armour_026g import HOLDER, HOLDS
from check_body_026g import BODY, LOG, MODEL, NONE, PLAYER, PROTECTOR, START, TICK, TICKED, Body, functor, words
from check_carried_026g import thing
from check_player_numbers_026g import MAKE, SETTINGS, STAMINA
from check_player_numbers_026g import START as RESTS

BONE, PART = 0x2D9A60, 0x2D9AE0
#: a player as a hit knows them, past what check_body has
ZONES, RECENT, HIT_RECEIVER, PLACE, ALIVE, HIT_MODEL, SUBSCRIBERS = 0x2E4, 0x2E8, 0x118, 0x114, 0x33C, 0x498, 0x4C8
#: a body's lists of who hears of its hits
HURT = 0x2C8, 0x2F8
#: how many hits a part remembers, and where what a kind of hit does to a part has its shares for others
MOST_HITS, ROUTES = 64, 0x24
#: the two of a body's protectors that are its own, and where a protector has the next one
OWN_PROTECTORS, NEXT = {"infection": 0x10, "pain": 0xF0}, 0x68
#: the match, past what the calls take: its world, its statistics and options, its places
WORLD, STATISTICS, OPTIONS, PLACES = (calls.ROOM + at for at in (0x20000, 0x3A000, 0x40000, 0x5C000))
#: the end of the options, with what an event is worth, is past the room
MORE_ROOM = OPTIONS + statistics.OPTIONS_SIZE - calls.BEYOND
ON_A_BONE = calls.ROOM + 0x5F000
#: who hits, if they are not whom they hit; and how many events there is room for
THEM, PLACE_COUNT, ROOM_FOR = calls.FRAME + 0x2D000, 3, 16
#: where the original's kills get what of their event is ours
FLAGS_OF = calls.EXTRA + 0xC00
#: the vtables of what hits: a bullet, a grenade; and of what they are of: a gun, a stack of grenades, a set of traps
BULLET, GRENADE, GUN, GRENADES, TRAPS = 0xA19160, 0xA13FB8, 0xA0422C, 0xA0B56C, 0xA044D4
RANGED, BLUNT, SLASH, EXPLOSIVE, TOXIC, RADIATION, FIRE, SHOCK = KINDS = range(8)
ALL = len(KINDS)
#: the kinds of modifiers that change a hit
CHANGES = {
    8: (0.0, -0.5, 0.4),         # an anomaly's
    41: (0.0, -0.5, 0.3),        # one's in an anomaly
    50: (0.0, 0.0, 10.0, 40.0),  # Friendly Anomaly
    51: (0.0, -0.3),             # on infection
    52: (0.0, -0.5),             # on pain, soon after another
    53: (0.0, 500.0, 6000.0),    # how soon
    54: (0.0, -0.9, 0.5),        # Second Chance: how strong a hit
    55: (0.0, -0.9),             # what it leaves
    66: (0.0, -0.5, 0.5),        # the stamina a hit takes
}
HEARD = body.HEARD + ("changes_hit", "changes_wound", "refuses", "hears", "wounded")
CHANGES_HIT, CHANGES_WOUND, REFUSES, HEARS, WOUNDED = (calls.EXTRA + 8 * n | 1 for n in range(len(body.HEARD), len(HEARD)))
LOG_SIZE = 0x1000
#: an item: its icon, and its entry of the dictionary
ICON, ENTRY = events.ICON, events.ENTRY
#: where the game has which category of items grenades are, and it here
GRENADE_CATEGORY, CATEGORY = 0x1F1DA1C, 5
MORE = f"""
named:                                  ; eax: the letters of the string at eax as one word
    push esi
    mov esi, eax
    xor eax, eax
.next:
    movzx ecx, byte [esi]
    test ecx, ecx
    jz .end
    imul eax, eax, 33
    add eax, ecx
    inc esi
    jmp .next
.end:
    pop esi
    ret
a_hit:                                  ; (hit)
    push ebx
    mov ebx, [esp + 8]
    mov eax, [ebx]
    call named
    log eax, [ebx + 0x1C], [ebx + 0x20], [ebx + 0x34], [ebx + 0x38], [ebx + 0x3C], [ebx + 0x40]
    movzx eax, byte [ebx + 0x44]
    log eax
    cmp eax, 0xFF                       ; where it was: only who hits a bone says it
    je .end
    cmp dword [{ON_A_BONE}], 0
    je .end
    log [ebx + 0x24], [ebx + 0x28], [ebx + 0x2C], [ebx + 0x30]
.end:
    pop ebx
    ret 4
changes_hit:                            ; (who: times what the damage, how much more the piercing; hit, damage, piercing)
    push ebx
    mov ebx, esp
    log 8
    push dword [ebx + 12]
    call a_hit
    mov eax, [ebx + 16]
    mov ecx, [ebx + 20]
    log [eax], [ecx]
    mov edx, [ebx + 8]
    movss xmm0, [eax]
    mulss xmm0, [edx]
    movss [eax], xmm0
    movss xmm0, [ecx]
    addss xmm0, [edx + 4]
    movss [ecx], xmm0
    pop ebx
    ret
changes_wound:                          ; (who: times what the damage; hit, damage)
    push ebx
    mov ebx, esp
    log 9
    push dword [ebx + 12]
    call a_hit
    mov eax, [ebx + 16]
    log [eax]
    mov edx, [ebx + 8]
    movss xmm0, [eax]
    mulss xmm0, [edx]
    movss [eax], xmm0
    pop ebx
    ret
refuses:                                ; (who: whether; part, affect)
    push ebx
    mov ebx, esp
    mov eax, [ebx + 12]
    call named
    log 10, eax, [ebx + 16]
    mov eax, [ebx + 8]
    mov eax, [eax]
    pop ebx
    ret
hears:                                  ; (who, whom a damage of more than something kills; part, damage, time, who did it)
    push ebx
    mov ebx, esp
    mov eax, [ebx + 12]
    call named
    mov edx, [ebx + 8]
    log 11, [edx], eax, [ebx + 16], [ebx + 20], [ebx + 24]
    mov eax, [edx + 4]
    test eax, eax
    jz .end
    movss xmm0, [ebx + 16]
    comiss xmm0, [edx + 8]
    jbe .end
    mov byte [eax + {ALIVE + 1}], 1
.end:
    pop ebx
    ret
wounded:                                ; (who, part, damage)
    push ebx
    mov ebx, esp
    mov eax, [ebx + 12]
    call named
    mov edx, [ebx + 8]
    log 12, [edx], eax, [ebx + 16]
    pop ebx
    ret
who_plays:                              ; (where to, a place): the player there, whom one more keeps
    movzx eax, byte [esp + 8]
    imul eax, eax, 0x30
    add eax, {PLACES}
    movzx ecx, byte [eax + 0xC]
    mov ecx, [eax + ecx * 4]
    inc dword [ecx + {events.KEPT}]
    mov eax, [esp + 4]
    mov [eax], ecx
    ret 8
rules:                                  ; edi: the world; (what, who by and whom)
    mov edx, esp
    mov eax, [edx + 8]
    movzx eax, word [eax]
    log 15, edi, [edx + 4], eax
    ret 8
emits:                                  ; ecx: an emitter; (where to, two numbers): its effect
    push ebx
    push esi
    mov ebx, esp
    mov esi, ecx
    log 18, esi, [ebx + 16], [ebx + 20]
    push 8
    call take
    mov dword [eax + 4], 1
    push eax
    push 0x60
    call take
    pop ecx
    pop ecx
    lea edx, [eax + 4]
    mov [ecx], edx
    mov [edx], ecx
    mov [eax + 12], esi
    mov dword [eax + 28], 1
    mov ecx, [ebx + 12]
    mov [ecx], eax
    mov esp, ebx
    pop esi
    pop ebx
    ret 12
lasts:                                  ; ecx: an emitter; (how long)
    mov edx, esp
    log 19, ecx, [edx + 4]
    ret 4
destroys:                               ; ecx: an emitter; (its effect)
    mov edx, [esp + 4]
    log 20, ecx, [edx + 16]
    mov edx, [edx + 4]
    mov dword [edx], 0
    ret 4
plays:                                  ; edi: who; (an effect, time, two numbers, its clock)
    mov edx, esp
    log 21, edi, [edx + 8], [edx + 12], [edx + 16], [edx + 20]
    mov edx, [edx + 4]
    mov edx, [edx]
    log [edx + 16], [edx + 20], [edx + 24]
    mov eax, [edx + 12]
    mov ecx, [eax + 4]                  ; whether it is still there after that
    add [edx + 28], ecx
    ret 20
sees: times 16 dd 0
    dd {events.HIT}
emitters: times 7 dd 0
    dd destroys, emits, 0, lasts
clients: times 19 dd 0
    dd who_plays
{events.FLAGS}
times {FLAGS_OF - calls.DATA} - ($ - $$) db 0
    jmp flags_of
last:                                   ; a label within the program's start is of the last one here
"""
INSTEAD = body.INSTEAD | {0x2D1EA0: "rules", 0x2DE090: "plays"}
#: where the asm above keeps its tables: the setup writes their places down here
TABLES = calls.ROOM + 0x5F010
NO_STATISTICS = f"""
    mov edi, {STATISTICS}
    xor eax, eax
    mov ecx, {statistics.HANDLER_SIZE // 4}
    rep stosd
"""
SETUP = body.setup(INSTEAD, LOG_SIZE) + "".join(
    f"    mov dword [{TABLES + 4 * n}], {name}\n" for n, name in enumerate(("sees", "emitters", "clients"))) + NO_STATISTICS


class Target(Body):
    """A player to be hit."""

    def __init__(self, rng, program, names, kinds, given=None):
        #: where each share is that a part passes on: (the share's place, the part's name, the other's)
        self.kinds, self.routes = kinds, []
        super().__init__(rng, program, names, {kind: rng.choice(values) for kind, values in CHANGES.items()} | (given or {}),
                         size=events.SIMULATED)
        self.place = rng.randrange(PLACE_COUNT)
        poke = lambda at, *values: self.poke(self.player + at, *values)
        self.program.fill(self.player + PLACE, bytes((self.place,)))
        poke(body.WORLD, WORLD)
        poke(events.KEPT, 1000)
        poke(events.IS_HIT, events.IS_HIT_TABLE)
        poke(events.INVENTORY, program.put(bytes(0x190)))
        poke(events.SPAWNED, rng.randrange(10000))
        self.program.fill(self.player + ZONES, bytes((rng.choice((0, 0, 1, 3)),)))
        self.program.fill(self.player + ALIVE, bytes((rng.random() < 0.97, rng.random() < 0.03)))
        self.bones = program.put(b"".join(words(self.named(name)).rjust(0x50, b"\0").ljust(0x6C, b"\0") for name in names))
        poke(HIT_MODEL, program.put(words(self.bones)) - 0x120)
        recent = program.put(b"", 16 * 8)
        poke(RECENT, recent, recent, recent + 16 * 8)
        self.zones = [events.Zone(rng, program.put) for _ in range(rng.choice((0, 0, 1, 2)))]
        zones = program.put(words(*(zone.hears for zone in self.zones)))
        poke(SUBSCRIBERS, zones, zones + 4 * len(self.zones))
        self.emitter = program.put(words(0, rng.choice((0, 1))))
        self.effect = program.put(words(self.emitter, 0x11111111, 0x22222222, rng.uniform(0.1, 9)).rjust(0x118, b"\0"))
        for part in self.parts:
            self.is_hit_by(part)

    def named(self, name):
        return self.program.put(name.encode() + b"\0")

    def is_hit_by(self, part):
        """What each kind of hit does to a part: how much is kept off, whom it passes a share on to, and what is played."""
        rng, first, later = self.rng, 0, self.parts[self.parts.index(part) + 1:]
        name = lambda one: self.names[self.parts.index(one)]
        for kind in rng.sample(self.kinds, len(self.kinds)):
            routes = [(to, rng.choice((0.0, 1.0, 0.5, rng.uniform(-0.1, 1.2)))) for to in later if rng.random() < 0.5]
            effect = self.effect if rng.random() < 0.4 else 0
            cell = rng.choice((0, 0, self.program.put(words(rng.choice((0, 0, self.player)), 1000))))
            armour = rng.choice((0.0, rng.random(), rng.random(), 1.6))
            first = self.program.put(words(first, kind, armour, len(routes), bool(routes) and rng.random() < 0.3, effect,
                                           cell, self.effect, NONE, *[value for route in routes for value in route]))
            self.routes += [(first + ROUTES + 8 * n + 4, name(part), name(to)) for n, (to, _) in enumerate(routes)]
        self.poke(part + body.HIT_KINDS, first)

    def is_guarded(self, part, name):
        """Others protect it, and hear of its wounds."""
        rng, program = self.rng, self.program
        changes = lambda: functor(rng.choice((0, CHANGES_HIT)), rng.choice((1.0, 0.5, 2.0)), rng.choice((0.0, 0.2, -0.3)))
        wounds = lambda: functor(rng.choice((0, CHANGES_WOUND)), rng.choice((1.0, 0.0, 0.7)))
        refuses = lambda: functor(rng.choice((0, REFUSES)), rng.choice((0, 0x100, 1, 0xAB01)))
        guard = lambda: words(0, 0) + changes() + wounds() + refuses()
        first = self.linked(guard, NEXT, rng.choice((0, 0, 1, 2)))
        own = OWN_PROTECTORS.get(name)
        program.write(self.model + PROTECTOR + own + NEXT if own else part + body.PROTECTORS + 8, first)
        hears = lambda: functor(rng.choice((0, WOUNDED, WOUNDED)), rng.randrange(9)) + functor(0)
        program.write(part + body.LISTENER + 4, self.linked(hears, 0x40, rng.choice((0, 0, 1, 2))))

    def is_watched(self):
        """Others hear of its hits; one of them may be what kills it."""
        rng, program = self.rng, self.program
        for at in HURT:
            first = 0
            for _ in range(rng.choice((0, 1, 2))):
                kills = rng.choice((0, 0, self.player)), rng.choice((0.0, 5.0, 50.0))
                hears = functor(HEARS, rng.randrange(9), *kills)
                first = program.put(words(rng.choice((ALL, *self.kinds)), 0) + hears + words(first))
            program.write(self.model + at + 0x24, first)

    def was_hit(self, ids):
        """A part has been hit by all of these since the last tick."""
        part = self.rng.choice(self.parts)
        self.program.fill(part + 0xE8, words(*[value for one in ids for value in (one, self.rng.uniform(0, 60))]))
        self.program.write(part + body.HITS + 4, part + 0xE8 + 8 * len(ids))


class Match:
    """The world of a player, and of one who hits them, its statistics and its options."""

    def __init__(self, rng, program, player, place, attacker=None):
        self.program, put = program, program.put
        shared = STATISTICS + statistics.SHARED
        for at, value in ((WORLD + 0x18FA8, STATISTICS), (WORLD + 0x18458, PLACES), (WORLD + 0x1845C, PLACES + PLACE_COUNT * 0x30),
                          (STATISTICS, 0xA0755C), (STATISTICS + statistics.CORE_OF, WORLD), (STATISTICS + statistics.CORE_OF + 4, OPTIONS),
                          (STATISTICS + statistics.CORE_OF + 8, PLACE_COUNT), (shared + 0x31C8, OPTIONS), (shared + 0x31E0, PLACE_COUNT)):
            program.write(at, value)
        program.write(GRENADE_CATEGORY, put(words(CATEGORY)))
        teams = rng.choice(((0, 1, 0), (0, 1, 2)))
        roster = [(0, 0, 0, 0)] * PLACE_COUNT
        here, self.sights, self.client = {place: player}, {}, put(words(0))
        if attacker and attacker.place != place:
            here[attacker.place] = THEM
            them = put(thing(events.SIMULATED, {
                events.KEPT: 1000, events.PLACE: bytes((attacker.place, 0)), events.IS_HIT: events.IS_HIT_TABLE, body.WORLD: WORLD,
                events.WHERE: struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *(rng.uniform(-9, 9) for _ in range(3)), 1),
                body.PROFILE: OPTIONS}))
            program.op(calls.COPY, ecx=events.SIMULATED // 4, esi=them, edi=THEM)
        kit = program.things[player + body.KIT_IN_USE - calls.FRAME - calls.THINGS]
        for of, one in here.items():
            in_use = kit if one == player else 0
            roster[of] = (*(one if n == in_use else 0 for n in range(3)), in_use)
            program.write(shared + of * statistics.RECORD + 0x1F0, body.words_to_int(rng.choice((0.0, 5.0, -5.0, rng.uniform(-5, 5)))))
            program.write(OPTIONS + of * 0x45FC + 0x45F4, rng.choice((0, 3, 10, 25, rng.randrange(12), rng.choice((0, NONE)))))
            program.write(OPTIONS + of * 0x45FC + 0x45EC, teams[of])
        if attacker:                                                       # with bullets, whose hits a sight marks
            self.sights = here
            presenters = put(words(self.client)) - events.CLIENT
            for one in here.values():
                program.write(one + events.PRESENTERS, presenters)
                mark = put(struct.pack("<BxxxIf", rng.choice((NONE & 0xFF, place)), 7, rng.random()))
                program.op(calls.COPY, ecx=3, esi=mark, edi=one + events.MARK)
        program.op(calls.COPY, ecx=PLACE_COUNT * 12, esi=put(b"".join(words(*of).ljust(0x30, b"\0") for of in roster)), edi=PLACES)
        self.nodes = put(b"", events.EVENT_SIZE * ROOM_FOR)
        links = [self.nodes + events.EVENT_SIZE * n for n in range(1, ROOM_FOR)] + [0]
        program.fill(self.nodes, b"".join(words(link).ljust(events.EVENT_SIZE, b"\xAB") for link in links))
        pool = put(thing(0x30, {0x20: struct.pack("<3I", self.nodes, 0, ROOM_FOR)}))
        program.op(calls.COPY, ecx=5, esi=put(thing(0x14, {0x10: pool})), edi=WORLD + events.EVENTS)

    def dump(self):
        program = self.program
        program.keep("events", "the world's events", self.nodes, events.EVENT_SIZE * ROOM_FOR)
        program.dump("statistics", "the match's statistics", PLACE_COUNT * statistics.RECORD, esi=STATISTICS + statistics.SHARED)
        for player in self.sights.values():
            program.dump("mark", "the mark on a sight", 0xC, esi=player + events.MARK)


class Attacker:
    """Who hits, and with what."""

    def __init__(self, rng, program, target):
        self.rng, self.program, self.target = rng, program, target
        self.place = rng.randrange(PLACE_COUNT)
        self.them = program.put(words(0, self.place))
        self.entry = program.put(thing(0x230, {0: 77, 0x228: bytes((rng.choice((CATEGORY, 9)),))}))
        ammo = program.put(thing(0x60, {0xC: rng.uniform(0, 2), 0x10: rng.uniform(0, 9), 0x50: rng.choice((0, 9))}))
        self.gun = program.put(thing(0x52C, {0x10: GUN, 0x10 + ICON: 48, 0x10 + ENTRY: self.entry, 0x524: rng.uniform(0, 1),
                                             0x528: rng.uniform(0, 3)})) + 0x10
        self.bullets = [self.thing(BULLET, number, 0x90, {0xC: self.gun, 0x40: ammo, 0x84: changes, 0x88: rng.randrange(min(changes, 1) + 1)})
                        for number, changes in zip(rng.sample((1, 2, 3, 103, 160, NONE), 2), rng.choices((0, 0, 2), k=2))]
        self.grenade = self.thing(GRENADE, rng.choice((5, NONE)), 0x10)
        blast = words(0, *(0,) * 13, rng.uniform(0, 30), rng.uniform(0, 1))
        program.write(target.player + HOLDER, HOLDS)                        # they were the target's own
        whose = program.put(words(target.player + HOLDER).rjust(0x178, b"\0"))
        self.grenades = program.put((words(GRENADES).ljust(0x250, b"\0") + words(whose)).ljust(0x278, b"\0") + blast)
        self.traps = program.put(words(TRAPS).ljust(0x270, b"\0"))
        for item in (self.grenades, self.traps):
            program.fill(item + ENTRY, words(self.entry))

    def thing(self, table, number, size, more={}):
        at = self.program.put(words(table, number).ljust(size, b"\0"))
        for where, value in more.items():
            self.program.fill(at + where, words(value))
        return at

    def hits(self, now):
        rng, program, target = self.rng, self.program, self.target
        by, of = rng.choice(((self.bullets[0], self.gun),) * 4 + ((self.bullets[1], self.gun), (self.bullets[1], 0),
                            (self.grenade, self.grenades), (self.grenade, self.grenades), (self.grenade, self.traps),
                            (self.grenade, self.gun), (self.grenade, 0), (0, 0), (0, 0), (0, self.gun)))
        kind = rng.choice(target.kinds)
        if kind == BLUNT and self.place != target.place:
            by, of, whose = 0, 0, 0                                        # a fall: another's blow kills (patch 108)
        else:
            whose = self.them if by or rng.random() < 0.5 else 0
        damage = rng.choice((0.0, 5.0, 25.0, 400.0, rng.uniform(-5, 60), rng.uniform(0, 60)))
        piercing = rng.choice((0.0, 0.0, 1.0, rng.random()))
        bone = whose and rng.random() < 0.6
        program.write(ON_A_BONE, int(bool(bone)))
        n = rng.randrange(len(target.parts))
        receiver = target.player + HIT_RECEIVER
        if bone:
            where = program.put(words(*(rng.uniform(-9, 9) for _ in range(3))))
            program.call(BONE, now, whose, n, kind, damage, piercing, by, where, rng.randrange(99), of, ecx=receiver)
        else:
            program.call(PART, now, whose, target.bones + n * 0x6C, kind, damage, piercing, by, of, ecx=receiver)


def some_parts(rng):
    """The parts that a death asks for, and maybe others, in any order."""
    parts = ["infection", "pain", "body", "head", *rng.sample(("body2", "bod", "left_hand", "left_leg"), rng.choice((0, 0, 1)))]
    return rng.sample(parts, len(parts))


def of_a_hit(rng):
    return hits(rng)[0]


def hits(rng, parts=some_parts, given=None):
    """A row of hits and whom they hit: a body of `parts`, whose kit has what is `given` beside what changes a hit."""
    program = Program("hits")
    # a hit's kind is one that each part knows
    kinds = rng.sample(KINDS, rng.choice((1, 2, 3)))
    names = parts(rng)
    target = Target(rng, program, names, kinds, given)
    attacker = Attacker(rng, program, target)
    match = Match(rng, program, target.player, target.place, attacker)
    for n, at in enumerate((target.player, target.emitter, match.client)):
        program.op(calls.COPY, ecx=1, esi=TABLES + 4 * n, edi=at)
    now = rng.randrange(10000, 1 << 23)
    settings = program.put(words(*SETTINGS))
    program.call(MAKE, target.kit, eax=target.player + STAMINA, ecx=settings)
    program.call(RESTS, eax=target.player + STAMINA, ecx=now)
    program.call(START, now, edi=target.model)
    if rng.random() < 0.3:                                                 # nothing hurts it yet, or less
        until = now + rng.choice((0, 100, 5000, -100, -900))
        program.write(target.model + TICKED + 4, until)
        program.write(target.model + TICKED + 8, rng.choice((0, 1000, 3000, 0x90000000)))
    program.write(target.model + PROTECTOR + 4, rng.choice((0, 1, 1)))
    program.write(target.model + PROTECTOR + 8, max(now - rng.choice((0, 300, 5000)), 0))
    for part, name in zip(target.parts, names):
        target.is_guarded(part, name)
    target.is_watched()
    if rng.random() < 0.4:
        target.was_hit(rng.choice((range(100, 100 + MOST_HITS), range(100, 100 + MOST_HITS - 1), (1, 2, 3))))
    for _ in range(rng.choice((2, 4, 6))):
        if rng.random() < 0.2:
            now += rng.choice((50, 50, 1000, rng.randrange(9000)))
            program.call(TICK, target.model, 50, esi=now)
        if rng.random() < 0.2:
            target.ails(rng.choice(target.parts), now)
        attacker.hits(now + rng.choice((0, 0, 0, rng.randrange(50))))
    program.dump("log", "all that is told", LOG_SIZE, esi=LOG)
    program.dump("body", "the player, their kit, their body, its parts and what hit them", target.end - target.start, esi=target.start)
    match.dump()
    for zone in target.zones:
        zone.is_kept(program)
    return program, target


CHECK = Check(
    kinds=((of_a_hit, 1),),
    # and when they killed themselves last, which nobody reads
    own={"body": [events.KILLED_AT, *(at + events.SIMULATED - PLAYER for at in body.ROOMS)]},
    ported=((0x2D9A60, 0x2D9AD4), (0x2D9AE0, 0x2D9B8B), (0x2D9B90, 0x2D9F26), (0x2D9F26, 0x2D9F32), (0x2E5080, 0x2E514B),
            (0x2E5150, 0x2E5290), (0x2E5550, 0x2E55A7), (0x3296C0, 0x329707), (0x329A20, 0x329A67), (0x329FF0, 0x32A41A), (0x32A740, 0x32A797),
            (0x32AB90, 0x32AC8F), (0x32B650, 0x32B6C5), (0x32B830, 0x32B88C), (0x32B890, 0x32B912), (0x32B9A0, 0x32B9E9),
            (0x32B9F0, 0x32BA5B), (0x332810, 0x332882), (0x332890, 0x3328EF), (0x3328F0, 0x332939), (0x332940, 0x332A29),
            (0x332A30, 0x332B68), (0x332B70, 0x332CAE), (0x332CB0, 0x332D61), (0x33FA80, 0x33FB92)),
    entry=BONE,
    told=1.0,
    untold=frozenset((
        0x2E5589, 0x332CEF,                                          # a time of more than 2^31 ms
        0x2E51EA, 0x2E5231, 0x2E5238,                                # an assertion: a listener without a function
        0x32B660, 0x32B6A4, 0x32B6AB,                                # and one hit more than a part has room for: it forgets one first
        0x2D9BFA, 0x2D9C1B, 0x2D9C3B,                                # the most that a part lost: the statistics, who alone are told, do
        0x2D9E43, 0x2D9E6D, 0x2D9E73, 0x2D9E7E, 0x2D9E8B,            # nothing with it
    )),
    setup=SETUP,
    extra=body.extra(HEARD, LOG_SIZE, MORE),
    patched=(statistics.goes(events.KNOWS_KILLS[0], FLAGS_OF, events.KNOWS_KILLS[1]),),
    room=MORE_ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 491, "what a hit does to a player is the original's")
