#!/usr/bin/env python3
"""Patches 521 and 519 (what a match is told of a hit on a player, of their pain's end, of a death and of a shot, in Rust), by the
original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_player_events_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match with statistics somewhere in it (check_match_statistics_026g.py) and three players in it with bodies, guns
and what they hold, who hit and kill each other and themselves: by bullets that went straight, through something or glanced
off, by blows, by grenades and by nobody; who left the match before what they threw; and who shoot, in the zones of anomalies
too. Compared are the statistics, the world's events, the mark on each one's sight, the anomalies, and what the hud hears.

What the original has not is told to it here: which way a bullet came, and that pain alone killed, in a kill's flags (patch 67,
check_kill_feed_026g.py), and whose life a kill ended (patch 281)."""
import struct

import calls_026g as calls
import check_match_statistics_026g as statistics
from calls_026g import Check
from check_carried_026g import thing
from check_match_statistics_026g import CORE, OPTIONS, PLACES, ROSTER

HIT, KILLED, FIRED, LIMB, RELIEF = 0x1F3C70, 0x2DA170, 0x2D7800, 0x2D7610, 0x2DBCA0
#: the console setting hit_mark_damage_amount_koef, in the exe's data: 1.0 there, and whatever the game's settings say
HIT_MARK_WEIGHT = 0xA799A0
#: the people, each a client's player: what of them the simulation has, and what the client has
PEOPLE, PERSON = CORE + statistics.MINE, 0x10000
PEOPLE_COUNT = 3
SIMULATED, OF_THE_CLIENT, CLIENT_SIZE = 0x760, 0xF470, 0xE0
#: a player: how many keep them, their faces, their place, what they hold, their body and zones, their life, where they are, who
#: hears them, their profile and when they killed somebody last (their stamina's m_last_boost_time_in_ms, +6C0h+7Ch)
KEPT, HOLDER, INVENTORY, SHOOTS, PLACE, IS_HIT, WORLD, HELD, BODY, ZONES, SPAWNED, ALIVE, WHERE, HEARERS, PROFILE, KILLED_AT = \
    0xD0, 0x108, 0x10C, 0x110, 0x114, 0x118, 0x120, 0x128, 0x2E0, 0x2E4, 0x328, 0x33C, 0x40C, 0x4C8, 0x6B8, 0x73C
#: the tables of three of their faces
HOLDER_TABLE, SHOOTS_TABLE, IS_HIT_TABLE = 0xA10B04, 0xA10B18, 0xA10B24
#: the client's: who knows its network client, and the mark on their sight {whose, when, how much}
PRESENTERS, CLIENT, MARK = 0xF478, 0x53AC, 0xF534
#: a body: its parts, and until when nothing hurts it, which a shot of theirs ends here (patch 179)
POOLS, PROTECTED, BODY_SIZE, POOL_SIZE = 0x110, 0x320, 0x3C0, 0xB0
POOL_NAME, POOL_MOST, POOL_HAS = 0x80, 0x9C, 0xA0
#: an item: its slot, its entry of the dictionary, its icon; and a gun, with its item and the numbers of a blow with it
SLOT, ENTRY, ICON, ITEM_SIZE, GUN_ITEM, BLOW, GUN_SIZE = 0x254, 0x25C, 0x224, 0x270, 0x10, 0x53C, 0x5A0
OF_NO_SLOT, AMMO_ICON = 0x17, 0x50
#: the methods of an item in a gun, of a set of grenades and of one of no class
ITEM_TABLES = 0xA0422C, 0xA0B56C, 0xA1395C
#: a world's events: the list, its room and how many; an event, and which words of it the original leaves 0
EVENTS, LEAVES_OUT, EVENT_SIZE, ROOM_FOR = 0x12740, 0x18FE0, 0x2C, 12
#: a zone that hears, whose it is, and an anomaly as what hears of it
HEARS, HEARS_TABLE, GROUP, ANOMALY_HEARS, ANOMALY_HEARS_TABLE = 0x12C, 0xA16620, 0x1AC, 8, 0xA16A18
ANOMALY, FEELS, NUMBERS, STIRRED = 0x1BC, 0x14C, 0x160, 0x180

#: what stands behind the statistics' own functions: a network client's methods and those of what is held; whose life ends, for
#: the original's event
AT = calls.EXTRA + 0x700
CLIENT_TABLE, HELD_TABLE, CARRIED_TABLE = AT, AT + 0x60, AT + 0xE0
FLAGS_OF = AT + 0x180

#: what of a kill's event is ours is told to the original: it goes on there after it wrote what it was
FLAGS = f"""
; At 0x2DA3D1: eax a kill's event, bl what it says it was, esi who died, ebp the bullet. What the original writes there, and what
; patches 67 and 281 have it say too.
flags_of:
    mov [eax + 4], bl
    mov edx, [esi + {SPAWNED}]
    mov [eax + 8], edx
    push eax
    push ecx
    push edi
    xor edi, edi
    cmp bl, 3
    je .way
    test ebp, ebp
    jz .way
    cmp byte [esp + 12 + 0x14], 0       ; a blow
    jne .way
    cmp dword [ebp + 0x84], 0
    je .way
    mov edi, 1
    cmp byte [ebp + 0x88], 0
    je .way
    mov edi, 4
.way:
    mov edx, [esi + {BODY}]
    mov edx, [edx + {POOLS}]
    mov ch, 0                           ; 1: pain is left; 2: the body is, 4: the head is
.part:
    test edx, edx
    jz .parts
    mov eax, [edx + {POOL_NAME}]
    mov cl, 1
    cmp byte [eax], 'p'
    je .known
    mov cl, 2
    cmp dword [eax], 'body'
    je .whole
    mov cl, 4
    cmp byte [eax], 'h'
    jne .next
    jmp .known
.whole:
    cmp byte [eax + 4], 0
    jne .next
.known:
    cmp dword [edx + {POOL_HAS}], 0
    jle .next
    or ch, cl
.next:
    mov edx, [edx]
    jmp .part
.parts:
    cmp ch, 6
    jne .said
    or edi, 2
.said:
    mov edx, edi
    pop edi
    pop ecx
    pop eax
    mov [eax + 5], dl
    mov edx, [esi + {WORLD}]
    push dword 0x2DA3DA
    ret
"""
KNOWS_KILLS = 0x2DA3D1, "8858048b9620010000"

EXTRA = statistics.EXTRA + f"""
times {AT - calls.DATA} - ($ - $$) db 0
    times {0x4C // 4} dd nothing
    dd who_plays
times {HELD_TABLE - calls.DATA} - ($ - $$) db 0
    times {0x7C // 4} dd nothing
    dd its_number
times {CARRIED_TABLE - calls.DATA} - ($ - $$) db 0
    times {0x94 // 4} dd nothing
    dd itself
times {FLAGS_OF - calls.DATA} - ($ - $$) db 0
    jmp flags_of
who_plays:                              ; (where to, a place): the player there, whom one more keeps
    movzx eax, byte [esp + 8]
    imul eax, eax, 0x30
    add eax, {ROSTER}
    movzx ecx, byte [eax + 0xC]
    mov ecx, [eax + ecx * 4]
    test ecx, ecx
    jz .nobody
    inc dword [ecx + {KEPT}]
.nobody:
    mov eax, [esp + 4]
    mov [eax], ecx
    ret 8
its_number:
    mov eax, 77
    ret
itself:
    mov eax, ecx
    ret
{FLAGS}last:                                   ; a label within the program's start is of the last one here
"""

SETUP = f"""
    mov edi, {PEOPLE}
    xor eax, eax
    mov edx, {PEOPLE_COUNT}
.person:
    mov ecx, {SIMULATED // 4}
    rep stosd
    add edi, {OF_THE_CLIENT - SIMULATED}
    mov ecx, {CLIENT_SIZE // 4}
    rep stosd
    add edi, {PERSON - OF_THE_CLIENT - CLIENT_SIZE}
    dec edx
    jnz .person
"""


class Person:
    """A player of the match who hits, is hit and shoots."""

    def __init__(self, match, n, place):
        rng, program, put = match.rng, match.program, match.program.put
        self.match, self.place, self.kit, self.at = match, place, rng.randrange(3), PEOPLE + n * PERSON
        self.here = rng.random() < 0.9
        far = rng.choice((0.0, 1.0, 40.0))
        feet = [rng.uniform(-far, far) for _ in range(3)]
        self.guns = [match.gun(slot) for slot in (7, 10)]
        battery = put(thing(0x20, {0: CARRIED_TABLE}))
        self.inventory = put(thing(0x190, {0x10C + 4 * 7: struct.pack("<I", self.guns[0] + GUN_ITEM),
                                           0x10C + 4 * 10: struct.pack("<I", self.guns[1] + GUN_ITEM),
                                           0x174: self.at + HOLDER, 0x178: rng.choice((0, 0, battery))}))
        for gun in self.guns:
            program.fill(gun + GUN_ITEM + 0x250, struct.pack("<I", self.inventory))
        self.body, self.pools = self.a_body(rng, put)
        self.zones = [Zone(rng, put) for _ in range(rng.choice((0, 1, 1, 2)))]
        hears = put(struct.pack("<3I", *(zone.hears for zone in self.zones), *(0,) * (3 - len(self.zones))))
        held = put(thing(0x100, {0: HELD_TABLE}))
        self.simulated = put(thing(SIMULATED, {
            KEPT: 1000, HOLDER: HOLDER_TABLE, INVENTORY: self.inventory, SHOOTS: SHOOTS_TABLE, PLACE: bytes((place,
                                                                                                             self.kit)),
            IS_HIT: IS_HIT_TABLE, WORLD: CORE, HELD: rng.choice((held,
                                                                 *self.guns)), BODY: self.body, ZONES: bytes([rng.choice((0,
                                                                                                                          2))]),
            SPAWNED: rng.randrange(1 << 21), ALIVE: bytes([rng.random() < 0.8]),
            WHERE: struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *feet, 1),
            HEARERS: struct.pack("<3I", hears, hears + 4 * len(self.zones), hears + 12), PROFILE: OPTIONS + 0x45FC * place}))
        # who is held by a gun's own table says a number of theirs too
        self.client = put(thing(CLIENT_SIZE, {
            PRESENTERS: match.client - CLIENT,
            MARK: struct.pack("<BxxxIf", rng.choice((0xFF, *match.chosen)), rng.randrange(1 << 21),
                              rng.choice((0.0, 1.0, rng.random())))},
            OF_THE_CLIENT))

    def a_body(self, rng, put):
        """The parts that are asked for, among others, in any order."""
        first, pools = 0, {}
        for name in rng.sample(("pain", "body", "head", "left_leg", "infection"), 5):
            most = rng.choice((100.0, 50.0, rng.uniform(1, 300)))
            has = rng.choice((0.0, most, most * 1e-7, most * rng.random()))
            first = pools[name] = put(thing(POOL_SIZE, {0: first, POOL_NAME: self.match.name(name), POOL_MOST: most,
                                                        POOL_HAS: has}))
        return put(thing(BODY_SIZE, {POOLS: first, PROTECTED: rng.randrange(1 << 21)})), pools

    def comes(self):
        """They are in the match, or were."""
        program = self.match.program
        for at, size, of in ((self.at, SIMULATED, self.simulated), (self.at + OF_THE_CLIENT, CLIENT_SIZE, self.client)):
            program.op(calls.COPY, ecx=size // 4, esi=of, edi=at)
        entry = [0, 0, 0, self.kit]
        entry[self.kit] = self.at if self.here else 0
        program.op(calls.COPY, ecx=4, esi=program.put(struct.pack("<4I", *entry)), edi=ROSTER + 0x30 * self.place)

    def dump(self):
        program = self.match.program
        program.dump("player", "a player", SIMULATED, esi=self.at)
        program.dump("mark", "the mark on a sight", 0xC, esi=self.at + MARK)
        for name, pool in self.pools.items():
            program.keep("part", f"{name} of a body", pool, POOL_SIZE)
        program.keep("inventory", "an inventory", self.inventory, 0x190)
        for zone in self.zones:
            zone.is_kept(program)


class Zone:
    """A zone of an anomaly that hears whoever is in it."""

    def __init__(self, rng, put):
        self.anomaly = put(thing(ANOMALY, {
            ANOMALY_HEARS: ANOMALY_HEARS_TABLE, FEELS: bytes([rng.random() < 0.8]), 0x150: rng.choice((0.0, 10.0,
                                                                                                       -1e-7)), 0x154: 100.0,
            NUMBERS: struct.pack("<7I", *(rng.choice((0, 10, 200, 0xFFFFFFF0)) for _ in range(7)))}))
        state = put(thing(0x30, {0x28: self.anomaly}))
        group = put(thing(0x28, {0x20: state}))
        self.hears = put(thing(GROUP + 8, {HEARS: HEARS_TABLE, GROUP: group})) + HEARS

    def is_kept(self, program):
        program.keep("anomaly", "an anomaly", self.anomaly, ANOMALY)


class Match(statistics.Match):
    """With three whom the case is about, and room for the world's events."""

    def is_played(self):
        rng, program, put = self.rng, self.program, self.program.put
        self.names, self.entries = {}, []
        self.client = put(struct.pack("<I", put(struct.pack("<I", CLIENT_TABLE))))
        self.chosen = rng.sample(range(self.places), PEOPLE_COUNT)
        self.lay()
        self.people = [Person(self, n, place) for n, place in enumerate(self.chosen)]
        self.here = [person for person in self.people if person.here]
        for person in self.people:
            person.comes()
        nodes = put(b"", EVENT_SIZE * ROOM_FOR)
        links = [nodes + EVENT_SIZE * n for n in range(1, ROOM_FOR)] + [0]
        program.fill(nodes, b"".join(struct.pack("<I", link).ljust(EVENT_SIZE, b"\xAB") for link in links))
        self.pool = put(thing(0x30, {0x20: struct.pack("<3I", nodes, 0, ROOM_FOR)}))
        self.nodes = nodes
        self.list = put(thing(0x14, {0x10: self.pool}))
        program.op(calls.COPY, ecx=5, esi=self.list, edi=CORE + EVENTS)
        program.write(CORE + LEAVES_OUT, 0xAB00 | (rng.random() < 0.1))
        self.shots, self.thrown = [self.bullet() for _ in range(2)], [self.item() for _ in range(2)]

    def name(self, name):
        if name not in self.names:
            self.names[name] = self.program.put(name.encode() + b"\0")
        return self.names[name]

    def entry(self):
        """What an item is, as one of three there are."""
        if len(self.entries) == 3:
            return self.rng.choice(self.entries)
        self.entries.append(self.program.put(thing(0x230, {0: struct.pack("<H", self.rng.randrange(1, 500)),
                                              0x228: bytes([self.rng.choice((self.category, self.rng.randrange(30)))])})))
        return self.entries[-1]

    def gun(self, slot):
        rng = self.rng
        at = self.program.put(thing(GUN_SIZE, {
            0: HELD_TABLE, GUN_ITEM: ITEM_TABLES[0], GUN_ITEM + SLOT: rng.choice((slot, slot,
                                                                                  OF_NO_SLOT)), GUN_ITEM + ENTRY: self.entry(),
            GUN_ITEM + ICON: bytes([rng.randrange(256)]), BLOW + AMMO_ICON: bytes([rng.choice((0, 48))])}))
        return at

    def item(self):
        """What kills without a bullet: grenades, a trap."""
        rng = self.rng
        return self.program.put(thing(ITEM_SIZE, {0: rng.choice(ITEM_TABLES), SLOT: rng.choice((13, OF_NO_SLOT)),
                                                  ENTRY: self.entry(),
                                                  ICON: bytes([rng.randrange(256)])}))

    def bullet(self):
        """Of one of the guns, or a blow with it."""
        rng, put = self.rng, self.program.put
        gun = rng.choice(rng.choice(self.people).guns)
        ammo = gun + BLOW if rng.random() < 0.3 else put(thing(0x60, {AMMO_ICON: bytes([rng.choice((0, 9, 31))])}))
        changes = rng.choice((0, 0, 1, 2))
        return put(thing(0x90, {4: rng.randrange(1 << 16), 0xC: gun + GUN_ITEM, 0x40: ammo, 0x58: rng.randrange(1 << 16),
                                0x5C: rng.randrange(1 << 21), 0x84: changes, 0x88: bytes([rng.randrange(changes + 1)])}))

    def by_whom(self, victim, bullet):
        """Whoever did it: with a bullet somebody who is still there."""
        rng = self.rng
        others = self.here if bullet else self.people
        if not bullet and rng.random() < 0.3:
            return 0xEE00 | 0xFF
        return 0xEE00 | rng.choice((*others, *others, victim)).place

    # what a hit, a death and a shot tell

    def is_hit(self):
        rng = self.rng
        self.now += rng.choice((0, 50, 50, 1950, 2050))
        # how much a hit's pain counts on the shooter's sight is a setting the game reads at each hit: any value
        self.program.write(HIT_MARK_WEIGHT, struct.unpack("<I", struct.pack("<f", rng.choice((1.0, 1.0, 0.5, 2.0, 0.0, -1.0))))[0])
        victim, bullet = rng.choice(self.here), rng.choice((0, *self.shots, *self.shots))
        self.program.call(HIT, self.now, self.by_whom(victim, bullet), 0xEE00 | victim.place, rng.uniform(0, 60),
                          rng.choice((0.0, 1e-6, 1e-7, -1.0, -1e-7, rng.uniform(0, 60),
                                      rng.uniform(0, 60))), bullet, self.yes(), ecx=victim.at)

    def dies(self):
        rng = self.rng
        self.now += rng.choice((0, 50, 1950, 2000, 2050))
        victim, bullet = rng.choice(self.here), rng.choice((0, 0, *self.shots, *self.shots))
        # a bullet comes with its gun
        source = struct.unpack_from("<I", self.program.things,
                                    bullet + 0xC - calls.FRAME - calls.THINGS)[0] if bullet else rng.choice(
            (0, *self.thrown))
        bone = self.name(rng.choice(("brain", "face", "brai", "faces", "chest", "")))
        self.program.call(KILLED, self.now, self.by_whom(victim, bullet), bone, source, bullet, esi=victim.at)

    def shoots(self):
        shooter = self.rng.choice(self.here)
        self.program.call(FIRED, self.rng.choice((1, 8, 0xFFFF, 0xAB0001)), ecx=shooter.at + SHOOTS)

    def is_lame(self):
        """A limb of theirs is broken, or whole again."""
        self.program.call(LIMB, 0, self.rng.choice((3, 4)), self.rng.randrange(3), self.now,
                          ecx=self.rng.choice(self.here).at)

    def bears_no_pain(self):
        self.program.call(RELIEF, ecx=self.rng.choice(self.here).at)

    TELLS = ((is_hit, 5), (dies, 4), (shoots, 2), (bears_no_pain, 1), (is_lame, 0.3))

    def ends(self):
        program = super().ends()
        for person in self.people:
            person.dump()
        program.keep("events", "the world's events", self.nodes, EVENT_SIZE * ROOM_FOR)
        program.keep("room", "their room", self.pool, 0x30)
        program.dump("list", "their list", 0x14, esi=CORE + EVENTS)
        return program


def of_a_match(rng):
    while True:
        match = Match(rng, "a match's hits, deaths and shots")
        if match.places >= PEOPLE_COUNT:
            break
    match.is_played()
    if match.here:
        match.goes_on(rng.choice((1, 1, 4, 10)))
    return match.ends()


CHECK = Check(
    kinds=((of_a_match, 1),),
    # every word of a player is compared: when they killed somebody last is their stamina's, which its tick reads (0x329827)
    own={},
    ported=((0x1F3C70, 0x1F3D82), (0x2D7610, 0x2D7647), (0x2DBCA0, 0x2DBCC2), (0x2D7800, 0x2D78AE), (0x2D9F40, 0x2DA170),
            (0x2DA170, 0x2DA477)),
    entry=HIT,
    told=1.0,
    untold=frozenset((0x2D7621,           # the statistics do nothing with a limb
                      0x2D7822,           # no player is at the address 0
                      0x2D9FAE)),         # the number of what is held, which the statistics do not ask for
    setup=SETUP,
    extra=EXTRA,
    room=statistics.MINE + PEOPLE_COUNT * PERSON,
    both=statistics.CHECK.both,
    # a kill's flags and whose life it ended are ours (patches 67 and 281)
    patched=(statistics.goes(KNOWS_KILLS[0], FLAGS_OF, KNOWS_KILLS[1]),),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 521, "what the built exe's matches are told of hits, deaths and shots is the original's")
