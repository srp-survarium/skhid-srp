#!/usr/bin/env python3
"""Whether a player's tick, what an input makes them do and what a fall does to them are in the built exe (patches 487 to 489)
as the original's: calls of both on this machine's CPU (calls_026g.py):

    python check_player_tick_026g.py <the 0.26g survarium.exe> [--patched exe] [--cases n] [--seed n]

A case is a player with two guns and a battery, whom the world takes through a few steps, each with the inputs that came for it
and before and after its bodies go. They run, crouch, jump and fall, turn, press every key, spot others and use things, change
what they hold, may not hold it, carry more, are hurt, land at every speed, kill themselves and die. Compared are all that is told on the way (the
clips, the hands, the inventory, the physics world, who hears them), where they are to go and where they stand, and all of the
player after it, with what their match is told of hits and deaths. What else goes on in a tick has checks of its own, and is a
stand-in here: the clips themselves, what is held, the things in the inventory, the physics world and the effects.

A step that ends no tick leaves how fast a player is said to be (patch 168, docs/notes/fall_damage.md "A part of a tick"): the
original is told so first."""
import struct

import calls_026g as calls
import check_body_026g as body
import check_match_statistics_026g as statistics
import check_player_events_026g as events
import check_player_hit_026g as hit
import check_posture_026g as posture
from calls_026g import COPY, Check, Program
from check_gun_026g import COUNT, DOES, ENTRY, HELD, NUMBERS, OF_A_GUN, WANTED, WEIGHT, WEIGHT_DIRTY, WOUNDED, stands_in
from check_gun_numbers_026g import ACTIONS, ALIVE, INVENTORY, KEPT, MODEL, WEAPON, floats, patched, word
from check_carried_026g import HOLDER_TABLE, thing
from check_player_hit_026g import WORLD
from check_player_numbers_026g import LIST, LISTS
from check_posture_026g import NOW, OF_A_BATTERY, OF_A_CALL, PLAYING, STATES, Moving

STEPS, TICKS, STANDS, APPLIES, HANDS, LANDS = 0x2DA9A0, 0x2DAA60, 0x2D93A0, 0x2D86E0, 0x2D7650, 0x2D8220
#: how fast is too fast to land, and up to where it does nothing; so much to each leg; how fast they went
FATAL, HARMLESS, HURTS, HOW_FAST = 0x30C, 0x310, 0x314, 0x334
# a player's, past what the checks before this one have
PLACE, OWNER, RECEIVER, CORE, USED, SPAWNED, INPUT, JUMP, DYING, CHOOSES, SPOTTED, PHYSICS, WHERE, FEET, EYE, YAW, HIT_MODEL, AIR, \
    WHEN_MOVED = 0x114, 0x110, 0x118, 0x120, 0x134, 0x328, 0x32C, 0x338, 0x33D, 0x33E, 0x348, 0x350, 0x40C, 0x43C, 0x44C, 0x490, \
    0x498, 0x304, 0xF270
PLAYER_SIZE = 0x760
#: a match's: the inputs of each place, a list the oldest of which is its second word; how far it has been
INPUTS, INPUTS_SIZE, BEEN_AT = 0x2FCC, 0x480, 0x18FC4
#: an input that waits: the next one, its turn and keys, its time
NODE_TURN, NODE_TIME, NODE_SIZE = 8, 0x20, 0x28
# of what is held: whether it moves with the clips, whether one throws with it; its item, and that one's slot
MOVES, LETS_THROW, ITEM, SLOT = 0xD, 0xE, 0x10, 0x264
# an inventory's: its slots, where those of the artefacts begin and how many, which is chosen, and what is carried
SLOTS, ARTEFACTS, CHOSEN, CARRIED = 0x10C, 0x168, 0x170, 0x178
FIRST_GUN, SECOND_GUN = 7, 10
#: the slots of what is at hand, but for the back's; what an item weighs and how it is used, a stack's and a gun's; and the
#: methods of one of no class of its own
AT_HAND, FIRST_POCKET, POCKETS, WEIGHS, USED_AS, IN_HAND, ITEM_SIZE, PLAIN_ITEM = (13, 14, 15, 16, 17, 18, 0, 1, 2, 4, 5, 6), 13, 6, \
    0x218, 0x24C, 2, 0x270, 0xA1395C
# a controller's: its walk and air control, its place, its capsule and which way that stands, what it is told and knows
WALK, STANDS_AT, CAPSULE, UPRIGHT, CROUCHES, JUMPS = 0x20, 0x80, 0x1D0, 0x1F0, 0x200, NUMBERS + 0xC
#: a hit of a ray, and in it whom it met; the groups a ray asks for to use something
HIT_SIZE, MET, TO_USE = 0x28, 0x1C, 0x8A
KEYS = tuple(1 << n for n in (0, 1, 2, 3, 4, 5, 7, 8, 9, 12, 13, 14, 15, 16, 19, 21, 22, 23, 25, 26, 28))
USE, DROP, SUICIDE, SPOT = 1 << 21, 1 << 22, 1 << 24, 1 << 28
SPOTTABLE, HIDES, USABLE = 0x800, (2, 8), 0x80
LOG_SIZE = 0x3000

#: what the stand-ins know of a case, behind what the check of the posture has at a place of its own: when a clip has an event,
#: and up to when they went; whether each tick of them has them chosen again; what may be taken in hand, held and put away, a bit
#: for each thing; what the rays meet
CELLS = posture.FOUND + 0x30
EVENTS, WENT_TO, AGAIN, MAY, RAYS = (CELLS + 4 * n for n in (0, 1, 2, 3, 6))
CELLS_SIZE = 0x20
TAKES, STAYS, GOES = range(3)

#: where the original writes how fast they are, and what does it instead: only at the end of a tick
SAYS_HOW_FAST, SAID, OF_A_TICK = 0x2D9541, bytes.fromhex("D944240C D99B34030000"), calls.FRAME - 0x20

#: what the original asks of a hit that no player is behind, and what does it instead: a battery is spotted by its body too
#: (patch 38, docs/notes/spotting.md); and how long one waits to spot again, where we have no wait
NOT_A_PLAYER, ASKS_MORE, WAITS, WAIT, NO_WAIT = 0x2D8A0F, bytes.fromhex("8B0E 8B490C"), 0x2D87C1, *(
    bytes.fromhex("C7874C030000") + struct.pack("<I", ms) for ms in (3000, 0))
#: the vtables of a battery's body's owner, in a client and in what both of its classes are
BODIES = 0xA043DC, 0xA13EEC

#: the methods of the things that are stand-ins, the last of the program: a slot's place, and by whom it is done
TABLES = {
    "a player": {0x40: events.HIT, 0x44: APPLIES, 0x48: TICKS, 0x4C: "dies"},
    "one who is told": {0x40: events.HIT, 0x44: "is_to_apply", 0x48: "is_to_tick", 0x4C: "dies"},
    "a world": {0x3C: "moves", 0x4C: "looks_along"},
    "what is met": {0: "its_group"},
    "whose it is": {4: "its_geometry", 8: "their_player", 0x10: "no_battery"},
    "who is spotted": {0: "is_spotted", 4: "can_be"},
    "what is used": {0x30: "can_be", 0x38: "is_used_on", 0x3C: "is_used", 0x40: "is_used_no_more"},
    "what they have": {0x2C: "is_pressed", 0x50: "no_battery", 0x58: "its_geometry", 0x64: "their_player"},
}
WORDS = {name: (max(slots) + 4) // 4 for name, slots in TABLES.items()}
OF = {}
for name in TABLES:
    OF[name] = OF_A_TICK - 4 * sum(WORDS.values()) + 4 * sum(WORDS[other] for other in OF)
#: what is held, whatever it is: how it says that one sprints or crouches with it is its own
HOLDS = {0: "may_be_taken", 4: "may_stay", 0xC: "looks_up", 0x10: "is_theirs", 0x14: "is_made_ready", 0x18: "is_taken", 0x1C: "is_put_away",
         0x28: "goes_on", 0x2C: "is_held", 0x30: "can_go"}
#: the game's own, by where it is
INSTEAD = {
    0x39F360: "tree_says", 0x39F690: "tree_is_told", 0x392300: "next_event", 0x3917D0: "clips_go_on", 0x391960: "clips_are_at",
    0x3919E0: "clips_forget", 0x2D9690: "clips_are_chosen", 0x2DA4B0: "has_a_head", 0x2DD8A0: "effects_go_on", 0x2DDA40: "effects_are",
    0x2DC390: "whose_geometry", 0xEB5B0: "frees",
    0x2D1EA0: "rules", 0x32A7A0: "plays",
    0xE5B60: "nothing",                       # the glows of a patch ask for their effects at the first tick
}


def says(name, number, *what, takes=0, then=""):
    """A stand-in that writes down what it is told: what is in `eax`, `ecx`, ..., an argument by its number, or [where] it leads."""
    arg = lambda one: f"[edx + {4 * one + 4}]" if isinstance(one, int) else one
    return f"{name}:\n    mov edx, esp\n    log {number}, {', '.join(map(arg, what))}\n{then}    ret {takes}\n"


#: how large the code is that spots batteries, and where: before the tables
BATTERY_SIZE = 64
SPOTS_BATTERIES = min(OF.values()) - BATTERY_SIZE
#: and where the original's kills get what of their event is ours
FLAGS_OF = SPOTS_BATTERIES - 8

ASM = body.logs(LOG_SIZE) + f"""
rows:                                   ; the 16 floats at eax
    push edx
    push ecx
    mov edx, eax
    mov ecx, 16
.row: log [edx]
    add edx, 4
    loop .row
    pop ecx
    pop edx
    ret
enters:                                 ; (a lock)
    mov eax, 1
leaves:
    ret 4
tree_says:                              ; (a tree, where to, whose)
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    add esi, 0x10
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    ret 12
tree_is_told:                           ; eax: a tree; (whose, a place)
    push esi
    push edi
    log 1, eax, [esp + 12]
    lea edi, [eax + 0x10]
    mov eax, [esp + 16]
    call rows
    mov esi, eax
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    ret 8
next_event:                             ; ecx: the clips
    mov edx, [{EVENTS}]
.later: mov eax, [edx]
    add edx, 4
    cmp eax, [{WENT_TO}]
    jbe .later
    ret
clips_go_on:                            ; esi: the clips; (up to when)
    log 2, [esp + 4]
    mov eax, [esp + 4]
    mov [{WENT_TO}], eax
    ror dword [{AGAIN}], 1
    mov al, [{AGAIN}]
    and al, 1
    ret 4
clips_are_at:                           ; eax: the clips, edx: a place; (whose)
    log 3, [esp + 4]
    mov eax, edx
    call rows
    ret 4
clips_are_chosen:                       ; esi: a player; (when)
    log 4, [esp + 4]
    push dword [esp + 4]
    mov eax, esi
    mov ecx, {HANDS}
    call ecx
    ret 4
is_pressed:                             ; ecx: an item; (whether its key goes down, when)
    mov edx, esp
    movzx eax, byte [edx + 4]
    log 5, ecx, eax, [edx + 8]
    ret 8
whose_geometry:                         ; esi: a list; (a geometry, a cast, an offset)
    mov eax, [esp + 4]
    push dword [eax + 4]
    push 4
    call take
    pop ecx
    pop ecx
    mov [eax], ecx
    mov [esi], eax
    add eax, 4
    mov [esi + 4], eax
    mov [esi + 12], eax
    ret 12
frees:                                  ; (a block, of what, two words of where)
    mov eax, [esp + 4]
    mov dword [eax], 0xDDDDDDDD
    ret 16
looks_along:                            ; ecx: a world; (from, along, how far, a list, what it is, what it meets)
    push ebx
    push esi
    push edi
    lea ebx, [esp + 12]
    mov eax, [ebx + 4]
    log 6, [eax], [eax + 4], [eax + 8]
    mov eax, [ebx + 8]
    log [eax], [eax + 4], [eax + 8], [ebx + 20], [ebx + 24]
    mov esi, [{RAYS}]
    cmp dword [ebx + 24], {TO_USE}
    je .meets                               ; patch 23's reaches further, for what is under the feet: check_use_scan_026g
    log [ebx + 12]
    mov esi, [{RAYS} + 4]
.meets: lodsd
    imul eax, {HIT_SIZE}
    test eax, eax
    jz .nothing
    push eax
    call take
    pop ecx
    mov edi, eax
    mov edx, [ebx + 16]
    mov [edx], eax
    shr ecx, 2
    rep movsd
    mov [edx + 4], edi
    mov [edx + 12], edi
.nothing: pop edi
    pop esi
    pop ebx
    ret 24
moves:                                  ; ecx: a world; (a body, to where)
    log 7, [esp + 4]
    mov eax, [esp + 8]
    call rows
    ret 8
its_group: mov eax, [ecx + 4]
    ret
its_geometry: mov eax, [ecx + 4]
    ret
their_player: mov eax, [ecx + 8]
    ret
no_battery: xor eax, eax
    ret
can_be: mov eax, [ecx + 4]
    ret 4
is_used_on:                             ; ecx: a thing; (its user, when, what they look at)
    mov edx, esp
    log 8, ecx, [edx + 4], [edx + 8], [edx + 12]
    mov eax, [ecx + 8]
    ret 12
is_used:                                ; ecx: a thing; (its user, when)
    mov eax, [esp + 4]
    log 9, ecx, [esp + 8]
    log [eax + 0xC], [eax + 0x10], [eax + 0x14], [eax + 0x18], [eax + 0x1C], [eax + 0x20]
    mov [eax + 4], ecx
    ret 8
is_used_no_more:
    mov eax, [esp + 4]
    log 10, ecx
    mov dword [eax + 4], 0
    ret 4
dies:                                   ; ecx: a player; (when)
    log 11, [esp + 4]
    mov word [ecx + {ALIVE}], 0
    ret 4
is_to_tick:
    mov eax, [esp + 4]
    log 12, eax
    mov [ecx + 0x324], eax
    ret 4
may_be_taken:                           ; ecx: a thing; (a player)
    mov eax, {TAKES}
    jmp may
may_stay: mov eax, {STAYS}
may: call asked
    ret 4
can_go: mov eax, {GOES}
asked: mov eax, [{MAY} + eax * 4]
    shr ecx, 4                          ; a bit for each thing
    shr eax, cl
    and eax, 1
    or eax, 0xAB00
    ret
""" + "".join((
    says("is_to_apply", 13, 0, "[eax]", "[eax + 4]", takes=8).replace("    log", "    mov eax, [edx + 8]\n    log"),
    says("rules", 15, 0, takes=8),
    says("plays", 17, 0, 1, takes=8), says("is_spotted", 18, "ecx", 0, takes=4),
    says("clips_forget", 20, "edx").replace("    mov edx, esp\n", ""), says("has_a_head", 21, "eax"),
    says("effects_go_on", 22, 0, 1, takes=8), says("effects_are", 23, "edi"),
    says("looks_up", 24, "ecx", 0, takes=4), says("is_theirs", 25, "ecx", 0, takes=4), says("is_made_ready", 26, "ecx"),
    says("is_taken", 27, "ecx", 0, takes=4), says("is_put_away", 28, "ecx", 0, takes=4), says("goes_on", 29, "ecx", 0, takes=4),
    says("is_held", 30, "ecx"),
)) + events.FLAGS + f"""times {FLAGS_OF - calls.DATA} - ($ - $$) db 0
    jmp near flags_of
times {SPOTS_BATTERIES - calls.DATA} - ($ - $$) db 0
spots_batteries:                        ; esi: what is met; edi: who looks
    mov ecx, [esi]
    mov ecx, [ecx + 12]
    cmp dword [ecx], {BODIES[0]:#x}
    je .is
    cmp dword [ecx], {BODIES[1]:#x}
    je .is
    jmp {NOT_A_PLAYER + len(ASKS_MORE):#x}
.is: lea esi, [ecx - 4]
    push edi
    mov ecx, esi
    call can_be
    test al, al
    jz .not
    push edi
    mov ecx, esi
    call is_spotted
    jmp 0x2D888F
.not: jmp 0x2D8A8F
    times {BATTERY_SIZE} - ($ - spots_batteries) db 0
""" + "".join(
    "    dd " + ", ".join(str(slots.get(4 * n, "nothing")) for n in range(WORDS[name])) + "\n" for name, slots in TABLES.items()) + f"""
    cmp byte [ebp + 16], 0              ; the original's of a step after the bodies went: whether it ends a tick
    je .part
    fld dword [esp + 12]
    fstp dword [ebx + {HOW_FAST}]
.part: jmp {SAYS_HOW_FAST + len(SAID)}
"""


class Flesh(hit.Target):
    """The body of a player who is there already, whose brain a shot of their own reaches and whose legs a fall."""

    names = ["brain", "infection", "pain", "right_foot", "left_foot", "body", "head"]

    def __init__(self, whose):
        self.rng, self.program, self.player, self.kit = whose.rng, whose.program, whose.player, whose.kit
        self.kinds, self.resources, self.effect, self.model = [hit.RANGED, hit.BLUNT], [], 0, whose.wounds
        self.parts = [self.program.put(bytes(body.PART)) for _ in self.names]
        self.poke(self.model + body.OWNER, self.player)
        self.poke(self.model + body.PROTECTOR, self.model)
        self.poke(self.model + body.TICKED, 0, body.NONE, 0)
        self.poke(self.model + body.DURATIONS, *(1000,) * body.AFFECTS)
        self.poke(self.model + body.PARTS, len(self.parts), calls.UNTOUCHED, self.parts[0], self.parts[-1])
        for at, after, name in zip(self.parts, self.parts[1:] + [0], self.names):
            self.make_part(at, after, name)
        for part in self.parts:
            self.is_hit_by(part)


def turned(rng):
    """A place: where, and three rows of how it faces."""
    x, y, z, w = (rng.gauss(0, 1) for _ in range(4))
    size = 2 / (x * x + y * y + z * z + w * w)
    return ((1 - size * (y * y + z * z), size * (x * y + z * w), size * (x * z - y * w)),
            (size * (x * y - z * w), 1 - size * (x * x + z * z), size * (y * z + x * w)),
            (size * (x * z + y * w), size * (y * z - x * w), 1 - size * (x * x + y * y)),
            tuple(rng.uniform(-300, 300) for _ in range(3)))


def rows(place):
    return b"".join(floats(*row, 1.0 if n == 3 else 0.0) for n, row in enumerate(place))


class Living(Moving):
    """A player whom the world takes along."""

    def begins(self, program):
        super().begins(program)
        assert program.put(bytes(CELLS_SIZE)) == CELLS

    def body(self):
        super().body()
        self.wounds = self.program.put(bytes(body.BODY))
        self.is_at(self.player, (MODEL, word(self.wounds)))
        self.flesh = Flesh(self)

    def cell(self, at, *values):
        """What a stand-in knows, before the first call."""
        self.is_at(at, (0, struct.pack(f"<{len(values)}I", *values)))

    def __init__(self, rng, program):
        super().__init__(rng, program)
        player, put = self.player, program.put
        for kind in body.OURS:                                              # a wound's healing asks for two more of them
            program.write(self.kit + kind * 4, 0)
            program.write(self.kit + LISTS + kind * LIST + 4, 0)
        self.place = rng.randrange(3)
        self.now = rng.randrange(1000, 1 << 23)
        self.keys = 0
        self.second = put(bytes(WEAPON))
        self.far = [tuple(rng.uniform(-300, 300) for _ in range(3))]
        self.tree = put(word(1000) + bytes(12) + rows(self.near(turned(rng))))
        self.hit_body = put(bytes(16))
        self.world = put(word(OF["a world"]))
        self.spots, self.uses = self.things_to_spot(), self.things_to_use()
        self.sees = self.near(turned(rng))
        self.is_at(player, (0, word(OF["a player"])), (PLACE, bytes((self.place,))), (RECEIVER, word(events.IS_HIT_TABLE)), (CORE, word(WORLD)),
                   (0x324, word(self.now)), (JUMP, word(rng.randrange(13))), (PHYSICS, word(self.world)), (WHERE, rows(self.near(turned(rng)))),
                   (EYE, rows(self.sees)), (YAW, floats(rng.uniform(-9, 9))), (AIR, floats(rng.uniform(0, 3))),
                   (HIT_MODEL, word(put(bytes(0x12C) + word(self.hit_body)))))
        dims = rng.uniform(0.2, 0.5), rng.uniform(0.2, 0.6)
        self.is_at(self.controller, (STANDS_AT, rows(self.near(turned(rng)))), (CAPSULE, floats(dims[0], dims[1], dims[0])), (UPRIGHT, word(1)))
        self.is_at(self.weapon, (ITEM, word(hit.GUN)), (SLOT, word(rng.choice((FIRST_GUN, SECOND_GUN)))),
                   (ITEM + WEIGHS, floats(rng.uniform(0, 9))), (ITEM + USED_AS, word(IN_HAND)), (ITEM + KEPT, word(1000)),
                   (ITEM + ENTRY, word(self.entries + 4)))
        for one in self.items:
            self.is_at(one, (0, word(PLAIN_ITEM)), (WEIGHS, floats(rng.uniform(0, 0.5))))
        # one or two: what is chosen is one of them, or there is nothing in the hands of who puts a battery down
        guns = dict(zip(rng.sample((FIRST_GUN, SECOND_GUN), rng.choice((1, 2, 2))), rng.sample((self.weapon, self.second), 2)))
        for slot, gun in guns.items():
            self.is_at(self.inventory, (SLOTS + 4 * slot, word(gun + ITEM)))
        self.is_at(player, (WOUNDED, word(HOLDER_TABLE)))
        self.has_things(rng.choice(list(guns)))
        self.is_told()

    def has_things(self, chosen):
        """What is in the slots at hand, and those for artefacts, if any."""
        rng = self.rng
        artefacts = rng.choice((0, 0, 1, 2))
        first = FIRST_POCKET + POCKETS - artefacts
        for slot in rng.sample(AT_HAND, rng.choice((3, 6, 9))):
            # a pocket has an artefact, or a stack of what one throws or uses; what is worn may have a key too
            made = {0: OF["what they have"], KEPT: 1000, WEIGHS: rng.uniform(0, 3), USED_AS: rng.choice((0, 1, 1, 1)), ENTRY: self.entries,
                    COUNT: struct.pack("<H", rng.choice((0, 1, 3))), 4: int(slot >= first), 8: int(slot >= FIRST_POCKET and rng.random() < 0.5)}
            self.is_at(self.inventory, (SLOTS + 4 * slot, word(self.program.put(thing(ITEM_SIZE, made)))))
        begins = self.inventory + SLOTS + 4 * first if artefacts else 0
        self.is_at(self.inventory, (ARTEFACTS, word(begins) + word(artefacts)), (CHOSEN, word(chosen)))

    def near(self, place):
        """The same, about where they all are."""
        x, y, z = self.far[0] if hasattr(self, "far") else (0, 0, 0)
        near = self.rng.choice((0.02, 0.2, 2))
        return *place[:3], tuple(of + self.rng.uniform(-near, near) for of in (x, y, z))

    def is_told(self):
        """What the stand-ins say from now on."""
        rng, bits = self.rng, lambda: self.rng.getrandbits(32) | self.rng.getrandbits(32)
        times = sorted(self.now + rng.randrange(400) for _ in range(rng.choice((0, 1, 4))))
        self.cell(EVENTS, self.program.put(struct.pack(f"<{len(times) + 1}I", *times, calls.UNTOUCHED | 0xF0000000)), 0, rng.getrandbits(32) & rng.getrandbits(32),
                  bits(), bits(), bits(), self.met(self.uses), self.met(self.spots))

    def met(self, things):
        """What a ray meets of these, the nearest first, all within reach of the eye."""
        rng = self.rng
        met = [patched(bytes(HIT_SIZE), (0, floats(*(of + rng.uniform(-1.1, 1.1) for of in self.sees[3]))), (MET, word(rng.choice(things))))
               for _ in range(rng.choice((0, 1, 2, 4)))]
        return self.program.put(word(len(met)) + b"".join(met))

    def thing_met(self, group, geometry=0, player=0, whose=0):
        put = self.program.put
        whose = whose or put(word(OF["whose it is"]) + word(geometry) + word(player))
        return put(word(OF["what is met"]) + word(0xAB0000 | group) + word(0) + word(whose))

    def things_to_spot(self):
        """Players and other things that one spots, that nobody spots any more, and what hides them."""
        rng, put = self.rng, self.program.put
        someone = [put(word(OF["who is spotted"]) + word(0xAB00 | seen)) for seen in (0, 1, 1)]
        player = put(bytes(0x11C) + word(OF["who is spotted"]) + word(rng.choice((0xAB00, 0xAB01))))
        whom = lambda one: put(word(0) + word(one))
        battery = put(bytes(0x54) + word(OF["who is spotted"]) + word(rng.choice(BODIES)))
        return [self.thing_met(SPOTTABLE, player=player), self.thing_met(SPOTTABLE), self.thing_met(SPOTTABLE | rng.choice(HIDES)),
                *(self.thing_met(SPOTTABLE, geometry=whom(one)) for one in rng.sample((*someone, 0), 2)),
                self.thing_met(SPOTTABLE | HIDES[1], whose=battery + 0x58),
                *(self.thing_met(group) for group in HIDES), self.thing_met(rng.choice((10, 0x10)))]

    def things_to_use(self):
        """What can be used and what cannot now, and what is in the way."""
        rng, put = self.rng, self.program.put
        things = [put(word(OF["what is used"]) + word(0xAB00 | can) + word(0xAB00 | rng.choice((0, 1)))) for can in (0, 1)]
        self.used = things
        return [*(self.thing_met(USABLE, geometry=put(word(0) + word(thing))) for thing in things), *(self.thing_met(group) for group in HIDES),
                self.thing_met(0x10)]

    def is_made(self):
        super().is_made()
        rng, program = self.rng, self.program
        program.op(COPY, ecx=WEAPON // 4, esi=self.weapon, edi=self.second)
        program.write(self.second + SLOT, rng.choice((FIRST_GUN, SECOND_GUN)))
        for at, value in ((self.player + PLAYING, self.tree), (WORLD + INPUTS, 0), (self.weapon + DOES, self.states[posture.IDLE])):
            program.write(at, value)
        self.match = hit.Match(rng, program, self.player, self.place)
        program.call(body.START, self.now, edi=self.wounds)

    def another(self):
        """An input: how they turn, and the keys they hold."""
        rng = self.rng
        half = lambda: rng.choice((0, 0, 0x8000, rng.randrange(0x3400), 0x8000 | rng.randrange(0x3400)))
        if rng.random() < 0.7:
            self.keys ^= sum(rng.sample(KEYS, rng.choice((1, 1, 2, 5))))
        if rng.random() < 0.05:
            self.keys ^= SUICIDE
        if rng.random() < 0.3:
            self.keys |= rng.choice((USE, SPOT, DROP))
        return word(half() | half() << 16) + word(self.keys)

    def changes(self):
        """Something else is so."""
        rng, program, player = self.rng, self.program, self.player
        held = lambda: rng.choice((self.weapon, self.weapon, self.second, self.battery))
        for at, value in rng.sample((
                (player + HELD, held()), (player + HELD, held()), (player + WANTED, held()), (player + WANTED, held()),
                (self.moves + NOW, rng.choice(STATES)), (self.moves + NOW, STATES[2]), (self.moves + NOW, STATES[2]),
                (player + ALIVE, rng.choice((0, 1, 1, 0x101, 0x10001))), (player + USED, rng.choice((0, *self.used))),
                (player + SPOTTED, rng.choice((0, 40, 50, 5000))),
                (player + JUMP, rng.randrange(13)), (self.controller + JUMPS, rng.choice((0, 1))), (self.controller + JUMPS, 1),
                (self.controller + CROUCHES, sum(rng.choice((0, 1)) << 8 * n for n in range(3))), (self.controller + CROUCHES, 0x10100),
                (self.wounds + posture.BROKEN, rng.randrange(3) | rng.randrange(3) << 8), (player + HOW_FAST, struct.unpack("<I", floats(rng.choice((0, 0.0005, 2))))[0]),
                (self.inventory + CARRIED, rng.choice((0, self.battery))), (self.inventory + CARRIED, self.battery),
                (self.inventory + WEIGHT_DIRTY, 1), (self.inventory + WEIGHT, struct.unpack("<I", floats(rng.uniform(0, 90)))[0]),
                (self.weapon + 0xC, rng.getrandbits(32) & 0x01010101), (self.battery + 0xC, rng.getrandbits(32) & 0x01010101),
                (player + WHEN_MOVED, OF_A_CALL), (player + SPAWNED, self.now + 50),
                *((MAY + 4 * n, rng.getrandbits(32)) for n in range(3)), (AGAIN, rng.getrandbits(32))), rng.choice((1, 2, 4))):
            program.write(at, value)

    def step(self):
        """A step of the world, with the inputs for it, and some that are done or not yet to be."""
        rng, program, player = self.rng, self.program, self.player
        elapsed = rng.choice((50, 50, 50, 50, 17, 1000))
        end = self.now + elapsed
        times = [end if rng.random() < 0.3 else self.now + rng.randrange(1, elapsed + 1) for _ in range(rng.choice((0, 1, 1, 2)))]
        times += [self.now - rng.randrange(100) for _ in range(rng.choice((0, 0, 1)))] + [end + 50] * rng.choice((0, 0, 1))
        after = 0
        for time in sorted(set(times), reverse=True):
            after = program.put(patched(bytes(NODE_SIZE), (0, word(after)), (NODE_TURN, self.another()), (NODE_TIME, word(time))))
        lists = program.put(word(0) + word(after))
        program.write(WORLD + INPUTS, lists - self.place * INPUTS_SIZE)
        program.write(WORLD + BEEN_AT, end + rng.choice((-1000, -20, 0, 1000)))
        program.call(STEPS, elapsed, end, 1, ecx=player)
        program.dump("walk", "how far their body is to go", 0x20, esi=self.controller + WALK)
        self.stands()
        if rng.random() < 0.4:                                              # the clips go on, and so do the bodies
            self.pours(self.tree + 0x10, rows(self.near(turned(rng))))
        if rng.random() < 0.7:
            self.pours(self.controller + STANDS_AT, rows(self.near(turned(rng))))
        program.call(STANDS, elapsed, end, rng.choice((1, 1, 0xABCDEF01, 0, 0xABCDEF00)), ecx=player)
        self.stands()
        program.dump("moved", "who waited for them to have moved", 4, esi=player + WHEN_MOVED)
        self.now = end

    def stands(self):
        self.program.dump("stands", "where their body stands", 0x40, esi=self.controller + STANDS_AT)

    def is_kept(self):
        program = self.program
        program.dump("log", "all that is told", LOG_SIZE, esi=body.LOG)
        program.dump("told", "who hears of it", 0x10, esi=posture.TOLD)
        self.match.dump()
        for of, what, at, size in (("player", "the player", self.player, PLAYER_SIZE), ("inventory", "what they have", self.inventory, 0x190),
                                   ("wounds", "their wounds", self.wounds, body.BODY), ("controller", "their body", self.controller, 0x210),
                                   ("tree", "where their clips have them", self.tree, 0x50),
                                   *(("part", "a part of their body", part, body.PART) for part in self.flesh.parts),
                                   *(("hearer", "who hears them", one, 0x10) for one in self.hearer)):
            program.keep(of, what, at, size)


def made(rng, what):
    program = Program(what)
    one = Living(rng, program)
    one.is_made()
    return one, program


def of_steps(rng):
    """The world goes on, and they with it."""
    one, program = made(rng, "a player who goes")
    for _ in range(rng.choice((2, 3))):
        one.changes()
        one.step()
    one.is_kept()
    return program


def of_inputs(rng):
    """One input after another, whenever."""
    one, program = made(rng, "a player who does")
    for _ in range(5):
        one.changes()
        program.call(APPLIES, one.now, program.put(one.another()), ecx=one.player)
        if rng.random() < 0.3:
            one.now += 50
            program.call(TICKS, one.now, ecx=one.player)
    one.is_kept()
    return program


def of_hands(rng):
    """What is in their hands goes on, however it is."""
    one, program = made(rng, "a player's hands")
    for last in (False,) * 7 + (True,):
        one.changes()
        if last and rng.random() < 0.5:                                     # nothing at all: nobody who goes on has that
            program.write(one.player + WANTED, 0)
        program.call(HANDS, one.now, eax=one.player)
        program.dump("hands", "what they hold, and are to", 8, esi=one.player + HELD)
    one.is_kept()
    return program


def of_landings(rng):
    """They come down, one fall after another."""
    one, program = made(rng, "a player who lands")
    harmless = rng.uniform(5, 12)
    fatal = harmless + rng.uniform(1, 9)
    for at, value in ((FATAL, fatal), (HARMLESS, harmless), (HURTS, rng.uniform(0.1, 5))):
        program.write(one.player + at, struct.unpack("<I", floats(value))[0])
    for _ in range(4):
        speed = rng.choice((harmless, fatal, 0.0, rng.uniform(0, harmless), *(rng.uniform(harmless, fatal) for _ in range(3)), rng.uniform(fatal, 60)))
        program.call(LANDS, speed, ecx=one.player)
    one.is_kept()
    return program


def of_asked(rng):
    """A step of a player who is only told of their ticks and inputs; or one in no match."""
    one, program = made(rng, "a player who is told")
    program.write(one.player, OF["one who is told"])
    if rng.random() < 0.3:
        program.write(one.player + CORE, 0)
    for _ in range(3):
        one.step()
    one.is_kept()
    return program


CHECK = Check(
    kinds=((of_steps, 0.4), (of_inputs, 0.3), (of_hands, 0.15), (of_landings, 0.08), (of_asked, 0.07)),
    own={**posture.CHECK.own, "wounds": [body.PROTECTOR + at + 4 * n for at in (0x28, 0x108) for n in range(4)], "stands": (0x3C,), "controller": (STANDS_AT + 0x3C,)},      # a place's fourth float, that nobody reads
    ported=((HANDS, 0x2D77BC), (0x2D7990, 0x2D7B68), (LANDS, 0x2D84B1), (0x2D86A0, 0x2D86DB), (APPLIES, 0x2D8AC8), (0x2D8AD0, 0x2D8BAC), (0x2D8BB0, 0x2D8ED7),
            (0x2D8EE0, 0x2D9058), (0x2D9060, 0x2D939F), (STANDS, 0x2D956D), (0x2D95B0, 0x2D9687), (STEPS, 0x2DAA54), (TICKS, 0x2DAB6C),
            (0x2DC4B0, 0x2DC550)),
    entry=TICKS,
    told=1.0,
    untold=frozenset((
        0x2D79D9, 0x2D7A1F, 0x2D7A5B, 0x2D7B48, 0x2D9214, 0x2D9323, 0x2D935D,  # a product with 0, and sums with one
        0x2D9299,                                                         # both ways go on alike
        0x2D8B30, 0x2D8B7E, 0x2D9095, 0x2D93EC,                           # whoever lets a tree of clips go last: never a tick
        0x2D913A, 0x2D952F, 0x2D963A,                                     # a step of more than 2^31 ms
    )),
    patched=((SAYS_HOW_FAST, SAID, b"\xE9" + struct.pack("<i", OF_A_TICK - SAYS_HOW_FAST - 5) + b"\x90" * 5),
             (WAITS, WAIT, NO_WAIT), statistics.goes(events.KNOWS_KILLS[0], FLAGS_OF, events.KNOWS_KILLS[1]), (NOT_A_PLAYER, ASKS_MORE, b"\xE9" + struct.pack("<i", SPOTS_BATTERIES - NOT_A_PLAYER - 5))),
    both=statistics.CHECK.both,
    setup=posture.CHECK.setup + body.empty_log(LOG_SIZE) + hit.NO_STATISTICS + "    mov dword [0x870114], enters\n    mov dword [0x8700CC], leaves\n"
    + "".join(stands_in(at, by) for at, by in INSTEAD.items())
    + "".join(f"    mov dword [{table + at:#x}], {by}\n" for table in (OF_A_GUN, OF_A_BATTERY) for at, by in HOLDS.items()),
    extra=posture.CHECK.extra + ASM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 489, "a player's tick, what an input makes them do and what a fall does to them are the original's")
