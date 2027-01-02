#!/usr/bin/env python3
"""Patches 515 and 516 (batteries and their containers, in Rust over crates/game-core): of the original exe and of the built
one, on this machine's CPU (calls_026g.py):

    python check_battery_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a battery that lies in the physics world, is in a container or in somebody's hands. They look at it, take it, carry
it while its clips tell when they are over, take another thing in hand, die, put it into a container or let it fall, where it
follows its body; and another battery is loaded from what is saved of it, and goes on. Or a player looks at a container and
uses it. Compared after every step are the battery and what is done with it, and in the end the player with their kit, the
containers, the world's list of ticks, the bodies, who listens to clips, and all that was told on the way: the physics world,
the rule, the statistics, the world's events and the clips.

The strikes with one are ours alone (patch 143, check_battery_hit_026g.py): nobody presses their key here. How a world has
the containers is check_batteries_026g.py's."""
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import BYTE, COPY, COPY_AT, Check, Program
from check_body_026g import LOG, empty_log, logs
from check_carried_026g import EXTRA as OF_A_PLAYER, HOLDER_TABLE, TICKED, WORKS, Player, thing
from check_grenades_026g import BODY_TABLE, BONE, FLESH, GOES, LIES, OBJECT, OBJECT_TABLE, TIME, TURNS, WHERE, numbers, place
from check_gun_026g import CLIP_OVER, HEARD, HEARD_SIZE, LISTENING, MALLOC, OWN as OF_A_GUN, SUBSCRIBE, TYPE_NAME, UNSUBSCRIBE, stands_in
from check_player_numbers_026g import LINK
from check_traps_026g import eye_of
from check_usables_026g import PHYSICS_TELLS, Area, a_physics_world

CAN_TAKE, CAN_HOLD, GIVE, TAKE, LET_GO = 0x300D40, 0x300D70, 0x300B00, 0x300B20, 0x300F40
PLACE, STAND, ENTER, LEAVE, PICKED_UP, FALLS, DROP, FOLLOW = 0x300A20, 0x3009B0, 0x300900, 0x300690, 0x300CE0, 0x300DC0, 0x300E50, 0x301140
TICK, CAN_GO, IS_CARRIED, SAVE, LOAD, FOUND = 0x301240, 0x301270, 0x3018C0, 0x301470, 0x301660, 0x301C40
CAN_USE, USE_INFO, USE_BEGINS, USE_GOES_ON, USE_ENDS, IS_AT = 0x300710, 0x300770, 0x3007E0, 0x300830, 0x2F85B0, 0x2F8440
CAN_USE_IT, ITS_INFO, ITS_USE_BEGINS, ITS_USE_GOES_ON = 0x31CB10, 0x31CBB0, 0x31CC40, 0x31CCF0
#: usable_objects_detection_distance, the game's setting of how far a use reaches, m: 2 in the exe, 1.8 in a game
USE_REACH = 0xA710D8
#: the original's: what puts what is done with one together; its body comes and goes; its container is told to take it
MAKE, BODY_COMES, BODY_GOES, PUT_IN = 0x301920, 0x301CB0, 0x301DB0, 0x300F20
#: the engine's that a case has stand-ins for: how long a clip is, a bone of the battery's, the world's events; and the physics
#: world's, but for how fast something moves between two places
CLIP_TIME, ITS_BONE, NEW_EVENT, FILES_EVENT = 0x30D750, 0x3013E0, 0x2D43B0, 0x2D0A60
UPDATES, ADDS, REMOVES, SPEEDS = 0x0750F0, 0x0758B0, 0x075A60, 0x075220

# a battery's
BATTERY, USER_OF, USABLE, SPOTTABLE, STATES, NOW, SHOWN_TO, CONTAINER, CLIPS = 0x2D0, 0x8, 0x14, 0x54, 0x170, 0x178, 0x1A4, 0x1A8, 0x1AC
PHYSICS_OF, BURDEN, SAFE, TRANSFORM, DRAWN, MIDDLE, SPEED, FLESHED, RULE, NODE, INSERTED = \
    0x1B0, 0x1B4, 0x1C4, 0x204, 0x244, 0x284, 0x290, 0x2A8, 0x2AC, 0x2B0, 0x2C8
#: what is done with one: its kind, its clips and the one it waits for, and all of it
KIND, HAS_CLIPS, AWAITED, STATE, IS_CARRY = 0x20, 0xC8, 0xCC, 0xEC, 3
# a player's: as who uses something, what they hold and will hold, their keys, whether they live, what calls when they move
USER, USER_SIZE, HELD, PENDING, KEYS, ALIVE, MOVED = 0x130, 0x2C, 0x128, 0x12C, 0x330, 0x33C, 0xF270
STRIKES = 1 << 27
#: an inventory's: its slots, the one chosen, the battery; and how broken the arms of a body are, and its legs before them
SLOTS, SELECTED, CARRIED, WOUNDS = 0x10C, 0x170, 0x178, 0x388
PROFILE, KITS, KIT_SIZE, TEAM = 0x6B8, 0xF4, 0x704, 0x45EC
# a world's
PLAYERS, PLAYS, STATISTICS, ITEMS_IN_USE = 0x18458, 0x18FD8, 0x18FA8, 0x18840 + 6 * 0x10
# a rule's, and a container's as what is used
ITEMS, CONTAINERS, CORE, OPEN, A_RULE = 0x110, 0x130, 0x158, 0x160, 0x164
STORED, ITS_TEAM, ITS_RULE, A_CONTAINER = 0x148, 0x158, 0x160, 0x168
#: a clip's: how many keep it; how one stands: that it may be put away; what a body in Bullet knows of its weight
CLIP_KEPT, PUTS_AWAY, WEIGHS, ACTIVE, SLOW_FOR = 0xDC, 0x2B, 0x110, 0xE4, 0xE8
#: the player's way to stand is the lobby's here, the eighth, which nobody leaves: check_posture_026g.py has the others
POSTURES = 8

AT = calls.EXTRA + 0x100
SLOT = {name: AT + at for name, at in {"battery": 0, "usable": 0xD0, "spottable": 0x120, "rule": 0x130, "statistics": 0x150,
                                       "clips": 0x160,
                                       "held": 0x180, "posture": 0x1F8, "physics": 0x218}.items()}
#: the case's own calls: a clip of the carrier's tells something; they move; what is in a list; by which groups a shape is in the
#: physics world; and what the next bones are
CLIP, MOVES, SAYS, THERE, BONES, LOG_SIZE = AT + 0x280, AT + 0x290, AT + 0x2A0, AT + 0x2B0, AT + 0x2C0, 0x1800
TABLES = {
    "battery": {0: CAN_TAKE, 4: CAN_HOLD, 0x10: GIVE, 0x14: TAKE, 0x1C: LET_GO, 0x24: PLACE, 0x2C: TICK, 0x30: CAN_GO,
                0x50: "no",
                0x58: SAVE, 0x5C: LOAD, 0x64: IS_CARRIED, 0x68: "no", 0x70: "no", 0x9C: "enters", 0xA0: "leaves", 0xA4: STAND,
                0xA8: "its_bone", 0xAC: BODY_COMES, 0xB0: BODY_GOES, 0xB4: "drops", 0xB8: PUT_IN, 0xBC: "is_picked_up",
                0xC0: "is_taken_out", 0xC4: FOLLOW},
    "usable": {0x40: USE_ENDS, 0x44: IS_AT, 0x48: "puts_in"},
    "spottable": {0: FOUND},
    "rule": {0x1C: "rule_hears"},
    "statistics": {0xC: "counts"},
    "clips": {0: "clips_get", 4: "clips_start", 0xC: "clips_stop", 0x14: "clips_save", 0x18: "clips_load"},
    "held": {0x50: "sprints", 0x68: "no", 0x70: "no"},
    "posture": {0x18: "no"},
    "physics": {0x20: UPDATES, 0x2C: ADDS, 0x38: REMOVES, 0x5C: SPEEDS},
}


def table(name, slots):
    return (f"times {SLOT[name] - AT:#x} - ($ - own) db 0\n"
            f"    dd {', '.join(str(slots.get(slot, 'nothing')) for slot in range(0, max(slots) + 4, 4))}\n")


EXTRA = OF_A_PLAYER + f"""
align 0x100
own:
{"".join(table(name, slots) for name, slots in TABLES.items())}
times {CLIP - AT:#x} - ($ - own) db 0
    jmp clip
align 16
    jmp moves
align 16
    jmp says
align 16
    jmp there
align 16
bones: times 32 dd 0
{logs(LOG_SIZE)}
{PHYSICS_TELLS}
{LISTENING}
adds: log 4, ecx, [esp + 4], [esp + 8], [esp + 12]
    ret 12
removes: log 5, ecx, [esp + 4], [esp + 8]
    ret 8
no: xor eax, eax
yes: ret
sprints: mov eax, [ecx + 4]
    ret
enters: log 6, ecx
    jmp {ENTER}
leaves: log 7, ecx
    jmp {LEAVE}
drops: log 8, ecx
    jmp {DROP}
is_picked_up: log 9, ecx
    jmp {PICKED_UP}
is_taken_out: log 10, ecx
    mov dword [ecx + {CONTAINER}], 0
    ret
puts_in:                                ; as the container's own does it, which has room here
    log 11, ecx, [esp + 4]
    mov edx, [esp + 4]
    mov eax, [ecx + {STORED + 4}]
    mov [eax], edx
    add dword [ecx + {STORED + 4}], 4
    ret 4
rule_hears: mov eax, [esp + 8]          ; (what, of what, when)
    log 12, ecx, [esp + 4], [eax], [eax + 4], [esp + 12]
    ret 12
counts: log 13, ecx, [esp + 4], [esp + 8], [esp + 12], [esp + 16]
    ret 16
clips_get: log 14, [esp + 4]
    ret 4
clips_start: log 15, [esp + 4]
    ret 4
clips_stop: movzx eax, byte [esp + 4]
    log 16, eax
    ret 4
clips_save: log 17, [esp + 4], [esp + 8]
    ret 8
clips_load: log 18, [esp + 4], [esp + 8], [esp + 12]
    ret 12
new_event: mov eax, event
    ret
files_event: log 20, edx, [eax], [eax + 0x18], [eax + 0x24]
    ret
takes_long: movss xmm0, [.long]
    ret
.long: dd 1.5
bone:                                   ; edi: a player, (where to, a name)
    mov edx, [esp + 8]
    mov eax, [edx + 4]
    and eax, 0xFFFFFF                   ; six letters and their end
    log 21, edi, [edx], eax
    mov edx, bones
    jmp is_there
its_bone:                               ; ecx: a battery, (where to, a name)
    mov edx, [esp + 8]
    mov eax, [edx + 4]
    and eax, 0xFFFFFF
    log 22, ecx, [edx], eax
    mov edx, bones + 64
is_there:
    push esi
    push edi
    mov edi, [esp + 12]
    mov eax, edi
    mov esi, edx
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    ret 8
clip:                                   ; (a battery, an event, which of its clips it waits for, whether it is that)
    push edi
    mov ecx, [esp + 8]
    mov eax, [ecx + {NOW}]
    mov edi, [esp + 12]
    mov edx, 0x77                       ; a clip of another's
    test eax, eax
    jz .told
    cmp dword [eax + {KIND}], {IS_CARRY}
    je .told
    mov ecx, [esp + 16]
    mov [eax + {AWAITED}], cl
    cmp dword [esp + 20], 0
    je .told
    mov eax, [eax + {HAS_CLIPS}]
    mov edx, [eax + ecx * 4]
.told: mov [edi + 4], edx
    mov dword [edi + 0x24], 0x7F7F7F7F
    push edi
    push {CLIP_OVER}
    call tells
    pop edi
    ret 16
moves:                                  ; ecx: a player: what waits for that, once
    mov eax, [ecx + {MOVED}]
    test eax, eax
    jz .nobody
    and eax, -2
    lea edx, [ecx + {MOVED + 8}]
    push edx
    call [eax + 4]
    pop edx
.nobody: ret
says:                                   ; what is in the list ecx
    log 23
    mov edx, [ecx]
.one: cmp edx, [ecx + 4]
    je .all
    log [edx]
    add edx, 4
    jmp .one
.all: ret
event: times 10 dd 0
{live.MEMORY}"""
STANDS_IN = {MALLOC: "malloc", TYPE_NAME: "yes", SUBSCRIBE: "subscribes", UNSUBSCRIBE: "unsubscribes",
             CLIP_TIME: "takes_long",
             BONE: "bone", ITS_BONE: "its_bone", NEW_EVENT: "new_event", FILES_EVENT: "files_event", UPDATES: "updates",
             ADDS: "adds", REMOVES: "removes"}


def near(rng, at, most=2.4):
    """Somewhere about a place."""
    return [part + rng.uniform(-most, most) / 1.5 for part in at]


def turned(rng):
    """A place that only turns and moves things: between two such the physics world knows how something moved."""
    return eye_of(rng)[0]


class Scene(Player):
    """A player and another in a match with a rule, two containers and a physics world."""

    def __init__(self, rng, program):
        assert program.put(bytes(HEARD_SIZE)) == HEARD
        super().__init__(rng, program)
        self.rng, self.now, put = rng, 50 * rng.randrange(1, 1 << 20), program.put
        at, which = struct.unpack_from("<2B", program.things, self.at + 0x114 - calls.FRAME - calls.THINGS)
        self.profile = self.kit - KITS - which * KIT_SIZE
        self.teams()
        self.other = put(thing(0x98, {0xD0: 1000, 0x108: HOLDER_TABLE, 0x114: bytes((n := (at + 1) % 3, 0))}, 0xD0)) - 0xD0
        self.program.fill(self.other + USER, thing(USER_SIZE, {0: self.other}))
        places = bytearray(0x30 * 3)
        struct.pack_into("<I", places, 0x30 * at + 4 * which, self.at)
        struct.pack_into("<I", places, 0x30 * n, self.other)
        places[0x30 * at + 0xC] = which
        first = put(bytes(places))
        self.physics = a_physics_world(program, SLOT["physics"])
        self.hands = [put(thing(0x10, {0: SLOT["held"], 4: rng.choice((0, 0, 0, 1))})) for _ in range(2)]
        self.selected = rng.randrange(8)
        self.alive = True
        for where, value in ((self.at + OBJECT, OBJECT_TABLE), (self.at + USER, self.at), (self.at + HELD, self.hands[0]),
                             (self.at + PENDING, self.hands[0]), (self.at + KEYS, rng.getrandbits(32) & ~STRIKES),
                             (self.at + TIME, self.now), (self.inventory + SELECTED, self.selected),
                             (self.inventory + SLOTS + 4 * self.selected, rng.choice((0, self.hands[1] + 0x10))),
                             (self.world + STATISTICS, rng.choice((0, put(struct.pack("<I", SLOT["statistics"])))))):
            program.fill(where, struct.pack("<I", value))
        program.fill(self.world + PLAYERS, struct.pack("<2I", first, first + len(places)))
        program.fill(self.world + PLAYS, struct.pack("<I", 1 << at | 1 << n))
        self.stands = turned(rng)
        program.fill(self.at + WHERE, self.stands)
        #: what calls when they move is far behind a player: no room is taken for it
        self.pours(self.at + MOVED, bytes(0x14))
        self.rule = put(thing(A_RULE, {0: SLOT["rule"], CORE: self.world, OPEN: bytes((rng.choice((0, 1, 1, 1)),))}))
        self.clips = [put(thing(0xE0, {CLIP_KEPT: 9})) for _ in range(6)]
        self.told = put(bytes(0x28))
        self.containers = [Container(self, team) for team in (0, 1)]
        self.lists(CONTAINERS, [one.at for one in self.containers])
        self.bones()

    def pours(self, to, made):
        self.program.op(COPY, ecx=len(made) // 4, edi=to, esi=self.program.put(made))

    def lists(self, at, those):
        first = self.program.put(struct.pack(f"<{len(those)}I", *those))
        self.program.fill(self.rule + at, struct.pack("<2I", first, first + 4 * len(those)))

    def bones(self):
        self.pours(BONES, turned(self.rng) + turned(self.rng))

    def teams(self):
        """The player's team is past all of their kits."""
        end = calls.FRAME + calls.THINGS + len(self.program.things)
        assert end <= self.profile + TEAM
        self.program.put(bytes(self.profile + TEAM + 4 - end))
        self.team = self.rng.randrange(2)
        self.program.fill(self.profile + TEAM, struct.pack("<I", self.team))

    def passes(self):
        self.now += self.rng.choice((50, 50, 50, 50, 0, 1000))
        self.program.write(self.at + TIME, self.now)

    def looks(self):
        """What they look at is about as far as one reaches, or not."""
        rng, feet = self.rng, struct.unpack_from("<3f", self.stands, 0x30)
        eyes = [rng.uniform(-0.5, 0.5) for _ in range(3)]
        self.pours(self.at + USER + 0xC, struct.pack("<6f", *eyes, *near(rng, (a + b for a, b in zip(feet, eyes)))))

    def dies(self):
        self.alive = False
        self.program.write(self.at + ALIVE, 0)

    def changes(self):
        """Their arms and legs, and what they have in hand."""
        rng = self.rng
        self.program.write(self.body + WOUNDS, rng.randrange(3) | rng.choice((0, 0, 0, 1, 2)) << 8)
        self.holds(rng.choice(self.hands))

    def holds(self, item, pending=None):
        self.program.write(self.at + HELD, item)
        self.program.write(self.at + PENDING, item if pending is None else pending)

    def dump(self):
        super().dump()
        program = self.program
        for one in self.containers:
            one.dump()
        for who in (self.at, self.other):
            program.keep("user", "a player who uses something", who + USER, USER_SIZE)
        program.keep("hands", "what a player has in hand", self.at + HELD, 8)
        program.keep("carried", "which battery a player has", self.inventory + CARRIED, 4)
        program.dump("moved", "what waits for a player to move", 0x14, esi=self.at + MOVED)
        program.keep("ticks", "the world's list of ticks", self.world + ITEMS_IN_USE, 0x10)
        program.keep("heard", "who listens to clips", HEARD, HEARD_SIZE)
        program.dump("told", "all that is told", LOG_SIZE, esi=LOG)


def a_usable(at, table_, area, put):
    """What is used, for what has it within itself at `at`: nobody uses it."""
    loaded = at + 0x14
    return {0: table_, 8: struct.pack("<3I", loaded, loaded, loaded + 0x14), 0x38: put(struct.pack("<I", area.at)), 0x3C: 1}


class Container:
    """A team's, with room for more than a match has."""

    def __init__(self, scene, team):
        rng, program = scene.rng, scene.program
        self.program, self.team, self.count, put = program, team, 0, program.put
        self.area = Area(rng, program, 1, (0x10, 1))
        self.at = put(bytes(A_CONTAINER))
        self.slots = put(b"", 4 * 8)
        program.fill(self.at, thing(A_CONTAINER, {
            **a_usable(self.at, SLOT["usable"], self.area, put), STORED: struct.pack("<2I", self.slots,
                                                                                     self.slots), ITS_TEAM: team,
            ITS_RULE: scene.rule}))

    def has(self, batteries):
        self.count = len(batteries)
        self.program.fill(self.slots, b"".join(struct.pack("<I", one) for one in batteries))
        self.program.fill(self.at + STORED + 4, struct.pack("<I", self.slots + 4 * len(batteries)))

    def dump(self):
        self.program.call(SAYS, ecx=self.at + STORED)
        self.program.keep("container", "a container", self.at, A_CONTAINER)
        self.area.dump(THERE)


class Battery:
    """One of the rule's, as it is made: in no world, in no container, in nobody's hands."""

    def __init__(self, scene, burden):
        self.scene, rng, program = scene, scene.rng, scene.program
        self.program, put = program, program.put
        #: which container has it, and who is taking it
        self.container, self.users = None, []
        self.area = Area(rng, program, 1, (0x10, 1))
        self.flesh = put(thing(FLESH, {
            LIES: place(rng), ACTIVE: rng.choice((1, 1, 2, 4, 5)), SLOW_FOR: rng.uniform(0, 3), WEIGHS: (numbers(rng, 3, 1.0) + bytes(4)) * 3,
            GOES: numbers(rng, 3, 9.0), TURNS: numbers(rng, 3), WEIGHS + 0x50: numbers(rng, 7, 2.0)}))
        self.body = put(thing(0x20, {0: BODY_TABLE, 0x14: self.flesh}))
        postures = put(bytes(0x30 * POSTURES))
        for n in range(POSTURES):
            after = postures + 0x30 * (n + 1) if n + 1 < POSTURES else 0
            program.fill(postures + 0x30 * n, thing(0x30, {0: SLOT["posture"], 4: after, 0x20: n, PUTS_AWAY: bytes((rng.choice((1, 1, 0)),))}))
        self.posture = postures + 0x30 * (POSTURES - 1)
        self.clips = put(thing(0x60, {0: SLOT["clips"], 0x18: postures, 0x20: self.posture, 0x4C: scene.at}))
        self.at = put(bytes(BATTERY))
        usable = self.at + USABLE
        program.fill(self.at, thing(BATTERY, {
            0: SLOT["battery"], 4: scene.world, SPOTTABLE: SLOT["spottable"], SHOWN_TO: rng.randrange(4), CLIPS: self.clips,
            PHYSICS_OF: scene.physics, BURDEN + 8: burden, BURDEN + 0xC: rng.uniform(-0.5, 0.5), SAFE: place(rng),
            TRANSFORM: place(rng), DRAWN: place(rng), MIDDLE: numbers(rng, 3, 0.5), SPEED: numbers(rng,
                                                                                                   6), FLESHED: self.body,
            RULE: scene.rule, NODE: self.at, NODE + 4: FOLLOW, NODE + 0x10: 0xFFFFFFFF, NODE + 0x14: b"\xFF",
            **{USABLE + at: value for at, value in a_usable(usable, SLOT["usable"], self.area, put).items()}}))
        for _ in range(rng.choice((0, 0, 1, 2))):                            # what else slows them so
            program.call(LINK, ecx=put(struct.pack("<2IIf", 0, 0, burden, rng.uniform(-0.5, 0.5))), edx=scene.kit)
        of = [put(struct.pack("<6I", *rng.sample(scene.clips, 6))) for _ in range(3)]
        program.call(MAKE, of[0], 1.0, of[1], of[2], 1.0, eax=self.at)

    # where it is

    def lies(self):
        self.program.call(ENTER, self.program.put(place(self.scene.rng)), ecx=self.at)

    def is_in(self, container, others):
        """It is in a container from the start, among others."""
        those = [*others, self.at]
        self.scene.rng.shuffle(those)
        container.has(those)
        self.container = container
        self.program.fill(self.at + CONTAINER, struct.pack("<I", container.at))

    # what happens to it

    def falls_on(self):
        """The physics world had its body, which may be under all of the map; then a tick."""
        scene, rng = self.scene, self.scene.rng
        if rng.random() < 0.8:
            lies = bytearray(place(rng))
            struct.pack_into("<f", lies, 0x34, rng.choice((rng.uniform(-300, 300), rng.uniform(-300, 300), -128.0, 5.0, 5.0)))
            scene.pours(self.flesh + LIES, bytes(lies))
            scene.pours(self.flesh + GOES, numbers(rng, 7, 9.0))
        scene.passes()
        self.program.call(TICKED, 50, scene.now, 1, eax=NODE, ecx=self.at)

    def is_wanted(self):
        scene, program, rng = self.scene, self.program, self.scene.rng
        if rng.random() < 0.5:
            program.write(scene.at + USER + 4, rng.choice((self.at + USABLE, *(one.at for one in scene.containers))))
        program.gives(program.call(CAN_TAKE, scene.at, ecx=self.at), "whether it can be taken", BYTE)
        program.gives(program.call(CAN_HOLD, scene.at, ecx=self.at), "whether it can be held", BYTE)

    def is_taken(self):
        self.scene.holds(self.at)
        self.program.call(GIVE, self.scene.at, ecx=self.at)
        self.program.call(TAKE, ecx=self.at)
        self.users = []

    def clip_tells(self):
        rng = self.scene.rng
        self.program.call(CLIP, self.at, self.scene.told, rng.randrange(4), rng.random() < 0.7)
        self.program.dump("event", "what a clip is told to do then", 4, esi=self.scene.told + 0x24)

    def goes_on(self):
        """A tick in the hands."""
        scene, program = self.scene, self.program
        scene.passes()
        if scene.rng.random() < 0.6:
            scene.bones()
        program.call(TICK, ecx=self.at)
        program.gives(program.call(CAN_GO, ecx=self.at), "whether something else can be in the hands", BYTE)
        program.gives(program.call(IS_CARRIED, ecx=self.at), "whether it is carried", BYTE)
        program.dump("state", "what is done with it", STATE - 0x18, kind=COPY_AT, eax=self.at + NOW)

    def is_let_go(self, for_good=1):
        self.program.call(LET_GO, 0xAB00 | for_good, ecx=self.at)

    def is_looked_at(self):
        scene, program = self.scene, self.program
        user, usable = scene.at + USER, self.at + USABLE
        program.gives(program.call(CAN_USE, user, ecx=usable), "whether one can use it", BYTE)
        program.gives(program.call(USE_INFO, user, ecx=usable), "what it says")

    def is_used(self):
        """They begin to take it, and maybe another does too."""
        scene, program, usable = self.scene, self.program, self.at + USABLE
        self.is_let_be()
        self.users = scene.rng.choice(([scene.at], [scene.at], [scene.at, scene.other], [scene.other, scene.at]))
        for who in self.users:
            program.call(USE_BEGINS, who + USER, scene.now, ecx=usable)
        scene.looks()
        program.gives(program.call(USE_GOES_ON, scene.at + USER, scene.now, 0, ecx=usable), "whether a use goes on", BYTE)

    def is_let_be(self):
        for who in self.users:
            self.program.call(USE_ENDS, who + USER, ecx=self.at + USABLE)
        self.users = []

    def is_seen(self):
        self.program.dump("battery", "a battery", BATTERY, esi=self.at)

    def is_somewhere(self):
        room = self.program.put(b"", 0x40)
        self.program.gives(self.program.call(PLACE, room, ecx=self.at), "where it is")
        self.program.keep("place", "where a battery is", room, 0x40)

    def dump(self):
        self.area.dump(THERE)
        self.program.keep("battery", "a battery", self.at, BATTERY)
        self.program.keep("body", "a battery's body", self.body, 0x18)
        self.program.keep("flesh", "a battery's Bullet body", self.flesh, 0x180)


LYING, STORED_IN, HAD = "it lies there", "it is in a container", "somebody has it"


def goes_on(rng, scene, one, where, steps, ends=True):
    """A battery's life from `where`: where it is in the end."""
    program = scene.program
    for _ in range(steps):
        what = rng.random()
        if rng.random() < 0.15:
            program.call(FOUND, scene.at, ecx=one.at + SPOTTABLE)
        if rng.random() < 0.15:
            one.is_somewhere()
        if where == HAD:
            if what < 0.35:
                one.clip_tells()
            if what < 0.1 and scene.alive:
                scene.holds(one.at, rng.choice(scene.hands))
            elif what > 0.9 and scene.alive:
                scene.dies()
            one.goes_on()
            if 0.6 < what < 0.72 or not scene.alive:
                into = rng.choice((None, None, *scene.containers)) if scene.alive else None
                if into:                                                     # their use of it began, and their hands are free
                    program.write(scene.at + USER + 4, into.at)
                    program.write(one.at + CONTAINER, into.at)
                elif rng.random() < 0.3:                                     # or of the one that they do not put it into
                    program.write(one.at + CONTAINER, scene.containers[0].at)
                    program.write(scene.at + USER + 4, scene.containers[1].at)
                one.is_let_go()
                scene.holds(scene.hands[0])
                where, one.container = STORED_IN if into else LYING, into
        elif where == LYING and (what < 0.4 or not scene.alive):
            one.falls_on()
            if rng.random() < 0.4:
                program.call(MOVES, ecx=scene.at)
                program.write(scene.at + MOVED, 0)
        elif what < 0.6 or not scene.alive:
            scene.changes()
            one.is_looked_at()
            one.is_wanted()
        else:
            if where == LYING:
                one.is_used()
                one.is_wanted()
            if where == STORED_IN or what > 0.7:
                one.is_taken()
                where = HAD
        one.is_seen()
    if ends and where == HAD and rng.random() < 0.2:                         # who has it is taken out of the world
        one.is_let_go(0)
    return where


def begins(rng, scene, one):
    """Where it is at first."""
    where = rng.choice((LYING, LYING, STORED_IN, HAD))
    if where == LYING:
        one.lies()
    else:
        others = [scene.program.put(b"\0" * 16) for _ in range(rng.choice((0, 1, 3)))]
        one.is_in(rng.choice(scene.containers), others)
        if where == HAD:
            one.is_taken()
    return where


def reaches(rng, program):
    """How far a use reaches is a setting of the game's, which it may have otherwise than the exe: every row says how far."""
    reach = rng.choice((2.0, 2.0, 1.8, 1.0, 3.5, 0.25))
    program.write(USE_REACH, struct.unpack("<I", struct.pack("<f", reach))[0])


def of_a_battery(rng):
    program = Program("a battery")
    reaches(rng, program)
    scene = Scene(rng, program)
    one = Battery(scene, rng.choice((4, 5, WORKS)))
    scene.lists(ITEMS, [one.at])
    goes_on(rng, scene, one, begins(rng, scene, one), rng.choice((4, 8, 12)))
    one.dump()
    scene.dump()
    return program


def of_a_saved_one(rng):
    """Another's world has it: another battery of the same rule is that."""
    program = Program("a saved battery")
    reaches(rng, program)
    scene = Scene(rng, program)
    one, other = (Battery(scene, WORKS) for _ in range(2))
    scene.lists(ITEMS, [one.at, other.at])
    if rng.random() < 0.5:
        other.lies()
    where = goes_on(rng, scene, one, begins(rng, scene, one), rng.choice((0, 2, 5)), ends=False)
    if where == HAD and rng.random() < 0.5:                                  # it lies there, or does not yet
        one.goes_on()
    size = 0x100
    saved = program.put(b"", size)                                           # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, size, 0))
    writer = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))
    program.call(SAVE, writer, 0x5AFE, ecx=one.at)
    for who in (scene.at, scene.other):                                      # who uses it there uses nothing here yet
        program.write(who + USER + 4, 0)
        program.write(who + USER + 0x28, 0)
    if where == HAD:                                                         # who loads its user gives it to them
        scene.empty()
        scene.holds(other.at)
        program.write(other.at + USER_OF, scene.at)
        program.write(scene.inventory + CARRIED, other.at)
    if where == STORED_IN:                                                   # and so does who loads its container
        slots = one.container.slots
        scene.pours(slots, struct.pack("<I", other.at))
        program.write(one.container.at + STORED + 4, slots + 4)
    reader = program.put(struct.pack("<3I", saved, saved, size))
    program.call(LOAD, reader, 0x10AD, rng.randrange(1 << 16), ecx=other.at)
    other.container, other.users = one.container, one.users if where == LYING else []
    goes_on(rng, scene, other, where, rng.choice((1, 2, 5)))
    program.keep("saved", "a saved battery", saved, size)
    program.keep("saved", "how long a saved battery is", packet, 16)
    program.keep("reader", "how much a battery reads", reader, 12)
    for each in (one, other):
        each.dump()
    scene.dump()
    return program


def of_a_container(rng):
    """Who looks at a container and uses it."""
    program = Program("a container")
    reaches(rng, program)
    scene = Scene(rng, program)
    battery = program.put(bytes(BATTERY))
    for one in scene.containers:
        one.has([program.put(b"\0" * 16) for _ in range(rng.choice((0, 1, 3)))])
    user, used = scene.at + USER, None
    for _ in range(rng.choice((6, 12))):
        scene.changes()
        scene.looks()
        has = rng.random() < 0.5
        program.write(scene.inventory + CARRIED, battery if has else 0)
        one = rng.choice(scene.containers)
        program.gives(program.call(CAN_USE_IT, user, ecx=one.at), "whether one can use a container", BYTE)
        program.gives(program.call(ITS_INFO, user, ecx=one.at), "what a container says")
        program.gives(program.call(ITS_USE_GOES_ON, user, scene.now, 0, ecx=one.at), "whether a container's use goes on",
                      BYTE)
        # own ones take what is carried, the others give what they have
        if has if one.team == scene.team else one.count:
            if used:
                program.call(USE_ENDS, user, ecx=used.at)
            scene.passes()
            program.call(ITS_USE_BEGINS, user, scene.now, ecx=one.at)
            program.dump("hands", "what a player has in hand", 8, esi=scene.at + HELD)
            used = one
    program.keep("battery", "a battery", battery, BATTERY)
    scene.dump()
    return program


CHECK = Check(
    kinds=((of_a_battery, 0.5), (of_a_saved_one, 0.35), (of_a_container, 0.15)),
    own={"heard": OF_A_GUN["heard"], "state": frozenset((8, 0x10, 0x14))},
    ported=((LEAVE, 0x300702), (CAN_USE, 0x30075F), (USE_INFO, 0x3007D0), (USE_BEGINS, 0x300825), (USE_GOES_ON, 0x3008FB),
            (ENTER, 0x3009A4), (STAND, 0x300A02), (PLACE, 0x300AE4), (TAKE, 0x300CD0), (PICKED_UP, 0x300D20), (CAN_TAKE,
                                                                                                               0x300D94),
            (FALLS, 0x300E44), (DROP, 0x300F1C), (LET_GO, 0x301132), (FOLLOW, 0x301237), (TICK, 0x301260), (CAN_GO, 0x30129D),
            (SAVE, 0x301657), (LOAD, 0x3018B1), (FOUND, 0x301C95), (BODY_COMES, 0x301DD2), (CAN_USE_IT, 0x31CBA7), (ITS_INFO,
                                                                                                                    0x31CC3B),
            (ITS_USE_BEGINS, 0x31CCE2), (ITS_USE_GOES_ON, 0x31CDA7), (0x31CDF0, 0x31CE2E), (0x344730, 0x344985), (0x344A70,
                                                                                                                  0x344E32), (0x344E40, 0x344F56)),
    entry=TICK,
    told=1.0,
    # of a time of 24 days and more
    untold=frozenset((0x344B60,)),
    setup=live.SETUP + empty_log(LOG_SIZE) + "    mov dword [0x1F1D9C4], bones\n" + "".join(stands_in(at, by) for at,
                                                                               by in STANDS_IN.items()),
    extra=EXTRA,
    room=live.ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 515, "the built exe's batteries are the original's")
