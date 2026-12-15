#!/usr/bin/env python3
"""Patch 274 (recoil): the recoil calculator's shot and tick in Rust, with a
weapon's own values over the rule (docs/notes/recoil.md).

    python check_recoil_026g.py <original survarium.exe>

Requires Python `unicorn`. In the patched exe, on made-up weapons:

- weapon_core's constructor after the recoil's loader (0x2DF2AF, to
  0x2DF2B6): the weapon's `recoil` table read (the config's child and has
  stubbed: a table of ours), every register and ESP kept;
- the calculator's shot (0x331C50) and tick (0x331A50), each called whole
  and left by its own `ret` and `ret 4` with every register kept: after
  each, the calculator's fields (the generator's seed, the last shot, the
  recoil, its speeds, the controller's error and integral) against the rule
  written out here, the game's own pow (0x3A9B0) run as it is;
- the calculator's serialize at its end (`recoil.saved`, 0x3320AB, to its
  `ret`) and deserialize after a shot's fields (`recoil.world_loaded`,
  0x332135, to its `ret`): the run's streak after them, the game's byte
  writer stubbed, a reader of ours.

Checked: a stock weapon's held trigger at 650 a minute (shots inside the
ticks) and its way back; a weapon whose config has every new key, from the
hip and aimed and crouched, a first shot and the ones after it (each axis's
growth: the top's and the right's up, the left's down, to their limits); a
tick of a weapon not fired changes nothing; the streak saved (a byte after a
shot's fields, 0 for a weapon without keys, nothing for one not fired) and
loaded (the next shot's kicks go on from it); a weapon destroyed is stock
again at its address.
"""
import math
import os
import struct
import sys

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI

import patch_026g as base
import check_hide_ui_026g as hide
import check_second_sights_026g as sights

LOADED, LOADED_AFTER = 0x2DF2AF, 0x2DF2B6
SHOT, TICK = 0x331C50, 0x331A50
SAVED, WORLD_LOADED = 0x3320AB, 0x332135
GUN = sights.WEAPONS + 0x2000 * 6
CALC, PARAMETERS = GUN + 0x468, GUN + 0x430
CLIPS, POSTURE = GUN + 0x1800, GUN + 0x1900
TOP, SIDE, STEP = 63.735, 21.48, 50

# min/max left, right (config numbers over 21.48), top (over 63.735), shake; shake_time_scale, power, P, I, D
RANGES = (1.4 / SIDE, 1.8 / SIDE, 1.2 / SIDE, 2.0 / SIDE, 1.8 / TOP, 2.2 / TOP, 0.8, 1.0)
POWER, GAINS = 0.8, (5.0, 10.0, 0.0)
# a limit in units, None for none (every kick whole); a growth (per shot, its limit or None), None for none
NO_GROWTH = dict(top=None, left=None, right=None)
STOCK = dict(delay=50, limit=1.0, side_limit=1.0, shake_limit=1.0, first_after=300, first=1.0, growth=NO_GROWTH,
             aimed=1.0, crouch=1.0, kick=None)


def f32(value):
    return struct.unpack("<f", struct.pack("<f", value))[0]


def ms_of(seconds):
    return math.ceil(f32(f32(seconds) * 1000.0))


class Model:
    """The rule (the `recoil` crate's), on the calculator's own fields."""

    def __init__(self, rpm, tuning, seed):
        self.interval = ms_of(f32(60.0 / rpm))
        self.tuning, self.seed, self.fired = tuning, seed, None
        self.kick = tuning["kick"] if tuning["kick"] is not None else self.interval

    def draw(self):
        self.seed = (self.seed * 0x8088405 + 1) & 0xFFFFFFFF
        return (self.seed >> 12) / 1048576.0

    def shot(self, at, ticked, aimed, crouched):
        right, left, top, shake = (lo + (hi - lo) * self.draw() for lo, hi in
                                   (RANGES[2:4], RANGES[0:2], RANGES[4:6], RANGES[6:8]))
        tuning, before = self.tuning, self.fired
        first = before is None or at - before["shot"] >= tuning["first_after"]
        streak = 0 if first else min(before["streak"] + 1, 255)

        def run(growth):
            if growth is None:
                return tuning["first"] if streak == 0 else 1.0
            per, limit = growth
            grown = tuning["first"] + streak * per
            if limit is not None:
                grown = min(grown, limit) if per > 0 else max(grown, limit)
            return max(grown, 0.0)

        held = (tuning["aimed"] if aimed else 1.0) * (tuning["crouch"] if crouched else 1.0)
        growth = tuning["growth"]
        if growth["left"] is None and growth["right"] is None:
            side, side_scale = right - left, run(None) * held
        else:
            side, side_scale = right * run(growth["right"]) - left * run(growth["left"]), held
        scales = (side_scale, run(growth["top"]) * held, run(None) * held)
        now = [0.0] * 3 if before is None else before["at"]
        ahead = 0.0 if before is None else max(0, before["shot"] + self.kick - ticked) / 1000.0
        heading = now if before is None else [now[i] + before["speed"][i] * ahead for i in range(3)]
        so_far = (abs(heading[0]), max(heading[1], 0.0), heading[2])
        limits = (tuning["side_limit"], tuning["limit"], tuning["shake_limit"])
        kept = [1.0 if limits[i] is None else 1.0 - min(so_far[i] / limits[i], 1.0) ** POWER for i in range(3)]
        drawn = (side, top, shake)
        low = (-1.0, -1.0, 0.0)
        target = [min(1.0, max(low[i], heading[i] + drawn[i] * kept[i] * scales[i])) for i in range(3)]
        left_ms = at + self.kick - ticked
        if left_ms > 0:
            speed = [(target[i] - now[i]) / (left_ms / 1000.0) for i in range(3)]
        else:
            now, speed = target, [0.0] * 3
        self.fired = dict(shot=at, at=list(now), speed=speed, error=[0.0] * 3, integral=[0.0] * 3, streak=streak)

    def tick(self, start, now):
        fired = self.fired
        if fired is None:
            return
        dt = max(0, now - start)
        arrived = fired["shot"] + self.kick
        back = max(arrived, fired["shot"] + self.interval + self.tuning["delay"])
        kick = min(max(arrived - start, 0), dt)
        rest = min(max(now - max(start, back), 0), dt)
        low = (-1.0, -1.0, 0.0)
        for i in range(3):
            fired["at"][i] += fired["speed"][i] * kick / 1000.0
            if kick < dt:
                fired["speed"][i] = 0.0
            if rest > 0:
                error, seconds = fired["at"][i], rest / 1000.0
                fired["integral"][i] += error * seconds
                derivative = (error - fired["error"][i]) / seconds
                fired["error"][i] = error
                fired["speed"][i] = -(GAINS[0] * error + GAINS[1] * fired["integral"][i] + GAINS[2] * derivative)
                fired["at"][i] += fired["speed"][i] * seconds
            fired["at"][i] = min(1.0, max(low[i], fired["at"][i]))


class Run(sights.Run):
    def weapon(self, rpm, seed, aimed=False, crouched=False):
        """A weapon at GUN as its constructor leaves it: the loaded parameters, the calculator at rest."""
        self.emu.mem_write(GUN, bytes(0x2000))
        values = RANGES + (8.0, POWER) + GAINS + (60.0 / rpm,)
        self.emu.mem_write(PARAMETERS, struct.pack("<14f", *values))
        self.emu.mem_write(CALC, struct.pack("<III", GUN, seed, 0xFFFFFFFF))
        self.word(GUN + 0x5A4, 0xFFFFFFFF)
        self.emu.mem_write(GUN + 0x5E8, bytes([aimed]))
        if crouched:                         # its clip set's posture now, a crouch (kind 1)
            self.word(GUN + 0x278, CLIPS)
            self.word(CLIPS + 0x20, POSTURE)
            self.word(POSTURE + 0x20, 1)

    def loaded(self, keys):
        """weapon_core's constructor past the recoil's loader, the weapon's `recoil` table with `keys`."""
        table = self.table({name: self.node(2, sights.f32(value)) for name, value in keys.items()})
        regs = {UC_X86_REG_EBP: GUN, UC_X86_REG_ESI: table}
        _, out, esp, _ = self.site(LOADED, (LOADED_AFTER,), regs)
        assert esp == hide.STACK + 0x9000, hex(esp)
        expected = {**hide.GAME, **regs, 0: 0}
        # the replayed mov edx,[esp+2Ch] of a zeroed frame
        assert {r: v for r, v in out.items() if hide.GAME.get(r) != 0x0D0D0D0D} == \
            {r: v for r, v in expected.items() if r in out and hide.GAME.get(r) != 0x0D0D0D0D}, out

    def call(self, start, regs, arguments=()):
        """A function called whole: back at the caller with its arguments popped, every register kept."""
        frame = {0: struct.pack("<I", hide.SENTINEL), 4: b"".join(struct.pack("<I", a) for a in arguments)}
        _, out, esp, _ = self.site(start, (hide.SENTINEL,), regs, frame)
        assert esp == hide.STACK + 0x9000 + 4 + 4 * len(arguments), hex(esp)
        assert out == {**hide.GAME, **regs}, {hex(r): hex(v) for r, v in out.items()}

    def saved(self):
        """serialize's end, `pop ebx / add esp,8 / ret`, from `recoil.saved`: the bytes the patch
        writes after the calculator's own."""
        self.written.clear()
        frame = {0: bytes(12), 12: struct.pack("<I", hide.SENTINEL)}
        regs = {UC_X86_REG_EDI: CALC, UC_X86_REG_ESI: sights.WRITER}
        _, out, esp, _ = self.site(SAVED, (hide.SENTINEL,), regs, frame)
        assert esp == hide.STACK + 0x9000 + 16, hex(esp)
        assert {r: v for r, v in out.items() if r != UC_X86_REG_EBX} == \
            {r: v for r, v in {**hide.GAME, **regs}.items() if r != UC_X86_REG_EBX}, out
        return bytes(self.written)

    def world_loaded(self, stream):
        """deserialize after a shot's fields, `mov [eax+44h],esi / pop esi / ret`, from
        `recoil.world_loaded` over `stream`: how many bytes the patch read."""
        at, reader = self.block(len(stream) + 4), self.block(12)
        self.emu.mem_write(at, stream)
        for offset, value in ((0, at), (4, at), (8, len(stream))):
            self.word(reader + offset, value)
        integral_z = self.read(CALC + 0x44)
        frame = {0: struct.pack("<II", 0x05050505, hide.SENTINEL)}
        regs = {UC_X86_REG_EAX: CALC, UC_X86_REG_ECX: reader, UC_X86_REG_ESI: integral_z}
        _, _, esp, _ = self.site(WORLD_LOADED, (hide.SENTINEL,), regs, frame)
        assert esp == hide.STACK + 0x9000 + 8, hex(esp)
        assert self.read(CALC + 0x44) == integral_z
        return self.read(reader + 4) - at

    def state(self):
        seed, shot = struct.unpack("<II", self.read(CALC + 4, 8))
        floats = lambda at: list(struct.unpack("<3f", self.read(CALC + at, 12)))
        return seed, shot, floats(0xC), floats(0x18), floats(0x30), floats(0x3C)

    def same(self, model, what):
        seed, shot, at, speed, error, integral = self.state()
        assert seed == model.seed, (what, hex(seed), hex(model.seed))
        fired = model.fired or dict(shot=0xFFFFFFFF, at=[0.0] * 3, speed=[0.0] * 3, error=[0.0] * 3, integral=[0.0] * 3)
        assert shot == fired["shot"], (what, shot, fired["shot"])
        for name, got in (("at", at), ("speed", speed), ("error", error), ("integral", integral)):
            for g, want in zip(got, fired[name]):
                assert abs(g - want) <= 2e-5 * max(1.0, abs(want)), (what, name, got, fired[name])

    def fire(self, model, rpm, shots, until, aimed=False, crouched=False, start=10_000):
        """A held trigger from `start` (a tick after the weapon's last): each tick the weapon's, then
        the shots whose time fell in it."""
        interval, fired, last = 60_000.0 / rpm, 0, start - STEP
        for now in range(start, start + until + 1, STEP):
            self.word(GUN + 0x5A4, now)
            self.call(TICK, {UC_X86_REG_ESI: CALC, UC_X86_REG_EAX: now - last}, (now,))
            model.tick(last, now)
            self.same(model, f"the tick at {now}")
            while fired < shots and start + int(fired * interval) <= now:
                at = start + int(fired * interval)
                self.call(SHOT, {UC_X86_REG_EDI: CALC, UC_X86_REG_EAX: at})
                model.shot(at, now, aimed, crouched)
                self.same(model, f"shot {fired + 1} at {at}")
                fired += 1
            last = now
        assert fired == shots, fired


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    r = Run(bytes(built))

    r.weapon(650, seed=0x1234)
    r.loaded({})
    before = r.state()
    r.word(GUN + 0x5A4, 9_000)
    r.call(TICK, {UC_X86_REG_ESI: CALC, UC_X86_REG_EAX: 50}, (9_000,))
    assert r.state() == before
    print("ok a tick of a weapon not fired: nothing written, ret 4, the registers kept")

    model = Model(650, STOCK, 0x1234)
    r.fire(model, 650, shots=12, until=3_000)
    assert abs(model.fired["at"][1]) < 0.01 and model.seed != 0x1234
    r.weapon(650, seed=0x1234)
    model = Model(650, STOCK, 0x1234)
    r.fire(model, 650, shots=12, until=1_100)
    climb = model.fired["at"][1] * TOP
    assert climb > 15.0, climb
    print(f"ok a stock weapon at 650 a minute: 12 shots and the way back as the rule has them, each "
          f"tick and shot; {climb:.1f} of the config's degrees up with the trigger held")

    keys = dict(compensation_delay=0.2, recoil_limit=10.0, side_recoil_limit=3.0, shake_recoil_limit=0.0,
                first_shot_recoil_scale=2.0, first_shot_reset_time=0.2, top_recoil_growth=0.25,
                top_recoil_growth_limit=3.0, left_recoil_growth=-0.1, left_recoil_growth_limit=0.5,
                right_recoil_growth=0.1, aimed_recoil_scale=0.5, crouch_recoil_scale=0.8, kick_time=0.03)
    tuned = dict(delay=200, limit=10.0 / TOP, side_limit=3.0 / SIDE, shake_limit=None, first_after=200, first=2.0,
                 growth=dict(top=(0.25, 3.0), left=(-0.1, 0.5), right=(0.1, None)), aimed=0.5, crouch=0.8, kick=30)
    for aimed, crouched in ((False, False), (True, False), (True, True)):
        r.weapon(600, seed=7, aimed=aimed, crouched=crouched)
        r.loaded(keys)
        model = Model(600, tuned, 7)
        r.fire(model, 600, shots=30, until=4_000, aimed=aimed, crouched=crouched)
        # a second burst after the first's way back: its first shot a first shot again
        r.fire(model, 600, shots=3, until=400, aimed=aimed, crouched=crouched, start=14_050)
    print("ok a weapon with every new key: from the hip, aimed, aimed and crouched; two bursts")

    r.weapon(600, seed=7)
    r.loaded(keys)
    assert r.saved() == b"", "a weapon not fired saves no streak"
    model = Model(600, tuned, 7)
    r.fire(model, 600, shots=3, until=200)
    assert r.saved() == bytes([2]), "the third shot of a run"
    assert r.world_loaded(bytes([9, 0xAA])) == 1
    model.fired["streak"] = 9
    r.fire(model, 600, shots=1, until=0, start=10_250)
    assert model.fired["streak"] == 10 and r.saved() == bytes([10]), "the loaded run goes on"
    r.weapon(600, seed=7)
    r.loaded({})
    model = Model(600, STOCK, 7)
    r.fire(model, 600, shots=3, until=200)
    assert r.saved() == bytes([0]), "a weapon without keys keeps no streak"
    assert r.world_loaded(bytes([4])) == 1
    r.fire(model, 600, shots=1, until=0, start=10_250)
    print("ok the streak saved after a shot's fields and loaded: the run goes on from it; 0 without keys, "
          "nothing for a weapon not fired")

    r.destroyed(GUN)
    r.weapon(600, seed=7)
    model = Model(600, STOCK, 7)
    r.fire(model, 600, shots=5, until=1_000)
    print("ok a weapon destroyed: a weapon made at its address without the keys is stock")


if __name__ == "__main__":
    main()
