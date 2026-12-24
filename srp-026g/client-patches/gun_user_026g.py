"""Who has a gun in their hands, for the Unicorn checks of one thing a gun does.

A gun is one rule since patches 483 and 484 (docs/PLAN-RUST-ENGINE.md, parts 2c and 2d), and only its own calls lead to it:
its tick, its update, a shot, what its user may do, what a world has of it. They read more of a gun and of its user than a check of one thing makes. `User` makes the
rest: somebody alive who stands still, with both arms whole and a kit that changes nothing, and a gun that does nothing by
itself. What a check has made already it keeps, but for what is in their hands and how they stand.
"""
import struct

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_ESP

import check_gun_026g as whole
import check_gun_numbers_026g as gun
from check_player_numbers_026g import SETTINGS, STAMINA

TICK, UPDATE, CAN_SPRINT, CAN_AIM, AIM, LOWER = \
    whole.GUN_TICK, whole.UPDATE, whole.CAN_SPRINT, whole.CAN_AIM, whole.AIM, whole.LOWER
SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE = range(1, 9)
SHOT, SAVE, LOAD, PUT_AWAY = 0x2E23A0, 0x2E3130, 0x2E3490, 0x2E2DB0
#: where a bullet begins: EDI the gun, and on the stack whose, from where, how fast, of what, when, who shot, ...
EMIT = 0x322830
KEYS, OF_A_GUN, NEVER = whole.KEYS, whole.OF_A_GUN, gun.NEVER
#: how much zeroed memory a user takes
ROOM = 0x4000
# in it
CLIPS, POSTURE, CONTROLLER, WOUNDS, LUNGS, SPREADS, METHODS, CODE, STATES, KITS = \
    0, 0x80, 0x100, 0x400, 0x800, 0xA00, 0xB00, 0xC00, 0x1000, 0x2000
AMMUNITION, OF_THIS_GUN, OF_CLIPS, OF_A_SHOOTER, EVENT, WRITER, PACKET, READER, WORLD = \
    0x3800, 0x3B00, 0x3BC0, 0x3BE0, 0x3C00, 0x3C40, 0x3C60, 0x3C80, 0x3D00
STATE = 0x1A0
#: how much of a world a gun has at most, and where in that its mechanism or its recoil is: it has no chamber, and takes one
#: kind of ammunition
WORLD_SIZE, AFTER_ROUNDS = 0x300, 12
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
        emu.mem_write(whole.ON_GROUND, bytes.fromhex("8a8004020000c3"))               # mov al, [eax+204h] / ret
        self.words(room + METHODS, *(code + YES if n == 6 else code for n in range(8)))
        clips, posture = room + CLIPS, room + POSTURE
        self.words(posture, room + METHODS)
        self.words(clips + 0x10, 1, 0, posture, posture, posture)
        self.words(clips + 0x4C, player)
        emu.mem_write(room + CONTROLLER + 0x100 + 0x202, b"\1\0\1")
        self.words(room + CONTROLLER, room + CONTROLLER + 0x100)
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

    def gun_does(self, what, *others):
        """The gun does `what`, and may go on to `others`, each with nothing to it. For a check that has no such states."""
        can = (what, *others)
        for n, one in enumerate(can):
            at = self.room + STATES + STATE * n
            self.words(at, self.room + METHODS, at + STATE if n + 1 < len(can) else 0)
            self.words(at + whole.ID, one)
            self.words(at + whole.OF_GUN, self.weapon)
        self.words(self.weapon + FIRST_STATE, self.room + STATES)
        self.words(self.weapon + whole.DOES, self.room + STATES)

    def doing(self):
        return self.word(self.word(self.weapon + whole.DOES) + whole.ID)

    def is_loaded(self, rounds=30, speed=100.0):
        """The gun has ammunition, and nothing comes of what goes on around it: its flash, its bullets (EMIT), its clips,
        what they tell it, its item in a world."""
        for at, gives_back in ((EMIT, 0x20), (0x391C40, 0x14), (0x3921A0, 8), (0x2FFDF0, 8), (0x2FFF10, 0xC)):
            self.emu.mem_write(at, struct.pack("<BH", 0xC2, gives_back))
        for words in range(4):
            self.emu.mem_write(self.nothing(words), struct.pack("<BH", 0xC2, 4 * words))
        self.words(self.room + METHODS + 0x10, self.nothing(2), self.nothing(3))
        self.words(self.room + OF_CLIPS, *map(self.nothing, (1, 1, 1, 1, 0, 2, 3)))
        self.words(self.room + CLIPS, self.room + OF_CLIPS)
        if self.word(self.weapon) == OF_A_GUN:
            self.emu.mem_write(self.room + OF_THIS_GUN, bytes(self.emu.mem_read(OF_A_GUN, 0xB0)))
            for at in (0x94, 0xA4, 0xA8, 0xAC):
                self.words(self.room + OF_THIS_GUN + at, self.nothing(1))
            self.words(self.weapon, self.room + OF_THIS_GUN)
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
        self.emu.mem_write(self.weapon + 0x5E4, bytes((rounds, rounds, 0, 1)))

    def nothing(self, words):
        return self.room + CODE + 0x20 + 4 * words

    # `call` is a check's way to call a function: (where, its registers, its arguments)
    def shoots(self, call, at):
        """The gun, loaded, at a time: how its bullets begin."""
        bullets = []

        def begins(emu, *_):
            velocity, = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 12, 4))
            bullets.append(struct.unpack("<3f", emu.mem_read(velocity, 12)))

        self.words(self.room + EVENT + 0x10, at)
        hook = self.emu.hook_add(UC_HOOK_CODE, begins, begin=EMIT, end=EMIT)
        call(SHOT, {}, self.weapon, self.room + EVENT)
        self.emu.hook_del(hook)
        return bullets

    def saved(self, call):
        """What a world has of the gun."""
        self.words(self.room + PACKET, 0, self.room + WORLD, WORLD_SIZE, 0)
        self.words(self.room + WRITER, 0, 0, 0, 0, 0, self.room + PACKET)
        call(SAVE, {UC_X86_REG_ECX: self.weapon}, self.room + WRITER, 0)
        return bytes(self.emu.mem_read(self.room + WORLD, self.word(self.room + PACKET + 12)))

    def is_as(self, call, world):
        """The gun is as a world has it, which has nothing else."""
        self.emu.mem_write(self.room + WORLD, world)
        self.words(self.room + READER, self.room + WORLD, self.room + WORLD, len(world))
        # what a burden it is stays out of their kit: it is there already, for most
        kit = self.word(self.player + gun.PROFILE) + gun.FIRST_KIT + self.emu.mem_read(self.player + gun.KIT_BYTE, 1)[0] * gun.KIT_STRIDE
        changes = bytes(self.emu.mem_read(kit, gun.KIT_STRIDE))
        call(LOAD, {UC_X86_REG_ECX: self.weapon}, self.room + READER, 0, 0)
        self.emu.mem_write(kit, changes)
        assert self.word(self.room + READER + 4) == self.room + WORLD + len(world), "what a world has of a gun"
