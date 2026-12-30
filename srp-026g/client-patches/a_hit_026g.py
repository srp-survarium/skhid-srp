"""A player who can be hit, for the checks that run the built exe in Unicorn and ask what our skills and rules make of a hit:
the game deals it, whole (base_player::hit), in a match that is told of it (a_match_026g.py)."""
import struct

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESP

import a_match_026g as a_match

HIT_BONE, HIT_PART, HIT_RECEIVER = 0x2D9A60, 0x2D9AE0, 0x118
RANGED, BLUNT, SLASH, EXPLOSIVE, TOXIC, RADIATION, FIRE, SHOCK = KINDS = range(8)
TIME = 600_000
NEVER = 0xFFFFFFFF
#: memory of this module's own: the match's options and statistics, what is called, the rest
ROOM, ROOM_SIZE = 0x6F000000, 0x100000
OPTIONS, STATISTICS, CALLED, THINGS = (ROOM + at for at in (0, 0x60000, 0x6F000, 0x70000))
PLACES = 20
#: the statistics' methods, and where they are of the world; of a world, its statistics; what makes something a bullet
STATISTICS_METHODS, OF_WORLD, HAS_STATISTICS, BULLET = 0xA0755C, 0x3238, 0x18FA8, 0xA19160
#: what is called here, and what of the game's is no part of a hit (its rules): what each takes off
WOUNDED, ARRIVES, HEARS, BACK = (CALLED + 0x10 * n for n in range(1, 5))
RULES = 0x2D1EA0
TAKES = {WOUNDED: 0, ARRIVES: 0, HEARS: 0, RULES: 8}


def words(*values):
    return b"".join(struct.pack("<f" if isinstance(value, float) else "<I", value) for value in values)


class Victim:
    """Makes a live player of a fixture's one who can be hit. `parts` are the names of the body to make, or of the body that is
    there already the parts, by name; one who `dies` of it has a body and a head too. Nobody protects it, and it has no armour.
    `match` is the match they are in, of the fixture's world if there is one."""

    def __init__(self, emu, player, stack, parts):
        self.emu, self.player, self.stack, self.next = emu, player, stack, THINGS
        if any(start == ROOM for start, *_ in emu.mem_regions()):
            self.next, self.match = emu.victim.next, emu.victim.match                  # what that one was given stays
        else:
            emu.mem_map(ROOM, ROOM_SIZE, UC_PROT_ALL)
            self.match = a_match.Match(emu, stack, self.read(player + a_match.IN_WORLD) or a_match.WORLD)
            for at in TAKES:
                emu.hook_add(UC_HOOK_CODE, lambda emu, at, *_: emu.victim.called(at), begin=at, end=at)
        emu.victim = self                                                              # the last one made is who is hit
        self.dies, self.told, self.arrived = False, {}, None
        if not isinstance(parts, dict):
            self.poke(player + 0x2E0, self.put(bytes(0x520)))
            parts = {name: self.put(bytes(0x310)) for name in parts}
            for (name, at), after in zip(parts.items(), [*parts.values()][1:] + [0]):
                self.poke(at, after)
                self.poke(at + 0x7C, self.read(player + 0x2E0), self.put(name.encode() + b"\0"))
                self.poke(at + 0x9C, 1.0, 1.0)
            self.poke(self.read(player + 0x2E0) + 0x108, len(parts), 0, *([*parts.values()][n] for n in (0, -1)))
        self.model, self.parts, self.kinds = self.read(player + 0x2E0), parts, {}
        self.poke(self.model + 0x32C, NEVER)
        self.poke(self.model + 0x3B0, player, 0, self.model)
        self.poke(self.model + 0x2C8, 8, 0)
        self.poke(self.model + 0x2C8 + 0x24, self.put(words(8, 0) + self.functor(HEARS) + words(0)))
        for name, at in parts.items():
            for vector, first, end in ((0x30, 0x3C, 0x7C), (0xDC, 0xE8, 0x2E8)):       # its affects, what hit it
                self.poke(at + vector, at + first, at + first, at + end)
            for kind in KINDS:
                self.kinds[name, kind] = self.put(words(self.kinds.get((name, kind - 1), 0), kind).ljust(0x24, b"\0"))
            self.poke(at + 0x18, self.kinds[name, KINDS[-1]])
            self.poke(at + 0x2F8, self.put(self.functor(WOUNDED) + self.functor(0) + words(self.read(at + 0x2F8))))
        emu.mem_write(player + 0x33C, b"\1\0")
        recent = self.put(bytes(0x80))
        self.poke(player + 0x2E8, recent, recent, recent + 0x80)
        kit = self.emu.mem_read(player + 0x115, 1)[0]
        self.poke(player + 0x6C0 + 0x48, self.read(player + 0x6B8) + 0xF4 + kit * 0x704)
        self.poke(player + a_match.IN_WORLD, self.match.core)
        self.poke(self.match.core + HAS_STATISTICS, STATISTICS)
        self.poke(STATISTICS, STATISTICS_METHODS)
        self.poke(STATISTICS + OF_WORLD, self.match.core, OPTIONS, PLACES)
        self.poke(STATISTICS + 8 + 0x31C8, OPTIONS)
        self.poke(STATISTICS + 8 + 0x31E0, PLACES)
        for place in range(PLACES):                                                    # too old hands to be helped
            self.poke(OPTIONS + place * 0x45FC + 0x45F4, 10)

    def put(self, made):
        at, self.next = self.next, self.next + (len(made) + 15 & ~15)
        assert self.next <= ROOM + ROOM_SIZE
        self.emu.mem_write(at, made)
        return at

    def poke(self, at, *values):
        self.emu.mem_write(at, words(*values))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def float(self, at):
        return struct.unpack("<f", self.emu.mem_read(at, 4))[0]

    def text(self, at):
        return bytes(self.emu.mem_read(at, 16)).split(b"\0")[0].decode()

    def functor(self, called):
        return words((self.put(words(0, called)) | 1) if called else 0).ljust(0x20, b"\0")

    def called(self, at):
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 + 4 * n)
        if at == WOUNDED:
            self.told[self.text(arg(1))] = self.float(sp + 12)
        elif at == ARRIVES:
            self.arrived = self.float(arg(2)), self.float(arg(3))
        elif at == HEARS and self.dies:
            emu.mem_write(self.player + 0x33D, b"\1")
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + TAKES[at])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def armour(self, name, kind, share):
        self.poke(self.kinds[name, kind] + 8, share)

    def last_protector(self, name):
        """Lets `arrived` say what of a hit's damage and piercing arrives at the part's own protectors, which are none."""
        node = self.put(words(0, 0) + self.functor(ARRIVES) + self.functor(0) * 2 + words(0))
        self.poke(self.parts[name] + 0xC4, node, node)

    def hit(self, name, kind, damage, piercing=0.0, by=0, of=0, attacker=None, time=TIME):
        """What a hit on a part did to it; None when it never reached it. `attacker` is a place."""
        whose = 0 if attacker is None else self.put(words(0, attacker))
        if by and whose and self.read(by) == BULLET:
            self.is_there(attacker)
        part = self.put(bytes(0x4C) + words(self.put(name.encode() + b"\0")))
        return self.deal(HIT_PART, name, time, whose, part, kind, float(damage), float(piercing), by, of)

    def is_there(self, place):
        """Who shoots plays, and has a sight on which the client marks what they hit."""
        entry = self.read(self.match.core + a_match.HAS_PLACES) + 0x30 * place
        self.match.plays(place, self.read(entry + 4 * self.emu.mem_read(entry + 0xC, 1)[0]) or None)

    def deal(self, fn, name, *args):
        """The same of a hit as `fn` takes it."""
        self.told, self.arrived = {}, None
        self.emu.mem_write(self.stack - 4 * len(args) - 4, words(BACK, *args))
        self.emu.reg_write(UC_X86_REG_ESP, self.stack - 4 * len(args) - 4)
        self.emu.reg_write(UC_X86_REG_ECX, self.player + HIT_RECEIVER)
        self.emu.emu_start(fn, BACK, count=2_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == BACK and self.emu.reg_read(UC_X86_REG_ESP) == self.stack
        return self.told.get(name)
