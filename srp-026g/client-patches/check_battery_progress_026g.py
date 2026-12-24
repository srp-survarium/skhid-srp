#!/usr/bin/env python3
"""Patch 92 (battery_progress): a battery's carriers earn 2 points (40
hundredths of event 6) for each 10 m the battery comes nearer their team's
container than ever in its life, held on the battery and paid when it is
delivered there.

Runs the carrier's tick and the match's statistics (patches 505 and 509, which
tell it of the rest) in the patched exe on made-up objects; the batteries'
lives are the patch's own, seen in what a world has of them:
- base_player::tick after the held object's tick (0x2DAAD3, to the push after
  the replayed mov ecx,[esp+10h] / push edi): the first carry of a life keeps
  both containers' bands and earns nothing; coming nearer holds a step a 10 m
  for the carrier's place and kit and changes no score and tells no listener;
  back and forth and a second carrier over the same ground earn nothing;
  nothing for a player holding no battery or another item, without a battery
  rule or statistics handler, or for a place or team that is none of the
  match's; the registers, the stack and every byte of the game's as the
  replayed instructions leave them;
- a put-in (the handler's on_victory_item_event 0x26DAA0): every carrier of
  the container's team is paid what it holds in its own place and kit cell,
  the listener told, after what the game counts itself; the other team's
  steps are dropped; the battery's life begins again; the count wraps as the
  game's;
- start_match (0x26D8D0): every life begins again;
- the statistics saved (0x26DB40) and loaded (0x26DB60): each battery's life
  (two progress bytes, the count of cells holding steps, each one's cell and
  steps) and its last taker follow its record, and a load gives them back.
"""
import struct
import sys
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *
import patch_026g as base
import check_hide_ui_026g as hide
import scored_026g as scored
from scored_026g import points

TICK, TICK_AFTER = 0x2DAAD3, 0x2DAAD8         # mov ecx,[esp+10h] (4) / push edi (1), then push ecx
START, VICTORY_ITEM, SAVE, LOAD = 0x26D8D0, 0x26DAA0, 0x26DB40, 0x26DB60   # thiscall, the handler; ret 8, 10h, 4, 4
WRITERS = {0x1F3DE0: 1, 0x2F5DA0: 2, 0x804E0: 4, 0x1F48A0: 4}   # w<u8>, w<u16>, w<f32>, w<u32>: eax the value; writer + 4 names; ret 14h
PUT, TAKE = 0, 1                              # what is done with a battery

DATA = 0x30000000
PLAYER, ITEMS, RULE, OTHER = DATA, DATA + 0x1000, DATA + 0x2000, DATA + 0x3000
RETURN, WRITER, READER, STREAM = DATA + 0x4000, DATA + 0x4100, DATA + 0x4200, DATA + 0x5000
RULES, METHODS, CODE, CONTAINERS = DATA + 0x4400, DATA + 0x4480, DATA + 0x4600, DATA + 0xB000
# where a battery and a container are: their methods +24h and +44h, (a transform), of a position at +4 and +160h
BATTERY_AT = bytes.fromhex("8b442404 f30f7e4104 660fd64030 8b510c 895038 c20400")
CONTAINER_AT = bytes.fromhex("8b442404 f30f7e8160010000 660fd64030 8b9168010000 895038 c20400")
CORE = DATA + 0x10000                         # the statistics handler at +18FA8h
HANDLER = DATA + 0x30000                      # its shared statistics at +8
SHARED = HANDLER + 8
MANAGER = SHARED + 0x2760                     # the batteries' records at +20h, 100h each
HUD = HANDLER + scored.HUD                    # who hears of points
OPTIONS = DATA + 0x40000                      # a place's team at +45ECh + place x 45FCh
SIZE = 0xA0000
RECORD, KITS, PLACE_SIZE = 0x1F8, 3, 0x45FC
BATTERIES = [DATA + 0x8000 + 0x400 * i for i in range(10)]
EVENT, STEP, STOLEN = 6, 40, 26
NEW = (0, 0, ())                              # a life that begins: untouched for both teams, nothing held


def cell(place, kit, event=EVENT):
    """A count's address: the place's record, then (3 x event + kit) u16."""
    return SHARED + RECORD * place + 2 * (KITS * event + kit)


def record(index):
    return MANAGER + 0x20 + 0x100 * index


class Run(hide.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(DATA, SIZE, UC_PROT_ALL)
        self.notified, self.written = [], []
        self.emu.hook_add(UC_HOOK_CODE, self.notify, begin=scored.TELL, end=scored.TELL)
        for at in WRITERS:
            self.emu.hook_add(UC_HOOK_CODE, self.write, begin=at, end=at)
        # query_resources (cdecl, 0xE5B60): returns, nothing loads (Forest
        # Protection's glow, patch 111, asks its effect at the first tick)
        self.emu.hook_add(UC_HOOK_CODE, self.no_query, begin=0xE5B60, end=0xE5B60)

    def no_query(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4)

    def call(self, function, *args, **regs):
        sp = hide.STACK + 0x9000 - 4 * (len(args) + 1)
        self.emu.mem_write(sp, struct.pack(f"<{len(args) + 1}I", RETURN, *args))
        self.notified = []
        _, after = self.run(function, (RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: HANDLER})
        assert self.stopped == RETURN and after == sp + 4 * (len(args) + 1), hex(self.stopped or 0)

    def notify(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.notified.append((emu.reg_read(UC_X86_REG_EAX), self.read(sp + 4), self.read(sp + 8)))
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 12)

    def write(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        assert self.read(sp + 4) == WRITER, hex(self.read(sp + 4))
        self.written.append((self.text(self.read(sp + 20)), bytes(emu.mem_read(emu.reg_read(UC_X86_REG_EAX), WRITERS[address]))))
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 24)

    def setup(self, place=3, kit=1, team=1, batteries=10, statistics=True, rule=True, held=2, places=4):
        """A match of `places` places whose rule has `batteries`; the player
        at `place` with `kit`, of `team`, holds battery `held` (an index, None
        for nothing, 'other' for an item of no rule's). Team 0's container at
        the origin, team 1's 100 m along x. Places other than `place` are of
        the other team. Every life begins (start_match)."""
        self.emu.mem_write(DATA, bytes(SIZE))
        self.places = places
        self.emu.mem_write(PLAYER + 0x114, bytes([place, kit]))
        self.word(PLAYER + 0x120, CORE)
        self.word(PLAYER + 0x128, {None: 0, 'other': OTHER}.get(held, BATTERIES[held] if isinstance(held, int) else 0))
        scored.weigh(self, HANDLER, OPTIONS + scored.WEIGHTS)
        self.emu.mem_write(CODE, BATTERY_AT)
        self.emu.mem_write(CODE + 0x40, CONTAINER_AT)
        self.word(METHODS + 0x24, CODE)
        self.word(METHODS + 0x44, CODE + 0x40)
        self.word(CORE + 0x18824, RULES)
        self.word(CORE + 0x18828, RULES + 4)
        self.word(RULES, RULE)
        self.word(RULE + 0x10C, 1)
        self.word(RULE + 0x110, ITEMS)
        self.word(RULE + 0x114, ITEMS + 4 * batteries)
        self.word(RULE + 0x130, CONTAINERS)
        self.word(RULE + 0x134, CONTAINERS + 8)
        for index, x in enumerate((0, 100)):
            container = CONTAINERS + 0x100 + 0x200 * index
            self.word(CONTAINERS + 4 * index, container)
            self.word(container, METHODS)
            self.word(container + 0x158, index)
            self.emu.mem_write(container + 0x160, struct.pack('<3f', x, 0, 0))
        for i in range(batteries):
            self.word(ITEMS + 4 * i, BATTERIES[i])
            self.word(BATTERIES[i], METHODS)
            self.emu.mem_write(BATTERIES[i] + 4, struct.pack('<3f', 50, 0, 0))
        self.emu.mem_write(OPTIONS + 0x577B5, bytes([places]))
        for p in range(20):
            self.team(p, team if p == place else 1 - team)
        for i in range(10):
            self.word(record(i) + 0xF8, 3)
            self.word(record(i) + 0xFC, 0xFFFF)
        self.start()
        if not statistics:
            self.word(CORE + 0x18FA8, 0)
        if not rule:
            self.word(MANAGER + 0xA38, 0)
        self.at(50)

    def start(self):
        self.call(START, CORE, OPTIONS)

    def team(self, place, team):
        self.word(OPTIONS + PLACE_SIZE * place + 0x45EC, team)

    def player(self, place, kit, team):
        """The ticked player is at `place` with `kit`, of `team`."""
        self.emu.mem_write(PLAYER + 0x114, bytes([place, kit]))
        self.team(place, team)

    def at(self, x, z=0.0):
        """The player stands at (x, 0, z), its transform otherwise the identity."""
        self.emu.mem_write(PLAYER + 0x40C, struct.pack('<16f', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, 0, z, 1))

    def tick(self, x=None, z=0.0):
        """The tick's site to the push: what changed of DATA ({address: (before, after)} by u16)."""
        if x is not None:
            self.at(x, z)
        before = self.read(DATA, SIZE)
        sp = hide.STACK + 0x9000
        self.word(sp + 0x10, 0x5EC0DE)
        regs = {**hide.GAME, UC_X86_REG_EBX: PLAYER, UC_X86_REG_EDI: 123450}
        self.notified = []
        after, sp_after = self.run(TICK, (TICK_AFTER,), sp, regs)
        assert self.stopped == TICK_AFTER, hex(self.stopped or 0)
        assert sp_after == sp - 4 and self.read(sp - 4) == 123450, 'push edi replayed'
        assert after == {**regs, UC_X86_REG_ECX: 0x5EC0DE}, after
        return diff(before, self.read(DATA, SIZE))

    def site(self, start, end, regs):
        before = self.read(DATA, SIZE)
        sp = hide.STACK + 0x9000
        self.notified = []
        after, sp_after = self.run(start, (end,), sp, {**hide.GAME, **regs})
        assert self.stopped == end and sp_after == sp
        return after, diff(before, self.read(DATA, SIZE))

    def count(self, place, kit, event=EVENT):
        return struct.unpack("<H", self.read(cell(place, kit, event), 2))[0]

    def deliver(self, index, place, kit, owner=None):
        """The player puts battery `index`, which was last in the other team's container (or its own's), into its own.
        (what every cell has more of event 6, who then has how many points more, in the order the hud hears of it)"""
        team = self.read(OPTIONS + PLACE_SIZE * place + 0x45EC)
        self.word(record(index) + 0xF8, 1 - team if owner is None else owner)
        cells = [(p, k) for p in range(self.places) for k in range(KITS)]
        had = {c: self.count(*c) for c in cells}
        points_of = {p: struct.unpack("<H", self.read(scored.score(HANDLER, p), 2))[0] for p in range(20)}
        self.call(VICTORY_ITEM, place, kit, PUT, BATTERIES[index])
        assert self.read(record(index) + 0xF8) == team
        told = []
        for who, p, now in self.notified:
            assert who == HUD
            told.append((p, now - points_of[p]))
            points_of[p] = now
        return {c: self.count(*c) - had[c] & 0xFFFF for c in cells if self.count(*c) != had[c]}, told

    def serialize(self):
        """What a world has of the batteries, with the rest of its statistics about it."""
        self.written = []
        self.call(SAVE, WRITER)
        names = [name for name, _ in self.written]
        first, end = names.index(b"players_mask"), names.index(b"m_team_points[0]")
        part = lambda of: b"".join(value for _, value in of)
        self.around = part(self.written[:first]), part(self.written[end:])
        return part(self.written[first:end])

    def deserialize(self, batteries):
        """Loads them, with the rest as it was saved last; how much of the batteries was read."""
        head, tail = self.around
        stream = head + batteries + tail
        self.emu.mem_write(STREAM, stream)
        for offset, value in ((0, STREAM), (4, STREAM), (8, len(stream))):
            self.word(READER + offset, value)
        self.call(LOAD, READER, 0)
        return self.read(READER + 4) - STREAM - len(head) - len(tail)

    def lives(self):
        """Every battery's life as a world has it: (team 0's byte, team 1's, ((cell, steps), ...))."""
        stream, at, lives = self.serialize(), 0, []
        for _ in range(self.read(RULE + 0x114) - self.read(RULE + 0x110) >> 2):
            for _ in range(KITS):
                mask, = struct.unpack_from('<I', stream, at)
                at += 4 + 4 * bin(mask).count('1')
            at += 8 + 2
            zero, one, count = stream[at:at + 3]
            extra = 1 if count & 0x80 else 0
            count &= 0x7F
            pairs = tuple((stream[at + 3 + extra + 2 * i], stream[at + 4 + extra + 2 * i]) for i in range(count))
            lives.append((zero, one, pairs))
            at += 3 + extra + 2 * count
        assert at == len(stream), (at, len(stream))
        return lives

    def life(self, index=2):
        return self.lives()[index]


def diff(before, after):
    return {DATA + i: (struct.unpack_from("<H", before, i)[0], struct.unpack_from("<H", after, i)[0])
            for i in range(0, len(before), 2) if before[i:i + 2] != after[i:i + 2]}


def check_last_taker(patched):
    """Who took a battery last is saved: the next put-in counts the same after a load, a late join or a rewind."""
    source, joiner = Run(patched), Run(patched)
    for r in (source, joiner):
        r.setup(batteries=1, place=1, kit=2, places=2)
        r.word(record(0) + 0xF8, 0)  # Enemy container's battery.
        r.serialize()

    def stolen_home(r):
        had = r.count(1, 2, STOLEN)
        r.deliver(0, 1, 2)
        return r.count(1, 2, STOLEN) - had

    source.emu.mem_write(record(0) + 0xFD, b'\x01')
    stream = source.serialize()
    source.emu.mem_write(record(0) + 0xFD, b'\xFF')
    empty = source.serialize()
    for previous in (0xFF, 0, 19):
        joiner.emu.mem_write(record(0) + 0xFD, bytes([previous]))
        assert joiner.deserialize(stream) == len(stream)
        assert joiner.serialize() == stream
        assert stolen_home(joiner) == 1
    # An earlier no-taker state must erase the later taker too:
    # rewind / next match initialization cannot keep stale credit.
    assert joiner.deserialize(stream) == len(stream)
    assert joiner.deserialize(empty) == len(empty)
    assert joiner.read(record(0) + 0xFD, 1) == b'\xFF'
    assert stolen_home(joiner) == 0
    assert joiner.deserialize(stream) == len(stream)
    joiner.team(1, 0)
    joiner.word(record(0) + 0xF8, 0)
    had = joiner.count(1, 2, STOLEN)
    joiner.deliver(0, 1, 2, owner=0)
    assert joiner.count(1, 2, STOLEN) == had  # Own team: no steal.
    print('ok last taker: event 26 converges after join/load/rewind, including nobody')


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    check_last_taker(patched)
    r = Run(patched)

    # A team-1 carrier (place 3, kit 1: cell 10) at x: 0 m to team 0's
    # container is x, to team 1's 100 - x.
    r.setup()
    assert r.tick(40) == {} and r.notified == []
    assert r.life() == (5, 7, ())
    print('ok the first carry of a life keeps both bands (4, 6) and earns nothing')
    assert r.tick(75) == {} and r.notified == []
    assert r.life() == (5, 3, ((10, 4),))
    print('ok 60 m -> 25 m from its container: four steps held for the carrier, no score, no listener')
    assert r.tick(50) == {} and r.tick(76) == {} and r.life() == (5, 3, ((10, 4),))
    print('ok back and forth over the same ground: nothing more')
    assert r.tick(85) == {} and r.life() == (5, 2, ((10, 5),))
    print('ok new ground: one more step held')
    r.word(PLAYER + 0x128, 0)
    assert r.tick(99) == {} and r.life() == (5, 2, ((10, 5),))
    r.word(PLAYER + 0x128, BATTERIES[2])
    r.player(1, 0, 1)
    assert r.tick(86) == {} and r.life() == (5, 2, ((10, 5),))
    assert r.tick(95) == {} and r.life() == (5, 1, ((3, 1), (10, 5)))
    print('ok dropped and taken by a teammate (cell 3): nothing for the ground covered, a step held for new ground')
    assert r.notified == [] and all(r.read(cell(p, k), 2) == b'\0\0' for p in range(4) for k in range(3))
    print('ok no score anywhere during the carry')

    # The relay delivered into team 1's container: both carriers paid at once, after what the game counts for the putter.
    held = r.life()
    paid, told = r.deliver(2, 3, 1)
    assert paid == {(3, 1): 5 * STEP, (1, 0): STEP}, paid
    assert told[-2:] == [(1, points(EVENT, STEP)), (3, points(EVENT, 5 * STEP))], told
    assert held != NEW and r.life() == NEW
    print('ok its own team\'s delivery pays both carriers 2 points a step (event 6), the hud told; '
          'the life begins again')

    # An enemy carries it nearer its own container, then the team-1 side
    # delivers it: team 0's steps are dropped.
    r.setup()
    r.player(0, 2, 0)
    r.tick(60), r.tick(10)
    r.player(3, 1, 1)
    r.tick(10), r.tick(75)
    assert r.life() == (2, 3, ((2, 5), (10, 2)))
    paid, told = r.deliver(2, 3, 1)
    assert paid == {(3, 1): 2 * STEP} and told[-1] == (3, points(EVENT, 2 * STEP)), (paid, told)
    assert {p for p, _ in told} == {3} and r.life() == NEW
    print('ok the other team\'s delivery: its carrier paid, team 0\'s five steps dropped unpaid')
    r.setup()
    r.tick(40), r.tick(75)
    paid, told = r.deliver(2, 0, 0)
    assert paid == {} and {p for p, _ in told} == {0} and r.life() == NEW
    print('ok delivered by the enemy: the carrier\'s steps dropped, nothing paid')
    r.setup()
    r.tick(40), r.tick(75)
    paid, told = r.deliver(4, 3, 1)
    assert paid == {} and r.life() == (5, 3, ((10, 4),))
    print('ok another battery\'s delivery: this one\'s steps stay held')

    for label, kwargs in [('nothing held', dict(held=None)), ('another item', dict(held='other')),
                          ('a battery of no rule', dict(held=7, batteries=5)), ('no battery rule', dict(rule=False)),
                          ('no statistics handler', dict(statistics=False)), ('team 2', dict(team=2)),
                          ('place 20', dict(place=20)), ('place 255', dict(place=255)), ('kit 3', dict(kit=3))]:
        r.setup(**kwargs)
        assert r.tick(40) == {} and r.tick(90) == {} and r.notified == [], label
        r.word(MANAGER + 0xA38, RULE)
        assert all(life == NEW for life in r.lives()), label
    print('ok nothing held, another item, a battery of no rule, no rule, no handler, a team, place or kit '
          'that is none of the match\'s: nothing')

    r.setup()
    r.tick(40), r.tick(51)
    r.emu.mem_write(cell(3, 1), struct.pack('<H', 0xFFFA))
    paid, _ = r.deliver(2, 3, 1)
    assert paid == {(3, 1): 2 * STEP} and r.count(3, 1) == 0xFFFA + 2 * STEP & 0xFFFF, paid
    print('ok the count wraps as the game\'s u16')

    # start_match: every life begins again.
    r.setup()
    r.tick(40), r.tick(75)
    assert r.life() == (5, 3, ((10, 4),))
    r.start()
    assert all(life == NEW for life in r.lives())
    print('ok start_match: every life begins again')

    # The statistics saved and loaded, two batteries.
    r.setup(batteries=2, places=2, place=1, kit=0)
    for i, (distance, nearest, owner_team, finder) in enumerate([(2.0, (1.0, 3.0), 1, 0), (0.5, (0.5, 0.25), 3, 0xFF)]):
        r.emu.mem_write(record(i) + 4 * 3, struct.pack('<f', distance))   # carried_distances[1][0]
        r.emu.mem_write(record(i) + 0xF0, struct.pack('<ffI', *nearest, owner_team) + bytes([finder, [19, 0xFF][i], 0, 0]))
    r.word(PLAYER + 0x128, BATTERIES[1])
    r.tick(60), r.tick(81)
    saved = {i: r.read(record(i), 0x100) for i in range(2)}
    stream = r.serialize()
    one = lambda distance, nearest, owner_team, finder, life: (
        struct.pack('<If', 2, distance) + struct.pack('<II', 0, 0) + struct.pack('<ff', *nearest)
        + bytes([owner_team, finder, *life]))
    expected = one(2.0, (1.0, 3.0), 1, 0, (0, 0, 0x80, 19)) + one(0.5, (0.5, 0.25), 3, 0xFF, (7, 2, 0x81, 0xFF, 3, 3))
    assert stream == expected, (stream.hex(), expected.hex())
    print('ok serialize: each record\'s life follows its first_finder (progress, count, cell and steps)')
    for i in range(2):
        r.emu.mem_write(record(i), bytes(0x100))
    r.word(record(0) + 0xF8, 3)
    r.tick(5)
    assert r.deserialize(stream) == len(stream)
    for i in range(2):
        loaded = r.read(record(i), 0x100)
        assert loaded == saved[i], (i, loaded.hex())
    assert r.serialize() == stream
    print('ok deserialize: every record back, its life too, the reader at the stream\'s end')
    legacy = one(2.0, (1.0, 3.0), 1, 0, (0, 0, 0)) + one(0.5, (0.5, 0.25), 3, 0xFF, (7, 2, 1, 3, 3))
    assert r.deserialize(legacy) == len(legacy)
    assert [r.read(record(i) + 0xFD, 1) for i in range(2)] == [b'\xFF', b'\xFF']
    assert r.life(1) == (7, 2, ((3, 3),))
    print('ok legacy progress loads without stale takers; new snapshots carry the native last-taker byte')


if __name__ == '__main__':
    main()
