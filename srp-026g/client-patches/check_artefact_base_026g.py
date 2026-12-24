#!/usr/bin/env python3
"""Patch 502 (what every artefact does alike, in Rust over crates/game-core) of the original exe and of the built one, on
this machine's CPU (calls_026g.py):

    python check_artefact_base_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is an artefact, in a container of an anomaly or in its player's inventory: it grows, is taken, pressed, ticked, given
back, shown, or saved and loaded into another one, by a player who may die on the way. Its kind is a made one, which keeps
what it is told with the artefact's state at that moment. Compared are every answer, the artefacts, what their kind was
told, the inventory, and the effects that they refer to.

A press of several of a kind is another thing in ours (patch 54): check_artefacts_026g.py has it."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_carried_026g import INVENTORY, Player, thing
from check_player_numbers_026g import LINK, LIST, LISTS

TICK, PRESS, TAKEN, REMOVED, GROW, END, TIME, SAVE, LOAD, SHOWN = (
    0x313200, 0x313300, 0x313470, 0x313490, 0x3134C0, 0x313530, 0x313640, 0x313670, 0x313760, 0x313880)
AWAY, GROWING, GROWN, PASSIVE, ACTIVE, ORPHANED = range(6)
#: what changes how long one cools
COOLS = 38
#: an artefact; after its own, what its kind was told, and what its kind says of the end of its active
SIZE, HEARD, OVER = 0x300, 0x2F8, 0x2FC
SLOT = 0x10C
#: the made kind, another one, how much of what was saved a load left, and whether an effect ended
KIND, OTHER_KIND, UNREAD, ENDED = calls.EXTRA, calls.EXTRA + 0x90, calls.EXTRA + 0x120, calls.EXTRA + 0x130


def told(place, takes):
    """A function of the made kind: (this, ..), which takes that many bytes off."""
    return f"""
told_{place:x}h:
    mov edx, [ecx + {HEARD}]
    inc dword [edx]
    mov eax, [edx + 4]
    keep {place}
    keep [ecx + 280h]
    keep [ecx + 28Ch]
    keep [ecx + 260h]
""" + "".join(f"    keep [esp + {4 + n}]\n" for n in range(0, takes, 4)) + f"""
    mov [edx + 4], eax
    movzx eax, byte [ecx + {OVER}]
    ret {takes}
"""


TOLD = {0x78: 8, 0x7C: 0, 0x80: 4, 0x84: 0, 0x88: 0, 0x8C: 0}
TABLE = "\n".join(f"    dd {at}" for at in (
    *(0,) * 10, 0x243590, 0, TAKEN, REMOVED, *(0,) * 16, *(f"told_{place:x}h" for place in TOLD)))
EXTRA = f"""
%macro keep 1
    imul eax, eax, 1000193h
    xor eax, %1
%endmacro
{TABLE}
{TABLE}
unread:                                 ; the reader ecx, the packet edx
    mov eax, [ecx]
    add eax, [edx + 12]
    sub eax, [ecx + 4]
    ret
align 16
    mov eax, [ecx + 8]                  ; the answer ecx
    ret
""" + "".join(told(*one) for one in TOLD.items())


def lay(program, at, made):
    """A thing's bytes, in room that was put before."""
    start = at - calls.FRAME - calls.THINGS
    program.things = program.things[:start] + made + program.things[start + len(made):]


class Artefact:
    #: the parts of it that anybody reads: (first, size)
    SPANS = ((0, SIZE),)

    def room(self):
        return self.program.put(b"", sum(self.SPANS[-1]))

    def own(self, rng):
        """What its kind has in it, by where it is."""
        return {HEARD: self.heard, OVER: rng.choice((0, 1))}

    def __init__(self, rng, player, state, held, slot, resource=None, stack=None, kind=KIND, item=1):
        self.player, self.program = player, player.program
        program = self.program
        self.stack = rng.random() < 0.7 if stack is None else stack
        count = struct.pack("<H", rng.choice((0, 1, 1, 2, 5))) if self.stack else struct.pack("<f", rng.choice((1.0, 0.3)))
        cooldown = rng.choice((60_000, 45_000, 100, 400_000, rng.randrange(1, 1 << 20)))
        self.heard = program.put(bytes(8))
        self.at = self.room()
        effect, self.cell = an_effect(program, resource) if resource else (0, 0)
        entry = thing(0x230, {0: struct.pack("<H", rng.randrange(1 << 16)), 0x22A: bytes([self.stack])})
        given = {
            0: kind, 0xD0: 5, 0x248: player.world, 0x24C: item, 0x250: player.inventory if held else 0,
            0x254: slot if held else 23, 0x25C: program.put(entry), 0x260: count, 0x270: self.at, 0x274: cooldown,
            0x278: rng.choice((0, 50, 30_000)), 0x27C: struct.pack("<HB", rng.choice((0xFFFF, 0xFFFF, 1, 2)), 0xFF),
            0x280: state, 0x284: b"\xFF", 0x288: rng.choice((0, 1, 50, 60, 130, 5000)),
            0x28C: rng.choice((0, 0, 0, 1, 50, 60, 130, rng.randrange(cooldown + 1))), 0x290: resource or 0, 0x294: self.cell,
            0x298: resource or 0, 0x29C: rng.choice((0, 2, 0xFFFFFFFF)), 0x2A0: rng.randrange(1 << 32), **self.own(rng)}
        for first, size in self.SPANS:
            lay(program, self.at + first, thing(size, {at: is_ for at, is_ in given.items() if first <= at < first + size}, first))
        if held:
            program.write(player.inventory + SLOT + 4 * slot, self.at)

    def dump(self):
        self.program.dump("artefact", "an artefact", OVER, esi=self.at)
        self.program.dump("heard", "what its kind was told", 8, esi=self.heard)
        if self.cell:
            self.program.dump("cell", "the count of who refers to its effect", 8, esi=self.cell)


def an_effect(program, resource):
    """An effect that plays, and the cell by which others refer to it."""
    effect = program.put(bytes(0x20))
    cell = program.put(struct.pack("<2I", effect + 4, 5))
    lay(program, effect, thing(0x20, {4: cell, 0x10: resource}))
    return effect, cell


def a_resource(program):
    """The resource of an effect: a client's own, which a world names by its address."""
    return program.put(thing(0x120, {0x118: 0xFFFFFFFF}))


def a_player(rng, program, asked=COOLS, of=Player, numbers=None):
    """One whose kit has some numbers of the kind that is asked for."""
    player = of(rng, program, {asked: rng.choice((0.0, 0.0, -0.25, 0.1)), **(numbers or {})})
    for _ in range(rng.choice((0, 0, 1, 2))):
        program.call(LINK, ecx=program.put(struct.pack("<2IIf", 0, 0, asked, rng.uniform(-0.3, 0.2))), edx=player.kit)
    return player


def dump_player(player):
    player.program.dump("list", "the kit's list of what cools", LIST - LIST % 4, esi=player.kit + LISTS + COOLS * LIST)
    player.program.dump("inventory", "an inventory", INVENTORY[1], esi=player.inventory + INVENTORY[0])


def tick(rng, one, now, dies=0.0):
    passed = rng.choice((50, 50, 60, 130, 1))
    if rng.random() < dies:
        one.program.write(one.player.at + 0x33C, 0)
    one.program.call(TICK, passed, now + passed, ecx=one.at)
    return now + passed


def of_a_life(rng):
    program = Program("an artefact")
    player = a_player(rng, program)
    held = rng.random() < 0.8
    # with its effect playing, or without one, a press plays no other
    resource = a_resource(program) if rng.random() < 0.5 else None
    one = Artefact(rng, player, rng.choice((PASSIVE, PASSIVE, ACTIVE, ACTIVE, ORPHANED) if held else (AWAY, GROWING, GROWN)),
                   held, rng.randrange(14, 18), resource)
    container = program.put(thing(0x70, {0x64: bytes([rng.randrange(256)])}))
    others = [Artefact(rng, player, PASSIVE, True, slot, None, None, *what) for slot, what in (
        (13, (OTHER_KIND, 1)), (18, (KIND, 2))) if rng.random() < 0.3]
    if not held and rng.random() < 0.6:
        program.call(GROW, container, eax=one.at)
    if held and rng.random() < 0.1:
        program.call(END, edi=one.at)
    now, dies = rng.choice((0, 1000, 1 << 30)), rng.choice((0.0, 0.0, 0.2))
    for _ in range(rng.choice((3, 6, 10))):
        what = rng.random()
        if what < 0.25:
            program.call(PRESS, 0xAB00 | rng.choice((1, 1, 1, 0)), now, ecx=one.at)
        elif what < 0.3:
            program.call(REMOVED, ecx=one.at)
        elif what < 0.36:
            program.call(TAKEN, ecx=one.at)
        elif what < 0.45:
            program.write(one.at + OVER, rng.choice((0, 1)))
        elif what < 0.5:
            program.write(one.at + 0x28C, rng.choice((0, 10, 70)))
        else:
            now = tick(rng, one, now, dies)
    told_of(program, one)
    for each in (one, *others):
        each.dump()
    dump_player(player)
    return program


def told_of(program, one):
    """How long its effect plays, and what its cell of the screen says."""
    time, cell = program.put(b"", 16), program.put(b"", 16)
    program.gives(program.call(TIME, time, 0, 0, 0, ecx=one.at + 0x268), "the time of its effect")
    program.dump("time", "the time of its effect", 8, esi=time)
    program.gives(program.call(ENDED, ecx=time), "whether its effect ended", calls.BYTE)
    program.call(SHOWN, cell, ecx=one.at)
    program.dump("cell of the screen", "its cell of the screen", 8, esi=cell)


def of_a_saved_one(rng):
    program = Program("a saved artefact")
    player = a_player(rng, program)
    held, resource, context = rng.random() < 0.8, a_resource(program), rng.random() < 0.6
    state = rng.choice((PASSIVE, PASSIVE, ACTIVE, ACTIVE, ORPHANED) if held else (AWAY, GROWING, GROWN))
    one = Artefact(rng, player, state, held, 13, resource if rng.random() < 0.8 else None)
    # an active one that is loaded without its effect plays it anew: without a resource it has none to play
    other = Artefact(rng, player, rng.choice((AWAY, PASSIVE, ACTIVE)), True, 14, None if state == ACTIVE and not context else resource,
                     one.stack)
    children = program.put(struct.pack("<3I", *(an_effect(program, resource)[0] for _ in range(3))))
    node = 0
    for _ in range(rng.choice((0, 1, 2, 3))):
        playing, _ = an_effect(program, rng.choice((resource, resource, 0)))
        node = program.put(thing(0x50, {0: playing, 0xC: children, 0x4C: node}))
    program.write(player.at + 0x358 + 0x2C, node)
    if state != PASSIVE:
        tick(rng, one, 0, 0.1)
    saved = program.put(b"", 0x40)                                          # room for more than it writes
    packet = program.put(struct.pack("<4I", 0, saved, 0x40, 0))
    writer, reader = program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), program.put(struct.pack("<3I", saved, saved, 0x40))
    program.call(SAVE, writer, writer if context else 0, ecx=one.at)
    program.call(LOAD, reader, reader if context else 0, 0, ecx=other.at)
    program.dump("saved", "the start of a saved artefact", 8, esi=saved)    # ours keeps more of one that works
    program.gives(program.call(UNREAD, ecx=reader, edx=packet), "what is left of a saved artefact")
    for each in (one, other):
        each.dump()
    dump_player(player)
    return program


CHECK = Check(
    kinds=((of_a_life, 0.65), (of_a_saved_one, 0.35)),
    own={},
    ported=((0x313200, 0x313300), (0x313300, 0x313348), (0x313470, 0x313486), (0x313490, 0x3134BE), (0x3134C0, 0x31352B),
            (0x313530, 0x313639), (0x313640, 0x313665), (0x313670, 0x31375B), (0x313760, 0x313873), (0x313880, 0x3138FF)),
    entry=TICK,
    told=1.0,
    untold=frozenset((0x313605, 0x3138B0, 0x3138CE)),                         # a time over 2^31 ms: no artefact has one
    extra=EXTRA,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 502, "the built exe's artefacts are the original's")
