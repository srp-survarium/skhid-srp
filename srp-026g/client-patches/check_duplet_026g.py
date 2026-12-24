#!/usr/bin/env python3
"""Patch 417. Exercise the native mode switch, queue, shot callback and
clip end in the linked client, with and without the duplet detour.

instant_fire runs the pellet loop, ammo, recoil and wear. Stand in for
aim, bullet creation and the listeners outside the gun. Inspect each
emission, including the shot time and pellet index, and compare the
calculator with check_recoil's model for two kicks at the same time.
Inspect the clip's sound selection and the particle and skeleton commands
submitted to the renderer, down to the transforms of the individual bores.
"""
import math
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX,
                               UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_recoil_026g as recoil
import check_second_sights_026g as sights
import check_hide_ui_026g as hide
import gun_user_026g as gun_user
import patch_026g as base

RESET, EVENT = 0x30ECC0, 0x30EBF0
END, DOUBLE_END = 0x30EA50, 0x310170
FIRED, EMIT = 0x30EC83, 0x322830
GUN, USER = recoil.GUN, sights.PLAYER
STATE, AMMO, ENTRY, MODES = 0x20000000, 0x20001000, 0x20002000, 0x20003000
PARAMS, FINISHED, REPEAT = 0x20004000, 0x20005000, 0x20005001
TABLE, OWNER, NOTIFY, STATS = 0x20006000, 0x20007000, 0x20008000, 0x20009000
NOW, SEED = 10_000, 0x1234
FIRE, NEXT = 0x20, 0x400
TOZ_34, TOZ_66, LANCASTER, ASHOT = 16, 17, 108, 4509
SOUND, PLAY, FOLLOW, DRAW = 0x297D31, 0x244120, 0x244570, 0x244F3F
PARTICLE, MOVE, SKIN = 0x22660, 0x22B30, 0x22490
FX, LIST, FLASHES = 0x2000A000, 0x2000A100, 0x2000A200
LIGHTS = (0x2000B000, 0x2000C000)
FRAME, BONES, MODEL = 0x2000D000, 0x2000D100, 0x2000E000
GAME, SCENE = sights.DATA + 0xA0000, sights.DATA + 0xB0000
RENDERER = SCENE - 0x200000
OFFSETS = {TOZ_34: ((0, -0.0201), (0, 0.0036)), TOZ_66: ((-0.0118, -0.0012), (0.0118, -0.0012)),
           LANCASTER: ((0.001, -0.0009), (0.001, 0.0309)), ASHOT: ((0, -0.0208), (0, 0.0209))}


class Run(recoil.Run):
    def __init__(self, data):
        super().__init__(data)
        self.word(TABLE + 0xA4, NOTIFY)
        self.word(TABLE + 4, STATS)
        self.word(OWNER, TABLE)
        self.word(STATE + 0x120, GUN)
        self.word(PARAMS + 0x10, NOW)
        # get_dispersed_bullet_direction, get_buck_shot_direction (returns
        # its output buffer), emit_bullet, on_fire, dispersion, statistics.
        for at, pop in ((0x2E1D50, 12), (0x2E2120, 8), (EMIT, 32), (NOTIFY, 4), (0x331150, 4), (STATS, 4),
                        (PARTICLE, 28), (MOVE, 20), (SKIN, 16)):
            result = b"\x8b\x44\x24\x04" if at == 0x2E2120 else b""
            self.emu.mem_write(at, result + struct.pack("<BH", 0xC2, pop))
            self.emu.hook_add(UC_HOOK_CODE, self.observe, begin=at, end=at)

    def observe(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == EMIT:
            assert emu.reg_read(UC_X86_REG_EDI) == GUN
            self.pellets.append((self.read(sp + 20), self.read(sp + 32, 1)[0]))
        elif address == NOTIFY:
            assert emu.reg_read(UC_X86_REG_ECX) == GUN and self.read(sp + 4) == PARAMS
        elif address == STATS:
            assert self.read(sp + 4) == self.count
        elif address in (PARTICLE, MOVE):
            renderer, scene, system, first, second = struct.unpack("<5I", self.read(sp + 4, 20))
            assert (renderer, scene) == (SCENE, hide.WORLD + 4)
            assert first == second
            if address == MOVE:
                system = self.read(system)
            self.lights.append((system, struct.unpack("<16f", self.read(first, 64))))
        elif address == SKIN:
            model, bones, other, count = struct.unpack("<4I", self.read(sp + 4, 16))
            assert emu.reg_read(UC_X86_REG_EDI) == SCENE
            assert model == MODEL + 0x108 and bones == other and count == 12
            self.pose = self.read(bones, 64 * count)
        self.visits.append(address)

    def native(self, start, args=(), *, ecx=STATE, esi=hide.GAME[UC_X86_REG_ESI]):
        frame = {0: struct.pack("<I", hide.SENTINEL), 4: b"".join(struct.pack("<I", n) for n in args)}
        initial = {UC_X86_REG_ECX: ecx, UC_X86_REG_ESI: esi}
        _, out, esp, _ = self.site(start, (hide.SENTINEL,), initial, frame)
        assert esp == hide.STACK + 0x9000 + 4 + 4 * len(args)
        for register in (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI):
            assert out[register] == initial.get(register, hide.GAME[register])
        return out[UC_X86_REG_EAX]

    def presses(self, keys):
        """An update of the gun, idle, with `keys` down: there the keys that change how it fires are read."""
        user = gun_user.User(self.emu, GUN, USER, sights.USER)
        user.gun_does(gun_user.IDLE, gun_user.FIRE, gun_user.RELOAD)
        self.word(GUN, gun_user.OF_A_GUN)
        self.word(USER + 0x330, keys)
        self.whole(gun_user.UPDATE, {UC_X86_REG_ECX: GUN})
        self.word(GUN, TABLE)
        self.word(GUN + 0x330, STATE)

    def report(self, gun, pair):
        self.word(FX + 0x30, GUN)
        self.word(FX - 0x168, 0 if gun == TOZ_66 else 0xA04EE4)
        self.word(FX - 0x170, 0xA05150 if gun == TOZ_66 else 0)
        # A domain FF event that cycled to the wrong sound, an older
        # event, then an old one-sound resource with no second report.
        for at, size, before, after in ((NOW, 2, not pair, pair), (NOW - 1, 2, 1, 0), (NOW, 1, 0, 0)):
            self.word(PARAMS + 0x10, at)
            for vec in (FX, FX + 0x18):
                self.word(vec, LIST)
                self.word(vec + 4, LIST + size * 4)
            self.emu.mem_write(FX + 0x39, bytes([before]))
            self.site(SOUND, (SOUND + 6,), {UC_X86_REG_ESI: FX, UC_X86_REG_EDI: PARAMS})
            assert self.read(FX + 0x39, 1) == bytes([after]), (gun, pair, at, size)

    def flashes(self, gun, pair):
        self.word(GUN + 0x180C, hide.WORLD)
        self.word(hide.WORLD + 0x9C, GAME)
        self.word(GAME + 0x5360, RENDERER)
        self.word(RENDERER + 0x200064, SCENE)
        self.word(GUN + 0x81C, FLASHES)
        self.word(GUN + 0x824, 2)
        for i, system in enumerate(LIGHTS):
            self.word(FLASHES + i * 4, system)
            self.word(system + 0xD0, 1)
            self.word(system + 0x2E8, int(pair or i == 0))
        # Roll 90 degrees, then translate. A draw must keep each active
        # system on its barrel, even after the gun moves.
        for z in (2, 3):
            base = (0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 1, 2, z, 1)
            self.emu.mem_write(GUN + 0x620, struct.pack("<16f", *base))
            self.lights = []
            if z == 2:
                self.native(PLAY, (NOW, 1), ecx=GUN)
            else:
                self.native(FOLLOW, esi=GUN)
            expected = OFFSETS[gun] if pair else [(0, 0)]
            assert len(self.lights) == len(expected), (gun, pair, self.lights)
            for i, (x, y) in enumerate(expected):
                system, mat = self.lights[i]
                assert system == LIGHTS[i] and self.read(system + 0xD0) == 2
                assert mat[:12] == base[:12] and mat[14:] == base[14:]
                assert math.dist(mat[12:14], (1 - y, 2 + x)) < 1e-6, mat
            assert self.read(GUN + 0x827, 1)[0] == (not pair)
        # A callback suppressed by FX history must still skip both plays.
        self.lights = []
        self.native(PLAY, (NOW, 0), ecx=GUN)
        assert not self.lights

    def draw(self, pair, count=12, travel=1.0):
        # The game stores the negative of the clips' X angles in these
        # rows. Rotate the parent too, to catch a slide in model space.
        def matrix(i, angle):
            c, s = math.cos(0.25 + angle), math.sin(0.25 + angle)
            return struct.pack("<16f", 1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, i, 0, 0, 1)
        angles = {2: 0.543357, 3: -0.819414 * travel, 8: 0.5467 - 0.663951 * travel}
        pose = b"".join(matrix(i, angles.get(i, 0)) for i in range(12))
        self.emu.mem_write(BONES, pose)
        self.word(GUN + 0x1810, MODEL)
        self.word(FRAME + 0xC, BONES)
        self.word(FRAME + 0x10, count)
        self.pose = None
        stop, out, sp, _ = self.site(DRAW, (DRAW + 6, 0x244F5F),
                                     {UC_X86_REG_EBP: FRAME, UC_X86_REG_EDI: RENDERER, UC_X86_REG_EBX: GUN})
        assert self.read(BONES, len(pose)) == pose and sp == hide.STACK + 0x9000
        if not pair:
            assert stop == DRAW + 6 and self.pose is None
            return
        assert stop == 0x244F5F and out[UC_X86_REG_EDI] == SCENE
        angles.update({2: 0.543357 - 0.680606 * travel, 3: -1.144885 * travel, 9: -0.325470 * travel})
        for i in range(12):
            expected = struct.unpack("<16f", matrix(i, angles.get(i, 0)))
            assert math.dist(struct.unpack_from("<16f", self.pose, 64 * i), expected) < 1e-4, i

    def trigger(self, gun, loaded, alternate, shots, *, held=True, count=10, entry=ENTRY, capacity=2):
        self.destroyed(GUN)  # exercise reuse at the same address and game time
        rpm = 300 if gun == TOZ_66 else 240
        self.weapon(rpm, SEED)
        self.count, self.pellets, self.visits = count, [], []
        self.word(GUN, TABLE)
        self.word(GUN + 8, USER)
        self.word(GUN + 0x26C, entry)
        self.word(ENTRY, gun)
        self.word(AMMO + 0x25C, ENTRY)
        self.word(GUN + 0x330, STATE)
        self.word(GUN + 0x538, AMMO)
        self.word(GUN + 0x594, OWNER)
        self.word(GUN + 0x5A4, NOW)
        self.word(GUN + 0x5E0, MODES)
        self.emu.mem_write(MODES, b"\x01\x02")
        self.emu.mem_write(GUN + 0x5E4, bytes([capacity, loaded, 0, 2]))
        self.emu.mem_write(GUN + 0x240, struct.pack("<f", 0.125))
        self.emu.mem_write(GUN + 0x270, struct.pack("<f", 1.0))
        self.emu.mem_write(AMMO + 0x2A4, struct.pack("<f", 450.0 if count == 1 else 250.0))
        self.emu.mem_write(AMMO + 0x2AC, bytes([count]))
        for _ in range(1 if alternate else 2):
            self.presses(NEXT)
        self.presses(NEXT | FIRE)  # blocked while firing
        self.visits, self.pellets = [], []
        assert self.read(GUN + 0x5E6, 1)[0] == alternate
        self.word(USER + 0x330, FIRE if held else 0)
        self.word(STATE + 0x124, 5)
        self.native(RESET, esi=STATE)
        queued = min(loaded, 2 if alternate else 1)
        assert self.read(STATE + 0x13C, 2) == bytes([queued, 0])
        assert self.native(EVENT, (PARAMS,)) == 0
        left = queued - shots
        if not left:
            # A second callback for a spent queue must remain a no-op (patch 148).
            assert self.native(EVENT, (PARAMS,)) == 0
        assert self.pellets == [(NOW, i) for i in range(count)] * shots, self.pellets
        assert self.visits == ([0x2E1D50] + [0x2E2120, EMIT] * count + [NOTIFY, 0x331150, STATS]) * shots
        assert self.read(GUN + 0x5E5, 2) == bytes([loaded - shots, alternate])
        assert self.read(GUN + 0x270) == sights.f32(1.0 - shots * 0.125)
        assert self.read(STATE + 0x13C, 2) == bytes([left, not held and not left])
        model = recoil.Model(rpm, recoil.STOCK, SEED)
        for _ in range(shots):
            model.shot(NOW, NOW, False, False)
        self.same(model, (gun, loaded, alternate, shots))
        # State 312 (TOZ-66) uses vtable 0xA15160 slot 9. With one
        # shell left it finishes the clip even with a round still queued.
        self.native(DOUBLE_END if gun == TOZ_66 else END, (FINISHED, REPEAT))
        done = not left or (gun == TOZ_66 and loaded - shots == 1)
        assert self.read(FINISHED, 2) == bytes([done, not done])
        if gun == TOZ_66:
            assert self.read(STATE + 0x16C, 1)[0] == (loaded - shots == 1)


def main():
    with open(sys.argv[1], "rb") as f:
        original = f.read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    site = hide.file_at(built, FIRED)
    assert built[site] == 0xE9
    r = Run(bytes(built))
    # Keep every other patch, including recoil, identical in the control.
    before = hide.file_at(original, FIRED)
    control = bytearray(built)
    control[site:site + 7] = original[before:before + 7]
    stock = Run(bytes(control))
    for gun in (TOZ_34, TOZ_66, LANCASTER, ASHOT):
        stock.trigger(gun, 2, True, 1)
        for held in (True, False):
            r.trigger(gun, 2, True, 2, held=held)
            r.trigger(gun, 2, False, 1, held=held)
            r.trigger(gun, 1, True, 1, held=held)
        r.trigger(gun, 0, True, 0)
        r.trigger(gun, 2, True, 2, count=1)
        print(f"ok item {gun}: same-time pellets, recoil, wear, trigger release, clip end, single, last and empty")
        for loaded, alternate, pair in ((2, False, False), (2, True, True), (1, True, False)):
            r.trigger(gun, loaded, alternate, 2 if pair else 1)
            r.report(gun, pair)
            r.flashes(gun, pair)
            r.draw(pair and gun == TOZ_66)
            if pair and gun == TOZ_66:
                r.draw(True, travel=0.5)
                r.draw(False, count=10)
                r.word(STATE + 0x124, 4)
                r.draw(False)
            # School replay: the immediate FX callback comes inside
            # instant_fire. Ammo already fell by one, but the queue
            # and last-shot time have not changed yet. In particular
            # the last single shell in mode 2 still plays only once.
            r.word(STATE + 0x124, 5)
            r.word(STATE + 0x13C, 2 if pair else 1)
            r.word(GUN + 0x470, 0xFFFFFFFF)
            r.emu.mem_write(GUN + 0x5E5, bytes([loaded - 1]))
            r.flashes(gun, pair)
        print(f"ok item {gun}: single and paired reports, flash positions and tracking, hammer and trigger pose")
    r.trigger(12, 2, True, 1)  # unrelated item given the same queue and capacity
    r.trigger(TOZ_34, 2, True, 1, entry=0)
    r.trigger(TOZ_66, 2, True, 1, capacity=3)
    print("ok other guns and missing or mismatched data keep the queued shot")


if __name__ == "__main__":
    main()
