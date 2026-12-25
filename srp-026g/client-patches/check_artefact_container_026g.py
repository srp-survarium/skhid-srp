#!/usr/bin/env python3
"""Patch 504 (a container of an anomaly, in Rust over crates/game-core) of the original exe and of the built one, on this
machine's CPU (calls_026g.py):

    python check_artefact_container_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player at a container, alone or with others who search it: they ask what it has, search it tick by tick, and get
the artefact in it into a container of their own, by the game's own take_artefact, in place of another one if they have no
room. Compared are every answer, the container, its anomaly, who searches, the artefacts with who refers to them, the
inventory, and what the container and the match's count of taken artefacts were told, which are made ones here. Containers
that are saved and loaded are in check_zones_026g.py, with their anomaly.

What patch 80 counts beside the game (an artefact that goes into a free container) is ours alone: who has a free one is of a
place that nothing counts for here. check_artefact_score_026g.py has that."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_artefact_base_026g import AWAY, EXTRA, GROWING, GROWN, PASSIVE, Artefact, a_player, dump_player, lay
from check_carried_026g import thing

CAN_USE, USE_INFO, USE = 0x31C6B0, 0x31C720, 0x31C780
#: what changes how long a search takes
SEARCH_TIME = 7
#: a container; the made tables of one and of the match's counts, with who keeps what they are told
SIZE, HEARD, TABLES = 0x70, 0x68, calls.EXTRA + 0x800
ANOMALY, ANOMALY_TABLE = 0x1BC, 0xA169CC
#: a place that nothing counts for
UNCOUNTED = 21
ARTEFACT_SLOTS = 13


def told(name, at, takes, *also):
    """A function that is told something: (this, ..), which takes that many bytes off."""
    return f"""
{name}:
    mov edx, [ecx + {at}]
    inc dword [edx]
    mov eax, [edx + 4]
""" + "".join(f"    keep [esp + {4 + n}]\n" for n in range(0, takes, 4)) + "".join(f"    keep {what}\n" for what in also) + f"""
    mov [edx + 4], eax
    ret {takes}
"""


TABLE, COUNTS_TABLE = TABLES, TABLES + 0x80
MORE = f"""
times {TABLES - calls.DATA} - ($ - $$) db 0
    times 12 dd 0
    dd {CAN_USE}
    times 5 dd 0
    dd searched
times {COUNTS_TABLE - calls.DATA} - ($ - $$) db 0
    times 4 dd 0
    dd counted
""" + told("searched", HEARD, 4, "[ecx + 4Ch]", "[ecx + 60h]") + told("counted", 4, 8) + """
"""


class User:
    """A player who may search: what a container knows of them."""

    def __init__(self, program, player, started, after=0):
        self.program, self.player = program, player
        self.at = program.put(struct.pack("<3I7fI", player.at, 0, started, *(0.25,) * 7, after) + bytes(4))

    def dump(self):
        self.program.dump("user", "who searches", 0x2C, esi=self.at)


class Container:
    def __init__(self, rng, player, holds, users, id_):
        self.player, self.program = player, player.program
        put = self.program.put
        self.heard, self.time = put(bytes(8)), rng.choice((3000, 1000, 1, 0, rng.randrange(1, 1 << 16)))
        self.anomaly = put(thing(ANOMALY, {
            0: ANOMALY_TABLE, 0x12C: struct.pack("<2f", rng.uniform(1, 90), rng.uniform(0, 30)),
            0x138: bytes([rng.randrange(2)]), 0x13C: rng.getrandbits(32), 0x14C: bytes([rng.randrange(2)]),
            0x150: struct.pack("<2f", rng.uniform(0, 100), rng.choice((0.0, 50.0, 100.0))), 0x15C: rng.choice((0, 7, 60)),
            0x1B8: rng.getrandbits(32)})) if rng.random() < 0.7 else 0
        ids = put(b"", 16)
        self.at = put(thing(SIZE, {
            0: TABLE, 8: ids, 0xC: ids, 0x10: ids + 16, 0x28: len(users), 0x30: users[0].at if users else 0,
            0x34: users[-1].at if users else 0, 0x4C: holds.at if holds else 0, 0x50: self.anomaly, 0x54: player.world,
            0x58: self.time, 0x5C: rng.choice((0, 60_000, rng.randrange(1 << 20))), 0x60: rng.randrange(1 << 32),
            0x64: bytes([id_]), HEARD: self.heard}))

    def dump(self):
        self.program.dump("container", "a container", SIZE, esi=self.at)
        self.program.dump("heard", "what it and the match's counts were told", 8, esi=self.heard)
        if self.anomaly:
            self.program.dump("anomaly", "its anomaly", ANOMALY, esi=self.anomaly)


def begin(rng, what):
    """A player with some containers, in some of them an artefact, in a match that counts what is taken or not."""
    program = Program(what)
    player = a_player(rng, program, SEARCH_TIME)
    slots = rng.choice((0, 1, 1, 2, 3))
    full = rng.random() < 0.5
    own = [Artefact(rng, player, PASSIVE, True, ARTEFACT_SLOTS + n) for n in range(slots) if full or rng.random() < 0.3]
    lay(program, player.inventory + 0x168,
        struct.pack("<2I", player.inventory + 0x10C + 4 * ARTEFACT_SLOTS, 0xABABAB00 | slots))
    lay(program, player.inventory + 0x178, struct.pack("<I", player.at if rng.random() < 0.15 else 0))
    if len(own) < slots:
        lay(program, player.at + 0x114, bytes([UNCOUNTED]))
    return program, player, own, slots


def of_a_search(rng):
    program, player, own, slots = begin(rng, "a search")
    now = rng.choice((0, 50, 1 << 30, (1 << 32) - 100, rng.randrange(1 << 32)))
    state = rng.choice((GROWN, GROWN, GROWN, GROWN, GROWING, AWAY))
    holds = Artefact(rng, player, state, False, 0) if rng.random() < 0.9 else None
    user = User(program, player, now)
    queue = [User(program, player, now) for _ in range(rng.choice((0, 0, 0, 1, 2)))]
    if rng.random() < 0.5:
        queue.insert(rng.randrange(len(queue) + 1), user)
    for one, after in zip(queue, queue[1:]):
        lay(program, one.at + 0x28, struct.pack("<I", after.at))
    container = Container(rng, player, holds, queue, rng.randrange(256))
    if rng.random() < 0.7:
        lay(program, player.world + 0x18FA8, struct.pack("<I", program.put(struct.pack("<2I", COUNTS_TABLE, container.heard))))
    else:
        lay(program, player.world + 0x18FA8, bytes(4))
    program.gives(program.call(CAN_USE, user.at, ecx=container.at), "whether it can be searched", calls.BYTE)
    program.gives(program.call(USE_INFO, user.at, ecx=container.at), "what a player reads")
    program.write(player.at + 0x330, rng.randrange(1 << 32) | 1 << 21)
    # one that may be over comes last, and only if there is something to get and somewhere to put it
    passed = sorted(rng.randrange(container.time // 10 + 1) for _ in range(rng.choice((0, 1, 2)))) if container.time else []
    if holds and slots:
        passed.append(rng.randrange(2 * container.time + 2))
    for each in passed:
        what = rng.random()
        if what < 0.1:
            program.write(player.at + 0x330, rng.randrange(1 << 32) & ~(1 << 21))
        looks_at = 0 if 0.1 < what < 0.2 else container.at
        going = program.call(USE, user.at, now + each & 0xFFFFFFFF, looks_at, ecx=container.at)
        program.gives(going, "whether a search goes on", calls.BYTE)
    container.dump()
    user.dump()
    for one in ([holds] if holds else []) + own:
        one.dump()
    dump_player(player)
    return program


CHECK = Check(
    kinds=((of_a_search, 1.0),),
    own={},
    ported=((0x33BCD0, 0x33BD4A), (0x31BA00, 0x31BA81), (0x31C6B0, 0x31C71C), (0x31C720, 0x31C77D), (0x31C780, 0x31C89B),
            (0x31C8A0, 0x31C923)),
    entry=CAN_USE,
    told=1.0,
    # a number over 2^31
    untold=frozenset((0x31BA46, 0x31C7E1, 0x31C871, 0x31C883, 0x33BCE4)),
    extra=EXTRA + MORE,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 504, "the built exe's containers are the original's")
