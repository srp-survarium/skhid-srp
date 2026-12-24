#!/usr/bin/env python3
"""Patches 420-423 (Metro hard weapons: mechanism pressure/capacitor/clockwork,
flamethrower cone & FLM1 history, 3D projectile tracers, and mono pitch audio)
exercised directly in the patched 0.26g executable under Unicorn.

    python check_metro_hard_026g.py <original survarium.exe>
"""
import math
import os
from pathlib import Path
import struct
import sys

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (
    UC_X86_REG_EAX,
    UC_X86_REG_EBP,
    UC_X86_REG_EBX,
    UC_X86_REG_ECX,
    UC_X86_REG_EDI,
    UC_X86_REG_EDX,
    UC_X86_REG_EIP,
    UC_X86_REG_ESI,
    UC_X86_REG_ESP,
    UC_X86_REG_XMM0,
)

import check_hide_ui_026g as hide
import check_second_sights_026g as sights
import gun_user_026g as gun_user
import patch_026g as base

# Patch 420 sites
MECH_SER, MECH_SER_AFTER = 0x2E3209, 0x2E3210
MECH_DESER, MECH_DESER_AFTER = 0x2E3594, 0x2E359B
MECH_SPEED, MECH_SPEED_AFTER = 0x2E248E, 0x2E2493
MECH_COST, MECH_COST_AFTER = 0x2E2533, 0x2E253A
MECH_CLAMP, MECH_CLAMP_AFTER = 0x32DA68, 0x32DA6E

# Patch 421 sites
FLAME_FIRE, FLAME_FIRE_AFTER, FLAME_FIRE_SKIP = 0x2E2480, 0x2E2486, 0x2E2533

# Patch 422 sites
BULLET_EMITTED, BULLET_EMITTED_AFTER = 0x3228A8, 0x3228AF
TRACER_REMOVE, TRACER_REMOVE_AFTER, TRACER_REMOVE_HANDLED = 0x25B79C, 0x25B7A3, 0x25B7D8

# Patch 423 sites
SOUND_PITCH, SOUND_PITCH_AFTER = 0x05C34A, 0x05C350
SOUND_DETACH, SOUND_DETACH_AFTER = 0x05CB92, 0x05CB97

EXTRA = 0x31000000
BULLET = EXTRA + 0x1000
ITEM_ENTRY = EXTRA + 0x2000
PROPAGATOR = EXTRA + 0x3000
PROXY = EXTRA + 0x3200
VOICE = EXTRA + 0x3400
BRIDGE = EXTRA + 0x3600
SRC_VOICE = EXTRA + 0x3800
SRC_VTABLE = EXTRA + 0x3A00
SET_FREQ_STUB = EXTRA + 0x3C00
ENGINE_IFACE = EXTRA + 0x4000
FIRE_FRAME = EXTRA + 0x5000
FIRE_PARAMS = EXTRA + 0x5200

W_TIKHAR = sights.WEAPONS + 0x8000
W_RAILGUN = sights.WEAPONS + 0xA000
W_FLAME = sights.WEAPONS + 0xC000
W_GATLING = sights.WEAPONS + 0xE000
W_STOCK = sights.WEAPONS + 0x10000


def f32_bits(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def bits_f32(u):
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFFFFFF))[0]


class HardRun(sights.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(EXTRA, 0x20000, UC_PROT_ALL)
        self.freq_calls = []
        # Stub COM IXAudio2SourceVoice::SetFrequencyRatio (vtable +0x68, stdcall ret 0x0C)
        self.word(SRC_VOICE, SRC_VTABLE)
        self.word(SRC_VTABLE + 0x68, SET_FREQ_STUB)
        self.emu.mem_write(SET_FREQ_STUB, b"\x33\xc0\xc2\x0c\x00")
        self.emu.hook_add(UC_HOOK_CODE, self.on_set_freq, begin=SET_FREQ_STUB, end=SET_FREQ_STUB)

    def on_set_freq(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        voice, ratio_bits, op_set = struct.unpack("<III", self.read(sp + 4, 12))
        self.freq_calls.append((voice, bits_f32(ratio_bits), op_set))

    def mech_config(self, params):
        entries = {"object": self.table({})}
        if params is not None:
            entries["parameters"] = self.table({k: self.node(1, v) for k, v in params.items()})
        return self.table(entries)

    def make_weapon(self, weapon, params, dict_id=4510):
        self.word(weapon + 8, sights.PLAYER)
        self.word(weapon + 0x10 + 0x25C, weapon + 0x1000)
        self.emu.mem_write(weapon + 0x1000, struct.pack("<H", dict_id))
        frame = {4: struct.pack("<III", weapon, self.mech_config(params), 0x77)}
        self.site(sights.MADE, (sights.MADE_AFTER,), {}, frame)

    def in_hand(self, weapon):
        """An idle gun of two rounds, which its user can sprint with."""
        user = gun_user.User(self.emu, weapon, sights.PLAYER, sights.USER)
        user.breathes()
        user.rested()
        user.gun_does(gun_user.IDLE, gun_user.FIRE)
        self.emu.mem_write(weapon + 0x5E4, b"\2\2")
        self.emu.mem_write(weapon + 0x5EA, b"\1")
        return user

    def ticks(self, weapon, now):
        self.in_hand(weapon)
        self.whole(gun_user.TICK, {UC_X86_REG_ECX: weapon}, now)

    def lets(self, question, weapon):
        self.in_hand(weapon)
        return self.whole(question, {UC_X86_REG_ECX: weapon})[UC_X86_REG_EAX] & 0xFF != 0

    def fires(self, weapon):
        """Whether it goes on to a shot as its user pulls the trigger."""
        user = self.in_hand(weapon)
        self.word(sights.PLAYER + 0x330, gun_user.KEYS["fire"])
        self.whole(gun_user.UPDATE, {UC_X86_REG_ECX: weapon})
        self.word(sights.PLAYER + 0x330, 0)
        return user.doing() == gun_user.FIRE

    def serialize_mech(self, weapon):
        self.written = bytearray()
        self.site(MECH_SER, (MECH_SER_AFTER,), {UC_X86_REG_EBX: weapon, UC_X86_REG_ESI: sights.WRITER})
        return bytes(self.written)

    def deserialize_mech(self, weapon, raw_bytes):
        self.emu.mem_write(sights.STATE, raw_bytes)
        self.word(sights.READER + 0, sights.STATE)
        self.word(sights.READER + 4, sights.STATE)
        self.word(sights.READER + 8, len(raw_bytes))
        self.site(MECH_DESER, (MECH_DESER_AFTER,), {UC_X86_REG_EDI: weapon, UC_X86_REG_EBX: sights.READER})
        return self.read(sights.READER + 4) - sights.STATE


def run_checks(original):
    built, _ = base.build(
        original,
        "section",
        Path(base.default_bin("section")).read_bytes(),
        None,
        Path(base.late_join_bin()).read_bytes(),
    )
    r = HardRun(built)
    out = []

    # 1. Register all 4 mechanism weapons + 1 stock weapon
    r.make_weapon(W_TIKHAR, {"mechanism_kind": 1}, 4510)
    r.make_weapon(W_RAILGUN, {"mechanism_kind": 2}, 4511)
    r.make_weapon(W_FLAME, {"mechanism_kind": 1, "flamethrower": 1, "hip_only": 1}, 4513)
    r.make_weapon(W_GATLING, {"mechanism_kind": 3, "hip_only": 1}, 4514)
    r.make_weapon(W_STOCK, {}, 62)

    # 2. Inline 3-byte serialize / deserialize roundtrip + stock writes 0 bytes
    assert r.serialize_mech(W_STOCK) == b"", "stock weapon must write 0 mechanism bytes"
    assert r.serialize_mech(W_TIKHAR) == bytes([200, 0, 0])
    assert r.serialize_mech(W_RAILGUN) == bytes([204, 0, 0])
    assert r.serialize_mech(W_GATLING) == bytes([204, 0, 0])
    assert r.deserialize_mech(W_TIKHAR, bytes([230, 99, 88])) == 3
    assert r.serialize_mech(W_TIKHAR) == bytes([230, 0, 0]), "non-Clockwork must enforce spin=0, heat=0"
    assert r.deserialize_mech(W_GATLING, bytes([180, 150, 90])) == 3
    assert r.serialize_mech(W_GATLING) == bytes([180, 150, 90])
    out.append((True, "patch 420: 3-byte inline serialize/deserialize and invariants"))

    # 3. Hip-only aim denial (Flamethrower & Gatling deny; Tikhar & stock continue)
    for w, expected in ((W_FLAME, False), (W_GATLING, False), (W_TIKHAR, True), (W_STOCK, True)):
        assert r.lets(gun_user.CAN_AIM, w) == expected, hex(w)
    out.append((True, "patch 420: hip-only can_aim denial for Flamethrower and Gatling"))

    # 4. Stateless tick: Railgun auto-recharge (+1/18ms up to 204), Tikhar red-zone bleed (>204 -> 204)
    r.deserialize_mech(W_RAILGUN, bytes([100, 0, 0]))
    r.word(W_RAILGUN + 0x5A4, 1000)
    r.word(sights.PLAYER + 0x330, 0)
    r.ticks(W_RAILGUN, 1500)
    assert r.serialize_mech(W_RAILGUN)[0] == 128, r.serialize_mech(W_RAILGUN)
    r.word(W_TIKHAR + 0x5A4, 1000)
    r.ticks(W_TIKHAR, 5000)
    assert r.serialize_mech(W_TIKHAR)[0] == 220, r.serialize_mech(W_TIKHAR)
    out.append((True, "patch 420: stateless clock-grid Railgun recharge and Tikhar overpressure bleed"))

    # 5. Muzzle speed scaling, shot cost, heat, pierce clamp <= 1.0, sprint lock, want_fire gate
    r.emu.reg_write(UC_X86_REG_XMM0, f32_bits(100.0))
    r.deserialize_mech(W_TIKHAR, bytes([255, 0, 0]))
    r.site(MECH_SPEED, (MECH_SPEED_AFTER,), {UC_X86_REG_EBX: W_TIKHAR})
    assert abs(bits_f32(r.emu.reg_read(UC_X86_REG_XMM0)) - 115.0) < 0.05
    r.site(MECH_COST, (MECH_COST_AFTER,), {UC_X86_REG_EBX: W_TIKHAR})
    assert r.serialize_mech(W_TIKHAR)[0] == 241
    r.emu.reg_write(UC_X86_REG_XMM0, f32_bits(1.45))
    r.site(MECH_CLAMP, (MECH_CLAMP_AFTER,), {UC_X86_REG_EBX: BULLET})
    assert abs(bits_f32(r.emu.reg_read(UC_X86_REG_XMM0)) - 1.0) < 1e-5
    r.deserialize_mech(W_GATLING, bytes([180, 140, 245]))
    assert not r.lets(gun_user.CAN_SPRINT, W_GATLING) and r.lets(gun_user.CAN_SPRINT, W_STOCK)
    assert not r.fires(W_GATLING) and r.fires(W_STOCK)
    out.append((True, "patch 420: muzzle scaling, shot cost, pierce clamp <= 1.0, Gatling gates"))

    # 6. Patch 421: Flamethrower instant_fire bypasses emit_bullet (exits to 0x2E2533)
    r.word(W_FLAME + 8, 0)  # no user -> returns SkipEmit safely without touching physics world
    r.word(FIRE_FRAME + 0x0C, FIRE_PARAMS)
    r.word(FIRE_PARAMS + 0x10, 5000)
    stopped, _, _, _ = r.site(FLAME_FIRE, (FLAME_FIRE_AFTER, FLAME_FIRE_SKIP),
                              {UC_X86_REG_EBX: W_FLAME, UC_X86_REG_EBP: FIRE_FRAME})
    assert stopped == FLAME_FIRE_SKIP
    stopped, _, _, _ = r.site(FLAME_FIRE, (FLAME_FIRE_AFTER, FLAME_FIRE_SKIP),
                              {UC_X86_REG_EBX: W_STOCK, UC_X86_REG_EBP: FIRE_FRAME})
    assert stopped == FLAME_FIRE_AFTER
    out.append((True, "patch 421: Flamethrower instant_fire skips emit_bullet cleanly"))

    # 7. Patch 422: Helsing bullet gets 0.0m custom 3D tracer_id (0x8000 | slot) and tracer.remove clears it
    ITEM_HELSING = W_TIKHAR + 0x10
    ENTRY_HELSING = W_TIKHAR + 0x1000
    r.word(BULLET + 0x04, 777)
    r.word(BULLET + 0x0C, ITEM_HELSING)
    r.word(BULLET + 0x40, FIRE_PARAMS)  # displaced mov ecx,[eax+40h]; cmp byte [ecx+48h],0
    r.word(BULLET + 0x44, 0)
    r.emu.mem_write(BULLET + 0x8A, struct.pack("<H", 0xFFFF))
    r.word(ITEM_HELSING + 0x25C, ENTRY_HELSING)
    r.emu.mem_write(ENTRY_HELSING, struct.pack("<H", 4512))  # Helsing dict_id
    r.site(BULLET_EMITTED, (BULLET_EMITTED_AFTER,), {UC_X86_REG_EAX: BULLET})
    tid = struct.unpack("<H", r.read(BULLET + 0x8A, 2))[0]
    assert tid & 0x8000 != 0, hex(tid)
    stopped, _, _, _ = r.site(TRACER_REMOVE, (TRACER_REMOVE_AFTER, TRACER_REMOVE_HANDLED),
                              {UC_X86_REG_ECX: ENGINE_IFACE, UC_X86_REG_EDI: BULLET})
    assert stopped == TRACER_REMOVE_HANDLED
    assert struct.unpack("<H", r.read(BULLET + 0x8A, 2))[0] == 0xFFFF
    out.append((True, "patch 422: 0.0m 3D projectile tracer_id allocation and remove_tracer handoff"))

    # 8. Patch 423: sound-thread mono pitch modulation & unconditional 1.0f detach reset
    r.word(PROPAGATOR + 0x04, VOICE)
    r.word(PROPAGATOR + 0x08, PROXY)
    r.word(VOICE + 0x14, BRIDGE)
    r.word(BRIDGE + 0x10, SRC_VOICE)
    r.emu.mem_write(PROXY + 0x8F, bytes([255]))
    r.freq_calls.clear()
    r.site(SOUND_PITCH, (SOUND_PITCH_AFTER,), {UC_X86_REG_EDI: PROPAGATOR})
    assert len(r.freq_calls) == 1 and abs(r.freq_calls[0][1] - 1.15) < 1e-4, r.freq_calls
    r.freq_calls.clear()
    r.site(SOUND_DETACH, (SOUND_DETACH_AFTER,), {UC_X86_REG_EDI: BRIDGE})
    assert len(r.freq_calls) == 1 and abs(r.freq_calls[0][1] - 1.0) < 1e-5, r.freq_calls
    out.append((True, "patch 423: sound-thread mono pitch ratio and 1.0f detach reset"))

    # Clean eviction
    for w in (W_TIKHAR, W_RAILGUN, W_FLAME, W_GATLING, W_STOCK):
        r.destroyed(w)
    assert r.serialize_mech(W_TIKHAR) == b""
    out.append((True, "patch 420: weapon destructor evicts mechanism entry cleanly"))
    return out


def main():
    if len(sys.argv) < 2:
        print("usage: check_metro_hard_026g.py <original survarium.exe>")
        sys.exit(1)
    original = open(sys.argv[1], "rb").read()
    failed = 0
    for ok, text in run_checks(original):
        print(f"[{'PASS' if ok else 'FAIL'}] {text}")
        if not ok:
            failed += 1
    sys.exit(failed)


if __name__ == "__main__":
    main()
