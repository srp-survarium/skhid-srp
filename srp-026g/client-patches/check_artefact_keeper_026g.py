#!/usr/bin/env python3
"""Patch 109's Keeper of the Artifacts (docs/notes/artefact-skills.md) in Unicorn on the built exe.

    python check_artefact_keeper_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own code runs on made-up objects:
generic_anomaly_core::register_artefacts (0x31B8E0, with patch 109's hook at its entry) registers
a map anomaly's pool and the hidden Keeper anomaly's (no container) into a core world's artefact
vector; each player's tick from 0x2DAAD3 (base_player::tick before tick_animations: the hooks of
the site in their order, patch 109's Keeper last) gives a due Keeper its place's artefact through
the game's own take_artefact (0x2FC850), set_item and on_taken. Stubs: each kind's client register
(vfn +70h: it writes the world and links a client list), passive link and unlink (vfn +7Ch,
+84h), and the resource query the glow asks at its first tick (answered nothing).

Checked: the pool is the container-less anomaly's ids alone (the map's own dormant artefacts,
lower ids, are never taken); nothing before the start (waiting, the countdown); from the start a
Keeper there takes its place's artefact of the draw's kind (place p the p-th by id; state 3,
count 1, cooldown 0, its activation time 0: the mark) into its first empty container (the second
when the first is held); with every container held it waits, and takes it when one frees in the
same life, or at a respawn in another kit with room; dead, it waits; never a second: through a
death with denormals flushed as the game may run (MXCSR DAZ and FTZ, 0xFE5E0) by the game's own
on_holder_death (its degrade zeroes the count's bytes, the artefact's condition) and
artefact_base::tick (state 5, kept in its container), the respawn's on_taken (state 3 again), and
then a take with every container held that replaces it (take_artefact's own eviction: dormant
again, in no inventory) and a container freed after; a late joiner (bit 13) nothing before its
first death, then the same; nothing without the Keeper bit, a draw of no kind, or a place past
the pool; a new load (the vector empty again) forgets the last map's pool. World loads (the
game's own inventory::deserialize for the current kits, the load's end 0x2D2D5D with patch 109's
hook; `Worlds`): after each, every kit's slots hold exactly the registered artefacts the world has
in them, and a replayed spawn's on_taken (setup_from_profile's last loop) meets none in no
inventory: the countdown's world (the kit's count 0) after the start's gift, a world from before a
respawn into another kit (a late joiner's and another place's gifts after it, a kept artefact), a
world without the place, several loads in a row, an artefact the world has in a kit whose object
lost it. The registry's room (patch 109's two hooks in game_world_core's constructor 0x2CFFE8 and
destructor 0x2D0355, the game's own code around them): a block of the game's allocator for 255
entries where the game keeps 128 inline, Radar's 148 (its 28 and the pool's six kinds' 120)
registered by the game's own register_artefacts with no overflow, the block freed after the
destructor's own clear released each reference, the vector on its inline buffer again. Says nothing of the
cook, the save (check_artefact_carry_026g.py saves and loads the activation time) or a real
match.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_READ
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_ESI, \
    UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_MXCSR

import patch_026g as base
from check_artefacts_026g import Game, STOP

REGISTER = 0x31B8E0           # (anomaly, world), `ret 8`
VTABLES = {'Larkspur': 0xA05FE4, 'Onyx': 0xA06084, 'Spring': 0xA05F44}
CLIENT_REGISTER = {0x25F0B0, 0x25F5F0, 0x25EB60}   # vfn +70h of each
PASSIVE_LINK = {0x3121A0, 0x312810, 0x3118C0}       # vfn +7Ch of each
PASSIVE_UNLINK = {0x312370, 0x312950, 0x311960}     # vfn +84h of each
ON_HOLDER_DEATH = 0x2FCA50    # inventory::on_holder_death (EAX the inventory)
ARTEFACT_TICK = 0x313200      # artefact_base::tick (thiscall: elapsed ms, time), `ret 8`
ON_TAKEN = 0x313470           # artefact_base::on_taken (thiscall), a respawn's setup_from_profile's vfn +38h
TAKE = 0x2FC850               # inventory::take_artefact (EAX the inventory, [esp+4] &the incoming)
FLUSH = 0x1F80 | 0x8040       # MXCSR: exceptions masked, DAZ and FTZ (0xFE5E0's _DN_FLUSH and 8000h)
NEVER = 0xFFFFFFFF            # the activation time the constructor writes (0x313059)
RANKS = 0xA0                  # kit modifier 40, artefact_power
CREATE_FILE, WRITE_FILE, CLOSE_HANDLE, THREAD = 0x870048, 0x870108, 0x870040, 0x870118  # the log's imports
IMPORTS = STOP + 0x800        # their stubs
KEEPER = 8                    # its bit 3
LATE = 1 << 13                # a late joiner's kits (srp's mark)
TICK, TICK_END = 0x2DAAD3, 0x2DAADB   # base_player::tick: the carrier-tick hooks, up to tick_animations
QUERY = 0xE5B60               # query_resources (cdecl), which the glow calls at its first tick


def draw(n):
    return n << 9


class Keeper(Game):
    def __init__(self, data):
        super().__init__(data)
        self.emu.hook_add(UC_HOOK_CODE, self.on_stub, begin=0x25E000, end=0x313000)
        self.world = self.block(0x19100)
        self.storage = self.world + 0x1894C
        self.word(self.world + 0x18940, self.storage)
        self.word(self.world + 0x18944, self.storage)
        self.word(self.world + 0x18948, self.storage + 0x200)
        self.places = self.block(20 * 0x30)                     # the roster: core_active_player's table
        self.word(self.world + 0x18458, self.places)
        self.word(self.world + 0x1845C, self.places + 20 * 0x30)
        self.handler = None
        self.lines = []
        for n, slot in enumerate((CREATE_FILE, WRITE_FILE, CLOSE_HANDLE)):
            self.word(slot, IMPORTS + 0x10 * n)
            self.emu.hook_add(UC_HOOK_CODE, self.on_import, begin=IMPORTS + 0x10 * n, end=IMPORTS + 0x10 * n)
        self.emu.mem_write(IMPORTS + 0x30, bytes.fromhex('b801000000c3'))   # GetCurrentThreadId: 1
        self.word(THREAD, IMPORTS + 0x30)
        self.emu.hook_add(UC_HOOK_CODE, self.no_query, begin=QUERY, end=QUERY)

    def no_query(self, emu, address, size, _):
        esp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EIP, self.read(esp))
        emu.reg_write(UC_X86_REG_ESP, esp + 4)

    def on_import(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        if address == IMPORTS:                  # CreateFileA: 7 arguments, a handle
            pops, result = 28, 0x1234
        elif address == IMPORTS + 0x10:         # WriteFile(file, bytes, size, &written, 0)
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode().strip())
            self.word(args[3], args[2])
            pops, result = 20, 1
        else:                                   # CloseHandle
            pops, result = 4, 1
        from unicorn.x86_const import UC_X86_REG_EAX
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def on_stub(self, emu, address, size, _):
        if address in CLIENT_REGISTER:          # thiscall (world), `ret 4`
            esp = emu.reg_read(UC_X86_REG_ESP)
            self.word(self.ecx() + 0x248, self.read(esp + 4))
            emu.reg_write(UC_X86_REG_ESP, esp + 8)
            emu.reg_write(UC_X86_REG_EIP, self.read(esp))
        elif address in PASSIVE_LINK or address in PASSIVE_UNLINK:   # thiscall (), `ret`
            esp = emu.reg_read(UC_X86_REG_ESP)
            emu.reg_write(UC_X86_REG_ESP, esp + 4)
            emu.reg_write(UC_X86_REG_EIP, self.read(esp))

    def ecx(self):
        from unicorn.x86_const import UC_X86_REG_ECX
        return self.emu.reg_read(UC_X86_REG_ECX)

    def artefact(self, kind):
        at = self.block(0x8C8 if kind == "Sponge" else 0x400)
        self.word(at, VTABLES[kind])
        self.emu.mem_write(at + 0x27C, struct.pack('<H', 0xFFFF))
        self.emu.mem_write(at + 0x27E, b'\xff')
        self.word(at + 0x254, 23)
        self.word(at + 0x28C, 1234)             # a cooldown left over: the gift clears it
        self.word(at + 0x2A0, NEVER)            # its activation time, the constructor's
        self.word(at + 0xD0, 10)                # references (the vector's, a container's)
        config = self.block(0x240)              # its config: +22Ah 0, not a stack
        if kind in ('Sponge', 'Rattle', 'Coil'):
            self.word(config, {'Sponge': 758, 'Rattle': 759, 'Coil': 760}[kind])
        self.word(at + 0x25C, config)
        return at

    def anomaly(self, kinds, containers):
        at = self.block(0x200)
        pool = [self.artefact(kind) for kind in kinds]
        array = self.block(4 * len(pool))
        for n, item in enumerate(pool):
            self.word(array + 4 * n, item)
        self.word(at + 0x1B0, array)
        self.word(at + 0x1B4, len(pool))
        listed = self.block(8)
        self.word(at + 0x140, listed)
        self.word(at + 0x144, listed + 4 * containers)
        return at, pool

    def register(self, anomaly):
        self.call(REGISTER, (anomaly, self.world))

    def ids(self):
        begin, end = self.read(self.world + 0x18940), self.read(self.world + 0x18944)
        return [self.read(at) for at in range(begin, end, 4)]

    def player(self, place, ranks, containers=2, kit=0):
        player, inventory, profile = self.block(0x800), self.block(0x200), self.block(0x2000)
        slots = inventory + 0x10C + 4 * 16                     # its containers: slots 16.., of its 23 (+10Ch)
        self.word(player + 0x10C, inventory)
        self.emu.mem_write(player + 0x114, bytes([place, kit]))
        self.word(player + 0x120, self.world)
        self.word(player + 0xD0, 10)                            # references (the roster lookup adds one)
        self.emu.mem_write(player + 0x33C, b'\x01')
        self.word(self.places + place * 0x30 + kit * 4, player)
        self.emu.mem_write(self.places + place * 0x30 + 0xC, bytes([kit]))
        self.word(self.world + 0x18FD8, self.read(self.world + 0x18FD8) | 1 << place)
        self.word(player + 0x6B8, profile)
        self.word(profile + 0xF4 + kit * 0x704 + RANKS, struct.unpack('<I', struct.pack('<f', float(ranks)))[0])
        self.word(inventory + 0x168, slots)
        self.emu.mem_write(inventory + 0x16C, bytes([containers]))
        return player, inventory, slots

    def statistics(self, place, event, kit, count=1):
        if self.handler is None:
            self.handler = self.block(0x40 + 20 * 0x1F8)
            self.word(self.world + 0x18FA8, self.handler)
        shared = self.handler + 8
        self.emu.mem_write(shared + place * 0x1F8 + 2 * (3 * event + kit), struct.pack('<H', count))

    def tick(self, player):
        """The player's tick at the carrier-tick site, up to tick_animations."""
        from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_EDI
        self.emu.reg_write(UC_X86_REG_ESP, 0x21007000)
        self.emu.reg_write(UC_X86_REG_EBX, player)
        self.emu.reg_write(UC_X86_REG_EDI, 0)
        self.emu.emu_start(TICK, TICK_END, count=2_000_000)

    def started(self, on=True):
        self.word(self.world + 0x18FE4, 3 if on else 2)

    def state(self, item):
        return self.read(item + 0x280)

    def holder(self, player, inventory):
        """The inventory's holder (+174h), whose vfn +0Ch is the player (artefact_base::tick)."""
        holder, vtable, code = self.block(0x10), self.block(0x10), self.block(0x10)
        self.emu.mem_write(code, b'\xB8' + struct.pack('<I', player) + b'\xC3')
        self.word(vtable + 0xC, code)
        self.word(holder, vtable)
        self.word(inventory + 0x174, holder)


def keeper_exclusives(data):
    # Use the actual linked vtables. As for stock artifacts, stub resource registration
    # and passive effects here. The two artifact harnesses exercise those methods.
    for number, name, symbol in [(4, 'Sponge', 'sponge_artefact_vtable'), (5, 'Rattle', 'rt_vtable'),
                                 (6, 'Coil', 'coil_vtable')]:
        g = Keeper(data)
        table = base.arena().symbols[symbol] + 4
        VTABLES[name] = table
        for offset, targets in [(0x70, CLIENT_REGISTER), (0x7C, PASSIVE_LINK)]:
            method = g.read(table + offset)
            targets.add(method)
            if method > 0x313000:
                g.emu.hook_add(UC_HOOK_CODE, g.on_stub, begin=method, end=method)
        hidden, pool = g.anomaly([name, name], containers=0)
        g.register(hidden)
        g.statistics(0, 2, 1, 0)
        g.started()
        for place, skill in enumerate((0, KEEPER)):
            player, _, slots = g.player(place, skill + draw(number))
            g.tick(player)
            g.tick(player)
            assert g.read(slots) == (pool[place] if skill else 0)
            assert g.read(slots + 4) == 0
        assert g.state(pool[0]) == 0 and g.state(pool[1]) == 3
        print(f'{name} given once to the Keeper and never to the other player')


def check(data):
    g = Keeper(data)
    # The map's own anomaly first (lower ids), then the hidden one: four a kind, a place each.
    mine, own = g.anomaly(['Spring', 'Onyx', 'Larkspur'], containers=2)
    hidden, pool = g.anomaly(['Larkspur'] * 4 + ['Onyx'] * 4 + ['Spring'] * 4, containers=0)
    larkspur, onyx, spring = pool[0:4], pool[4:8], pool[8:12]
    g.register(mine)
    g.register(hidden)
    assert g.ids() == own + pool, 'both pools registered in order'
    assert [g.read(a + 0x27E) & 0xFF for a in own + pool] == list(range(15))
    assert all(g.read(a + 0x248) == g.world for a in own + pool)

    def given(player, slots, at=0):
        g.tick(player)
        return g.read(slots + 4 * at)

    g.statistics(0, 2, 1, 0)
    p0, inv0, slots0 = g.player(0, KEEPER + draw(1))
    # Before the start (the countdown): nothing.
    g.started(False)
    assert given(p0, slots0) == 0 and g.state(larkspur[0]) == 0
    # From the start: its place's artefact (place 0, the first Larkspur) into its first empty container.
    g.started()
    assert given(p0, slots0) == larkspur[0]
    assert g.state(larkspur[0]) == 3 and g.read(larkspur[0] + 0x250) == inv0
    assert struct.unpack('<H', g.emu.mem_read(larkspur[0] + 0x260, 2))[0] == 1
    assert g.read(larkspur[0] + 0x28C) == 0 and g.state(own[2]) == 0
    assert g.read(larkspur[0] + 0x2A0) == 0 and all(g.read(a + 0x2A0) == NEVER for a in pool[1:])
    # Never a second: its next ticks.
    assert given(p0, slots0) == larkspur[0]
    # A death as the game has it, denormals flushed: on_holder_death's degrade (its +234h 0, the
    # count's bytes the condition float: 1 is a denormal, flushed to 0) and the artefact's tick
    # with its holder dead (state 5, still in its container); the respawn in the same kit,
    # setup_from_profile's on_taken (state 3). Its count is gone, its mark is not.
    g.emu.reg_write(UC_X86_REG_MXCSR, FLUSH)
    gift = larkspur[0]
    g.holder(p0, inv0)
    g.emu.mem_write(p0 + 0x33C, b'\x00')
    g.call(ON_HOLDER_DEATH, eax=inv0)
    g.call(ARTEFACT_TICK, (16, 1000), ecx=gift)
    g.statistics(0, 2, 0)
    assert g.state(gift) == 5 and g.read(slots0) == gift and g.read(gift + 0x250) == inv0
    assert g.read(gift + 0x260) == 0, 'the death zeroed the count (the condition float)'
    assert given(p0, slots0) == gift
    g.emu.mem_write(p0 + 0x33C, b'\x01')
    g.call(ON_TAKEN, ecx=gift)
    assert g.state(gift) == 3 and given(p0, slots0) == gift
    # Every container held, a take replaces the first (take_artefact's eviction): the gift dormant
    # again, in no inventory. Still given: nothing, then nothing with a container freed.
    other, incoming = g.artefact('Onyx'), g.artefact('Spring')
    g.word(slots0 + 4, other)
    g.word(other + 0x250, inv0)
    g.word(other + 0x280, 3)
    held = g.block(4)
    g.word(held, incoming)
    g.call(TAKE, (held,), eax=inv0)
    assert (g.read(slots0), g.read(slots0 + 4)) == (other, incoming)
    assert g.state(gift) == 0 and g.read(gift + 0x250) == 0 and g.read(gift + 0x2A0) == 0
    assert given(p0, slots0) == other
    g.word(slots0 + 4, 0)
    assert given(p0, slots0, 1) == 0 and g.state(gift) == 0
    assert all(g.state(a) == 0 for a in pool[1:])
    # The first container held, the second empty: into the second (a kit with Resistance at its 5).
    p1, _, slots1 = g.player(1, KEEPER + draw(1) + 5)
    g.word(slots1, own[0])
    assert given(p1, slots1, 1) == larkspur[1] and g.read(slots1) == own[0]
    # Every container held: it waits; a container freed in the same life: then.
    p2, _, slots2 = g.player(2, KEEPER + draw(2))
    g.word(slots2, own[0])
    g.word(slots2 + 4, own[1])
    assert given(p2, slots2) == own[0] and g.state(onyx[2]) == 0
    g.word(slots2 + 4, 0)
    assert given(p2, slots2, 1) == onyx[2]
    # Every container held, then dead: it waits (a death keeps the kit's artefacts); the respawn
    # in another kit (its own object, its containers empty): then.
    p3, _, slots3 = g.player(3, KEEPER + draw(2))
    g.word(slots3, own[0])
    g.word(slots3 + 4, own[1])
    assert given(p3, slots3) == own[0]
    g.emu.mem_write(p3 + 0x33C, b'\x00')
    g.statistics(3, 2, 0)
    assert given(p3, slots3) == own[0] and g.state(onyx[3]) == 0
    p3b, _, slots3b = g.player(3, KEEPER + draw(2), kit=1)
    assert given(p3b, slots3b) == onyx[3]
    # A late joiner: nothing before its first death, its place's artefact after it.
    p4, _, slots4 = g.player(2, KEEPER + draw(3) + LATE, kit=1)
    assert given(p4, slots4) == 0
    g.statistics(2, 3, 1)
    assert given(p4, slots4) == spring[2]
    # Nothing: no skill (a draw alone), a draw of no kind, a place past the pool.
    p5, _, slots5 = g.player(5, draw(3))
    p6, _, slots6 = g.player(6, KEEPER + draw(6))
    p7, _, slots7 = g.player(7, KEEPER + draw(3))
    assert (given(p5, slots5), given(p6, slots6), given(p7, slots7)) == (0, 0, 0)
    for want in ['keeper: place 0 takes Larkspur id 3', 'keeper: place 1 takes Larkspur id 4',
                 'keeper: place 2 takes Onyx id 9', 'keeper: place 3 takes Onyx id 10',
                 'keeper: place 2 takes Spring id 13']:
        assert 'srp: ' + want in g.lines, (want, g.lines)
    assert sum('takes' in line for line in g.lines) == 5, g.lines
    print('Keeper: nothing in the countdown; from the start its place\'s artefact of the draw\'s kind (state 3, '
          'count 1, cooldown 0, marked) into the first empty container (the second behind a held first); all '
          'held: when one frees, or at a respawn in another kit; dead: waits; never a second (denormals '
          'flushed: a death zeroes its count, state 5 and back to 3 in its container; a take with every '
          'container held replaces it, dormant: still none); a late joiner after its first death; no skill, '
          'no kind, past the pool: nothing: PASS')

    # A new load: the vector rebuilt from empty, a map without the hidden anomaly.
    g.word(g.world + 0x18944, g.storage)
    again, own2 = g.anomaly(['Spring'], containers=1)
    g.register(again)
    p, _, slots = g.player(8, KEEPER + draw(3))
    assert given(p, slots) == 0 and g.state(own2[0]) == 0
    print('Keeper: a new load forgets the last map\'s pool; a map without one gives none: PASS')


CONTAINERS_READ, CONTAINERS_READ_END = 0x2FE5DE, 0x2FE77B   # inventory::deserialize's containers
SETUP_LAST, SETUP_LAST_END = 0x2FD19A, 0x2FD1C3   # setup_from_profile's last loop: each held slot's vfn +38h
LOADED, LOADED_END = 0x2D2D5D, 0x2D2D64           # game_world_core::deserialize's end (patch 109's hook), up to its pops


def late_join(data):
    """A late joiner (or a resynced game) loads the map as the others did: the same pools in the
    same order give the same ids; inventory::deserialize's own container read then names, by the
    id a world carries, the joiner's own copy of the gift (its state, owner and cooldown come with
    the hidden anomaly's save, native as any anomaly's: check_artefact_carry_026g.py runs
    artefact_base's save and load)."""
    worlds = []
    for _ in range(2):
        g = Keeper(data)
        mine, own = g.anomaly(['Spring', 'Onyx', 'Larkspur'], containers=2)
        hidden, pool = g.anomaly(['Larkspur', 'Larkspur', 'Onyx', 'Onyx', 'Spring', 'Spring'], containers=0)
        g.register(mine)
        g.register(hidden)
        worlds.append((g, pool))
    (played, pool), (joiner, copies) = worlds
    p, inventory, slots = played.player(0, KEEPER + draw(2))
    played.started()
    played.tick(p)
    given = played.read(slots)
    assert given == pool[2]
    gift_id = played.read(given + 0x27E) & 0xFF
    # The id the world carries (inventory::serialize writes +27Eh), read by the joiner's own code.
    inventory = joiner.block(0x400)
    joiner.word(inventory + 0x108, joiner.world)
    stream = joiner.block(16)
    joiner.emu.mem_write(stream, bytes([2, 0x40, gift_id, 0xFF]))
    reader = joiner.block(12)
    joiner.word(reader + 4, stream)
    from unicorn.x86_const import UC_X86_REG_EDI
    frame = 0x21006000
    joiner.emu.reg_write(UC_X86_REG_ESP, frame)
    joiner.emu.reg_write(UC_X86_REG_ESI, reader)
    joiner.emu.reg_write(UC_X86_REG_EDI, inventory)
    joiner.word(frame + 0x24, 0)
    joiner.emu.emu_start(CONTAINERS_READ, CONTAINERS_READ_END, count=100_000)
    containers = joiner.read(inventory + 0x168)
    assert containers == inventory + 0x10C + 0x40 * 4 and joiner.read(inventory + 0x16C) & 0xFF == 2
    assert joiner.read(containers) == copies[2] and joiner.read(containers + 4) == 0
    print('Keeper: a late joiner registers the same pool at the same ids and its inventory load names its '
          'own copy of the gift: PASS')


class Worlds(Keeper):
    """A game that keeps worlds and loads them as 0.26g does: what a world carries is every
    registered artefact's own record (inventory_item's load 0x2FFF8D: the holder's inventory, or
    none, and its slot; artefact_base's load: its state and its mark, the activation time) and,
    for each place in it, its current kit and that kit's container range and containers (read by
    the game's own inventory::deserialize, 0x2FE5DE..0x2FE77B: a saved count of 0 writes no
    slot). The other kits' objects, and every slot outside the range read, keep what the game's
    own run left in them. The load ends at game_world_core::deserialize's end (0x2D2D5D)."""

    def __init__(self, data):
        super().__init__(data)
        self.taken = []
        self.emu.hook_add(UC_HOOK_CODE, lambda emu, address, size, _: self.taken.append(self.ecx()),
                          begin=ON_TAKEN, end=ON_TAKEN)
        self.kits = []                                  # (place, kit, player, inventory)

    def kit(self, place, ranks, kit=0, containers=2, set_up=True):
        player, inventory, slots = self.player(place, ranks, containers, kit)
        self.word(inventory + 0x108, self.world)        # its core world (inventory::deserialize's ids)
        if not set_up:                                  # the constructor's (0x2FC515): no range yet
            self.word(inventory + 0x168, 0)
            self.emu.mem_write(inventory + 0x16C, b'\x00')
        self.kits.append((place, kit, player, inventory))
        return player, inventory, slots

    def set_up(self, inventory, containers=2):
        """The range setup_from_profile gives a kit at its end (0x2FD29F): containers 16.."""
        self.word(inventory + 0x168, inventory + 0x10C + 4 * 16)
        self.emu.mem_write(inventory + 0x16C, bytes([containers]))

    def current(self, place, kit):
        self.emu.mem_write(self.places + place * 0x30 + 0xC, bytes([kit]))

    def save(self):
        artefacts = {a: (self.read(a + 0x250), self.read(a + 0x254), self.read(a + 0x280), self.read(a + 0x2A0))
                     for a in self.ids()}
        places = {}
        active = self.read(self.world + 0x18FD8)
        for place in {p for p, _, _, _ in self.kits}:
            if not active & 1 << place:
                continue
            kit = self.read(self.places + place * 0x30 + 0xC) & 0xFF
            inventory = self.read(self.read(self.places + place * 0x30 + 4 * kit) + 0x10C)
            count = self.read(inventory + 0x16C) & 0xFF
            first = (self.read(inventory + 0x168) - inventory - 0x10C) // 4 if count else 0
            ids = []
            for n in range(count):
                item = self.read(self.read(inventory + 0x168) + 4 * n)
                ids.append(0xFF if item == 0 else self.read(item + 0x27E) & 0xFF)
            places[place] = (kit, inventory, count, first, ids, self.read(inventory + 0x180), self.read(inventory + 0x184) & 0xFF)
        return artefacts, places, active

    def load(self, world):
        from unicorn.x86_const import UC_X86_REG_EDI, UC_X86_REG_EBP
        artefacts, places, active = world
        self.word(self.world + 0x18FD8, active)
        for a, (owner, slot, state, mark) in artefacts.items():
            self.word(a + 0x250, owner)
            if owner:
                self.word(a + 0x254, slot)
            self.word(a + 0x280, state)
            self.word(a + 0x2A0, mark)
        for place, (kit, inventory, count, first, ids, weight, dirty) in places.items():
            self.current(place, kit)
            self.word(inventory + 0x180, weight)            # inventory::deserialize 0x2FE56D, 0x2FE583
            self.emu.mem_write(inventory + 0x184, bytes([dirty]))
            stream = self.block(4 + len(ids))
            self.emu.mem_write(stream, bytes([count] + ([first] + ids if count else [])))
            reader = self.block(12)
            self.word(reader + 4, stream)
            frame = 0x21006000
            self.emu.reg_write(UC_X86_REG_ESP, frame)
            self.emu.reg_write(UC_X86_REG_ESI, reader)
            self.emu.reg_write(UC_X86_REG_EDI, inventory)
            self.word(frame + 0x24, 0)
            self.emu.emu_start(CONTAINERS_READ, CONTAINERS_READ_END, count=100_000)
        self.emu.reg_write(UC_X86_REG_ESP, 0x21007000)
        self.emu.reg_write(UC_X86_REG_EBP, self.world)
        self.emu.emu_start(LOADED, LOADED_END, count=2_000_000)

    def spawn(self, place, kit, inventory):
        """The spawn into `kit`: it becomes current, setup_from_profile's last loop (each held
        slot's vfn +38h: an artefact's on_taken) and its range."""
        from unicorn.x86_const import UC_X86_REG_EDI
        self.current(place, kit)
        self.taken.clear()
        self.emu.reg_write(UC_X86_REG_ESP, 0x21007000)
        self.emu.reg_write(UC_X86_REG_EDI, inventory)
        self.emu.emu_start(SETUP_LAST, SETUP_LAST_END, count=200_000)
        self.set_up(inventory)
        return list(self.taken)

    def agree(self):
        """Every kit's slots hold exactly the registered artefacts the world has in them."""
        registered = set(self.ids())
        for place, kit, _, inventory in self.kits:
            for slot in range(23):
                item = self.read(inventory + 0x10C + 4 * slot)
                if item in registered:
                    assert (self.read(item + 0x250), self.read(item + 0x254)) == (inventory, slot), \
                        f'place {place} kit {kit} slot {slot} holds artefact {self.read(item + 0x27E) & 0xFF} the world has elsewhere'
        for a in registered:
            owner = self.read(a + 0x250)
            for place, kit, _, inventory in self.kits:
                if owner == inventory:
                    assert self.read(inventory + 0x10C + 4 * self.read(a + 0x254)) == a, \
                        f'place {place} kit {kit} lacks artefact {self.read(a + 0x27E) & 0xFF} the world has in it'

    def mends(self):
        return [line for line in self.lines if "world's load" in line]


def pools(g):
    hidden, pool = g.anomaly(['Larkspur'] * 4 + ['Spring'] * 4, containers=0)
    g.register(hidden)
    return pool[:4], pool[4:]


def start(data):
    """The match's start, no late join (the live crash of rev52, match 0x2e769931): the world kept
    in the countdown has the kit never set up (its count 0: inventory::deserialize writes no slot);
    the first spawn sets it up, the gift goes into slot 16. A load of that world leaves the slot:
    the replayed spawn's on_taken got the gift in no inventory."""
    g = Worlds(data)
    larkspur, _ = pools(g)
    player, inventory, slots = g.kit(0, KEEPER + draw(1), set_up=False)
    g.started(False)
    g.word(inventory + 0x180, struct.unpack('<I', struct.pack('<f', 12.5))[0])   # its weight, saved
    g.emu.mem_write(inventory + 0x184, b'\x00')                                 # and its flag
    countdown = g.save()
    g.spawn(0, 0, inventory)
    g.started()
    g.tick(player)
    assert g.read(slots) == larkspur[0] and g.read(larkspur[0] + 0x250) == inventory
    held = g.read(larkspur[0] + 0xD0)
    g.started(False)
    g.load(countdown)
    g.agree()
    assert g.read(slots) == 0 and g.read(larkspur[0] + 0xD0) == held - 1, (held, g.read(larkspur[0] + 0xD0))
    assert g.mends() == ["srp: keeper: a world's load empties place 0 kit 0 slot 16: artefact id 0"], g.lines
    assert (g.float(inventory + 0x180), g.read(inventory + 0x184) & 0xFF) == (12.5, 0), \
        'a mended current kit keeps the weight and its flag the world loaded (its next save writes them)'
    assert g.spawn(0, 0, inventory) == []
    g.started()
    g.tick(player)
    assert g.read(slots) == larkspur[0] and g.state(larkspur[0]) == 3
    g.agree()
    print("Keeper: a world from the countdown (the kit's count 0) loaded after the start's gift: its slot "
          "emptied, no on_taken of it at the replayed spawn, the gift again: PASS")


def other_kit(data):
    """A respawn into another kit with the gift after it (rev51's crash, match 0x69f885a), the
    late joiner's and another place's alike, and a kit's artefact kept from an earlier life: the
    world from before the respawn has the gift dormant and kit 1 not current; one load mends both
    places, keeps the kept one."""
    g = Worlds(data)
    larkspur, spring = pools(g)
    g.started()
    late = KEEPER + draw(1) + LATE
    a0, _, _ = g.kit(3, late)
    a1, inv_a1, slots_a1 = g.kit(3, late, kit=1)
    b0, _, _ = g.kit(1, KEEPER + draw(1))
    b1, inv_b1, slots_b1 = g.kit(1, KEEPER + draw(1), kit=1)
    for player, place in ((a0, 3), (b0, 1)):
        g.emu.mem_write(player + 0x33C, b'\x00')
        g.statistics(place, 2, 0)
        g.current(place, 0)
    kept = g.artefact('Onyx')
    g.word(slots_a1 + 4, kept)
    g.word(kept + 0x250, inv_a1)
    g.word(kept + 0x254, 17)
    g.word(kept + 0x280, 5)
    before = g.save()
    g.word(kept + 0x280, 3)
    for place, kit, inventory, player in ((3, 1, inv_a1, a1), (1, 1, inv_b1, b1)):
        g.spawn(place, kit, inventory)
        g.tick(player)
    assert (g.read(slots_a1), g.read(slots_b1)) == (larkspur[3], larkspur[1])
    g.load(before)
    g.agree()
    assert (g.read(slots_a1), g.read(slots_a1 + 4), g.read(slots_b1)) == (0, kept, 0)
    assert sorted(g.mends()) == sorted(["srp: keeper: a world's load empties place 3 kit 1 slot 16: artefact id 3",
                                        "srp: keeper: a world's load empties place 1 kit 1 slot 16: artefact id 1"]), g.lines
    assert g.spawn(3, 1, inv_a1) == [kept] and g.spawn(1, 1, inv_b1) == []
    g.tick(a1)
    g.tick(b1)
    assert (g.read(slots_a1), g.read(slots_b1)) == (larkspur[3], larkspur[1])
    g.agree()
    print("Keeper: a world from before a respawn into another kit (a late joiner's and another place's "
          "gift after it): both stale containers emptied in one load, the kept artefact kept, the gifts "
          "again: PASS")


def departed(data):
    """A world saved while a place was not in it (its bit clear: before its join, after it left):
    none of its kits loaded, the world has its gift dormant. Its kit's slot is emptied all the same."""
    g = Worlds(data)
    larkspur, _ = pools(g)
    g.started()
    player, inventory, slots = g.kit(2, KEEPER + draw(1))
    g.word(g.world + 0x18FD8, 0)
    absent = g.save()
    g.word(g.world + 0x18FD8, 1 << 2)
    g.tick(player)
    assert g.read(slots) == larkspur[2]
    g.load(absent)
    g.agree()
    assert g.read(slots) == 0
    print("Keeper: a world without the place (before its join): its kit's stale gift emptied: PASS")


def in_a_row(data):
    """Several loads in a row over the same start (the countdown's world, the kit's count 0) and its
    gift, then one from after it, then the same world again: each load leaves every kit as the
    world has it, and nothing more."""
    g = Worlds(data)
    larkspur, _ = pools(g)
    player, inventory, slots = g.kit(0, KEEPER + draw(1), set_up=False)
    before = g.save()
    for _ in range(3):
        g.spawn(0, 0, inventory)
        g.started()
        g.tick(player)
        assert g.read(slots) == larkspur[0]
        g.started(False)
        g.load(before)
        g.agree()
        assert g.read(slots) == 0 and g.state(larkspur[0]) == 0 and g.read(larkspur[0] + 0x2A0) == NEVER
    assert g.spawn(0, 0, inventory) == []
    g.started()
    g.tick(player)
    after, given = g.save(), g.read(larkspur[0] + 0xD0)
    g.load(before)
    assert g.read(larkspur[0] + 0xD0) == given - 1, 'the slot\'s reference released'
    g.load(after)
    g.agree()
    assert g.read(slots) == larkspur[0] and g.read(larkspur[0] + 0xD0) == given
    lines = len(g.mends())
    g.load(after)
    assert len(g.mends()) == lines and g.read(larkspur[0] + 0xD0) == given, 'an agreeing world mends nothing'
    print("Keeper: three loads in a row over the gift, then the world after it, then that world again: "
          "each as the world has it, an agreeing one untouched: PASS")


def restored(data):
    """The other way: the world has an artefact in a kit that is not current (kept from an earlier
    life), the kit's object has it no more (its own run took it out after the world was saved).
    The load puts it back, with the slot's reference."""
    g = Worlds(data)
    _, spring = pools(g)
    g.started()
    p0, _, _ = g.kit(4, 0)
    p1, inv1, slots1 = g.kit(4, 0, kit=1)
    g.current(4, 0)
    kept = spring[0]
    g.word(slots1 + 4, kept)
    g.word(kept + 0xD0, 11)
    g.word(kept + 0x250, inv1)
    g.word(kept + 0x254, 17)
    g.word(kept + 0x280, 5)
    g.word(kept + 0x2A0, 0)
    world = g.save()
    g.word(slots1 + 4, 0)                               # its own run: out of the slot
    g.word(kept + 0xD0, 10)
    g.word(kept + 0x250, 0)
    g.word(kept + 0x280, 6)
    g.load(world)
    g.agree()
    assert g.read(slots1 + 4) == kept and g.read(kept + 0xD0) == 11
    assert g.mends() == ["srp: keeper: a world's load restores place 4 kit 1 slot 17: artefact id 4"], g.lines
    assert g.spawn(4, 1, inv1) == [kept]
    print("Keeper: the world has an artefact in a kit whose object lost it: the load puts it back: PASS")


def registry_walk(data):
    g = Worlds(data)
    for kit in range(3):
        g.kit(0, 0, kit)
    # Isolate the final hook. No current-kit deserializer reads the vectors first.
    place_reads, id_reads = [], []
    def watch(out, begin, size):
        g.emu.hook_add(UC_HOOK_MEM_READ, lambda emu, access, addr, n, value, user: out.append((addr, n)),
                       begin=begin, end=begin + size - 1)
    watch(place_reads, g.places, 20 * 0x30)
    watch(id_reads, g.storage, 0x200)
    for holes in (0, 3):
        g.word(g.world + 0x18944, g.storage + 4 * holes)
        g.emu.mem_write(g.world + 0x18FE0, b'\x01')
        g.load(({}, {}, 0))
        assert not place_reads and not g.mends()
        assert g.read(g.world + 0x18FE0) & 0xFF == 0
    g.word(g.world + 0x18944, g.storage)
    first, second = pools(g)
    id_reads.clear()
    g.load(({}, {}, 0))
    assert place_reads and not g.mends()
    assert id_reads == [(g.storage + 4 * n, 4) for n in range(len(first) + len(second))], id_reads
    print("Keeper: empty and all-null registries skip the roster, a populated one read once across three kits: PASS")


ROOM_AT, ROOM_END = 0x2CFFD1, 0x2CFFEE        # game_world_core's constructor: the registry's begin, end, capacity
RELEASE_AT, RELEASE_END = 0x2D0330, 0x2D035B  # its destructor: two vectors cleared (the registry's references released)
GAME_ALLOCATOR = 0x1F1D9C4                    # the game's allocator (the cooks')
MALLOC, FREE = 0xE4F90, 0x1539D0              # doug_lea_allocator's malloc_impl (ESI, EAX the size; `ret 4`) and free_impl


def registry_room(data):
    g = Keeper(data)
    allocated, freed = [], []
    allocator = g.block(0x40)
    g.word(GAME_ALLOCATOR, allocator)

    def malloc(emu, address, size, _):
        esp = emu.reg_read(UC_X86_REG_ESP)
        block = g.block(emu.reg_read(UC_X86_REG_EAX))
        allocated.append((emu.reg_read(UC_X86_REG_ESI), emu.reg_read(UC_X86_REG_EAX), block))
        emu.reg_write(UC_X86_REG_EAX, block)
        emu.reg_write(UC_X86_REG_ESP, esp + 8)
        emu.reg_write(UC_X86_REG_EIP, g.read(esp))

    def free(emu, address, size, _):
        esp = emu.reg_read(UC_X86_REG_ESP)
        freed.append((emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_EAX)))
        emu.reg_write(UC_X86_REG_ESP, esp + 4)
        emu.reg_write(UC_X86_REG_EIP, g.read(esp))
    g.emu.hook_add(UC_HOOK_CODE, malloc, begin=MALLOC, end=MALLOC)
    g.emu.hook_add(UC_HOOK_CODE, free, begin=FREE, end=FREE)
    world = g.world                             # its registry made again by the constructor's own code
    inline = world + 0x1894C
    g.emu.reg_write(UC_X86_REG_EBX, world)
    g.emu.reg_write(UC_X86_REG_ESP, 0x2100F000)
    g.emu.emu_start(ROOM_AT, ROOM_END, count=100_000)
    begin, end, capacity = (g.read(world + off) for off in (0x18940, 0x18944, 0x18948))
    assert allocated == [(allocator, 255 * 4, begin)] and end == begin and capacity == begin + 255 * 4, \
        (allocated, hex(begin), hex(end), hex(capacity))
    mine, own = g.anomaly(['Spring'] * 28, containers=2)
    hidden, pool = g.anomaly(['Larkspur', 'Onyx', 'Spring'] * 40, containers=0)
    g.register(mine)
    g.register(hidden)
    assert g.ids() == own + pool and [g.read(a + 0x27E) & 0xFF for a in own + pool] == list(range(148))
    assert all(g.read(a + 0xD0) == 11 for a in own + pool), 'each held by the registry once'
    g.emu.reg_write(UC_X86_REG_EBP, world)
    g.emu.reg_write(UC_X86_REG_EBX, 0)
    g.emu.reg_write(UC_X86_REG_ESP, 0x2100F000)
    g.emu.emu_start(RELEASE_AT, RELEASE_END, count=1_000_000)
    assert all(g.read(a + 0xD0) == 10 for a in own + pool), 'each reference released by the game\'s clear'
    assert freed == [(allocator, begin)], freed
    assert [g.read(world + off) for off in (0x18940, 0x18944, 0x18948)] == [inline, inline, inline + 0x200]
    # A core world whose registry stayed inline (no block given) is left to the game.
    freed.clear()
    g.emu.reg_write(UC_X86_REG_EBP, world)
    g.emu.reg_write(UC_X86_REG_ESP, 0x2100F000)
    g.emu.emu_start(RELEASE_AT, RELEASE_END, count=1_000_000)
    assert not freed
    print("Keeper: the core world's artefact registry has room for 255 (a block of the game's allocator), Radar's "
          "148 registered by the game's own register_artefacts, the block freed after the destructor's clear: PASS")


def loads(data):
    registry_walk(data)
    start(data)
    other_kit(data)
    departed(data)
    in_a_row(data)
    restored(data)


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    keeper_exclusives(patched)
    registry_room(patched)
    check(patched)
    late_join(patched)
    loads(patched)


if __name__ == '__main__':
    main()
