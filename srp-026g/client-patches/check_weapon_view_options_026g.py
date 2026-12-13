#!/usr/bin/env python3
"""Patch 219 (the Rust patch weapon_view_options, rust/patches/src/weapon_view_options.rs):
the player's weapon view kept in user.cfg (../docs/notes/weapon-view-settings.md).

    python check_weapon_view_options_026g.py <original survarium.exe>

Requires Python `unicorn`. check_language_026g.py's harness (the exe's
sections and the arena loaded as they are; Scaleform's Invoke recorded,
translate_text the key's English text, game::save_user_config counted):

- on_configs_loaded's start (0x1EA210 to 0x1EA216): `srp_weapon_fov` (65),
  `srp_weapon_fov_aimed` (32.5), `srp_weapon_fov_scope` (32.5),
  `srp_sight_distance` (0), saved floats of kind 2 with their ranges, and
  `srp_weapon_fov_world` and `srp_handling_021` (saved bools, off), registered once; the original
  registers none;
- the Settings' call (0x1FF5D0): each slider with its steps within its range
  saves it (user.cfg written once), a value out of the range, not digits or
  none nothing; each answers root.srp_slider_option(name, label, saved,
  least, most, steps a unit) in its steps (1, 1/10, 1/100, whole cm with a sign);
  the checkbox with "1"/"0" root.srp_check_option(name,
  label, saved); `srp_weapon_view_texts` root.srp_weapon_view_texts(title, note);
  the original answers none of them.
The lens and the eye the values make: check_attachments_026g.py.
"""
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBX as EBX, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_EBP as EBP, UC_X86_REG_EDI as EDI, UC_X86_REG_ESI as ESI)

import patch_026g as base
import check_language_026g as language
from check_mouse_pitch_026g import CC_BOOL_VTABLE, CC_FLOAT_VTABLE, Run

LABELS = {"st_srp_weapon_fov_option": "Weapon FOV at the hip",
          "st_srp_weapon_fov_aimed_option": "Weapon FOV over sights",
          "st_srp_weapon_fov_scope_option": "Weapon FOV in scopes",
          "st_srp_sight_distance_option": "Sight distance",
          "st_srp_sight_distance_note": "+ farther, - closer",
          "st_srp_unit_cm": "%1$s cm",
          "st_srp_weapon_view_hip": "Hip", "st_srp_weapon_view_iron": "Iron sights", "st_srp_weapon_view_red_dot": "Red dot",
          "st_srp_weapon_view_scope": "Scope", "st_options_default_controls": "Default settings", "st_close": "Close",
          "st_srp_handling_021_option": "0.21 animations",
          "st_srp_weapon_fov_world_option": "Weapon at the world FOV",
          "st_srp_weapon_view_heading": "Weapon view"}
language.ENGLISH.update({key: text.encode() for key, text in LABELS.items()})

# name: (label key, default, least, most) in the variable's units, its steps to a unit
SLIDERS = {"srp_weapon_fov": ("st_srp_weapon_fov_option", 65.0, 40.0, 100.0, 1),
           "srp_weapon_fov_aimed": ("st_srp_weapon_fov_aimed_option", 32.5, 20.0, 65.0, 10),
           "srp_weapon_fov_scope": ("st_srp_weapon_fov_scope_option", 32.5, 16.25, 32.5, 100),
           "srp_sight_distance": ("st_srp_sight_distance_option", 0.0, -20.0, 50.0, 1)}
WORLD = "srp_weapon_fov_world"
HANDLING = "srp_handling_021"


def bits(value):
    return struct.pack("<f", value)


def steps(value, unit):
    return str(int(round(value * unit)))


def check_movement(r, setting, world, expect):
    """Exercise the tick, mt_draw and bone computer with a match pair and a lobby clip."""
    stack, player = language.hide.STACK + 0x8000, 0x41000000
    r.emu.mem_map(player, 0x20000)
    registry = 0x2247D00
    ids, pair, out = player + 0x10000, player + 0x10100, player + 0x10200
    first, body, entry, name = (player + v for v in (0x11000, 0x12000, 0x13000, 0x14000))
    r.word(registry + 0xE044, ids)
    r.word(registry + 0xE048, ids + 8)
    r.word(registry + 0x10050, 1)
    r.word(ids + 4, pair)
    r.word(pair, first)
    r.word(pair + 4, body)
    r.word(first + 0xB0, entry)
    r.word(entry + 8, name)
    r.word(player + 0x33C, 1)

    interval, direct, world_view, idle = (player + v for v in (0x15000, 0x16000, 0x16100, 0x17000))

    def choose(own):
        r.word(player + 0xF4E3, int(own))
        delegate = direct if own else world_view
        regs, _ = r.call_at(0x1F2640, (delegate,), {EAX: player, EBX: player})
        assert regs[EAX] == delegate
        assert bool(r.read(delegate)) != own
        _, sp = r.run(0x247684, (0x24768B,), stack, {**regs, EBP: stack + 0x100, EBX: player})
        assert r.stopped == 0x24768B and sp == stack - 4
        return r.read(sp)

    def resolve(wanted):
        # The converter already looked up the pair. It copies the first
        # resource into the fresh tree without invoking the restore resolver.
        frame = stack + 0x100
        r.word(frame - 8, 1)
        r.word(frame - 0x10, out)
        r.word(first + 0xDC, 3)
        r.word(body + 0xDC, 3)
        regs, sp = r.run(0x3997C7, (0x399835,), stack,
                         {**language.hide.GAME, EBP: frame, ESI: pair, EAX: out})
        assert r.stopped == 0x399835 and sp == stack
        assert regs[ESI] == pair and r.read(pair) == first and r.read(pair + 4) == body
        assert (r.read(out), r.read(out + 4), r.read(out + 8)) == (wanted, 0, 1)
        assert all(r.read(res + 0xDC) == 3 + (wanted == res) for res in (first, body))

        # Restoring by id has to choose the same direct clip.
        r.word(out, 0)
        r.word(first + 0xDC, 3)
        r.word(body + 0xDC, 3)
        regs, advance = r.call_at(0x2D7C50, (out, registry, 1))
        assert advance == 4
        assert all(regs[reg] == language.hide.GAME[reg] for reg in (EBP, EBX, ESI, EDI))
        assert regs[EAX] == out and r.read(out) == wanted
        assert all(r.read(res + 0xDC) == 3 + (wanted == res) for res in (first, body))

    def draw(delegate, clip, ident, wanted):
        for res in (first, body, idle):
            r.word(res + 0xDC, 3)
        r.word(interval, clip)
        r.word(interval + 8, ident)
        r.word(stack + 0x28, 0)
        _, sp = r.run(0x3B1985, (0x3B19D8,), stack, {**language.hide.GAME, EAX: interval, ECX: delegate})
        assert r.stopped == 0x3B19D8 and sp == stack
        assert r.read(stack + 0x30) == wanted
        assert r.read(interval) == clip and r.read(interval + 8) == ident
        # A bound body resolver owns one extra temporary until 0x3B1A76.
        refs = 2 if delegate == world_view else 1
        assert all(r.read(res + 0xDC) == 3 + refs * (wanted == res) for res in (first, body, idle))

    def sprint_end(direction, event_clip, released, *, blocked=False):
        # The real callback constructs a pair, compares the event's clip,
        # unsubscribes (empty list here) and clears the pending direction.
        item, core, clips, event = (player + v for v in (0x18000, 0x19000, 0x1A000, 0x1B000))
        r.word(item + 8, player)
        r.word(item + 0x278, core)
        r.word(item + 0x5EC, direction)
        r.word(core + 0x48, clips)
        r.word(core + 0x20, core + 0x100)
        r.word(core + 0x12C, int(blocked))
        r.word(clips + 0x468 + 4 * direction, first)
        r.word(clips + 0x8F8 + 4 * direction, body)
        r.word(event + 4, event_clip)
        r.word(event + 0x24, 0)
        for res in (first, body):
            r.word(res + 0xDC, 3)
        regs, advance = r.call_at(0x2E25C0, (event,), {ECX: item})
        assert advance == 8 and regs[EAX] == 0
        assert r.read(item + 0x5EC) == (6 if released else direction)
        assert r.read(event + 0x24) == int(released)
        assert all(r.read(res + 0xDC) == 3 for res in (first, body))

    def jump_step_end(callback, ended_flag, event_clip, ended):
        # A jump step keeps its pair at +1Ch and waits for that clip's
        # event (+22h set). The short landing also wants its interval (+21h
        # against +24h) and unsubscribes (empty list here).
        step, owner, selector, event = (player + v for v in (0x1C000, 0x1D000, 0x1D100, 0x1B000))
        r.emu.mem_write(step, bytes(0x40))
        r.emu.mem_write(event, bytes(0x28))
        r.word(step + 0x18, owner)
        r.word(owner + 0x18, selector)
        r.word(selector + 0x44, player)
        r.word(step + 0x1C, first)
        r.word(step + 0x20, body)
        r.emu.mem_write(step + 0x24, b"\x05")
        r.word(event + 4, event_clip)
        r.emu.mem_write(event + 0x21, b"\x05\x01")
        regs, advance = r.call_at(callback, (event,), {ECX: step})
        assert advance == 8 and regs[EAX] == 0
        got = r.read(step + ended_flag, 1), r.read(event + 0x24, 1)
        assert got == (bytes([ended]),) * 2, f"{callback:#x}: its step ended {got}, expected {ended}"
        assert all(r.read(res + 0xDC) == 3 for res in (first, body))

    tag = b"animations/single/weapons/srp_handling_021/rifles/stand/run/forward"
    for argument, enabled, saves in ((None, False, 0), ("1", True, 1), ("bad", True, 0), ("0", False, 1)):
        invokes, count = r.callback(HANDLING, argument)
        expect(invokes == [(language.MOVIE, "root.srp_check_option", (HANDLING, "0.21 animations", str(int(enabled))))]
               and count == saves and r.read(setting, 1) == bytes([enabled]) and r.read(world, 1) == bytes(1),
               f"0.21 with {argument!r}: option {enabled}, {saves} saves, projection unchanged")
        r.run(0x1F77EC, (0x1F77F2,), stack - 0x100, {**language.hide.GAME, EBP: stack})
        assert r.stopped == 0x1F77F2
        own, other = choose(True), choose(False)
        assert (own != direct) == enabled and other == world_view
        assert r.read(own) == r.read(direct) == 0
        for path, original in ((b"resources/" + tag, body), (tag, body),
                               (tag.replace(b"021/", b"021_other/"), first),
                               (b"resources/animations/single/weapons/other", first)):
            r.emu.mem_write(name, path + bytes(1))
            resolve(original)
            draw(own, original, 1, first if enabled else original)
            draw(other, original, 1, body)
            draw(direct, original, 1, original)
        r.emu.mem_write(name, tag + bytes(1))
        # During map two's load the registry is numbered, but the lobby
        # idle has its own live resource and id FFFFh. Also try a stale id,
        # the end of the vector and a vacant slot within its bounds.
        for ident in (0xFFFF, 1, 2, 0):
            draw(own, idle, ident, idle)
        draw(own, body, 2, body)
        draw(own, body, 0, body)
        r.word(first + 0xB0, 0)
        resolve(first)
        draw(own, body, 1, body)
        r.word(first + 0xB0, entry)
        r.word(player + 0x33C, 0)
        assert choose(True) == direct
        r.word(player + 0x33C, 1)
        r.word(registry + 0x10050, 0)
        draw(own, body, 1, body)
        r.word(registry + 0x10050, 1)
        draw(own, body, 1, first if enabled else body)
        expect(True, "tick, view selection, body, retention, lobby during map load, invalid ids and registry reset")
        for direction in (0, 2, 4):
            r.emu.mem_write(name, b"resources/animations/single/weapons/srp_handling_021/rifles/stand/sprint/sprint" + bytes(1))
            sprint_end(direction, body, True)
            sprint_end(direction, first, False)
            sprint_end(direction, idle, False)
            sprint_end(direction, body, False, blocked=True)
            r.emu.mem_write(name, b"resources/animations/single/weapons/other" + bytes(1))
            sprint_end(direction, first, True)
            sprint_end(direction, body, False)
        expect(True, "sprint ends on its evaluated clip in all three directions, other events keep the wait")
        # short_jump_start_state, short_jump_landing_state and jump_logic_state_prepare
        # (the sprint jump's run-up, which holds the sprint pair): each with its flag.
        for callback, ended_flag in ((0x341780, 0x28), (0x3422A0, 0x25), (0x342A50, 0x2C)):
            r.emu.mem_write(name, b"resources/animations/single/weapons/srp_handling_021/rifles/stand/jump/on_site" + bytes(1))
            jump_step_end(callback, ended_flag, body, True)
            jump_step_end(callback, ended_flag, idle, False)
            r.emu.mem_write(name, b"resources/animations/single/weapons/other" + bytes(1))
            jump_step_end(callback, ended_flag, first, True)
            jump_step_end(callback, ended_flag, body, False)
        expect(True, "a jump, its landing and a sprint jump's run-up end on the evaluated clip, other events keep the step")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    old, new = Run(original), Run(bytes(built))
    expect = lambda ok, text: print("ok", text) if ok else sys.exit("FAIL " + text)

    old.start()
    new.start()
    ours = new.variables()
    for name, (_, default, least, most, _) in SLIDERS.items():
        got = ours.get(name)
        expect(got is not None and got[:3] == (CC_FLOAT_VTABLE, 2, 1)
               and bytes(new.emu.mem_read(got[3], 4)) == bits(default),
               f"configs.start: {name} a saved float of kind 2, {default:g}")
    handling = ours[HANDLING]
    expect(handling[:3] == (CC_BOOL_VTABLE, 2, 1) and new.read(handling[3], 1) == bytes(1),
           "0.21 animations registered for user.cfg, off by default")
    world = ours.get(WORLD)
    expect(world is not None and world[:3] == (CC_BOOL_VTABLE, 2, 1) and new.read(world[3], 1) == b"\x00",
           f"configs.start: {WORLD} a saved bool of kind 2, off")
    expect(not any(name.startswith(("srp_weapon_fov", "srp_sight")) for name in old.variables()),
           "the original registers none")
    new.start()
    expect(list(new.variables()) == list(ours), "configs.start again: each registered once")

    def value(name):
        return struct.unpack("<f", new.emu.mem_read(ours[name][3], 4))[0]

    for name, (label, default, least, most, unit) in SLIDERS.items():
        good = steps((least + most) / 2, unit)
        cases = [(good, float(good) / unit, 1), (steps(least, unit), least, 1), (steps(most, unit), most, 1),
                 (str(int(round(least * unit)) - 1), None, 0), ("abc", None, 0), ("--5", None, 0),
                 (str(int(round(most * unit)) + 1), None, 0),
                 ("1.5", None, 0), (None, None, 0), (steps(default, unit), default, 1)]
        for argument, want, saves in cases:
            before = value(name)
            invokes, count = new.callback(name, argument)
            now = value(name)
            want = before if want is None or saves == 0 else want
            answer = (name, LABELS[label], steps(now, unit), steps(least, unit), steps(most, unit), str(unit))
            expect(invokes == [(language.MOVIE, "root.srp_slider_option", answer)] and count == saves
                   and bits(now) == bits(want),
                   f"{name} with {argument!r}: {now:g} ({steps(now, unit)} steps of 1/{unit}), user.cfg written "
                   f"{saves} time(s), answered with {steps(least, unit)} to {steps(most, unit)}")
    for argument, want, saves in (("1", True, 1), ("0", False, 1), ("on", False, 0), (None, False, 0)):
        invokes, count = new.callback(WORLD, argument)
        expect(invokes == [(language.MOVIE, "root.srp_check_option",
                            (WORLD, LABELS["st_srp_weapon_fov_world_option"], "1" if want else "0"))]
               and count == saves and (new.read(world[3], 1) == b"\x01") == want,
               f"{WORLD} with {argument!r}: {int(want)}, user.cfg written {saves} time(s), answered")
    check_movement(new, handling[3], world[3], expect)
    invokes, count = new.callback("srp_weapon_view_texts")
    expect(invokes == [(language.MOVIE, "root.srp_weapon_view_texts",
                        tuple(LABELS[key] for key in ("st_srp_weapon_view_heading", "st_srp_sight_distance_note",
                                                      "st_srp_unit_cm", "st_srp_weapon_view_hip", "st_srp_weapon_view_iron",
                                                      "st_srp_weapon_view_red_dot", "st_srp_weapon_view_scope",
                                                      "st_options_default_controls", "st_close")))]
           and count == 0, "srp_weapon_view_texts: the title and the sight distance's note, nothing saved")
    for name in list(SLIDERS) + [WORLD, HANDLING, "srp_weapon_view_texts"]:
        invokes, count = old.callback(name, "1")
        expect(invokes == [] and count == 0, f"the original ignores {name}")
    print("all checks passed")


if __name__ == "__main__":
    main()
