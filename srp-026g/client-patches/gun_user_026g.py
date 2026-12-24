"""Who has a gun in their hands, for the Unicorn checks of one thing a gun does.

A gun is one rule since patch 483 (docs/PLAN-RUST-ENGINE.md, part 2c), and only its own calls lead to it: its tick, its
update, what its user may do. They read more of a gun and of its user than a check of one thing makes. `User` makes the
rest: somebody alive who stands still, with both arms whole and a kit that changes nothing, and a gun that does nothing by
itself. What a check has made already it keeps, but for what is in their hands and how they stand.
"""
import struct

import check_gun_026g as whole
import check_gun_numbers_026g as gun
from check_player_numbers_026g import SETTINGS, STAMINA

TICK, UPDATE, CAN_SPRINT, CAN_AIM, AIM, LOWER = \
    whole.GUN_TICK, whole.UPDATE, whole.CAN_SPRINT, whole.CAN_AIM, whole.AIM, whole.LOWER
SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE = range(1, 9)
KEYS, OF_A_GUN, NEVER = whole.KEYS, whole.OF_A_GUN, gun.NEVER
#: how much zeroed memory a user takes
ROOM = 0x4000
# in it
CLIPS, POSTURE, CONTROLLER, WOUNDS, LUNGS, SPREADS, METHODS, CODE, STATES, KITS = \
    0, 0x80, 0x100, 0x400, 0x800, 0xA00, 0xB00, 0xC00, 0x1000, 0x2000
STATE = 0x1A0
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
