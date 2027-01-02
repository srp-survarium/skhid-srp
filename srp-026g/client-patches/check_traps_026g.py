#!/usr/bin/env python3
"""Patch 525 (the Rust traps over crates/game-core): the booby traps of the original exe and of the built one, on this
machine's CPU (calls_026g.py):

    python check_traps_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player with a kit and one or two sets of traps, which come into a world, and three others there. Traps are laid
where the player looks or anywhere, stepped into by some at once, disarmed by hand, hit by bullets and blasts, outlived,
taken back for a new life, shown where they would stand; or they are saved, and another set's are loaded from that.
Compared are every answer, the traps with their bodies, the sets, the inventory, who uses what, the world's lists, and all
that was told on the way: the physics world, the hits, the blasts and the statistics.

What a ray meets is the case's. A gun's stock disarms every trap of ours (patch 151), but one of the original's only if its set says so: no case has that."""
import math
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import BYTE, COPY, ROOM, Check, Program
from check_body_026g import LOG, LOG_SIZE, empty_log, logs
from check_carried_026g import EXTRA as OF_A_PLAYER, TICKED, Player, thing
from check_grenades_026g import BODY_TABLE, BULLETS, FLESH, INSTIGATOR, OBJECT, OBJECT_TABLE, PHYSICS, SAVED, TIME, WHERE, \
    numbers, place
from check_gun_026g import stands_in
from check_usables_026g import BY_GROUPS, IS_GHOST, KIND, Area, a_physics_world

TICK, LAY, USE, USE_INFO, CAN_USE = 0x304DB0, 0x304E80, 0x304F30, 0x305050, 0x305070
SAVE, LOAD, RESOLVE, HIT, STRIKE, CLEAR, EXPLODE = 0x3052E0, 0x3053C0, 0x305520, 0x305540, 0x305580, 0x3055B0, 0x3056D0
PRESS, COME, CLEAR_SET, SHOW = 0x306720, 0x3067A0, 0x306820, 0x3063E0
#: the engine's: a use begins; what an explosive trap does later: its functor's table, and the virtual call (+40h) in it
USE_BEGINS, LATER, CALLS_EXPLODE = 0x2F8570, 0xA14194, 0x305900
#: a player's: whom they are as a user, what they press, their eye; an inventory's battery; and where a world has its
#: players and its statistics
USER, USER_SIZE, ACTIONS, PRESSES_USE, EYE, CARRIED = 0x130, 0x2C, 0x330, 1 << 21, 0x44C, 0x178
PLAYERS, PLAYS, STATISTICS = 0x18458, 0x18FD8, 0x18FA8
#: the skills of who laid it: whom it spares, and whether it goes off when it is disarmed
SPARES, RIGGED = 0x2C, 0x2E
#: a trap: as what is stepped into, as what is used, as what is saved; its state, its place in the ticks
TRAP, SENSOR, USABLE, AS_SAVED, STATE, NODE = 0x274, 0x10, 0x34, 0x74, 0x198, 0x224
EXPLOSIVE, NO_HIT, BLUNT, EVER = 0x220, 8, 1, 0xFFFFFFFF
SET, NAMES = 0x2AC, (b"left_leg", b"right_foot", b"a_name_of_15___")
#: a team, and a kit's numbers, in a profile
TEAM, KITS, KIT_SIZE = 0x45EC, 0xF4, 0x704
#: how much room a row's things have: a full set with its three other players and all their shapes can be more than the
#: C000h of other checks' rows (a row of the groups that the turns are asked of has 49,168 bytes of them)
MOST = 0x10000
#: the match's materials: by their ids, the default one, and what of one a trap asks (the next byte: whether things stick)
MATERIALS, OF_IDS, DEFAULT, PUTS = ROOM + 0x10000, 0x108, 0x10308, 0x69

AT = calls.EXTRA + 0x100
OWN, WORLD_TABLE, HEARS, MEETS = AT, AT + 0x60, AT + 0xC0, AT + 0xF0
LAID, USED, BEGINS, SHOT, STRUCK = (AT + 0x110 + 0x10 * n for n in range(5))
#: what the next two rays meet, whose turn it is, whether a trap has room, and where
ANSWERS, ANSWER, ANSWER_WORDS = AT + 0x160, 0x28, 2 * 10 + 2 + 16
#: by which groups a shape is in the physics world
THERE, WALKS = AT + 0x220, AT + 0x230
TABLES = {
    OWN: {0x3C: CLEAR, 0x40: "goes_off"},
    WORLD_TABLE: {0x20: "updates", 0x2C: "adds", 0x38: "removes", 0x48: "rays", 0x54: "recovers"},
    HEARS: {0x28: "hears"},
    MEETS: {0: "group", 0x10: "material"}}
STANDS_IN = {
    0x2F8FE0: "shape_put", 0x2D9AE0: "hits", 0x339630: "splashes", 0x0750F0: "updates", 0x0758B0: "adds",
    0x075A60: "removes", 0x0763D0: "recovers",
    # the engine's memory, for the lists of who is in a trap: as the check of what is used has it
    0x101330: "takes", 0x1015E0: "nothing", 0x421E7E: "take", 0x420F17: "nothing", 0x405FE0: "takes_of", 0x405F60: "nothing"}


def table(at, slots):
    return (f"times {at - AT:#x} - ($ - own) db 0\n"
            f"    dd {', '.join(str(slots.get(slot, 'nothing')) for slot in range(0, max(slots) + 4, 4))}\n")


#: the world's update of one thing's box (bullet_physics_world::update_single_aabb), which the built exe calls by its address
#: for a trap's body and the original by the world's table: both are told alike here, so a stand-in is over its start. Who
#: walks, and the shape that a trap is stepped into by, are in the world for real, and theirs goes on to what was there: the
#: original's start, or where the built exe's jump led.
UPDATES_BOX, ITS_START, GOES_ON_AT = 0x0750F0, bytes.fromhex("53 56 8B D9 8B 733C"), 0x0750F7
PHYSICS_TELLS = f"""
updates:                                ; ecx: a world; (a thing of it)
    mov eax, [esp + 4]
    cmp dword [eax + {KIND}], {IS_GHOST}
    je .in_it
    log 3, ecx, eax
    ret 4
.in_it:
    mov ecx, {live.WORLD}
    jmp [as_it_was]
the_originals:
    db {", ".join(map(str, ITS_START))}
    mov eax, {GOES_ON_AT}
    jmp eax
as_it_was: dd 0
"""
KNOWS_ITS_BOXES = f"""
    cmp dword [as_it_was], 0            ; once: after the first row the stand-in's own jump is there
    jne .stood_in
    mov dword [as_it_was], the_originals
    cmp byte [{UPDATES_BOX:#x}], 0xE9
    jne .stood_in
    mov eax, [{UPDATES_BOX + 1:#x}]
    add eax, {UPDATES_BOX + 5:#x}
    mov [as_it_was], eax
.stood_in:
"""

EXTRA = OF_A_PLAYER + f"""
align 0x100
own:
{"".join(table(at, slots) for at, slots in TABLES.items())}
times {LAID - AT:#x} - ($ - own) db 0
    jmp laid
align 16
    jmp used
align 16
    jmp begins
align 16
    jmp shot
align 16
    jmp struck
align 16
answers: times {ANSWER_WORDS} dd 0
turn equ answers + {2 * ANSWER}
grounds: db 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0
times {THERE - AT:#x} - ($ - own) db 0
    jmp there
times {WALKS - AT:#x} - ($ - own) db 0
{live.WALKS}
{logs(LOG_SIZE)}
{PHYSICS_TELLS}
{BY_GROUPS}
rows:                                   ; ecx words at eax
    log [eax]
    add eax, 4
    loop rows
    ret
; what a match does with a trap in its state alone
laid:                                   ; one in its set: eax, by the player edi
    cmp dword [eax + {STATE}], 0
    je {LAY}
    ret 4
used:                                   ; one that the user disarms: ecx as what is used
    mov eax, [esp + 4]
    cmp [eax + 4], ecx
    je {USE}
    xor eax, eax
    ret 12
begins:                                 ; an armed one, by who uses nothing
    cmp dword [ecx + {STATE - USABLE}], 1
    jne .not
    mov eax, [esp + 4]
    cmp dword [eax + 4], 0
    je {USE_BEGINS}
.not: ret 8
shot:                                   ; one that lies in the physics world
    cmp dword [ecx + {STATE}], 1
    je {HIT}
    ret 0x28
struck:
    cmp dword [ecx + {STATE}], 1
    je {STRIKE}
    ret 0x20
; and who is told
goes_off:                               ; nobody asks what is left of its time then
    log 1, ecx, [esp + 4]
    mov dword [ecx + 0x268], 0
    jmp {EXPLODE}
shape_put:                              ; ecx: a shape; (a place): it is told, and the shape goes there as the game's own
    log 7, ecx                          ; collision_geometry::set_transform (0x2F8FE0) has it go: who steps into a trap
    push ecx                            ; meets its shape where it was laid
    mov eax, [esp + 8]
    mov ecx, 16
    call rows
    pop ecx
    push ebp
    mov ebp, esp
    and esp, -0x10
    mov edx, [ebp + 8]
    sub esp, 0x4c
    push esi
    mov esi, [ecx + 0x18]
    lea ecx, [esp + 0x10]
    call 0x74470                        ; physics::from_vostok
    mov eax, ecx
    mov ecx, [esi + 0x18]
    call 0x70c20                        ; btCollisionObject::setWorldTransform
    mov ecx, [esi + 0x18]
    lea eax, [esp + 0x10]
    call 0x70c80                        ; btCollisionObject::setInterpolationWorldTransform
    mov ecx, [esi + 0x14]
    mov eax, [ecx]
    mov edx, [esi + 0x18]
    mov eax, [eax + 0x20]
    push edx
    call eax
    pop esi
    mov esp, ebp
    pop ebp
    ret 4
hits:                                   ; (when, by whom, what part, a kind, how much, how deep, 0, with what)
    log 8, ecx, [esp + 4], [esp + 8], [esp + 16], [esp + 20], [esp + 24], [esp + 28], [esp + 32]
    mov ecx, [esp + 12]
    mov ecx, [ecx + 0x4C]
    xor eax, eax
.name:
    movzx edx, byte [ecx]
    imul eax, eax, 31
    add eax, edx
    inc ecx
    test edx, edx
    jnz .name
    log eax
    ret 0x20
splashes:                               ; esi: a blast; (whose bullets, where, when)
    log 9, [esp + 4], [esp + 12]
    mov eax, esi
    mov ecx, 16
    call rows
    mov eax, [esp + 8]
    mov ecx, 3
    call rows
    ret 12
adds: log 11, ecx, [esp + 4], [esp + 8], [esp + 12]
    ret 12
removes: log 12, ecx, [esp + 4], [esp + 8]
    ret 8
hears: log 13, ecx, [esp + 4], [esp + 8], [esp + 12], [esp + 16]
    ret 16
rays:                                   ; (what it meets, from, along, how far, a group, a mask, 0, 1)
    log 14, ecx, [esp + 16], [esp + 20], [esp + 24], [esp + 28], [esp + 32]
    mov eax, [esp + 8]
    mov ecx, 3
    call rows
    mov eax, [esp + 12]
    mov ecx, 3
    call rows
    push esi
    push edi
    mov edi, [esp + 12]
    mov esi, answers
    test byte [turn], 1
    jz .first
    add esi, {ANSWER}
.first:
    inc dword [turn]
    mov ecx, {ANSWER // 4}
    rep movsd
    pop edi
    pop esi
    mov eax, [esp + 4]
    ret 0x20
recovers:                               ; (a shape, from where, to where, a group, a mask)
    log 15, ecx, [esp + 4], [esp + 16], [esp + 20]
    push esi
    push edi
    mov esi, [esp + 16]
    mov ecx, 16
.from:
    push dword [esi]
    call log_it
    add esi, 4
    loop .from
    mov edi, [esp + 20]
    mov esi, turn + 8
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    mov eax, [turn + 4]
    ret 20
takes:                                  ; (bytes), of the heap eax
    mov ecx, [esp + 4]
    jmp bump
takes_of:                               ; (how many bytes)
    mov ecx, [esp + 4]
    mov ecx, [ecx]
    jmp bump
heaps: times 16 dd 0
group: mov ax, [ecx + 4]
    ret
material:                               ; (a part, whether it is a child): another for each, whenever it is asked
    movzx eax, byte [esp + 8]
    lea eax, [eax * 2 + 1]
    imul eax, [esp + 4]
    cmp word [ecx + 6], 0xFFFF
    je .none
    add ax, [ecx + 6]
    and eax, 3
    ret 8
.none: or eax, -1
    ret 8
{live.MEMORY}"""
SETUP = live.SETUP + empty_log(LOG_SIZE) + KNOWS_ITS_BOXES + "    mov dword [0x1F1D9C4], heaps\n" + "".join(
    f"    mov dword [{MATERIALS + at:#x}], {f'grounds + {4 * n - PUTS}' if n < 4 else 0}\n"
    for n, at in enumerate((OF_IDS, OF_IDS + 4, OF_IDS + 8, DEFAULT, OF_IDS + 12))) + "".join(
    stands_in(at, by) for at, by in STANDS_IN.items())


def eye_of(rng):
    """A player's eye: which way is right, up and front, and where it is."""
    if rng.random() < 0.15:
        right, up, front = (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)
    else:
        turn, look, lean = rng.uniform(-math.pi, math.pi), rng.uniform(-1.5, 1.5), rng.choice((0.0, rng.uniform(-0.4, 0.4)))
        (s, c), (t, d), (l, m) = ((math.sin(of), math.cos(of)) for of in (turn, look, lean))
        right, up, front = (c, 0.0, -s), (s * t, d, c * t), (s * d, -t, c * d)
        right, up = ([m * a + l * b for a, b in zip(right, up)], [m * b - l * a for a, b in zip(right, up)])
    at = [rng.uniform(-200, 200) for _ in range(3)]
    return struct.pack("<16f", *right, 0, *up, 0, *front, 0, *at, 1), front


def unit(rng, *leans):
    made = [rng.gauss(0, 1) + lean for lean in leans]
    return [n / math.hypot(*made) for n in made]


def of_the_game(place_):
    """A place of the physics world as the game writes it: z the other way."""
    (a, b, c), (d, e, f), (g, h, i) = place_[0]
    x, y, z = place_[1]
    return struct.pack("<16f", a, d, -g, 0, b, e, -h, 0, -c, -f, i, 0, x, y, -z, 1)


class Trapper(Player):
    """A player in a match with physics, bullets and statistics, and three others there."""

    def __init__(self, rng, program):
        super().__init__(rng, program, {SPARES: rng.choice((0.0, 0.0, 1.0, -1.0)), RIGGED: rng.choice((0.0, 0.0, 0.0, 1.0))})
        self.rng, self.now, put = rng, 50 * rng.randrange(1, 1 << 20), program.put
        self.physics = a_physics_world(program, WORLD_TABLE)
        self.bullets = put(struct.pack("<2I", 0, rng.randrange(1 << 31)))
        for at, value in ((self.at + INSTIGATOR, put(bytes(16))), (self.world + PHYSICS, self.physics),
                          (self.world + BULLETS, self.bullets), (self.world + STATISTICS, put(struct.pack("<I", HEARS)))):
            program.fill(at, struct.pack("<I", value))
        self.teams()
        eye, self.front = eye_of(rng)
        first = struct.unpack("<B", program.things[self.at + 0x114 - calls.FRAME - calls.THINGS:][:1])[0]
        chosen = program.things[self.at + 0x115 - calls.FRAME - calls.THINGS]
        places = [first, *rng.sample([n for n in range(8) if n != first], 3)]
        kits = [chosen, *(rng.randrange(3) for _ in range(3))]
        self.everybody = [self.at] + [self.other(n, kit) for n, kit in zip(places[1:], kits[1:])]
        slots = put(b"".join(thing(0x30, {4 * kits[places.index(n)]: self.everybody[places.index(n)],
                                          0xC: bytes([kits[places.index(n)]])}) if n in places else bytes(0x30) for n in range(8)))
        program.fill(self.world + PLAYERS, struct.pack("<2I", slots, slots + 0x30 * 8))
        program.fill(self.world + PLAYS, struct.pack("<I", sum(1 << n for n in places)))
        for player in self.everybody:
            program.fill(player + USER, thing(USER_SIZE, {0: player}))
            program.fill(player + OBJECT, struct.pack("<I", OBJECT_TABLE))
            program.fill(player + WHERE, place(rng))
            program.fill(player + ACTIONS, struct.pack("<I", rng.choice((PRESSES_USE, 0xFFFFFFFF))))
        program.fill(self.at + EYE, eye)
        self.met = [put(struct.pack("<I2H", MEETS, rng.choice((0x4, 0x4, 0x4, 0x4, 0x204)) | rng.randrange(32) << 11,
                                    rng.choice((0, 1, 2, 3, 3, 3, 4, 0xFFFF)))) for _ in range(2)]
        self.walkers = {player: self.walker(player) for player in self.everybody}
        self.looks()

    def walker(self, player):
        """What walks through the physics world for a player, far from everything at first."""
        put = self.program.put
        body = put(bytes(0x18))
        holder = put(struct.pack("<3I", body + 4, 1, 0))
        walker = live.Walker(self.program, (1000.0, 0.0, 0.0), put(struct.pack("<2I", 0, holder)), 0x204, 0x10,
                             walks=WALKS)
        self.program.fill(body, struct.pack("<6I", BODY_TABLE, 0, 0, player + OBJECT, 0, walker.object))
        return walker

    def profile(self, kit):
        """The profile whose this kit is the player's: everybody has the same numbers."""
        return self.kit - KITS - KIT_SIZE * kit

    def other(self, place_, kit):
        inventory = self.program.put(struct.pack("<2I", 0, self.rng.choice((0, 0, 0, 1)))) + 4 - CARRIED
        at = self.large((0xD0, 0x5F0))
        self.fill(at, (0xD0, 0x5F0), {
            0xD0: 1000, 0x108: 0, 0x10C: inventory, 0x114: bytes((place_, kit)), 0x6B8: self.profile(kit), TIME: self.now})
        return at

    def teams(self):
        """The teams of the three profiles, past all of this player's."""
        program, teams = self.program, [self.profile(kit) + TEAM for kit in (2, 1, 0)]
        end = calls.FRAME + calls.THINGS + len(program.things)
        assert end <= teams[0], hex(end - teams[0])
        program.put(bytes(teams[2] + 4 - end))
        for team in teams:
            program.fill(team, struct.pack("<I", self.rng.randrange(2)))

    def ray(self):
        """What one meets: ground, mostly."""
        rng = self.rng
        way = rng.random()
        normal = unit(rng, 0, 6, 0) if way < 0.6 else [0, 1, 0] if way < 0.75 else self.front if way < 0.85 \
            else unit(rng, 0, 0, 0)
        return struct.pack("<3ff3f3I", *(rng.uniform(-200, 200) for _ in range(3)), rng.uniform(0, 1), *normal,
                           rng.choice((*self.met, *self.met, 0)), rng.choice((0, 7, EVER)), rng.randrange(2))

    def looks(self):
        rng = self.rng
        fits = struct.pack("<2I", 0, rng.choice((0xAB00, 0xAB01, 1, 1)))
        self.copy(self.program.put(self.ray() + self.ray() + fits + place(rng)),
                  ANSWERS, ANSWER_WORDS)

    def copy(self, from_, to, words):
        self.program.op(COPY, ecx=words, esi=from_, edi=to)

    def passes(self, passed):
        self.now += passed
        self.program.write(self.at + TIME, self.now)

    def dump(self):
        super().dump()
        program = self.program
        for player in self.everybody:
            program.dump("user", "what a player uses", USER_SIZE, esi=player + USER)
        program.dump("list of saved", "the world's list of what is saved", 0x10, esi=self.world + SAVED)
        program.dump("told", "all that is told", LOG_SIZE, esi=LOG)


class Set:
    """Traps of a kind, and the item they are."""

    def __init__(self, trapper, slot, explosive, has):
        rng, program = trapper.rng, trapper.program
        self.trapper, self.program, put = trapper, program, program.put
        count, stacks = rng.choice(has), rng.random() < 0.8
        left = struct.pack("<H", rng.randrange(count + 1)) if stacks else struct.pack("<f", rng.choice((1.0, 0.0, 0.3)))
        entry = put(thing(0x120, {0x22A: bytes([stacks])}, 0x110)) - 0x110
        self.kind = rng.choice((NO_HIT, 0, 0, BLUNT, 3))
        self.at = trapper.large((0x230, SET - 0x230))
        life = lambda *some: rng.choice((50, 100, 120, 5000, *some))
        delay = rng.choice((0, 50, 100, 170))
        self.traps = [Trap(self, explosive, delay) for _ in range(count)]
        first = put(b"".join(struct.pack("<I", one.at) for one in self.traps))
        hurts = [struct.pack("<16sI2f", rng.choice(NAMES), rng.randrange(8), rng.uniform(0, 90), rng.uniform(0, 9))
                 for _ in range(rng.choice((0, 1, 2)))]
        harm = put(b"".join(hurts)) if hurts else 0
        trapper.fill(self.at, (0x230, SET - 0x230), {
            0x250: trapper.inventory, 0x254: slot, 0x25C: entry, 0x260: left, 0x268: first, 0x26C: first + 4 * count,
            0x274: harm, 0x278: harm + 0x1C * len(hurts), 0x280: rng.choice((0.7, 0.9, -1.0)), 0x284: rng.uniform(1, 4),
            0x288: life(0, 0, 0), 0x28C: life(), 0x290: life(), 0x294: rng.choice((0, 50, 100, 150, 3000)), 0x298: self.kind,
            0x29C: bytes((rng.randrange(2), rng.randrange(2))), 0x2A4: trapper.physics, 0x2A8: MATERIALS})
        program.call(COME, trapper.world, ecx=self.at)

    def dump(self):
        self.program.dump("set", "a set", SET - 0x230, esi=self.at + 0x230)
        for one in self.traps:
            one.dump()


class Trap:
    """One as the constructor and its loading leave it."""

    def __init__(self, set_, explosive, delay):
        trapper, self.program, self.set = set_.trapper, set_.program, set_
        self.trapper, rng, put = trapper, trapper.rng, set_.program.put
        self.flesh = put(thing(FLESH, {0x10: place(rng)}))
        self.body = put(thing(0x20, {0: BODY_TABLE, 0x14: self.flesh}))
        self.areas = [Area(rng, self.program, 1, (0x10, 0x204)) for _ in range(2)]
        self.lies = None
        steps_in, looked_at = (put(struct.pack("<I", area.at)) for area in self.areas)
        self.was_in = put(struct.pack("<3I", 0, 100, 0))                    # who is out of memory: the sensor forgets them
        inside = put(struct.pack("<I", self.was_in))
        users = put(bytes(8))
        self.at = put(bytes(TRAP))
        splash = struct.pack("<9I", 0, *(rng.getrandbits(32) for _ in range(8))) + struct.pack("<I", 3) + numbers(rng, 6, 50.0)
        self.program.fill(self.at, thing(TRAP, {
            0: OWN, 4: self.body, 0xC: struct.pack("<2H", 0x10, 0x204), SENSOR: 0xA141EC, SENSOR + 4: 0xA14238,
            SENSOR + 8: struct.pack("<3I", inside, inside + 4, inside + 4), SENSOR + 0x14: steps_in,
            SENSOR + 0x18: 1, USABLE: 0xA14244, USABLE + 4: 0xA14290, USABLE + 8: users, USABLE + 0xC: users,
            USABLE + 0x10: users + 8, USABLE + 0x38: looked_at, USABLE + 0x3C: 1, AS_SAVED: 0xA14298, 0x80: 0xA142A8,
            0x188: 0xA142C8, 0x18C: EVER, 0x194: set_.at, 0x1A0: place(rng), 0x1E0: splash, EXPLOSIVE: bytes([explosive]),
            NODE: self.at, NODE + 4: TICK, NODE + 0x10: EVER, NODE + 0x14: b"\xFF", 0x23C: trapper.physics,
            0x240: LATER | 1, 0x248: CALLS_EXPLODE, 0x250: self.at, 0x260: EVER, 0x26C: EVER, 0x270: delay}))

    def as_used(self):
        return self.at + USABLE

    def begins(self, user):
        self.program.call(BEGINS, user + USER, self.trapper.now, ecx=self.as_used())

    def goes_on(self, user, looks_at_it=True):
        # al is a yes or a no: the rest of eax is whatever it was
        self.program.gives(self.program.call(USED, user + USER, self.trapper.now, looks_at_it * self.as_used(),
                                             ecx=self.as_used()),
                           "whether a disarming goes on", BYTE)

    def laid(self):
        self.lies = live.a_place(self.trapper.rng, around=200.0)
        self.program.call(LAID, self.program.put(of_the_game(self.lies)), eax=self.at, edi=self.trapper.at)

    def entered(self):
        """Some walk to where it lies, if it still does."""
        rng = self.trapper.rng
        if self.lies:
            for player in rng.sample(self.trapper.everybody, rng.choice((1, 1, 2, 3))):
                self.trapper.walkers[player].goes(live.feet_near(rng, [(self.areas[0].form, self.lies)]))

    def tick(self, passed):
        self.program.call(TICKED, passed, self.trapper.now, passed == 50, eax=NODE, ecx=self.at)

    def dump(self):
        self.program.dump("trap", "a trap", TRAP, esi=self.at)
        self.program.dump("body", "a trap's body", 0x18, esi=self.body)
        self.program.dump("flesh", "a trap's Bullet body", 0x160, esi=self.flesh)
        self.program.keep("was in", "who is not in a trap any more", self.was_in, 12)
        for area in self.areas:
            area.dump(THERE)


def happens(trapper, sets, steps):
    """What a match does with them."""
    rng, program = trapper.rng, trapper.program
    every = [one for each in sets for one in each.traps]
    shown = program.put(b"", 0x40)

    def passes():
        passed = rng.choice((50, 50, 50, 50, 20))
        trapper.passes(passed)
        for one in every:
            one.tick(passed)

    for _ in range(steps):
        one, each, what = rng.choice(every), rng.choice(sets), rng.random()
        who = rng.choice(trapper.everybody)
        if what < 0.2:
            if rng.random() < 0.6:
                trapper.looks()
            program.call(PRESS, 0xAB00 | rng.choice((0, 0, 0, 1)), trapper.now, ecx=each.at)
        elif what < 0.36:
            one.laid()
        elif what < 0.48:
            one.entered()
            passes()
        elif what < 0.68:
            one.begins(who)
            if rng.random() < 0.3:
                one.begins(rng.choice(trapper.everybody))
            for _ in range(rng.choice((1, 2, 3))):
                if rng.random() < 0.1:
                    program.write(who + ACTIONS, 0)
                one.goes_on(who, rng.random() < 0.95)
                passes()
            for ask, tells in ((CAN_USE, "whether a trap can be used"), (USE_INFO, "what a trap's use is called")):
                if rng.random() < 0.4:
                    program.gives(program.call(ask, rng.choice(trapper.everybody) + USER, ecx=one.as_used()), tells)
        elif what < 0.76:
            kind = one.set.kind if rng.random() < 0.7 else rng.choice((0, 2, 3, 5))
            program.call(SHOT, trapper.now, 0, 0, kind, *[0] * 6, ecx=one.at)
        elif what < 0.8:
            program.call(STRUCK, trapper.now, *[0] * 7, ecx=one.at)
        elif what < 0.83:
            program.call(CLEAR, ecx=one.at)
        elif what < 0.85:
            program.call(CLEAR_SET, ecx=each.at)
        elif what < 0.9:
            trapper.looks()
            program.gives(program.call(SHOW, each.at, program.put(b"", 4), edi=shown), "whether a trap can stand there", BYTE)
            program.dump("shown", "where a trap would stand", 0x40, esi=shown)
        else:
            passes()
    passes()


def sets_of(rng, trapper, count, has, explosive):
    return [Set(trapper, slot, explosive, has) for slot in rng.sample(range(13, 19), count)]


def of_traps(rng):
    program = Program("traps", MOST)
    trapper = Trapper(rng, program)
    trapper.passes(0)
    sets = sets_of(rng, trapper, *rng.choice(((1, (2, 3, 5)), (2, (1, 2, 3)))), explosive=rng.random() < 0.4)
    happens(trapper, sets, rng.choice((6, 7, 9)))
    for each in sets:
        each.dump()
    trapper.dump()
    return program


def of_a_full_set(rng):
    """All of a set lie somewhere, and the key is let go again: which one is it?"""
    program = Program("a full set", MOST)
    trapper = Trapper(rng, program)
    trapper.passes(0)
    each, = sets_of(rng, trapper, 1, (3, 4, 5, 6), explosive=False)
    for one in rng.sample(each.traps, len(each.traps)):
        one.laid()
        trapper.passes(rng.choice((0, 50)))
    for one in rng.sample(each.traps, rng.choice((0, 0, 1, 2))):
        program.call(STRUCK, trapper.now, *[0] * 7, ecx=one.at)
    program.write(each.at + 0x260, 0x3F800000 | len(each.traps))           # some are left, as either kind counts them
    for _ in range(2):
        trapper.looks()
        program.call(PRESS, 0, trapper.now, ecx=each.at)
    each.dump()
    trapper.dump()
    return program


def of_a_saved_one(rng):
    """A trap as another's world has it, and who disarms it there."""
    program = Program("a saved trap", MOST)
    trapper = Trapper(rng, program)
    trapper.passes(0)
    one, other = sets_of(rng, trapper, 2, (1,), explosive=rng.random() < 0.4)
    for each in (one, other):
        happens(trapper, [each], rng.choice((0, 2, 3)))
        if rng.random() < 0.5:
            each.traps[0].laid()
            if rng.random() < 0.5:
                each.traps[0].begins(rng.choice(trapper.everybody))
    saved = program.put(b"", 0x80)                                         # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x80, 0))
    program.call(SAVE, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), 0, ecx=one.traps[0].at + AS_SAVED)
    reader = program.put(struct.pack("<3I", saved, saved, 0x80))
    program.call(LOAD, reader, 0, 0, ecx=other.traps[0].at + AS_SAVED)
    program.dump("saved", "a saved trap", 0x80, esi=saved)
    program.dump("saved", "how long a saved trap is", 4, esi=packet + 12)
    program.dump("saved", "how much a trap reads", 4, esi=reader + 4)
    for player in trapper.everybody:                                       # as a loaded world has its players
        program.write(player + USER + 4, 0)
        program.write(player + USER + 0x28, 0)
    program.call(RESOLVE, trapper.world, ecx=other.traps[0].at + AS_SAVED)
    happens(trapper, [other], rng.choice((0, 1, 2)))
    for each in (one, other):
        each.dump()
    trapper.dump()
    return program


CHECK = Check(
    kinds=((of_traps, 0.55), (of_a_full_set, 0.15), (of_a_saved_one, 0.3)),
    own={},
    ported=((0x3043B0, 0x3043C0), (0x3049C0, 0x304BD0), (0x304BD0, 0x304DAB), (TICK, 0x304E16), (0x304E20, 0x304E74), (LAY, 0x304EFB),
            (0x304F00, 0x304F26), (USE, 0x30503E), (USE_INFO, 0x30506A), (CAN_USE, 0x3050B7), (0x3050C0, 0x30514B),
            (0x305150, 0x305205), (0x305210, 0x3052C6), (SAVE, 0x3053B8), (LOAD, 0x305519), (RESOLVE, 0x305537), (HIT, 0x305571),
            (STRIKE, 0x30559F), (CLEAR, 0x3055E2), (0x3055F0, 0x3056CD), (EXPLODE, 0x305732), (0x305740, 0x305807),
            (0x305940, 0x30594D), (0x305EA0, 0x305F4C), (0x305F50, 0x305FBE), (0x305FC0, 0x306024), (0x306030, 0x3063D2),
            (SHOW, 0x306480), (0x306490, 0x306703), (PRESS, 0x306792), (COME, 0x30681A), (CLEAR_SET, 0x306844),
            (0x3068E0, 0x306933), (0x306980, 0x306A6A), (0x306A70, 0x306B60)),
    entry=TICK,
    told=1.0,
    # a time of 24 days and more; a set without a trap; and one that is in it, among those of which the oldest is asked
    untold=frozenset((0x304F83, 0x304FA9, 0x304FBB, 0x3068E7, 0x3068FE, 0x306909)),
    setup=SETUP,
    extra=EXTRA,
    room=live.ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 525, "the built exe's traps are the original's")
