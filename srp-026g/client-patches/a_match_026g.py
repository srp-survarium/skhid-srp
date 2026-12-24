"""A match that is told of hits, deaths and shots, for the checks that run the built exe in Unicorn and ask what our patches make
of one: the game tells it, whole (player_events.rs, check_player_events_026g.py)."""
import struct

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP

KILLED = 0x2DA170
NOBODY = 0xFF
#: memory of this module's own: a world, who plays where, its events, whoever this makes, what they are made of
ROOM, ROOM_SIZE = 0x6A000000, 0x200000
WORLD, ROSTER, POOL, NODES, NAMES, BACK, PEOPLE, THINGS = (
    ROOM + at for at in (0, 0x1A000, 0x1A800, 0x1A840, 0x1C000, 0x1CF00, 0x20000, 0x160000))
PLACES, PERSON, NODE, NODE_COUNT = 20, 0x10000, 0x2C, 0x80
#: a world: its events and their room, its places, whether it leaves its events out
EVENTS, EVENT_POOL, HAS_PLACES = 0x12740, 0x12750, 0x18458
#: a player: their faces' methods, inventory, place, world, body, profile
HOLDER, INVENTORY, SHOOTS, PLACE, IS_HIT, IN_WORLD, BODY, LIFE, PROFILE = 0x108, 0x10C, 0x110, 0x114, 0x118, 0x120, 0x2E0, 0x328, 0x6B8
FACES = {HOLDER: 0xA10B04, SHOOTS: 0xA10B18, IS_HIT: 0xA10B24}
#: a body's parts; a part's name, the most it has and what it has
PARTS, PART_NAME, PART_MOST, PART_HAS = 0x110, 0x80, 0x9C, 0xA0
BODY_OF = ("infection", "body", "head", "pain", "left_leg")
#: a gun's item, and the numbers of a blow with it
GUN_ITEM, BLOW = 0x10, 0x53C
#: a bullet: what shot it, its ammunition, how often its way changed and how often it glanced off
BY_ITEM, AMMO, CHANGES, RICOCHETS = 0xC, 0x40, 0x84, 0x88
KIND, NEXT, TIME = 0x18, 0x1C, 0x24


class Match:
    """`core` is the check's own world, else one is made. What of it is not there yet is made too."""

    def __init__(self, emu, stack, core=WORLD):
        self.emu, self.stack, self.core, self.next, self.names = emu, stack, core, THINGS, {}
        emu.mem_map(ROOM, ROOM_SIZE, UC_PROT_ALL)
        if not self.read(core + HAS_PLACES):
            self.poke(core + HAS_PLACES, ROSTER)
        for n in range(NODE_COUNT):
            emu.mem_write(NODES + NODE * n, struct.pack("<I", NODES + NODE * (n + 1)).ljust(NODE, b"\xCC"))    # used before
        self.poke(POOL + 0x20, NODES, 0, NODE_COUNT)
        self.poke(core + EVENT_POOL, POOL)

    def poke(self, at, *words):
        self.emu.mem_write(at, struct.pack(f"<{len(words)}I", *(word & 0xFFFFFFFF for word in words)))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def put(self, size):
        at, self.next = self.next, self.next + (size + 15 & ~15)
        assert self.next <= ROOM + ROOM_SIZE
        return at

    def name(self, name):
        if name not in self.names:
            self.names[name] = NAMES + 0x20 * len(self.names)
            self.emu.mem_write(self.names[name], name.encode() + b"\0")
        return self.names[name]

    def plays(self, place, player=None, kit=0, spawned=0):
        """A player at a place, and what they have to have; one of the check's own, or one made here."""
        player = player or PEOPLE + PERSON * place
        self.poke(self.read(self.core + HAS_PLACES) + 0x30 * place + 4 * kit, player)
        self.emu.mem_write(self.read(self.core + HAS_PLACES) + 0x30 * place + 0xC, bytes([kit]))
        self.emu.mem_write(player + PLACE, bytes((place, kit)))
        for at, methods in FACES.items():
            self.poke(player + at, methods)
        self.poke(player + IN_WORLD, self.core)
        self.poke(player + LIFE, spawned)
        for at, size in ((INVENTORY, 0x190), (PROFILE, 0x2000)):
            if not self.read(player + at):
                self.poke(player + at, self.put(size))
        if not self.read(player + BODY):
            self.has(player)
        return player

    def has(self, player, order=BODY_OF, **health):
        """A body, its parts in this order, whole but for what is said."""
        parts = [self.put(0xB0) for _ in order]
        for part, after, name in zip(parts, parts[1:] + [0], order):
            self.poke(part, after)
            self.poke(part + PART_NAME, self.name(name))
            self.emu.mem_write(part + PART_MOST, struct.pack("<2f", 1.0, health.get(name, 1.0)))
        body = self.put(0x3C0)
        self.poke(body + PARTS, parts[0])
        self.poke(player + BODY, body)

    def bullet(self, item, changes=0, ricochets=0, blow=False, icon=0):
        """Shot from a gun's item, or a blow with that gun."""
        bullet = self.put(0x90)
        ammo = item - GUN_ITEM + BLOW
        if not blow:
            ammo = self.put(0x60)
            self.emu.mem_write(ammo + 0x50, bytes([icon]))
        self.poke(bullet + BY_ITEM, item)
        self.poke(bullet + AMMO, ammo)
        self.poke(bullet + CHANGES, changes)
        self.emu.mem_write(bullet + RICOCHETS, bytes([ricochets]))
        return bullet

    def item(self, icon=0):
        """An item in no slot; as well a gun's."""
        item = self.put(BLOW + 0x60) + GUN_ITEM
        self.emu.mem_write(item + 0x224, bytes([icon]))
        self.poke(item + 0x254, 0x17)
        self.poke(item + 0x25C, self.put(0x230))
        return item

    def is_killed(self, victim, now, by=NOBODY, bone="chest", source=0, bullet=0):
        """A player dies by a place, of a hit on a bone, by an item, by a bullet: the event the world has of it then."""
        arguments = now, by, self.name(bone), source, bullet
        sp = self.stack - 4 * (len(arguments) + 1)
        self.poke(sp, BACK, *arguments)
        self.emu.reg_write(UC_X86_REG_ESI, victim)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        before = self.events()
        self.emu.emu_start(KILLED, BACK, count=2_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == BACK and self.emu.reg_read(UC_X86_REG_ESP) == self.stack
        (event,) = set(self.events()) - set(before)
        return event

    def events(self):
        """Where the world's events are, in their order."""
        events, at = [], self.read(self.core + EVENTS + 4)
        while at:
            events.append(at)
            at = self.read(at + NEXT)
        return events
