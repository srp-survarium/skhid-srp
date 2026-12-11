#!/usr/bin/env python3
"""Run the game's own input lists with patch 318's room, in the original and
in the build (README "Room for a match's inputs").

    python check_input_list_room_026g.py <original survarium.exe>

Requires Python `unicorn`. game_world_core keeps a place's inputs in a list
of 480h bytes, the times of its relayed ones in a list of 190h, and, as its
first member, every place's input events in one list (an event of 1C0h bytes
for each time an input changes), each with a pool over 27 nodes inside the
list; a full pool evicts the list's oldest node for a new one. Each case
runs the game's own code on the lists it builds:

- the vectors' constructors (0x2D41B0, 0x2D4330) and resizes (0x2D4050,
  0x2D41D0) to 20 places: the original's pools are over the 27 nodes inside
  each list; the build's over a room of 128 from the heap, one a list, and
  both return with the same registers;
- nodes taken through the game's allocates (0x1FCB60 an input's, a player's
  or a profile's; 0x1FCB00 a time's), each put at its list's end as the game
  does: the original's 28th is its first again (evicted), the build's first
  128 are 128 nodes of its room and its 129th the first again;
- a resize down to 5 places and to none (the destructors' loops 0x2D4700,
  0x2D4800, after the game's clear): the build frees exactly the rooms of
  the lists destroyed, each once, and leaves their pools over their own 27
  nodes, all free; a resize up again gives new rooms;
- a heap that gives nothing: the build's lists keep the game's 27 and work
  as the original's, with a line in the log (the log counts a repeated line);
- the input events: their constructor 0x2D3BC0, events through the game's
  allocate 0x2D3D70 (the original's 28th its first again, the build's 513th),
  the clear 0x2D3DF0, and pvp_match_core's destructor from its site 0x2D5766
  (after the world core's): the build frees the room once and leaves the pool
  over its own 27, the original and the build go on with the same registers;
  and a heap that gives nothing.

At four stack alignments. Says nothing about what a match plays; the owner's
test does.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_EFLAGS

import patch_026g as base

PLACES = 20
INLINE, ROOM = 27, 128
POOL, NODES = 0x18, 0x48               # a list's pool and the nodes inside it
FREE, HELD, CAPACITY, BUFFER = 0x20, 0x24, 0x28, 0x2C    # the pool's fields
CLEAR = 0x2D53C0                       # eax = the list
# (the vector's constructor (ecx), its resize, a list's bytes, a node's, the allocates (eax = the list))
INPUTS = dict(name="inputs", vector=0x2D41B0, resize=0x2D4050, stride=0x480, node=0x28, allocates=(0x1FCB60,))
TIMES = dict(name="times", vector=0x2D4330, resize=0x2D41D0, stride=0x190, node=0xC, allocates=(0x1FCB00,))
# The world core's input events: one list, the core's first member.
EVENTS_BUILD, EVENT_ALLOCATE, EVENTS_CLEAR = 0x2D3BC0, 0x2D3D70, 0x2D3DF0     # esi / eax / eax = the list
EVENT, EVENT_NEXT, EVENT_PREVIOUS, EVENT_ROOM = 0x1C0, 0x1B4, 0x1B8, 512
CORE_IN_MATCH = 0x1F8                  # pvp_match_core's world core
CORE_DESTROYED, CORE_DESTROYED_NEXT = 0x2D5766, 0x2D576C      # lea edi,[esi+138h] / call 0x321A80
CREATE_FILE, WRITE_FILE, CLOSE_HANDLE, TICK_COUNT = 0x870048, 0x870108, 0x870040, 0x870090
PROCESS_ID, THREAD_ID = 0x8701B8, 0x870118
HEAP_ALLOC, PROCESS_HEAP, HEAP_FREE = 0x87004C, 0x870050, 0x870054
MEMORY, HEAP, STACK, STUBS, STOP = 0x20000000, 0x24000000, 0x21000000, 0x22000000, 0x23000000
REGISTER = {"eax": UC_X86_REG_EAX, "ecx": UC_X86_REG_ECX, "edx": UC_X86_REG_EDX, "esi": UC_X86_REG_ESI,
            "edi": UC_X86_REG_EDI, "ebx": UC_X86_REG_EBX, "ebp": UC_X86_REG_EBP}
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((MEMORY, 0x100000), (HEAP, 0x400000), (STACK, 0x10000), (STUBS, 0x1000), (STOP, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.slots = (CREATE_FILE, WRITE_FILE, CLOSE_HANDLE, TICK_COUNT, PROCESS_ID, THREAD_ID, HEAP_ALLOC,
                      PROCESS_HEAP, HEAP_FREE)
        for n, slot in enumerate(self.slots):
            self.word(slot, STUBS + 0x10 * n)
            emu.hook_add(UC_HOOK_CODE, self.kernel32, begin=STUBS + 0x10 * n, end=STUBS + 0x10 * n)
        for at in (STOP, CORE_DESTROYED_NEXT):
            emu.hook_add(UC_HOOK_CODE, self.on_stop, begin=at, end=at)
        self.next, self.heap, self.ticks = MEMORY, HEAP, 0
        self.rooms, self.freed, self.lines, self.empty_heap = {}, [], [], False

    def kernel32(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        slot = self.slots[(address - STUBS) // 0x10]
        pops, result = 0, 0
        if slot == CREATE_FILE:
            pops, result = 28, 0x1234
        elif slot == WRITE_FILE:
            self.lines.append(bytes(emu.mem_read(args[1], args[2])))
            self.word(args[3], args[2])
            pops, result = 20, 1
        elif slot == CLOSE_HANDLE:
            pops, result = 4, 1
        elif slot == TICK_COUNT:
            self.ticks += 1000
            result = self.ticks
        elif slot == PROCESS_ID:
            result = 4242
        elif slot == THREAD_ID:
            result = 77
        elif slot == PROCESS_HEAP:
            result = 0x5EA0
        elif slot == HEAP_ALLOC:           # HeapAlloc(heap, flags, size), zeroed
            assert args[0] == 0x5EA0 and args[1] == 8, args
            pops = 12
            if not self.empty_heap:
                result, self.heap = self.heap, self.heap + (args[2] + 0xF) // 0x10 * 0x10
                emu.mem_write(result, bytes(args[2]))
                self.rooms[result] = args[2]
        else:                              # HeapFree(heap, flags, memory)
            assert args[0] == 0x5EA0 and args[1] == 0, args
            assert args[2] in self.rooms and args[2] not in self.freed, f"a free of {args[2]:#x}"
            self.freed.append(args[2])
            emu.mem_write(args[2], b"\xDD" * self.rooms[args[2]])     # a read of it after shows
            pops, result = 12, 1
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def on_stop(self, emu, address, size, _):
        self.stopped = True
        emu.emu_stop()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def block(self, size):
        at, self.next = self.next, self.next + (size + 0xF) // 0x10 * 0x10
        self.emu.mem_write(at, bytes(size))
        return at

    def call(self, va, args, align, **regs):
        """Calls `va` (its stack arguments `args`): (EAX, the kept registers)."""
        sp = STACK + 0x8000 - align
        for value in reversed(args):
            sp -= 4
            self.word(sp, value)
        sp -= 4
        self.word(sp, STOP)
        return self.run(va, sp, **regs)

    def run(self, va, sp, **regs):
        """Runs from `va` to a stop: (EAX, the kept registers)."""
        self.stopped = False
        fixed = {name: 0x1000 * (n + 1) for n, name in enumerate(REGISTER)}
        for name, value in {**fixed, **regs}.items():
            self.emu.reg_write(REGISTER[name], value)
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            self.emu.emu_start(va, 0, count=20_000_000)
        except UcError as error:
            raise AssertionError(f"{va:#x} faults at {self.emu.reg_read(UC_X86_REG_EIP):#x}: {error}")
        assert self.stopped, f"{va:#x} did not return"
        return self.emu.reg_read(UC_X86_REG_EAX), tuple(self.emu.reg_read(r) for r in KEPT)

    def pool(self, at, node):
        """(capacity, held, its buffer, its free nodes in order) of the list at `at`."""
        pool = at + POOL
        assert self.read(at + 0x10) == pool
        free, each = [], self.read(pool + FREE)
        while each and len(free) <= 5000:
            free.append(each)
            each = self.read(each)
        return self.read(pool + CAPACITY), self.read(pool + HELD), self.read(pool + BUFFER), free


class Lists:
    """One of game_world_core's vectors of lists, built by the game's code."""

    def __init__(self, game, kind, align):
        self.game, self.kind, self.align = game, kind, align
        self.vector = game.block(0xC + PLACES * kind["stride"])
        game.call(kind["vector"], (), align, ecx=self.vector)
        assert game.read(self.vector) == game.read(self.vector + 4) == self.vector + 0xC

    def resize(self, places):
        if self.kind is INPUTS:
            _, kept = self.game.call(self.kind["resize"], (), self.align, edi=self.vector, ecx=places)
        else:
            _, kept = self.game.call(self.kind["resize"], (places,), self.align, edi=self.vector)
        assert self.game.read(self.vector + 4) == self.vector + 0xC + places * self.kind["stride"]
        return kept

    def at(self, place):
        return self.vector + 0xC + place * self.kind["stride"]

    def pool(self, place):
        """(capacity, held, its buffer, its free nodes in order)."""
        return self.game.pool(self.at(place), self.kind["node"])

    def take(self, place, count, allocate):
        """Takes `count` nodes, each put at the list's end as the game does (0x2D4B0F..0x2D4B41)."""
        game, at, nodes = self.game, self.at(place), []
        for _ in range(count):
            node, _ = game.call(allocate, (), self.align, eax=at)
            assert node, "no node"
            last = game.read(at + 8)
            game.word(at, game.read(at) + 1)
            game.word(node, 0)
            game.word(node + 4, last)
            if game.read(at + 4) == 0:
                game.word(at + 4, node)
            else:
                game.word(last, node)
            game.word(at + 8, node)
            nodes.append(node)
        return nodes

    def clear(self, place):
        self.game.call(CLEAR, (), self.align, eax=self.at(place))


class Events:
    """A pvp_match_core's bytes with its world core's input events, built by the game's code."""

    def __init__(self, game, align):
        self.game, self.align = game, align
        self.match = game.block(CORE_IN_MATCH + NODES + INLINE * EVENT)
        self.at = self.match + CORE_IN_MATCH
        _, self.built = game.call(EVENTS_BUILD, (), align, esi=self.at)

    def pool(self):
        return self.game.pool(self.at, EVENT)

    def take(self, count):
        """Takes `count` events, each put at the list's end (next +1B4h, previous +1B8h)."""
        game, at, events = self.game, self.at, []
        for _ in range(count):
            event, _ = game.call(EVENT_ALLOCATE, (), self.align, eax=at)
            assert event, "no event"
            last = game.read(at + 8)
            game.word(at, game.read(at) + 1)
            game.word(event + EVENT_NEXT, 0)
            game.word(event + EVENT_PREVIOUS, last)
            if game.read(at + 4) == 0:
                game.word(at + 4, event)
            else:
                game.word(last + EVENT_NEXT, event)
            game.word(at + 8, event)
            events.append(event)
        return events

    def clear(self):
        self.game.call(EVENTS_CLEAR, (), self.align, eax=self.at)

    def destroyed(self):
        """pvp_match_core's destructor from its site, the world core's just returned."""
        return self.game.run(CORE_DESTROYED, STACK + 0x8000 - self.align, esi=self.match)


def check(original, built):
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, what
        checks += 1

    for align in range(4):
        for kind in (INPUTS, TIMES):
            name, node = kind["name"], kind["node"]
            stock, ours = Game(original), Game(built)
            both = [Lists(game, kind, align) for game in (stock, ours)]
            kept = [lists.resize(PLACES) for lists in both]
            expect(kept[0] == kept[1], f"{name}: the build's resize returns with the original's registers")
            expect(not stock.rooms and len(ours.rooms) == PLACES and set(ours.rooms.values()) == {ROOM * node},
                   f"{name}: one room of {ROOM} nodes a list ({ours.rooms})")
            for lists, room in zip(both, (INLINE, ROOM)):
                game = lists.game
                for place in range(PLACES):
                    capacity, held, buffer, free = lists.pool(place)
                    inline = lists.at(place) + NODES
                    expect(capacity == room and held == 0, f"{name}: a new pool of {room} ({capacity}, {held} held)")
                    expect(free == [buffer + n * node for n in range(room)], f"{name}: its {room} nodes free in order")
                    expect((buffer == inline) == (game is stock), f"{name}: the pool's nodes ({buffer:#x})")
                    if game is ours:
                        expect(buffer in game.rooms, f"{name}: the build's pool is over a room")
            expect(len({lists.pool(place)[2] for lists in both[1:] for place in range(PLACES)}) == PLACES,
                   f"{name}: each list its own room")

            # Nodes through the game's allocates: the original's 28th is its first again, the build's 129th.
            for allocate in kind["allocates"]:
                for lists, room in zip(both, (INLINE, ROOM)):
                    place = 3
                    nodes = lists.take(place, room + 1, allocate)
                    buffer = lists.pool(place)[2]
                    expect(len(set(nodes[:room])) == room and
                           all(buffer <= at < buffer + room * node and (at - buffer) % node == 0 for at in nodes),
                           f"{name}: {room} nodes of its room")
                    expect(nodes[room] == nodes[0], f"{name}: the node after the {room}th is the first, evicted")
                    expect(lists.game.read(lists.at(place)) == room and lists.pool(place)[1] == room,
                           f"{name}: the list holds {room}")
                    lists.clear(place)
                    expect(lists.game.read(lists.at(place)) == 0 and lists.pool(place)[1] == 0
                           and len(lists.pool(place)[3]) == room, f"{name}: cleared, every node free")

            # Destroyed lists: their rooms freed once, their pools as the game built them.
            stock_lists, our_lists = both
            our_lists.take(7, 40, kind["allocates"][0])
            stock_lists.take(7, 20, kind["allocates"][0])
            rooms = [our_lists.pool(place)[2] for place in range(PLACES)]
            kept = [lists.resize(5) for lists in both]
            expect(kept[0] == kept[1], f"{name}: the resize down returns with the original's registers")
            expect(sorted(ours.freed) == sorted(rooms[5:]), f"{name}: the rooms of the 15 lists destroyed are freed")
            for lists in both:
                for place in range(5, PLACES):
                    capacity, held, buffer, free = lists.pool(place)
                    expect((capacity, held, buffer) == (INLINE, 0, lists.at(place) + NODES)
                           and sorted(free) == [buffer + n * node for n in range(INLINE)],
                           f"{name}: a destroyed list's pool is over its own {INLINE} nodes")
            expect(all(our_lists.pool(place)[2] == rooms[place] for place in range(5)),
                   f"{name}: the lists kept keep their rooms")
            our_lists.resize(PLACES)
            stock_lists.resize(PLACES)
            again = [our_lists.pool(place)[2] for place in range(5, PLACES)]
            expect(all(room in ours.rooms and room not in ours.freed for room in again) and len(set(again)) == 15,
                   f"{name}: lists built again get new rooms")
            for lists in both:
                lists.resize(0)
            expect(sorted(ours.freed) == sorted(ours.rooms) and not stock.freed,
                   f"{name}: with no list left every room is freed, each once")

            # A heap that gives nothing: the game's 27, with a line.
            ours.empty_heap, ours.lines = True, []
            our_lists.resize(2)
            stock_lists.resize(2)
            expect(ours.lines and all(b"input_list_room" in line and b"27" in line for line in ours.lines),
                   f"{name}: a line for the lists without a room ({ours.lines})")
            for lists in both:
                capacity, held, buffer, free = lists.pool(1)
                expect((capacity, buffer, len(free)) == (INLINE, lists.at(1) + NODES, INLINE),
                       f"{name}: without a room the list keeps the game's nodes")
                nodes = lists.take(1, INLINE + 1, kind["allocates"][0])
                expect(nodes[INLINE] == nodes[0], f"{name}: and evicts at the 28th")
            frees = len(ours.freed)
            for lists in both:
                lists.resize(0)
            expect(len(ours.freed) == frees, f"{name}: a list without a room frees nothing")
        # The world core's input events.
        stock, ours = Game(original), Game(built)
        both = [Events(game, align) for game in (stock, ours)]
        expect(both[0].built == both[1].built, "events: the build's constructor returns with the original's registers")
        expect(not stock.rooms and list(ours.rooms.values()) == [EVENT_ROOM * EVENT],
               f"events: one room of {EVENT_ROOM} events ({ours.rooms})")
        for events, room in zip(both, (INLINE, EVENT_ROOM)):
            capacity, held, buffer, free = events.pool()
            expect((capacity, held) == (room, 0) and free == [buffer + n * EVENT for n in range(room)],
                   f"events: a new pool of {room}, its events free in order ({capacity}, {held} held, {len(free)} free)")
            expect((buffer == events.at + NODES) == (events.game is stock), f"events: the pool's nodes ({buffer:#x})")
            taken = events.take(room + 1)
            expect(len(set(taken[:room])) == room and
                   all(buffer <= at < buffer + room * EVENT and (at - buffer) % EVENT == 0 for at in taken),
                   f"events: {room} events of its room")
            expect(taken[room] == taken[0], f"events: the event after the {room}th is the first, evicted")
            expect(events.game.read(events.at) == room and events.pool()[1] == room, f"events: the list holds {room}")
            events.clear()
            expect(events.game.read(events.at) == 0 and events.pool()[1] == 0 and len(events.pool()[3]) == room,
                   "events: cleared, every event free")
        room = both[1].pool()[2]
        after = [events.destroyed() for events in both]
        expect(after[0] == after[1], "events: the destructor's site goes on with the original's registers")
        expect(ours.freed == [room] and not stock.freed, "events: the room is freed with the world core, once")
        for events in both:
            capacity, held, buffer, free = events.pool()
            expect((capacity, held, buffer) == (INLINE, 0, events.at + NODES)
                   and sorted(free) == [buffer + n * EVENT for n in range(INLINE)],
                   f"events: after the destructor the pool is over its own {INLINE} events")
        both[1].destroyed()
        expect(ours.freed == [room], "events: a core without a room frees nothing")
        # A heap that gives nothing: the game's 27, with a line.
        ours.empty_heap, ours.lines = True, []
        both = [Events(game, align) for game in (stock, ours)]
        expect(ours.lines and all(b"input_list_room" in line and b"27" in line for line in ours.lines),
               f"events: a line for the events without a room ({ours.lines})")
        for events in both:
            capacity, _, buffer, free = events.pool()
            expect((capacity, buffer, len(free)) == (INLINE, events.at + NODES, INLINE),
                   "events: without a room the list keeps the game's events")
            taken = events.take(INLINE + 1)
            expect(taken[INLINE] == taken[0], "events: and evicts at the 28th")
            events.clear()
            events.destroyed()
        expect(ours.freed == [room], "events: nothing more is freed")
    print(f"{checks} input-list cases passed (the original keeps {INLINE} nodes a list; the build {ROOM} a place's "
          f"list and {EVENT_ROOM} input events, from rooms it frees with the lists, and the game's {INLINE} when the "
          f"heap gives none)")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(original, bytes(built))


if __name__ == "__main__":
    main()
