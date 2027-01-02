#!/usr/bin/env python3
"""Patches 513 and 514 (what a player can use, and ammo crates, in Rust): of the original exe and of the built one, on this
machine's CPU (calls_026g.py):

    python check_usables_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is two things that players use, which may share a shape: they come into a physics world and leave it, four players
begin to use them and end it, and one of them is saved and loaded into the other. Or it is an ammo crate and a player at it,
who may be of another team, lets the key go, looks at another thing or stays until they are filled up; the client's crate
too. Compared are every answer, the things with their shapes and users, by which groups a shape is in the physics world, which
each exe makes itself (live_physics_026g.py), and all that the one item of a player's kit was told, whose answers are the
case's (what a crate asks of a whole kit is check_inventory_026g.py's)."""
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import BYTE, COPY, Check, Program
from check_body_026g import LOG, LOG_SIZE, empty_log, logs
from check_carried_026g import EXTRA as OF_A_PLAYER, Player, thing
from check_gun_026g import stands_in

INSERT, REMOVE, PLACE, SAVE, LOAD, RESOLVE = 0x2F8300, 0x2F83C0, 0x2F8440, 0x2F8460, 0x2F84C0, 0x2F8510
BEGIN, END, CAN_USE, USE_INFO, USE, FILLS, CLIENT_FILLS = 0x2F8570, 0x2F85B0, 0x2F8080, 0x2F80C0, 0x2F8120, 0x2F81A0, 0x2954D0
#: a shape with who listens to it, as what is used is listed in it; and a player as who uses something
GEOMETRY_TABLES, GEOMETRY, GHOST, SHAPE, ROOM_OF_USERS = (0xA13428, 0xA13454), 0x24, 0x1C, 0xD0, 20
#: in the physics world's contents: how it knows an object, that this is a ghost, and by which groups it is there
KNOWN, KIND, IS_GHOST, GROUPS = 0xC8, 0xF4, 4, 4
USABLE, USER, USER_SIZE, ACTIONS, PRESSES_USE = 0x40, 0x130, 0x2C, 0x330, 1 << 21
#: a player's team is in their profile, whose kits begin there; a world's players, and which of its places play
PROFILE, KITS, KIT_SIZE, TEAM, PLAYERS, PLAYS = 0x6B8, 0xF4, 0x704, 0x45EC, 0x18458, 0x18FD8
#: before the numbers of a kit are its slots, of which those of the pockets and of what is worn have what a crate asks; the
#: profile's list of what the player owns; and an inventory's slots, and whether it weighs otherwise
KIT_SLOTS, SLOTS, USABLE_SLOTS, OWNED, RECORD, SLOT, DIRTY = 0x5C, 23, (*range(13, 19), 3, 0, 1, 2, 4, 5, 6), 0x1568, 0xB4, 0x10C, 0x184
#: an item, and what it answers a crate, which nobody else reads: whether it lacks any, and whether they own more
ITEM_SIZE, CRATE_SAYS, ANSWERS = 0x290, 0x108, (0x101, 1, 0)

AT = calls.EXTRA + 0x100
CRATE_TABLE, BEGINS, ENDS = AT, AT + 0x50, AT + 0x60
#: the physics world of the case: its own methods
SAYS, WORLD_TABLE, THERE, ITEM_TABLE = AT + 0x80, AT + 0x90, AT + 0xE0, AT + 0xF0
STANDS_IN = {0x101330: "takes", 0x1015E0: "nothing", 0x421E7E: "take",
             0x420F17: "nothing", 0x405FE0: "takes_of", 0x405F60: "nothing"}


def table(at, slots):
    return (f"times {at - AT:#x} - ($ - own) db 0\n"
            f"    dd {', '.join(str(slots.get(slot, 'nothing')) for slot in range(0, max(slots) + 4, 4))}\n")


#: by which groups an object, ecx, is in the physics world's contents, or 0
BY_GROUPS = f"""
there:
    mov eax, [ecx + {KNOWN}]
    test eax, eax
    jz .not
    mov eax, [eax + {GROUPS}]
.not: ret
"""
#: what a physics world is told of the bodies in it, for the log: of a shape's ghost our own is told in another way
PHYSICS_TELLS = f"""
updates:
    mov eax, [esp + 4]
    cmp dword [eax + {KIND}], {IS_GHOST}
    je .ghost
    log 3, ecx, eax
.ghost: ret 4
{BY_GROUPS}"""
EXTRA = OF_A_PLAYER + f"""
align 0x100
own:
{table(CRATE_TABLE, {0x48: FILLS})}
times {BEGINS - AT:#x} - ($ - own) db 0
    jmp begins
align 16
    jmp ends
times {SAYS - AT:#x} - ($ - own) db 0
    jmp says
{table(WORLD_TABLE, {0x20: "updates"})}
times {THERE - AT:#x} - ($ - own) db 0
    jmp there
{table(ITEM_TABLE, {0x40: "filled", 0x44: "lacks"})}
{logs(LOG_SIZE)}
{PHYSICS_TELLS}
begins:                                 ; who uses nothing
    mov eax, [esp + 4]
    cmp dword [eax + 4], 0
    je {BEGIN}
    ret 8
ends:                                   ; who uses this, or nothing
    mov eax, [esp + 4]
    cmp [eax + 4], ecx
    je {END}
    cmp dword [eax + 4], 0
    je {END}
    ret 4
lacks:                                  ; (its slot of a kit, what is owned of it, and room for both answers)
    mov edx, esp
    log 4, ecx, [edx + 4], [edx + 8]
    mov eax, [ecx + {CRATE_SAYS}]
    mov ecx, [edx + 12]
    mov [ecx], al
    mov ecx, [edx + 16]
    mov [ecx], ah
    ret 16
filled: mov edx, esp                    ; (its slot of a kit, what is owned of it)
    log 5, ecx, [edx + 4], [edx + 8]
    ret 8
takes: mov ecx, [esp + 4]
    jmp bump
says:                                   ; what is in the list ecx
    log 6
    mov edx, [ecx]
.one:
    cmp edx, [ecx + 4]
    je .all
    log [edx]
    add edx, 4
    jmp .one
.all: ret
takes_of:                               ; (how many bytes)
    mov ecx, [esp + 4]
    mov ecx, [ecx]
    jmp bump
heaps: times 16 dd 0
{live.MEMORY}"""
SETUP = live.SETUP + empty_log(LOG_SIZE) + "    mov dword [0x1F1D9C4], heaps\n" + "".join(stands_in(at, by) for at,
                                                                             by in STANDS_IN.items())


def a_physics_world(program, table_):
    """One with methods of the case's, whose contents are a real one's."""
    at = program.put(thing(0x40, {0: table_}))
    program.op(COPY, ecx=1, esi=live.WORLD + 0x3C, edi=at + 0x3C)
    return at


class Area:
    """The shape of what players use or step into, as its loading leaves it: in no physics world, with nobody in it."""

    def __init__(self, rng, program, room, groups):
        self.program, put = program, program.put
        self.form = live.Form(rng, program)
        form = self.form.at
        self.object = live.a_ghost(program, form, live.a_place(rng, around=100.0), 0)
        self.ghost = put(thing(GHOST, {0x10: put(thing(0x40, {0xD0: 1000, 0x108: form}, SHAPE)) - SHAPE, 0x18: self.object}))
        listeners = put(b"", 4 * room)
        self.at = put(thing(GEOMETRY, {
            0: struct.pack("<2I", *GEOMETRY_TABLES), 0xC: struct.pack("<3I", listeners, listeners, listeners + 4 * room),
            0x18: self.ghost, 0x20: struct.pack("<2H", *groups)}))

    def dump(self, there):
        self.program.gives(self.program.call(there, ecx=self.object), "by which groups a shape is in the world")
        self.program.keep("object", "where a shape is", self.object + 0x10, 0x40)
        self.program.keep("geometry", "a shape", self.at, GEOMETRY)
        self.program.keep("ghost", "a shape's ghost", self.ghost, GHOST)


class Usable:
    def __init__(self, rng, program, areas):
        self.rng, self.program, self.areas, put = rng, program, areas, program.put
        self.loaded = put(bytes(ROOM_OF_USERS))
        self.at = put(thing(USABLE, {
            8: struct.pack("<3I", self.loaded, self.loaded, self.loaded + ROOM_OF_USERS),
            0x38: put(b"".join(struct.pack("<I", area.at) for area in areas)), 0x3C: len(areas)}))

    def dump(self):
        self.program.keep("usable", "what is used", self.at, USABLE)
        self.program.keep("loaded", "who used it in a loaded world", self.loaded, ROOM_OF_USERS)


def of_usables(rng):
    program = Program("two that are used")
    put, now = program.put, 50 * rng.randrange(1, 1 << 20)
    areas = [Area(rng, program, rng.choice((1, 2)), (0x10, rng.randrange(1, 1 << 16))) for _ in range(3)]
    usables = [Usable(rng, program, rng.sample(areas, rng.choice((1, 1, 2)))) for _ in range(2)]
    physics = a_physics_world(program, WORLD_TABLE)
    users, places = [], bytearray(0x30 * 20)
    for n in rng.sample(range(20), 4):
        at, kit = put(thing(0x98, {0xD0: 1000, 0x114: bytes((n, 0))}, 0xD0)) - 0xD0, rng.randrange(3)
        program.fill(at + USER, thing(USER_SIZE, {0: at, 0x24: rng.uniform(0, 1)}))
        struct.pack_into("<I", places, 0x30 * n + 4 * kit, at)
        places[0x30 * n + 0xC] = kit
        users.append((n, at + USER))
    first = put(bytes(places))
    world = put(thing(PLAYS + 4 - PLAYERS, {
        # one of them may have left the match since: nothing ends their use, and a world still has them as who uses a thing
        PLAYERS: struct.pack("<2I", first, first + len(places)),
        PLAYS: sum(1 << n for n, _ in users if rng.random() < 0.75)}, PLAYERS)) - PLAYERS
    inside, room = [False, False], put(b"", 0x40)
    saved, packet, reader = put(b"", 0x20), put(bytes(16)), put(bytes(12))
    program.fill(packet, struct.pack("<4I", 0, saved, 0x20, 0))
    writer = put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))
    for _ in range(rng.choice((8, 15, 25))):
        which, what = rng.randrange(2), rng.random()
        one = usables[which]
        if what < 0.3:
            program.call(REMOVE, one.at) if inside[which] else program.call(INSERT, one.at, physics)
            inside[which] = not inside[which]
        elif what < 0.7:
            now += rng.choice((0, 50, 1000))
            program.call(BEGINS, rng.choice(users)[1], now, ecx=one.at)
        elif what < 0.85:
            program.call(ENDS, rng.choice(users)[1], ecx=one.at)
        elif what < 0.95:
            program.gives(program.call(PLACE, room, ecx=one.at), "where it is")
            program.dump("place", "a place", 0x40, esi=room)
        else:                                                               # another world has it, whose players use nothing yet
            program.write(packet + 12, 0)
            program.call(SAVE, eax=one.at, edi=writer)
            program.op(calls.COPY, ecx=3, esi=put(struct.pack("<3I", saved, saved, 0x20)), edi=reader)
            for _, user in users:
                program.write(user + 4, 0)
                program.write(user + 0x28, 0)
            other = usables[1 - which]
            program.call(LOAD, eax=other.at, edi=reader)
            program.op(calls.COPY, ecx=2, esi=put(bytes(8)), edi=one.at + 0x30)
            program.write(one.at + 0x28, 0)
            program.call(RESOLVE, ecx=other.at, esi=world)
    for area in areas:
        program.call(SAYS, ecx=area.at + 0xC)                               # who listens to it
        area.dump(THERE)
    for each in usables:
        each.dump()
    for n, user in users:
        program.keep("user", "a player who uses something", user - USER + 0xD0, 0x98)
    for what, at, size in (("what was saved", saved, 0x20), ("how much was saved", packet, 16),
                           ("how much was loaded", reader, 12)):
        program.keep("saved", what, at, size)
    program.dump("told", "all that is told", LOG_SIZE, esi=LOG)
    return program


def of_a_crate(rng):
    program = Program("an ammo crate")
    program.put(bytes(0x10 + KIT_SLOTS & ~0xF))                             # the slots of a kit are right before its numbers
    put, player, now = program.put, Player(rng, program), 50 * rng.randrange(1, 1 << 20)
    profile = struct.unpack_from("<I", program.things, player.at + PROFILE - calls.FRAME - calls.THINGS)[0]
    end = calls.FRAME + calls.THINGS + len(program.things)                  # their team is past all of their kits
    put(bytes(profile + TEAM + 4 - end))
    program.fill(profile + TEAM, struct.pack("<I", rng.randrange(2)))
    # their kit has one thing in it, whose record is past the rest of them too
    slot, record = rng.choice(USABLE_SLOTS), max(0, end - profile - OWNED) // RECORD + 1
    kit = [0xFFFF] * SLOTS
    kit[slot] = 5 << 16 | record
    program.fill(player.kit - KIT_SLOTS, struct.pack(f"<{SLOTS}I", *kit))
    item = put(thing(ITEM_SIZE, {0: ITEM_TABLE, 0xD0: 1000}))
    program.fill(player.inventory + SLOT + 4 * slot, struct.pack("<I", item))
    user = player.at + USER
    program.fill(user, thing(USER_SIZE, {0: player.at, 8: now, 0x24: rng.uniform(0, 1)}))
    program.fill(player.at + ACTIONS, struct.pack("<I", rng.choice((PRESSES_USE, 0xFFFFFFFF, PRESSES_USE,
                                                                    0xFFFFFFFF ^ PRESSES_USE))))
    takes, whose = rng.choice((0, 50, 200, 3000)), rng.choice((0, 1, 2, 3))
    crate = put(thing(0x58, {0: CRATE_TABLE, 0x50: takes, 0x54: whose}))
    # the client's asks who is at the screen: nobody here
    screen = put(thing(0xA0, {0x9C: put(struct.pack("<I", put(bytes(8)))) - 0x53AC}))
    clients = put(thing(0x60, {0x5C: screen}))
    for _ in range(rng.choice((5, 9, 14))):
        what = rng.random()
        if what < 0.3:
            program.write(item + CRATE_SAYS, rng.choice(ANSWERS))
            program.gives(program.call(CAN_USE, user, ecx=crate), "whether it can be used")
        elif what < 0.6:
            program.write(item + CRATE_SAYS, rng.choice(ANSWERS))
            program.gives(program.call(USE_INFO, user, ecx=crate), "what it says")
        elif what < 0.9:
            now += rng.choice((0, 50, 50, takes))
            # al is a yes or a no: the rest of eax is whatever it was
            program.gives(program.call(USE, user, now, rng.choice((crate, crate, crate, crate, 0, clients)), ecx=crate),
                          "whether a use goes on", BYTE)
        elif what < 0.95:
            program.call(FILLS, player.at + 0x108, ecx=crate)
        else:
            program.call(CLIENT_FILLS, player.at + 0x108, ecx=clients)
    program.keep("user", "a player who uses something", user, USER_SIZE)
    program.keep("crate", "a crate", crate, 0x58)
    program.keep("inventory", "whether what they carry weighs otherwise", player.inventory + DIRTY, 4)
    program.dump("told", "all that is told", LOG_SIZE, esi=LOG)
    return program


CHECK = Check(
    kinds=((of_usables, 0.6), (of_a_crate, 0.4)),
    own={},
    ported=((0x2F8080, 0x2F80BE), (0x2F80C0, 0x2F811C), (0x2F8120, 0x2F8191), (0x2F81A0, 0x2F81C7), (0x2954EF, 0x2954FD),
            (0x2F8300, 0x2F83B0), (0x2F83C0, 0x2F8438), (0x2F8440, 0x2F8456), (0x2F8460, 0x2F84BD), (0x2F84C0, 0x2F8501),
            (0x2F8510, 0x2F856C), (0x2F8570, 0x2F85AB), (0x2F85B0, 0x2F8617), (0x2F8620, 0x2F8666)),
    entry=INSERT,
    told=1.0,
    # a time of 24 days and more; and one that is in a list, but behind its end
    untold=frozenset((0x2F816F, 0x2F8181, 0x2F83F4)),
    setup=SETUP,
    extra=EXTRA,
    room=live.ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 513, "the built exe's usable things and ammo crates are the original's")
