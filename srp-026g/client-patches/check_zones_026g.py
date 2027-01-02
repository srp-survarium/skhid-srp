#!/usr/bin/env python3
"""Patches 510, 511 and 512 (sensors, zones and anomalies, in Rust over crates/game-core) of the original exe and of the
built one, on this machine's CPU (calls_026g.py):

    python check_zones_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a few players who walk in and out of an anomaly's zones, of a zone that no anomaly has or of a base's, by a
physics world that each exe makes and asks itself (live_physics_026g.py). They are hurt, die or are gone from the match on
the way; the anomaly goes through its states, grows artefacts, and is saved and loaded again. Compared are all of it as it
is then, who is in what, who hears whom, what was saved, and all that was told on the way: the hits, the effects, and
what the artefacts did.

A player who is out of memory while an anomaly's zone still has them ends the original's game (0x319A10 looks for them by
an address that it reads from 0): here only a base forgets such ones.

Three things the original of this check does as ours. A base gives a player whose protection has ended by a shot none back
(patch 179). It puts what a sensor finds in order by where each is in memory, and keeps who is in a zone as they came,
ours both by their places in the match: here it sorts what it finds by their places (players are made in any order, so
that their places in memory say nothing of those), and who is in a zone too, before it tells the zone who is there. And a zone that rests after it hurt somebody is turned
off by it for each whom it hurt in a step: the second time that moves the memory behind the list of who hears its shape by
-4 bytes, and the game is over. Here, as in ours, it is off since the first."""
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import Check, Program
from check_artefact_base_026g import AWAY, GROWN
from check_body_026g import LOG, empty_log, logs
from check_carried_026g import HOLDER_TABLE, thing
from check_gun_026g import stands_in
from check_object_queries_026g import transform
from check_grenades_026g import BODY_TABLE, INSTIGATOR, OBJECT, OBJECT_TABLE

ENTER, LEAVE, TICK, REGISTER = 0x31B4B0, 0x31B530, 0x31B5B0, 0x31B8E0
SAVE, LOAD, RESOLVE = 0x31AF20, 0x31B0A0, 0x31C080
INSERT, REMOVE, TICK_ZONE, TURN_OFF, TICK_BASE, RESOLVE_BASE = 0x3080B0, 0x308170, 0x319A70, 0x319D30, 0x31AC60, 0x308220
SAVE_ZONE, LOAD_ZONE, RESOLVE_ZONE, EFFECT_TIME = 0x3193F0, 0x319470, 0x319E30, 0x31A520
#: the original's: it tells whose a sensor is who is in it
TELLS_WHO = 0x307E80
#: where it puts what a sensor found in order, by where each is in memory (call 0x308740)
FOUND_SORT = 0x307F48
#: and there it turns a zone off that hurt somebody (push 0 / push edx / call eax)
RESTS = 0x31C028
#: where a base protects who is in it
PROTECT = 0x31AD0F
ZONE_TABLES = {0: 0xA165A0, 0x108: 0xA165CC, 0x12C: 0xA16620, 0x130: 0xA16628}
ANOMALY_TABLE, BASE_TABLE, GEOMETRY_TABLES, CONTAINER_SAVED = 0xA169CC, 0xA1668C, (0xA13428, 0xA13454), 0xA16C64
#: a zone, and its lists, its curves, its effects and their clocks
ZONE, SENSOR, INSIDE, SAVED, HEARD, BY_PLACE, BY_SPEED = 0x408, 0x108, 0x110, 0x130, 0x158, 0x168, 0x188
GROUP, HURTS, LAST_HIT, SHOWN, CLOCKS, CLOCK_TABLE = 0x1AC, 0x1B0, 0x1CC, 0x1D8, 0x2C8, 0xA16640
#: a player: the zones that count them, their speed, their life, the effects they play, where they are and who hears them
PLAYER, PLACE, COUNTED, SPEED, ALIVE, WHERE, HEARERS, PROFILE = 0xD0, 0x114, 0x2E4, 0x334, 0x33C, 0x40C, 0x4C8, 0x6B8
#: their body, what of it says until when nothing hurts them, and their profile's team
PLAYER_END, HOLDER, BODY, PROTECTED, TEAM = 0x6C0, 0x108, 0x2E0, 0x320, 0x45EC
#: the first of the effects they play now
PLAYS_NOW = 0x358 + 0x2C
#: how many hits one stands: ours, in a word of theirs that nobody reads here
STANDS = 0x11C
#: an anomaly, and what of it a world saves
ANOMALY, OF_A_WORLD, GROWS, SPAWNS, FEELS, ENERGY, STATES = 0x1BC, 0x118, 0x124, 0x138, 0x14C, 0x150, 0x180
#: an artefact, and an artefacts' container with when it may have the next one
ARTEFACT, CONTAINER, HOLDS, NEXT = 0x2B0, 0x70, 0x4C, 0x60
#: a world: its players and artefacts, its time and who of its places plays
WORLD, WORLD_SIZE, PLAYERS, ARTEFACTS, TIME, PLAYS = 0x18450, 0xB90, 0x18458, 0x18940, 0x18FC0, 0x18FD8
PLACES, NEVER = 20, 0xFFFFFFFF
TOLD_SIZE = 0x1800
#: a match ends before a case has no room for more, with what is asked at its end
MOST_OPS = 195
#: by their groups who is in the zones, and who is no matter to them
ZONES, WALKS, PASSES = (0x100, 0x818), (0x808, 0x100), (0x4, 0xFFFF)

AT = live.MORE
SORTED, FORGETS, SAYS, RESTS_ONCE, PROTECTS, FOUND_BY_PLACE = (AT + 0x10 * n for n in range(6))
FACTORY, ARTEFACT_TABLE, COUNTS = AT + 0x60, AT + 0x90, AT + 0x130
STANDS_IN = {0x2D9AE0: "hits", 0x2DE090: "plays", 0x2DE350: "stops", 0x111860: "no", 0x101330: "takes", 0x1015E0: "gives",
             0x421E7E: "take", 0x420F17: "nothing", 0x405FE0: "takes_of", 0x405F60: "nothing"}


def table(at, slots):
    return (f"times {at - AT:#x} - ($ - own) db 0\n"
            f"    dd {', '.join(str(slots.get(slot, 'nothing')) for slot in range(0, max(slots) + 4, 4))}\n")


def told(slot, takes):
    """A function of an artefact that is told something."""
    return (f"told_{slot:x}h: log {slot}, [ecx + 280h]\n" + "".join(f"    log [esp + {4 + n}]\n" for n in range(0, takes, 4))
            + f"    ret {takes}\n")


#: of an artefact: it is saved, loaded, comes into the world and is ticked; and what every kind hears of itself
TOLD = {0x68: 8, 0x6C: 12, 0x70: 4, 0x74: 8, 0x78: 8, 0x7C: 0, 0x80: 4, 0x84: 0, 0x88: 0, 0x8C: 0}
EXTRA = live.extra(f"""
own:
    jmp sorted
align 16
    jmp forgets
align 16
    jmp says
align 16
    jmp rests_once
align 16
    jmp protects
align 16
    jmp by_place
align 16
{table(FACTORY, {0x1C: "destroys", 0x20: "emits", 0x28: "sets"})}
{table(ARTEFACT_TABLE, {slot: f"told_{slot:x}h" for slot in TOLD})}
{table(COUNTS, {0x18: "frees"})}
{logs(TOLD_SIZE)}
place_of:                               ; the place of whose the holder eax is: -1 of one that is gone
    mov eax, [eax]
    test eax, eax
    jz .gone
    mov eax, [eax + 8]
    movzx eax, byte [eax + {PLACE - OBJECT}]
    ret
.gone:
    or eax, -1
    ret
in_order:                               ; the holders from ecx to edx: by the places of whose they are, else as they were
    push ebx
    push esi
    push edi
    mov edi, ecx
    mov esi, edx
.again:
    mov ecx, edi
    xor ebx, ebx
.next:
    lea edx, [ecx + 4]
    cmp edx, esi
    jae .through
    mov eax, [ecx]
    call place_of
    push eax
    mov eax, [ecx + 4]
    call place_of
    pop edx
    cmp edx, eax
    jle .right
    mov eax, [ecx]
    mov edx, [ecx + 4]
    mov [ecx], edx
    mov [ecx + 4], eax
    inc ebx
.right:
    add ecx, 4
    jmp .next
.through:
    test ebx, ebx
    jnz .again
    pop edi
    pop esi
    pop ebx
    ret
sorted:                                 ; the sensor esi: who is in it by their places, before whose it is is told
    push eax
    push ecx
    push edx
    mov ecx, [esi + 8]
    mov edx, [esi + 0xC]
    call in_order
    pop edx
    pop ecx
    pop eax
    push ebp
    mov ebp, esp
    mov eax, [esi + 8]
    jmp {TELLS_WHO + 6}
by_place:                               ; what a sensor found, from edi to esi: the original has it by where it is in memory
    pushad
    mov ecx, edi
    mov edx, esi
    call in_order
    popad
    ret
forgets:                                ; the player eax is as a loaded world has them: no hearers, new effects
    mov ecx, [eax + {HEARERS}]
    mov [eax + {HEARERS + 4}], ecx
    mov byte [eax + {COUNTED}], 0
    mov edx, [eax + {PLAYS_NOW}]
.one:
    test edx, edx
    jz .all
    mov ecx, 0x30
    call bump
    push esi
    push edi
    mov esi, [edx]
    mov ecx, [esi + 4]
    mov dword [ecx], 0
    mov edi, eax
    mov ecx, 8
    rep movsd
    lea ecx, [eax + 0x20]
    mov [eax + 4], ecx
    lea edi, [eax + 4]
    mov [ecx], edi
    mov dword [ecx + 4], 1
    mov dword [eax + 0x1C], 1
    mov [edx], eax
    pop edi
    pop esi
    mov edx, [edx + 0x4C]
    jmp .one
.all: ret
says:                                   ; what is in the list ecx
    log 1
    mov edx, [ecx]
.one:
    cmp edx, [ecx + 4]
    je .all
    log [edx]
    add edx, 4
    jmp .one
.all: ret
rests_once:                             ; the anomaly ecx, its zone edx, what turns it off eax
    cmp byte [edx + 0x124], 0
    je .off
    push 0
    push edx
    call eax
.off: ret
protects:                               ; until edx, after ecx less and less: a body eax
    cmp dword [eax + 0x32C], -1
    je .ended
    mov [eax + 0x330], ecx
    mov [eax + 0x32C], edx
.ended:
    jmp 0x31AD1B
frees: log 2, [esp + 4]
    ret 16
hits:                                   ; (when, by whom, what part, a kind, how much, how deep, 0, with what)
    log 3, ecx, [esp + 4], [esp + 8], [esp + 16], [esp + 20], [esp + 24], [esp + 28], [esp + 32]
    mov edx, [esp + 12]
    mov edx, [edx + 0x4C]
    log [edx]
    dec dword [ecx + {STANDS - OBJECT}]
    jnz .stands
    mov byte [ecx + {ALIVE - OBJECT}], 0
.stands: ret 0x20
emits:                                  ; (where to, from when, how long)
    log 4, [esp + 8], [esp + 12]
    push ecx
    mov ecx, 0x30
    call bump
    pop ecx
    mov dword [eax], 0
    lea edx, [eax + 0x20]
    mov [eax + 4], edx
    mov [eax + 0xC], ecx
    mov dword [eax + 0x1C], 1
    lea ecx, [eax + 4]
    mov [edx], ecx
    mov dword [edx + 4], 1
    mov ecx, [esp + 4]
    mov [ecx], eax
    mov eax, ecx
    ret 12
sets: log 5, [esp + 4]
    ret 4
destroys: log 6
    mov edx, [esp + 4]
    mov edx, [edx + 4]
    mov dword [edx], 0
    ret 4
plays:                                  ; on edi (an effect, when, 1, 2, whose clock)
    log 7, edi, [esp + 8], [esp + 12], [esp + 16], [esp + 20]
    mov ecx, 0x50
    call bump
    mov edx, [esp + 4]
    mov edx, [edx]
    inc dword [edx + 0x1C]
    mov [eax], edx
    mov ecx, [edi + 0x2C]
    mov [eax + 0x4C], ecx
    mov [edi + 0x2C], eax
    ret 20
stops:                                  ; on eax, the effect ecx: nothing refers to it then
    log 8, eax
    lea edx, [eax + 0x2C - 0x4C]
.find:
    mov eax, [edx + 0x4C]
    test eax, eax
    jz .none
    cmp [eax], ecx
    je .found
    mov edx, eax
    jmp .find
.found:
    mov eax, [eax + 0x4C]
    mov [edx + 0x4C], eax
    mov eax, [ecx + 4]
    mov dword [eax], 0
.none: ret
no: xor eax, eax
    ret
takes:                                  ; (bytes), of the heap eax
    mov ecx, [esp + 4]
    jmp bump
takes_of:                               ; (how many bytes)
    mov ecx, [esp + 4]
    mov ecx, [ecx]
    jmp bump
gives: ret
{"".join(told(*one) for one in TOLD.items())}
align 4
counts: dd {COUNTS}
heaps: times 16 dd 0
""")
SETUP = live.SETUP + empty_log(TOLD_SIZE) + """
    mov dword [0x1F1D9C4], heaps
    mov dword [0x1F1D60C], 1
""" + "".join(stands_in(at, by) for at, by in STANDS_IN.items())


def goes_to(at, to, by=b"\xE9"):
    return by + struct.pack("<i", to - at - 5)


class Match:
    """Forms and those who walk among them, in a world that knows the time and who plays."""

    def __init__(self, rng, what, forgets=False):
        self.rng, self.program, self.forgets, self.zones, self.people = rng, Program(what), forgets, [], []
        put = self.program.put
        self.counts = put(struct.pack("<I", COUNTS))
        self.now = 50 * rng.randrange(1, rng.choice((20, 1 << 20)))
        factory = put(struct.pack("<I", FACTORY))
        self.resources = [put(thing(0x120, {0x108: factory, 0x10C: rng.getrandbits(32), 0x110: rng.getrandbits(32),
                                            0x114: rng.uniform(0.1, 3), 0x118: NEVER})) for _ in range(2)]
        self.places = put(bytes(0x30 * PLACES))
        self.artefacts = put(b"", 0x20)
        self.world = put(thing(WORLD_SIZE, {
            PLAYERS: struct.pack("<2I", self.places, self.places + 0x30 * PLACES),
            ARTEFACTS: struct.pack("<3I", *(self.artefacts + n for n in (0, 0, 0x20))), TIME: self.now}, WORLD)) - WORLD
        self.kept = []

    def area(self, room, groups, form=None, place=None):
        """What a sensor or what can be used has: a form at a place, which nobody listens to yet."""
        rng, put = self.rng, self.program.put
        form = form or live.Form(rng, self.program)
        place = place or live.a_place(rng, around=6.0)
        object_ = live.a_ghost(self.program, form.at, place, 0)
        shape = put(thing(0x40, {0xD0: 1000, 0x108: form.at}, 0xD0)) - 0xD0
        ghost, listeners = put(thing(0x1C, {0x10: shape, 0x18: object_})), put(b"", 4 * room)
        at = put(thing(0x24, {
            0: struct.pack("<2I", *GEOMETRY_TABLES), 0xC: struct.pack("<3I", listeners, listeners, listeners + 4 * room),
            0x18: ghost, 0x20: struct.pack("<2H", *groups)}))
        self.kept += [("geometry", "the shape of a sensor", at, 0x24), ("ghost", "a shape's ghost", ghost, 0x1C)]
        return at, (form, place)

    def curve(self, most):
        """Points of a curve from 0 to `most`: the numbers a config gives."""
        rng = self.rng
        points = sorted(rng.uniform(0, most) for _ in range(rng.choice((0, 1, 2, 2, 3, 4))))
        if rng.random() < 0.5 and len(points) > 1:
            points[0], points[-1] = 0.0, most
        keys = b"".join(struct.pack("<5fI", 0.0, rng.choice((0.0, 1.0, rng.uniform(-0.2, 1.4))), rng.uniform(-3, 3),
                                    rng.uniform(-3, 3), x, rng.random() < 0.3) for x in points)
        at = self.program.put(keys) if keys else 0
        return struct.pack("<2f6I", rng.uniform(0, 1), rng.uniform(0, 1), 0, 0, at, 0, len(points), 0)

    def enters(self, how_many, group=WALKS):
        # in any order: where somebody is in memory says nothing of their place
        for place in self.rng.sample(range(PLACES), how_many):
            who = Somebody(self, place, group if self.rng.random() < 0.95 else PASSES)
            self.program.fill(self.places + 0x30 * place, struct.pack("<I", who.at))
            self.people.append(who)
        self.program.fill(self.world + PLAYS, struct.pack("<I", sum(1 << who.place for who in self.people)))

    def forms(self):
        return [each for zone in self.zones for each in zone.forms]

    def passes(self):
        rng = self.rng
        passed = rng.choice((50, 50, 50, 50, 50, 100, 20))
        self.now = self.now + passed & 0xFFFFFFFF
        self.program.write(self.world + TIME, self.now)
        for who in self.people:
            who.lives()
        return passed, self.now, self.now % 50 == 0

    def saves(self, call, load, resolve, at):
        """It is saved, and what loads it later."""
        rng, program = self.rng, self.program
        shown = rng.random() < 0.7

        def packet(size):
            to = program.put(b"", size)
            end = program.put(struct.pack("<4I", 0, to, size, 0))
            return to, end, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, end))

        (saved, end, writer), (effects, effects_end, effects_writer) = packet(0x100), packet(0x400)
        program.call(call, writer, effects_writer if shown else 0, ecx=at)
        self.kept += [("saved", what, *of) for of, what in (
            ((saved, 0x100), "what was saved"), ((end, 0x10), "how much was saved"),
            ((effects, 0x400), "the effects that were saved"), ((effects_end, 0x10), "how much of effects was saved"))]
        now = self.now

        def loads():
            reader = program.put(struct.pack("<3I", saved, saved, 0x100))
            effects_reader = program.put(struct.pack("<3I", effects, effects, 0x400))
            self.kept += [("saved", "how much was loaded", of, 0xC) for of in (reader, effects_reader)]
            for who in self.people:
                program.call(FORGETS, eax=who.at)
            program.call(load, reader, effects_reader if shown else 0, self.world, ecx=at)
            self.now = now
            program.write(self.world + TIME, now)
            program.call(resolve, self.world, ecx=at)
        return loads

    def dump(self):
        program = self.program
        for zone in self.zones:
            zone.dump()
        for who in self.people:
            who.dump()
        for kind, what, at, size in self.kept:
            if kind == "geometry":
                program.call(SAYS, ecx=at + 0xC)                            # who listens to it
            program.keep(kind, what, at, size)
        program.dump("told", "all that is told", TOLD_SIZE, esi=LOG)


class Somebody:
    """A player as those know them who are asked about here, and as what walks through the physics world."""

    def __init__(self, match, place, group):
        rng, program, put = match.rng, match.program, match.program.put
        self.match, self.program, self.place, self.is_there = match, program, place, True
        self.at = put(bytes(PLAYER_END - PLAYER)) - PLAYER
        body = put(bytes(0x18))
        self.holder = put(struct.pack("<3I", body + 4, 1, match.counts))
        self.body, self.team = put(struct.pack("<8I", 0, 0, 0, rng.choice((0, 5000, 0xFFFFFFFF)), 7, 0, 0, 0)) - PROTECTED, rng.randrange(2)
        feet = live.feet_near(rng, match.forms())
        self.walker = live.Walker(program, feet, put(struct.pack("<2I", 0, self.holder)), *group)
        program.fill(body, struct.pack("<6I", BODY_TABLE, 0, 0, self.at + OBJECT, 0, self.walker.object))
        hearers, room = put(b"", 0x20), rng.choice((1, 2, 8))
        for at, is_ in {PLAYER: 1000, HOLDER: HOLDER_TABLE, INSTIGATOR: put(bytes(16)), PLACE: place, OBJECT: OBJECT_TABLE,
                        STANDS: rng.choice((0, 0, 1, 3)), BODY: self.body, ALIVE: 1,
                        PROFILE: put(struct.pack("<I", self.team)) - TEAM}.items():
            program.fill(self.at + at, struct.pack("<I", is_))
        program.fill(self.at + HEARERS, struct.pack("<3I", hearers, hearers, hearers + 4 * room))
        program.fill(self.at + SPEED, struct.pack("<f", self.speed()))
        program.fill(self.at + WHERE, transform((live.shapes.IDENTITY, feet)))

    def speed(self):
        return self.match.rng.choice((0.0, 1.0, self.match.rng.uniform(0, 7)))

    def lives(self):
        """What they do until the next step."""
        rng, program = self.match.rng, self.program
        what = rng.random()
        if not self.is_there or what < 0.55:
            return
        if what < 0.6:
            program.write(self.at + SPEED, struct.unpack("<I", struct.pack("<f", self.speed()))[0])
        elif what < 0.61:
            program.write(self.at + ALIVE, 0)
        elif what < 0.62:                                                   # out of the match, and maybe of memory
            self.is_there = False
            self.walker.leaves()
            if self.match.forgets:
                program.write(self.holder, 0)
            program.write(self.match.places + 0x30 * self.place, 0)
        else:
            feet = live.feet_near(rng, self.match.forms())
            self.walker.goes(feet)
            program.op(calls.COPY, ecx=3, esi=program.put(struct.pack("<3f", *feet)), edi=self.at + WHERE + 0x30)

    def dump(self):
        program = self.program
        program.call(SAYS, ecx=self.at + HEARERS)
        program.keep("player", "a player", self.at + PLAYER, PLAYER_END - PLAYER)
        program.keep("holder", "who remembers a player", self.holder, 0xC)
        program.keep("body", "a player's protection", self.body + PROTECTED, 0x20)


class Zone:
    def __init__(self, match, group=0, shares=None):
        rng, self.match, self.program, put = match.rng, match, match.program, match.program.put
        self.at = put(bytes(ZONE))
        if shares:
            areas = [(shares.areas[0], shares.forms[0])]
        else:
            areas = [match.area(rng.choice((1, 2)), ZONES) for _ in range(rng.choice((1, 1, 1, 2)))]
        self.areas, self.forms = map(list, zip(*areas))
        lists = [(at, put(b"", 0x20), rng.choice((1, 2, 8))) for at in (INSIDE, HEARD)]
        names = [put(name) for name in (b"body\0", b"left_leg\0")]
        hurts = [struct.pack("<I", name) + bytes(0x18) for name in rng.sample(names, rng.choice((0, 1, 1, 2)))]
        harm = put(b"".join(hurts)) if hurts else 0
        self.shown = rng.choice((0, *match.resources))
        areas = put(struct.pack(f"<{len(self.areas)}I", *self.areas))
        program = {**ZONE_TABLES, SENSOR + 0x14: struct.pack("<2I", areas, len(self.areas)),
                   **{at: struct.pack("<3I", first, first, first + 4 * room) for at, first, room in lists},
                   0x13C: bytes([rng.randrange(2)]), BY_PLACE: match.curve(1.0), BY_SPEED: match.curve(7.0), GROUP: group,
                   HURTS: struct.pack("<2I", harm, harm + 0x1C * len(hurts)), 0x1BC: rng.randrange(8),
                   0x1C0: struct.pack("<2f", rng.uniform(0, 90), rng.uniform(0, 9)), 0x1C8: rng.choice((50, 100, 170, 1000)),
                   LAST_HIT: NEVER, 0x1D0: b"\1", 0x1D4: self.shown, SHOWN: struct.pack("<3I", 0, 0, NEVER) * PLACES,
                   CLOCKS: struct.pack("<4I", CLOCK_TABLE, NEVER, 0, 0) * PLACES}
        self.program.fill(self.at, thing(ZONE, program))
        match.zones.append(self)

    def seen(self, who):
        """How far into its effect somebody would see it."""
        rng, put = self.match.rng, self.program.put
        # by eighths, where a part's end is often just what somebody sees of it, or any lengths: the order of their sum tells
        part = (lambda: (rng.randrange(9) / 8, rng.randrange(17) / 8)) if rng.random() < 0.5 \
            else (lambda: (rng.uniform(0, 1.2), rng.uniform(0, 2.1)))
        spans = [struct.pack("<2f", *part()) for _ in range(rng.choice((0, 1, 2, 3, 5, 6)))]
        told, answer = put(struct.pack("<6I", 0, 0, 0, 0, len(spans), put(b"".join(spans)) if spans else 0)), put(b"", 0x10)
        clock = put(struct.pack("<4I", CLOCK_TABLE, NEVER, self.at, who.at))
        self.program.call(EFFECT_TIME, answer, told, 0, 0, ecx=clock)
        self.program.dump("time", "where an effect is", 0xC, esi=answer)

    def dump(self):
        for at in (INSIDE, HEARD):
            self.program.call(SAYS, ecx=self.at + at)
        self.program.keep("zone", "a zone", self.at, ZONE)


class Anomaly:
    def __init__(self, match):
        rng, self.match, self.program, put = match.rng, match, match.program, match.program.put
        self.at = put(bytes(ANOMALY))
        many = rng.random() < 0.05                                          # more than a byte says of them
        left, states, fits = 10 if many else rng.choice((1, 2, 3, 4, 5)), [], rng.random() < 0.95
        for at in range(1 if many else rng.choice((1, 2, 3))):
            groups = []
            while left and len(groups) < 2 and (many or rng.random() < 0.7):
                some = min(left, 10 if many else rng.choice((1, 2, 3, 4)))
                left -= some
                groups.append(self.group(some))
            always = at == 0 and fits                                       # one is there for when none has what it wants
            first = put(struct.pack(f"<{len(groups)}I", *groups)) if groups else 0
            states.append(put(thing(0x30, {
                0: bytes([always or rng.random() < 0.9]), 8: 0 if always else rng.choice((0, 5, 20, 60)),
                0xC: bytes((not always and rng.random() < 0.15, not always and rng.random() < 0.4)),
                0x10: rng.choice((0, 0, 1, 2)), 0x14: rng.choice((0, 5, 100)),
                0x1C: struct.pack("<2I", first, first + 4 * len(groups)), 0x28: self.at})))
            for group in groups:
                self.program.fill(group + 0x20, struct.pack("<I", states[-1]))
            match.kept += [("state", "a state", states[-1], 0x30),
                           *(("group", "a group of zones", group, 0x28) for group in groups)]
        rng.shuffle(states)
        self.grows = not many and rng.random() < 0.6
        self.containers = [self.container(n) for n in range(rng.choice((1, 2)))] if self.grows else []
        self.artefacts = [self.artefact() for _ in range(rng.choice((1, 2, 3)))] if self.grows else []
        words = lambda of: put(struct.pack(f"<{len(of)}I", *of)) if of else 0
        list_ = lambda of, first: struct.pack("<2I", first, first + 4 * len(of))
        first = words(states)
        self.program.fill(self.at, thing(ANOMALY, {
            0: ANOMALY_TABLE, GROWS: bytes([self.grows]), 0x128: rng.choice((1, 2, 3)),
            0x12C: struct.pack("<2f", rng.uniform(0.05, 0.3), rng.uniform(0, 0.1)), 0x134: rng.choice((1.0, 0.5, 0.0)),
            SPAWNS: bytes([rng.randrange(2)]), 0x13C: match.now + rng.choice((0, 50, 200)),
            0x140: list_(self.containers, words(self.containers)), FEELS: bytes([rng.random() < 0.8]),
            ENERGY: rng.choice((0.0, 10.0, 70.0)), 0x154: 100.0, 0x158: rng.choice((0, 10, 200)),
            STATES: list_(states, first), 0x1A8: 0,
            0x1B0: struct.pack("<2I", words(self.artefacts), len(self.artefacts)), 0x1B8: rng.getrandbits(32)}))
        match.kept.append(("anomaly", "an anomaly", self.at, ANOMALY))

    def group(self, count):
        rng, put = self.match.rng, self.program.put
        at = put(bytes(0x28))
        zones = []
        for _ in range(count):
            zones.append(Zone(self.match, at, zones[-1] if zones and rng.random() < (0.1 if count < 9 else 0.7) else None))
        first = put(struct.pack(f"<{count}I", *(zone.at for zone in zones)))
        turns = rng.choice(((1, 0), (0, 0)) if count == 1 else ((1, 0), (0, 0), (0, 1)))
        self.program.fill(at, thing(0x28, {
            1: bytes(turns), 4: rng.choice((0, 1)), 8: rng.choice((1, 2)), 0xC: rng.randrange(1, count + 1),
            0x10: rng.choice((0, 0, 1)), 0x14: struct.pack("<2I", first, first + 4 * count)}))
        return at

    def container(self, id_):
        put = self.program.put
        ids = put(b"", 16)
        area, _ = self.match.area(1, (0x200, 0x4), live.Form(self.match.rng, self.program))
        at = put(thing(CONTAINER, {
            8: ids, 0xC: ids, 0x10: ids + 16, 0x38: put(struct.pack("<I", area)), 0x3C: 1, 0x40: CONTAINER_SAVED,
            0x50: self.at, 0x54: self.match.world, 0x58: 1000, 0x5C: 5000,
            NEXT: self.match.now + self.match.rng.choice((-50, 0, 0, 100, 150, 1000)), 0x64: bytes([id_])}))
        self.match.kept.append(("container", "a container", at, CONTAINER))
        return at

    def artefact(self):
        rng = self.match.rng
        at = self.program.put(b"", 8)
        at = self.program.put(thing(ARTEFACT, {
            0: ARTEFACT_TABLE, 0xD0: 1000, 0x248: self.match.world, 0x260: b"\1\0", 0x270: at, 0x274: 60_000,
            0x278: rng.choice((0, 100, 3000)), 0x27C: b"\xFF\xFF\xFF", 0x280: rng.choice((AWAY, AWAY, AWAY, GROWN)),
            0x284: b"\xFF", 0x2A0: NEVER}))
        self.match.kept.append(("artefact", "an artefact", at, ARTEFACT))
        return at

    def lives(self):
        """What happens to it until the next step."""
        rng, program = self.match.rng, self.program
        what = rng.random()
        if what < 0.2:
            program.write(self.at + ENERGY, struct.unpack("<I", struct.pack("<f", rng.choice((0.0, 7.0, 30.0, 100.0))))[0])
        elif what < 0.25 and self.containers:                               # somebody has searched it
            container = rng.choice(self.containers)
            program.write(container + HOLDS, 0)
            program.write(container + NEXT, self.match.now + rng.choice((0, 100, 500)))
            program.write(self.at + SPAWNS, 1)
            program.write(self.at + SPAWNS + 4, self.match.now + rng.choice((50, 100)))
        elif what < 0.28:                                                   # no player's game says so: a world may
            program.write(self.at + 0x190, rng.choice((0x0101, 0x0100, 1)))


def of_an_anomaly(rng):
    match = Match(rng, "an anomaly")
    anomaly, program = Anomaly(match), match.program
    match.enters(rng.choice((1, 2, 3, 4)) if len(match.zones) < 9 else 1)
    program.call(ENTER, live.WORLD, ecx=anomaly.at)
    if rng.random() < 0.7:
        program.call(REGISTER, anomaly.at, match.world)
    saved = None
    for _ in range(rng.choice((4, 10, 20))):
        if len(program.ops) > MOST_OPS:
            break
        passed = match.passes()
        anomaly.lives()
        program.call(TICK, *passed, ecx=anomaly.at)
        what = rng.random()
        if what < 0.1 and not saved:
            saved = match.saves(SAVE, LOAD, RESOLVE, anomaly.at + OF_A_WORLD)
        elif what < 0.3 and saved:
            saved()
            saved = None
    if rng.random() < 0.3:
        program.call(LEAVE, ecx=anomaly.at)
    match.dump()
    return program


def of_a_zone(rng):
    match = Match(rng, "a zone")
    zone, program = Zone(match), match.program
    match.enters(rng.choice((1, 2, 3, 4)))
    program.call(INSERT, zone.at + SENSOR, live.WORLD)
    saved = None
    for _ in range(rng.choice((4, 10, 20))):
        if len(program.ops) > MOST_OPS:
            break
        program.call(TICK_ZONE, *match.passes(), ecx=zone.at)
        what = rng.random()
        if what < 0.1 and not saved:
            saved = match.saves(SAVE_ZONE, LOAD_ZONE, RESOLVE_ZONE, zone.at + SAVED)
        elif what < 0.3 and saved:
            saved()
            saved = None
        elif what < 0.5:
            zone.seen(rng.choice(match.people))
    if rng.random() < 0.3:
        program.call(TURN_OFF, zone.at, rng.randrange(2))
    match.dump()
    return program


def of_a_base(rng):
    match = Match(rng, "a base", forgets=True)
    program, zones = match.program, [Zone(match)]
    if rng.random() < 0.4:                                                  # another one listens to the same shape
        zones.append(Zone(match, 0, zones[0]))
    match.enters(rng.choice((1, 2, 3, 5)))
    bases = []
    for zone in zones:                                      # its sensor is a zone's: what it has more is of its own
        inside = zone.at + INSIDE
        bases.append(program.put(thing(0x54, {
            0: BASE_TABLE, 8: program.things[inside - calls.FRAME - calls.THINGS:][:0xC],
            0x14: program.things[inside + 0xC - calls.FRAME - calls.THINGS:][:8],
            0x48: rng.choice((0, 1000, 5000)), 0x4C: rng.randrange(3000), 0x50: rng.randrange(2)})))
        program.call(INSERT, bases[-1], live.WORLD)
        match.kept.append(("base", "a base's zone", bases[-1], 0x54))
    for n in range(rng.choice((4, 10))):
        passed = match.passes()
        if rng.random() < 0.2:
            program.call(RESOLVE_BASE, rng.choice(bases))
        for base in bases:
            program.call(TICK_BASE, *passed, ecx=base)
        if len(bases) == 2 and rng.random() < 0.1:
            program.call(REMOVE, bases.pop(rng.randrange(2)))
    for base in bases:
        program.call(SAYS, ecx=base + 8)
    if rng.random() < 0.3:
        program.call(REMOVE, bases[0])
    match.dump()
    return program


CHECK = Check(
    kinds=((of_an_anomaly, 0.7), (of_a_zone, 0.2), (of_a_base, 0.1)),
    own={},
    ported=(
        (0x307810, 0x30786C), (0x307870, 0x3078C2), (0x3078D0, 0x307A8A), (0x307A90, 0x307B55), (0x307B60, 0x307BE6),
        (0x307BF0, 0x307C04), (0x307C10, 0x307C42), (0x307C50, 0x307CE4), (0x307CF0, 0x307D89), (0x307D90, 0x307E7A),
        (0x307E80, 0x307EF6), (0x307F00, 0x307F92), (0x307FA0, 0x3080A0), (0x3080B0, 0x308160), (0x308170, 0x30821C),
        (0x308220, 0x308478), (0x2F9860, 0x2F9B29), (0x3193F0, 0x319468), (0x319470, 0x3194F7), (0x319760, 0x31977C),
        (0x319780, 0x3198CA), (0x3198D0, 0x319A05), (0x319A70, 0x319AE2), (0x319AF0, 0x319D23), (0x319D30, 0x319DF9),
        (0x319E30, 0x31A0F4), (0x31A100, 0x31A20C), (0x31A210, 0x31A26F), (0x31A270, 0x31A2FB), (0x31A300, 0x31A376),
        (0x31A380, 0x31A400), (0x31A410, 0x31A4F7), (0x31A520, 0x31A617), (0x31A980, 0x31AA51), (0x31AC60, 0x31AC72),
        (0x31ACA0, 0x31AD4D), (0x31AF20, 0x31B099), (0x31B0A0, 0x31B1C8), (0x31B1D0, 0x31B22D), (0x31B230, 0x31B29E),
        (0x31B2A0, 0x31B38D), (0x31B390, 0x31B4A4), (0x31B4B0, 0x31B526), (0x31B530, 0x31B5A3), (0x31B5B0, 0x31B6B3),
        (0x31B6C0, 0x31B8DC), (0x31B8E0, 0x31B991), (0x31B9A0, 0x31B9E1), (0x31BA00, 0x31BA81), (0x31BA90, 0x31BC09),
        (0x31BC10, 0x31BCA4), (0x31BCB0, 0x31BD43), (0x31BD50, 0x31BD84), (0x31BD90, 0x31BDE5), (0x31BDF0, 0x31BE52),
        (0x31BE60, 0x31BFC5), (0x31BFD0, 0x31C048), (0x31C050, 0x31C07F), (0x31C080, 0x31C0BA), (0x31C0C0, 0x31C0F4),
        (0x31C100, 0x31C137), (0x31C530, 0x31C5A3), (0x31C5B0, 0x31C6B0)),
    untold=frozenset((
        # a number over 2^31: none here is
        0x319BB1, 0x319BCB, 0x31B5C5, 0x31B5E1, 0x31B6EF, 0x31BA46, 0x31BB0D, 0x31BD26,
        # who has just been found is not there, or was the last to be remembered
        0x307BA6, 0x3081B4, 0x31985A, 0x31A1EE, 0x31A19B, 0x31A1A4, 0x31A9F6, 0x31AA24, 0x2F9AE9, 0x319F85,
        # how much room a list has more
        0x308388, 0x30837C, 0x30839A, 0x30839E, 0x3083C6, 0x3083D5, 0x308414, 0x30841E, 0x308424,
        # a reference to nothing, which a load of an empty container gives back
        0x31C693,
        # what is logged if no state fits
        0x31BB2E, 0x31BB41, 0x31BB5C, 0x31BB6F, 0x31BBD5,
    )),
    entry=TICK,
    told=1.0,
    setup=SETUP,
    extra=EXTRA,
    room=live.ROOM,
    patched=((TELLS_WHO, bytes.fromhex("558bec8b4608"), goes_to(TELLS_WHO, SORTED) + b"\x90"),
             (FOUND_SORT, goes_to(FOUND_SORT, 0x308740, b"\xE8"), goes_to(FOUND_SORT, FOUND_BY_PLACE, b"\xE8")),
             (RESTS, bytes.fromhex("6a0052ffd0"), goes_to(RESTS, RESTS_ONCE, b"\xE8")),
             (PROTECT, bytes.fromhex("898830030000 89902c030000"), goes_to(PROTECT, PROTECTS) + b"\x90" * 7)),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 511, "the built exe's zones and anomalies are the original's")
