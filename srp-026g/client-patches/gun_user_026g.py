"""Who has a gun in their hands, for the Unicorn checks of one thing a gun does.

A gun is one rule since patches 483 to 485 (docs/PLAN-RUST-ENGINE.md, parts 2c to 2e), and only its own calls lead to it: its
tick, its update, what its user may do, what a world has of it, and what its user's clips tell those who listen to them. They
read more of a gun and of its user than a check of one thing makes. `User` makes the rest: somebody alive who stands still,
with both arms whole and a kit that changes nothing, and a gun that does nothing by itself. What a check has made already it
keeps, but for what is in their hands and how they stand.

What a gun does goes as in the game: `goes_on` is an update of it with some keys down, and `tells` a clip's event.
"""
import contextlib
import struct

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP

import check_gun_026g as whole
import check_gun_numbers_026g as gun
from check_player_numbers_026g import SETTINGS, STAMINA

TICK, UPDATE, CAN_SPRINT, CAN_AIM, AIM, LOWER = \
    whole.GUN_TICK, whole.UPDATE, whole.CAN_SPRINT, whole.CAN_AIM, whole.AIM, whole.LOWER
SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE = range(1, 9)
PULL, HOLD, RELEASE = range(3)
SAVE, LOAD, PUT_AWAY = 0x2E3130, 0x2E3490, 0x2E2DB0
#: a shot of the original's alone, whose gun goes on by predicates a check of one thing does not make
SHOT, PUSHES = 0x2E23A0, 0x53
#: where a bullet begins: EDI the gun, and on the stack whose, from where, how fast, of what, when, who shot, ...
EMIT = 0x322830
KEYS, OF_A_GUN, NEVER = whole.KEYS, whole.OF_A_GUN, gun.NEVER
#: how much zeroed memory a user takes
ROOM = 0x4000
#: their body, which is more than the memory a check of one thing has: whoever has a gun here stands on even ground
BODY, BODY_SIZE = 0x5E000000, 0x2D000
# in it
CLIPS, POSTURE, CONTROLLER, WOUNDS, LUNGS, SPREADS, METHODS, CODE, STATES, KITS = \
    0, 0x80, 0x100, 0x400, 0x800, 0xA00, 0xB00, 0xC00, 0x1000, 0x2000
AMMUNITION, FIRES, OF_CLIPS, OF_A_SHOOTER, EVENT, WRITER, PACKET, READER, WORLD = \
    0x3800, 0x3BB0, 0x3BC0, 0x3BE0, 0x3C00, 0x3C40, 0x3C60, 0x3C80, 0x3D00
# and of what goes with a world
BESIDE_WRITER, BESIDE_PACKET, BESIDE_READER, BESIDE = 0x3C90, 0x3CB0, 0x3CC0, 0x3CD0
STATE = whole.STATE
#: of a state with parts, the first of them and the one it is in; of a part of a throw, the throw; of a throw, what it holds
#: and which of those; of a shot, how many go on
FIRST_PART, PART, THROW_OF, HOLDS, WHICH, QUEUED = 0x148, 0x150, 0x138, 0x17C, 0x180, 0x13C
#: the clips of a state here: their numbers begin with this
OWN_CLIP = 0x4C495000
#: how much of a world a gun has at most, and where in that its mechanism or its recoil is, after its item's own: it has no
#: chamber, and takes one kind of ammunition
WORLD_SIZE, AFTER_ROUNDS = 0x300, 12
#: a gun's item: the world it is in, its inventory and its entry in the dictionary; and of a world, its places, twelve kits each
IN_WORLD, INVENTORY, ENTRY, WORLDS_PLACES, OF_A_PLACE = 0x258, 0x260, 0x26C, 0x18458, 12
#: in the room of a user: that world's place of theirs, and where it says so
PLACE, PLACES = 0x3AC0, 0x3AF0
YES = 0x10
#: a gun's first state
FIRST_STATE = 0x328


class User:
    """`emu`'s: `player` with `weapon` in their hands, `room` the memory for the rest of them."""

    def __init__(self, emu, weapon, player, room):
        self.emu, self.weapon, self.player, self.room = emu, weapon, player, room
        code = room + CODE
        emu.mem_write(code, bytes.fromhex("c3"))                                      # ret
        emu.mem_write(code + YES, bytes.fromhex("b001c3"))                            # mov al, 1 / ret
        self.words(room + METHODS, *(code + YES if n == 6 else code for n in range(8)))
        clips, posture = room + CLIPS, room + POSTURE
        self.words(posture, room + METHODS)
        self.words(clips + 0x10, 1, 0, posture, posture, posture)
        self.words(clips + 0x4C, player)
        if all(begins != BODY for begins, _, _ in emu.mem_regions()):
            emu.mem_map(BODY, BODY_SIZE)
        emu.mem_write(BODY, bytes(BODY_SIZE))
        emu.mem_write(BODY + 0x202, b"\1")                                             # they have room above them
        emu.mem_write(BODY + whole.NUMBERS + whole.NORMAL, gun.floats(0, 1, 0))
        self.words(room + CONTROLLER, BODY)
        self.words(player + whole.HELD, weapon, weapon)                                # and what they are to hold
        for at, value in ((gun.WOUNDED, gun.WOUNDS_OF), (gun.MODEL, room + WOUNDS), (whole.CONTROLLER, room + CONTROLLER),
                          (gun.PROFILE, room + KITS)):
            if not self.word(player + at):
                self.words(player + at, value)
        emu.mem_write(player + gun.ALIVE, b"\1")
        if not self.word(weapon):
            self.words(weapon, OF_A_GUN)
        self.words(weapon + gun.USER, player)
        self.words(weapon + gun.CLIPS, clips)
        self.words(weapon + gun.CHOSEN_AT, gun.NEVER)
        self.words(weapon + whole.AT_HAND, 6)
        if not self.word(weapon + gun.RECOIL):
            self.words(weapon + gun.RECOIL, weapon)
            self.words(weapon + gun.RECOIL + 8, gun.NEVER)
        if not self.word(weapon + gun.SPREAD):
            self.words(weapon + gun.SPREAD, weapon, room + SPREADS, room + SPREADS + 0x40)

    def words(self, at, *values):
        self.emu.mem_write(at, struct.pack(f"<{len(values)}I", *(value & 0xFFFFFFFF for value in values)))

    def word(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stands(self, kind, motion=0):
        self.words(self.room + POSTURE + gun.KIND, kind, motion)

    def rested(self):
        """They have all their stamina. For a check that has no stamina of its own."""
        self.emu.mem_write(self.player + STAMINA, gun.floats(*SETTINGS))
        self.emu.mem_write(self.player + STAMINA + 0x6C, gun.floats(SETTINGS[0]))

    def breathes(self):
        """The three states of a breath, as initialize_logic (0x31D450) leaves them but for the ways between them: a gun
        at the eye is ticked with them. For a check that has no breath of its own."""
        breath, states = self.weapon + gun.BREATH, [self.room + LUNGS + 0x50 * n for n in range(3)]
        reserve, speed, penalty, delay = (breath + at for at in (0x50, 0x54, 0x58, 0x5C))
        for state, table, following in zip(states, (gun.NORMAL, gun.HOLDING, gun.SHORT), states[1:] + [0]):
            self.words(state, table, following)
            self.words(state + 0x18, self.weapon, self.player, self.weapon + gun.SWAY)
            self.words(state + 0x24, *((reserve,) if table == gun.HOLDING else (speed, penalty)))
        self.words(states[1] + 0x48, speed, delay)
        self.words(breath, 3, 0, states[0], states[2], states[0])
        self.words(breath + 0x38, self.weapon, self.player)
        self.emu.mem_write(breath + 0x40, gun.floats(0, 0, 0, 1, 5, 1, 0, 0))
        self.emu.mem_write(self.player + gun.LUNGS, gun.floats(5, 1, 2, 0.2, 1, 2, 0.1, 0.05, 0))

    def gun_does(self, what, *others, kind="a gun"):
        """The gun does `what`, and may go on to `others`: each the game's own, as its cook leaves it. One of `kind`, or with
        what it does by its methods."""
        kinds = whole.KINDS_OF_GUN[kind] if isinstance(kind, str) else kind
        methods = {**whole.METHODS, THROW: 0xA1C1B0, **kinds}
        self.emu.mem_write(self.room + STATES, bytes(KITS - STATES))
        self.can, self.parts, can = {}, [], (what, *others)
        for one in can:
            self.can[one] = self.state(methods[one], one)
        for one, after in zip(can, can[1:]):
            self.words(self.can[one] + 4, self.can[after])
        if THROW in can:
            throw, self.parts = self.can[THROW], [self.state(of, THROW) for of in whole.THROWING]
            for one, after in zip(self.parts, self.parts[1:] + [0]):
                self.words(one + 4, after)
                self.words(one + THROW_OF, throw)
            self.words(throw + FIRST_PART, self.parts[0], self.parts[-1], 0)
        self.words(self.weapon + FIRST_STATE, self.can[what])
        self.words(self.weapon + whole.DOES, self.can[what])
        self.listeners().clear()
        self.emu.mem_write(whole.STOP_SOUNDS, bytes.fromhex("c3"))

    def state(self, methods, what):
        at = self.room + STATES + STATE * (len(self.can) + len(self.parts))
        while self.word(at):
            at += STATE
        assert at + STATE <= self.room + KITS, "room for what a gun does"
        self.words(at, methods)
        self.words(at + whole.HAVE_IT, 1)
        self.words(at + whole.OF_GUN, self.weapon, what)
        self.words(at + whole.HAS_CLIPS, at + whole.OWN_CLIPS, 0xFF)
        self.words(at + whole.OWN_CLIPS, *(OWN_CLIP + (what << 4) + n for n in range(10)))
        return at

    def at(self):
        """What the gun does now: a state, or its part."""
        does = self.word(self.weapon + whole.DOES)
        return self.word(does + PART) if self.parts and does == self.can.get(THROW) else does

    def doing(self):
        return self.word(self.word(self.weapon + whole.DOES) + whole.ID)

    def is_done(self, done=True):
        self.emu.mem_write(self.at() + whole.DONE, bytes((done,)))

    def goes_on(self, call, *keys):
        """An update of the gun with these keys of its user's down: what it does after that."""
        self.words(self.player + gun.ACTIONS, sum(KEYS[key] for key in keys))
        call(UPDATE, {UC_X86_REG_ECX: self.weapon})
        return self.doing()

    def listeners(self):
        """Who listens to the clips of a user here: to which event, the function, whose it is, and their key."""
        emu = self.emu
        if not hasattr(emu, "who_listens"):
            emu.who_listens = []

            def listens(*_):
                name, functor, key = struct.unpack("<3I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 12))
                _, _, method, _, whose = struct.unpack("<5I", emu.mem_read(functor, 20))
                emu.who_listens.append((self.text(name), method, whose, key))

            def listens_no_more(*_):
                name, key = self.text(emu.reg_read(UC_X86_REG_EAX)), self.word(emu.reg_read(UC_X86_REG_ESP) + 8)
                mine = [n for n, one in enumerate(emu.who_listens) if (one[0], one[3]) == (name, key)]
                for n in mine[:1]:
                    del emu.who_listens[n]

            for at, gives_back, heard in ((whole.SUBSCRIBE, 0x14, listens), (whole.UNSUBSCRIBE, 8, listens_no_more)):
                emu.mem_write(at, struct.pack("<BH", 0xC2, gives_back))
                emu.hook_add(UC_HOOK_CODE, heard, begin=at, end=at)
        return emu.who_listens

    def text(self, at):
        return bytes(self.emu.mem_read(at, 32)).split(b"\0")[0].decode()

    def hears(self, event):
        """Whether what the gun does now listens to this."""
        return any(name == event and whose == self.at() for name, _, whose, _ in self.listeners())

    def tells(self, call, event, clip=0, *, at=0, of=None, domain=0):
        """The clips of the gun's user tell of an event of theirs at a time, by the one of its clips the gun waits for or another:
        all who listen to it hear it. Whether the clip is over then, and whether it goes on from its beginning."""
        waits, told = self.at(), self.room + EVENT
        if clip == 0:
            self.emu.mem_write(waits + whole.AWAITED, b"\0")
        self.words(told, of or self.player, self.word(waits + whole.OWN_CLIPS) + clip, 0, 0, at, 0, 0, 0, domain, 0)
        for name, method, whose, key in list(self.listeners()):
            if name == event and (name, method, whose, key) in self.listeners():
                call(method, {UC_X86_REG_ECX: whose}, told)
        again, over = self.emu.mem_read(told + 0x23, 2)
        return over, again

    def is_loaded(self, rounds=30, speed=100.0):
        """The gun has ammunition, and nothing comes of what goes on around it: its flash, its bullets (EMIT), its clips,
        what they tell it."""
        self.listeners()
        self.emu.mem_write(EMIT, struct.pack("<BH", 0xC2, 0x20))
        for words in range(4):
            self.emu.mem_write(self.nothing(words), struct.pack("<BH", 0xC2, 4 * words))
        self.words(self.room + OF_CLIPS, *map(self.nothing, (1, 1, 1, 1, 0, 2, 3)))
        self.words(self.room + CLIPS, self.room + OF_CLIPS)
        if self.word(self.weapon) == OF_A_GUN:
            for at in (0x94, 0xA4, 0xA8, 0xAC):
                self.words(OF_A_GUN + at, self.nothing(1))
        self.words(self.room + OF_A_SHOOTER, self.nothing(0), self.nothing(1))
        self.words(self.player + 0x110, self.room + OF_A_SHOOTER)
        self.words(self.weapon + 0x594, self.player + 0x110)
        self.emu.mem_write(self.player + 0x44C, gun.floats(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1))
        self.words(self.room + AMMUNITION + 0xD0, 9)
        self.words(self.room + AMMUNITION + 0x25C, self.room + WORLD)                 # an entry of nothing
        self.emu.mem_write(self.room + AMMUNITION + 0x2A4, gun.floats(speed))
        self.emu.mem_write(self.room + AMMUNITION + 0x2AC, b"\1")
        self.words(self.weapon + 0x538, self.room + AMMUNITION)
        self.words(self.weapon + gun.RANDOM, self.word(self.weapon + gun.RANDOM) or 1)
        self.emu.mem_write(self.weapon + 0x5B0, b"\1")
        if not self.word(self.weapon + whole.FIRES):
            self.emu.mem_write(self.room + FIRES, b"\1")
            self.words(self.weapon + whole.FIRES, self.room + FIRES)
        self.emu.mem_write(self.weapon + 0x5E4, bytes((rounds, rounds, 0, 1)))

    def nothing(self, words):
        return self.room + CODE + 0x20 + 4 * words

    # `call` is a check's way to call a function: (where, its registers, its arguments)
    def shoots(self, call, at):
        """The gun, loaded, at a time: its user pulls the trigger, and its clip shoots once. How its bullets begin; it is idle
        again after that, and at the eye if it was."""
        aim = ("aim",) if self.emu.mem_read(self.weapon + gun.AIMED, 1)[0] else ()
        bullets = []

        def begins(emu, *_):
            velocity, = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 12, 4))
            bullets.append(struct.unpack("<3f", emu.mem_read(velocity, 12)))

        hook = self.emu.hook_add(UC_HOOK_CODE, begins, begin=EMIT, end=EMIT)
        if self.emu.mem_read(UPDATE, 1)[0] == PUSHES:
            self.words(self.room + EVENT + 0x10, at)
            call(SHOT, {}, self.weapon, self.room + EVENT)
            self.emu.hook_del(hook)
            return bullets
        if FIRE not in getattr(self, "can", ()):
            self.gun_does(IDLE, FIRE)
        assert self.goes_on(call, "fire", *aim) == FIRE, "a gun that shoots"
        self.tells(call, "shoot", at=at)
        self.emu.hook_del(hook)
        self.is_done()
        assert self.goes_on(call, *aim) == IDLE, "a gun that has shot"
        return bullets

    @contextlib.contextmanager
    def in_a_world(self):
        """Its item is an entry of nothing if it is none yet, and the world it is in has its user."""
        its = {at: self.word(self.weapon + at) for at in (IN_WORLD, ENTRY)}
        place, _ = self.emu.mem_read(self.player + gun.KIT_BYTE - 1, 2)
        self.words(self.room + PLACE, *[self.player] * OF_A_PLACE)
        self.words(self.room + PLACES, self.room + PLACE - place * 4 * OF_A_PLACE)
        for at, value in ((IN_WORLD, self.room + PLACES - WORLDS_PLACES), (ENTRY, self.room + WORLD)):
            if not its[at]:
                self.words(self.weapon + at, value)
        try:
            yield
        finally:
            for at, value in its.items():
                self.words(self.weapon + at, value)

    def item_saved(self):
        """How much of a world is its item's own, which comes first: how good it is, and who has it in which slot, if it is in
        an inventory."""
        return 7 if self.word(self.weapon + INVENTORY) else 5

    def saved(self, call):
        """What a world has of the gun."""
        self.words(self.room + PACKET, 0, self.room + WORLD, WORLD_SIZE, 0)
        self.words(self.room + WRITER, 0, 0, 0, 0, 0, self.room + PACKET)
        self.words(self.room + BESIDE_PACKET, 0, self.room + BESIDE, 0x30, 0)
        self.words(self.room + BESIDE_WRITER, 0, 0, 0, 0, 0, self.room + BESIDE_PACKET)
        with self.in_a_world():
            call(SAVE, {UC_X86_REG_ECX: self.weapon}, self.room + WRITER, self.room + BESIDE_WRITER)
        return bytes(self.emu.mem_read(self.room + WORLD, self.word(self.room + PACKET + 12)))

    def is_as(self, call, world):
        """The gun is as a world has it, which has nothing else."""
        self.emu.mem_write(self.room + WORLD, world)
        self.words(self.room + READER, self.room + WORLD, self.room + WORLD, len(world))
        # what a burden it is stays out of their kit: it is there already, for most
        kit = self.word(self.player + gun.PROFILE) + gun.FIRST_KIT + self.emu.mem_read(self.player + gun.KIT_BYTE, 1)[0] * gun.KIT_STRIDE
        changes = bytes(self.emu.mem_read(kit, gun.KIT_STRIDE))
        self.words(self.room + BESIDE_READER, self.room + BESIDE, self.room + BESIDE, 0x30)
        with self.in_a_world():
            call(LOAD, {UC_X86_REG_ECX: self.weapon}, self.room + READER, self.room + BESIDE_READER, 0)
        self.emu.mem_write(kit, changes)
        assert self.word(self.room + READER + 4) == self.room + WORLD + len(world), "what a world has of a gun"
