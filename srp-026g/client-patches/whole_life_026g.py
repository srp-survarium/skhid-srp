"""A player whose whole life the built exe runs, for the Unicorn checks of what a patch adds to a birth, a removal or a death, or to
what a world has of a player. These are Rust from one end to the other (patches 519 to 521), so there is no place within them to
start at: a check has the player born, taken out of the world, killed, saved and loaded, and finds here all that this goes through
beside what it is about: a body, what makes it go, a stamina, and somebody who draws none of it."""
import struct
from contextlib import contextmanager, nullcontext
from typing import NamedTuple

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP

import quiet_player_026g as quiet_player

#: base_player's: a birth (when, where the feet are, two angles), how one comes into the world and goes out of it (whether for
#: good), a round's start; the game's own player's death (when); a death as the match hears of it (ESI who died; when, whose
#: place did it, which bone, with what, which bullet); and what a world has of one, to be saved and to be loaded
BIRTH, INSERT, REMOVE, RESET, DEATH = 0x2DAC00, 0x2DA850, 0x2DA790, 0x2DBED0, 0x1F28E0
KILLED, SAVE, LOAD = 0x2DA170, 0x2DAF60, 0x2DB490
#: this module's own memory: a part for each player, in which are their controller, the rest that they need, and a world's bytes
ROOM, ROOM_SIZE, EACH, CONTROLLER_SIZE, THINGS, SAVED = 0x6C000000, 0x1000000, 0x34000, 0x2C790, 0x2D000, 0x2000
BACK = ROOM + ROOM_SIZE - 0x10
#: a player's own (quiet_player_026g.py has the others)
HIT_RECEIVER, CORE, ALIVE, INSERTED, SPOTTED_TIME, CONTROLLER, HIT_MODEL = 0x118, 0x120, 0x33C, 0x33F, 0x348, 0x494, 0x498
OWN_SHOWS = 0x3A8
#: a controller's world and its two sizes; the match's statistics; the lists of a match's ticks
IN_WORLD, SIZES, STATISTICS = 0x14, 0x60, 0x18FA8
#: the class of a player's body as it is hit
HIT_BODY = 0x9E2AF4
#: a body's parts (how many, .., the first, the last), whose it is and who protects it first; of a part its size, its affects and
#: hits, its body and name, how well it is; and which ones the game looks up whenever somebody is born or dies
PARTS, OWNER, PROTECTOR, PART_SIZE, LISTS, WHOSE, HEALTH = 0x108, 0x3B0, 0x3B8, 0x310, {0x30: (0x3C, 0x7C), 0xDC: (0xE8, 0x2E8)}, 0x7C, 0x9C
NAMES = ("pain", "infection", "body", "head")
#: the game's own functions that such a call goes through, and what they are while it does: no clips and no effects are there, a
#: body is moved in no physics world, whoever has clips stands at the middle of the world, and that they do not come back is
#: shown to nobody
SAYS_DISABLED = "8a442404888140030000c20400"
STANDS_IN = {
    0x1F2990: SAYS_DISABLED,
    0x70EE0: "c20400", 0x391BE0: "c3", 0x2DE7F0: "c3", 0x2D9690: "c20400", 0x2DA4B0: "c3", 0x2DDAD0: "c20800", 0x2DDDF0: "c20c00",
    0x2DE560: "c20400", 0x395B50: "c20800", 0x395690: "c20400", 0x391DB0: "c3", 0x39ED10: "c20400",
    0x39F360: "578b7c240c31c0b910000000f3ab5f8b442408c7000000803fc740140000803fc740280000803fc7403c0000803fc20c00",
}
#: what makes a body go is put where a life begins: only the original asks its physics world for it
ORIGINALS = {0x7F310: "c20400"}
#: the copy of a player's clips (where to put it), a world's new event, and that the world has it
CLIPS_COPIED, EVENT_NEW, EVENT_FILE = 0x395AF0, 0x2D43B0, 0x2D0A60
#: the imports that take a lock and leave it, and that say what a counter is at
IMPORTS = {0x870114: "b801000000c20400", 0x8700CC: "c20400", 0x870158: "b801000000c20400"}
#: a world's writer of a yes or no, which is told last what it is called, and the last that the game itself has of a player
WRITES_BOOL, LAST = 0x80FA0, b"m_respawn_disabled"
#: the first of the writers' switches (-debug_hash_mismatch: the dump of a world's names, with the second, which stays off):
#: with it on every value of a world goes through the game's writer of its kind with its name, and is the same bytes
NAMED = 0x1F1D32C
#: what is before the numbers of the objects in a player's hands and on the way there, as nothing here has effects: a word for
#: each thing they own, whose count is in their profile, and how they are
A_THING, COUNTED, HOW_THEY_ARE = 4, 0x1564, 3 + 4 * 4
#: how much of a player's part of a world is of the guns they took, before the game's own (patch 85)
TAKEN_GUNS = 29
#: the classes of a gun as an item and of an item of no class of its own
GUNS_ITEM, AN_ITEM = 0xA0422C, 0xA1395C
#: the methods of an item in an inventory that such a call asks for: nothing happens, and it is of no class of its own
ITEM = {0x1C: "c3", 0x20: "c3", 0x2C: "c20800", 0x30: "c3", 0x34: "c3", 0x38: "c3", 0x3C: "c3", 0x40: "c20800", 0x44: "c21000",
        **dict.fromkeys(range(0x4C, 0x68, 4), "31c0c3"), 0x68: "c20800", 0x6C: "c20c00", 0x70: "c20400"}
#: those of what is in the hands: whose it is, that it is made ready, taken (whether at once) and put away
HELD = {0x10: "c20400", 0x14: "c3", 0x18: "c20400", 0x1C: "c20400"}


@contextmanager
def up_to(emu, at, writes=False):
    """A run of the emulator within this ends as soon as the game reads there, or writes: what comes before in a function that is
    not run whole is done. It has to come to that. In a death each patch has had its say as the game reads what makes them go
    (CONTROLLER), in a removal as it writes that they are in no world (INSERTED)."""
    came = []

    def comes(emu, *_):
        came.append(True)
        emu.emu_stop()

    hook = emu.hook_add(UC_HOOK_MEM_WRITE if writes else UC_HOOK_MEM_READ, comes, begin=at, end=at)
    yield
    emu.hook_del(hook)
    assert came, f"never {'wrote' if writes else 'read'} {at:#x}"


class State(NamedTuple):
    """What a world has of a player: of the guns they took, the game's own with where in it the numbers are of what is in their
    hands and on the way there, and what other patches have behind it."""

    guns: bytes
    own: bytes
    behind: bytes
    hands: int

    def holding(self, held, pending=None):
        """The same with other objects there."""
        numbers = bytes([held, held if pending is None else pending])
        return self._replace(own=self.own[:self.hands] + numbers + self.own[self.hands + 2:])


class Life:
    """`player` has a class, a profile, a place, a world and an inventory; whatever else is not there is made here. They are in
    the world. `stack`: where a call's stack ends. `patched`: whether the exe has our patches."""

    def __init__(self, emu, player, stack, patched=True):
        self.emu, self.player, self.stack, self.taken_guns = emu, player, stack, TAKEN_GUNS if patched else 0
        self.stands_in = STANDS_IN if patched else STANDS_IN | ORIGINALS
        if not any(start == ROOM for start, *_ in emu.mem_regions()):
            emu.mem_map(ROOM, ROOM_SIZE, UC_PROT_ALL)
            emu.whole_lives, emu.nobody_draws = [], False
        self.room = ROOM + EACH * len(emu.whole_lives)
        assert self.room + EACH <= BACK
        self.next = self.room + THINGS
        emu.whole_lives.append(self)
        quiet_player.quiet(emu, player, self.put(bytes(quiet_player.SIZE)))
        self.has_parts()
        self.controller = self.room
        self.poke(self.controller + SIZES, 0.76, 1.8, 0.76, 1.1)
        self.poke(player + quiet_player.BODY, self.put(struct.pack("<2I", self.controller, self.put(bytes(0x40)))))
        self.poke(player + HIT_MODEL, self.put(struct.pack("<I", self.put(struct.pack("<I", HIT_BODY)))) - 0x12C)
        self.poke(player + OWN_SHOWS, self.put(struct.pack("<I", self.methods({4: "c3", 8: "c20800", 0xC: "c20c00"}, 4))))
        if not self.read(player + HIT_RECEIVER):
            self.poke(player + HIT_RECEIVER, self.methods({0x28: "8d81f4020000c3"}, 0x40))       # where they stand (+40Ch)
        self.has(self.read(player), {0x50: SAYS_DISABLED})
        self.has(self.read(self.read(player + quiet_player.HANDS)), HELD)
        first = emu.whole_lives[0]
        if self is first:
            self.tree, self.event = self.put(struct.pack("<I", 1000)), self.put(bytes(0x40))
            self.imports = {at: self.put(bytes.fromhex(code)) for at, code in IMPORTS.items()}
        self.tree, self.event, self.imports = first.tree, first.event, first.imports
        self.enters()

    # memory

    def read(self, at, size=4):
        return int.from_bytes(self.emu.mem_read(at, size), "little")

    def poke(self, at, *values):
        self.emu.mem_write(at, b"".join(struct.pack("<f" if isinstance(value, float) else "<I", value) for value in values))

    def put(self, made):
        at, self.next = self.next, self.next + (len(made) + 15 & ~15)
        assert self.next <= self.room + EACH - SAVED
        self.emu.mem_write(at, made)
        return at

    def has(self, methods, does):
        """A class does this where it does nothing yet."""
        for slot, code in does.items():
            if not self.read(methods + slot):
                self.poke(methods + slot, self.put(bytes.fromhex(code)))

    def methods(self, does, slots):
        at = self.put(bytes(4 * slots))
        self.has(at, does)
        return at

    def has_parts(self):
        """Their body has each part of NAMES, whatever it has already."""
        body = self.read(self.player + quiet_player.WOUNDS)
        self.poke(body + OWNER, self.player)
        self.poke(body + PROTECTOR, body)
        parts = [self.read(body + PARTS + 8)] if self.read(body + PARTS) else []
        while parts and self.read(parts[-1]):
            parts.append(self.read(parts[-1]))
        there = {bytes(self.emu.mem_read(self.read(at + WHOSE + 4), 0x10)).split(b"\0")[0].decode() for at in parts}
        for name in NAMES:
            if name in there:
                continue
            at = self.put(bytes(PART_SIZE))
            if parts:
                self.poke(parts[-1], at)
            parts.append(at)
            self.poke(at + WHOSE, body, self.put(name.encode() + b"\0"))
            self.poke(at + HEALTH, 1.0, 1.0)
            for vector, (first, end) in LISTS.items():
                self.poke(at + vector, at + first, at + first, at + end)
        self.poke(body + PARTS, len(parts), 0, parts[0], parts[-1])

    # calls

    @contextmanager
    def nobody_draws(self):
        """The game's own that stand in are so for one call: a check may have others of its own there. Or for all the calls that it
        makes within this, which is faster."""
        if self.emu.nobody_draws:
            yield
            return
        copied = b"\x8b\x44\x24\x04\xc7\x00" + struct.pack("<I", self.tree) + b"\xc2\x04\x00"
        made = {at: bytes.fromhex(code) for at, code in self.stands_in.items()}
        made |= {CLIPS_COPIED: copied, EVENT_NEW: b"\xb8" + struct.pack("<I", self.event) + b"\xc3", EVENT_FILE: b"\xc3"}
        made |= {at: struct.pack("<I", code) for at, code in self.imports.items()}
        before = {at: bytes(self.emu.mem_read(at, len(code))) for at, code in made.items()}
        self.emu.nobody_draws = True
        try:
            self.write_code(made)
            yield
        finally:
            self.write_code(before)
            self.emu.nobody_draws = False

    def write_code(self, made):
        for at, code in made.items():
            self.emu.mem_write(at, code)
            self.emu.ctl_remove_cache(at, at + len(code))

    def call(self, function, *arguments, **registers):
        named = {"ecx": UC_X86_REG_ECX, "esi": UC_X86_REG_ESI}
        with self.nobody_draws():
            sp = self.stack - 4 * len(arguments) - 4
            self.poke(sp, BACK, *arguments)
            self.emu.reg_write(UC_X86_REG_ESP, sp)
            for name, value in registers.items():
                self.emu.reg_write(named[name], value)
            self.emu.emu_start(function, BACK, count=5_000_000)
            at, sp = self.emu.reg_read(UC_X86_REG_EIP), self.emu.reg_read(UC_X86_REG_ESP)
            assert at == BACK and sp == self.stack, f"{function:#x} stopped at {at:#x}, {sp - self.stack:+#x}"

    def of_player(self, function, *arguments, in_physics):
        """`in_physics`: whether their body is in the physics world already, so that nothing has to come into it or leave it."""
        self.poke(self.controller + IN_WORLD, int(in_physics))
        self.call(function, *arguments, ecx=self.player)
        self.poke(self.controller + IN_WORLD, 0)

    # what becomes of them

    def enters(self):
        self.of_player(INSERT, 1, in_physics=True)

    def is_born(self, now, feet=(0.0, 0.0, 0.0), yaw=0.0, pitch=0.0):
        self.of_player(BIRTH, now, self.put(struct.pack("<3f", *feet)), yaw, pitch, in_physics=False)
        self.enters()

    def leaves(self):
        self.of_player(REMOVE, 1, in_physics=False)

    def dies(self, now):
        self.of_player(DEATH, now, in_physics=False)

    def begins_again(self):
        self.of_player(RESET, in_physics=False)

    def is_killed(self, now, by, bone="body", item=0, bullet=0):
        """The match hears that somebody killed them, which nobody counts. What the world has of it from then on."""
        world = self.read(self.player + CORE)
        counts = self.read(world + STATISTICS)
        self.poke(world + STATISTICS, 0)
        self.emu.mem_write(self.event, bytes(0x40))
        self.call(KILLED, now, by, self.put(bone.encode() + b"\0"), item, bullet, esi=self.player)
        self.poke(world + STATISTICS, counts)
        return bytes(self.emu.mem_read(self.event, 0x40))

    # what a world has of them

    def saved(self, living=False):
        """A State of them. It has them dead, whatever they are: where the living walk is in no such physics world. `living`: as
        they are, for a patched exe, whose bodies ask none."""
        saved = self.room + EACH - SAVED
        packet = self.put(struct.pack("<4I", 0, saved, SAVED, 0))
        writer, kept = self.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), self.put(bytes(4))
        ends = []

        def written(emu, *_):
            if bytes(emu.mem_read(self.read(emu.reg_read(UC_X86_REG_ESP) + 20), len(LAST))) == LAST:
                ends.append(self.read(packet + 12) + 1)

        def save(named):
            """What a world has of them: as a game writes it, or with every value by the game's writer with its name."""
            self.poke(packet + 12, 0)
            self.emu.mem_write(NAMED, bytes([named]))
            with nullcontext() if living else self.dead():
                self.of_player(SAVE, writer, 0, self.put(bytes(0x10)), kept, in_physics=False)
            self.emu.mem_write(NAMED, b"\0")
            return bytes(self.emu.mem_read(saved, self.read(packet + 12)))

        # Where the game's own part ends is where its last value is written, which only the named way tells: a game writes
        # its values straight to the packet's end. Both ways are to give the same bytes.
        hook = self.emu.hook_add(UC_HOOK_CODE, written, begin=WRITES_BOOL, end=WRITES_BOOL)
        named = save(True)
        self.emu.hook_del(hook)
        made, (end,) = save(False), ends
        assert made == named, "a world's values by their names are other bytes than a game writes"
        things = self.read(self.read(self.player + quiet_player.PROFILE) + COUNTED, 1)
        return State(made[:self.taken_guns], made[self.taken_guns:end], made[end:], A_THING * things + HOW_THEY_ARE)

    def loaded(self, state, now, of_another=False, living=False):
        """They are as a State has them, but that they live if they did. `of_another`: another game's world has it. `living`: it is
        such a State."""
        made = state.guns + state.own + state.behind
        at = self.room + EACH - SAVED
        self.emu.mem_write(at, made)
        reader = self.put(struct.pack("<3I", at, at, len(made)))
        kept = self.put(struct.pack("<I", self.tree))
        # What makes the living go is in no physics world while it is put where they stand, but is as the load goes on from there:
        # nothing has to come into one.
        hook = self.emu.hook_add(UC_HOOK_MEM_WRITE, lambda *_: self.poke(self.controller + IN_WORLD, int(living)),
                                 begin=self.player + SPOTTED_TIME, end=self.player + SPOTTED_TIME)
        with nullcontext() if living else self.dead():
            self.of_player(LOAD, reader, 0, kept, now, int(of_another), 0, 0, in_physics=False)
        self.emu.hook_del(hook)
        assert self.read(reader + 4) == at + len(made), "a player's part of a world ends elsewhere"

    @contextmanager
    def dead(self):
        alive = self.read(self.player + ALIVE, 1)
        self.emu.mem_write(self.player + ALIVE, b"\0")
        try:
            yield
        finally:
            self.emu.mem_write(self.player + ALIVE, bytes([alive]))
