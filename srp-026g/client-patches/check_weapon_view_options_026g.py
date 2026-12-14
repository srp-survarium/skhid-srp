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
    """Exercise animations_pair, mt_draw's view choice and the bone computer with a gun's clip set and a lobby clip."""
    stack, player = language.hide.STACK + 0x8000, 0x41000000
    r.emu.mem_map(player, 0x20000)
    registry = 0x2247D00
    ids, pair, out = player + 0x10000, player + 0x10100, player + 0x10200
    first, body, entry, name = (player + v for v in (0x11000, 0x12000, 0x13000, 0x14000))
    # The match's registry as register_animation leaves it (registry_entries): the body clip twice.
    r.word(registry + 0xE044, ids)
    r.word(registry + 0xE048, ids + 8)
    r.word(registry + 0x10050, 1)
    r.word(ids + 4, pair)
    r.word(pair, body)
    r.word(pair + 4, body)
    r.word(first + 0xB0, entry)
    r.word(entry + 8, name)
    r.word(player + 0x33C, 1)

    interval, direct, world_view, idle = (player + v for v in (0x15000, 0x16000, 0x16100, 0x17000))
    # The held gun ([player+128h], a client weapon by its vtable), its selector
    # (+278h) and clip set (+48h): slot 222 (jump 0) converted, slot 0 not, and
    # the body clip again in slot 223 beside another of the pack's clips.
    gun, selector, clips, other = (player + v for v in (0x18000, 0x19000, 0x1A000, 0x1E000))
    WEAPON_VTABLE, SLOT = 0xA04174, 222
    r.word(gun, WEAPON_VTABLE)
    r.word(gun + 0x278, selector)
    r.word(selector + 0x48, clips)
    for slot, (hud, clip) in ((0, (idle, idle)), (SLOT, (first, body)), (SLOT + 1, (other, body))):
        r.word(clips + 0x108 + 4 * slot, hud)
        r.word(clips + 0x598 + 4 * slot, clip)
    r.word(other + 0xB0, entry)

    def made_pair(wanted):
        # animations_pair(EAX the first handle, the second on the stack, ESI the pair):
        # the pair, each clip's count taken once for each place it has in it.
        holders = player + 0x10300
        r.word(holders, first)
        r.word(holders + 4, body)
        r.word(out, 0)
        r.word(out + 4, 0)
        for res in (first, body):
            r.word(res + 0xDC, 3)
        regs, advance = r.call_at(0x296F60, (holders + 4,), {EAX: holders, ESI: out})
        assert advance == 8 and regs[EAX] == out
        assert all(regs[reg] == language.hide.GAME[reg] for reg in (EBP, EBX, EDI)) and regs[ESI] == out
        assert (r.read(out), r.read(out + 4)) == (wanted, body), (hex(r.read(out)), hex(r.read(out + 4)))
        assert (r.read(holders), r.read(holders + 4)) == (first, body)
        assert r.read(first + 0xDC) == 3 + (wanted == first) and r.read(body + 0xDC) == 4 + (wanted == body)

    def choose(own):
        r.word(player + 0xF4E3, int(own))
        delegate = direct if own else world_view
        regs, _ = r.call_at(0x1F2640, (delegate,), {EAX: player, EBX: player})
        assert regs[EAX] == delegate
        assert bool(r.read(delegate)) != own
        _, sp = r.run(0x247684, (0x24768B,), stack, {**regs, EBP: stack + 0x100, EBX: player})
        assert r.stopped == 0x24768B and sp == stack - 4
        return r.read(sp)

    def draw(delegate, clip, ident, wanted):
        for res in (first, body, idle, other):
            r.word(res + 0xDC, 3)
        r.word(interval, clip)
        r.word(interval + 8, ident)
        r.word(stack + 0x28, 0)
        _, sp = r.run(0x3B1985, (0x3B19D8,), stack, {**language.hide.GAME, EAX: interval, ECX: delegate})
        assert r.stopped == 0x3B19D8 and sp == stack
        assert r.read(stack + 0x30) == wanted, (hex(r.read(stack + 0x30)), hex(wanted))
        assert r.read(interval) == clip and r.read(interval + 8) == ident
        # A bound body resolver owns one extra temporary until 0x3B1A76.
        refs = 2 if delegate == world_view else 1
        assert all(r.read(res + 0xDC) == 3 + refs * (wanted == res) for res in (first, body, idle, other))

    tag = b"animations/single/weapons/srp_handling_021/rifles/stand/jump/on_site"
    for argument, enabled, saves in ((None, False, 0), ("1", True, 1), ("bad", True, 0), ("0", False, 1)):
        invokes, count = r.callback(HANDLING, argument)
        expect(invokes == [(language.MOVIE, "root.srp_check_option", (HANDLING, "0.21 animations", str(int(enabled))))]
               and count == saves and r.read(setting, 1) == bytes([enabled]) and r.read(world, 1) == bytes(1),
               f"0.21 with {argument!r}: option {enabled}, {saves} saves, projection unchanged")
        r.run(0x1F77EC, (0x1F77F2,), stack - 0x100, {**language.hide.GAME, EBP: stack})
        assert r.stopped == 0x1F77F2
        r.word(player + 0x128, gun)
        own, other_view = choose(True), choose(False)
        assert (own != direct) == enabled and other_view == world_view
        assert r.read(own) == r.read(direct) == 0
        for path, converted in ((b"resources/" + tag, True), (tag, True),
                                (tag.replace(b"021/", b"021_other/"), False),
                                (b"resources/animations/single/weapons/other", False)):
            r.emu.mem_write(name, path + bytes(1))
            # The simulation's pair, whatever the setting: the body clip twice for a clip of the pack.
            made_pair(body if converted else first)
            draw(own, body, 1, first if enabled and converted else body)
            draw(other_view, body, 1, body)
            draw(direct, body, 1, body)
        r.emu.mem_write(name, tag + bytes(1))
        # A clip no slot's body is, the lobby's idle during map two's load
        # (its id FFFFh, or a stale one) and a body whose first-person clip is itself.
        for ident in (0xFFFF, 1, 2, 0):
            draw(own, idle, ident, idle)
        draw(own, other, 1, other)
        # A clip of the pack without a name entry is no clip of the pack.
        r.word(first + 0xB0, 0)
        made_pair(first)
        draw(own, body, 1, other if enabled else body)
        r.word(first + 0xB0, entry)
        # A dead player, and one who holds nothing or no gun, keep the game's own resolver.
        r.word(player + 0x33C, 0)
        assert choose(True) == direct
        r.word(player + 0x33C, 1)
        r.word(player + 0x128, 0)
        assert choose(True) == direct
        r.word(player + 0x128, gun)
        r.word(gun, WEAPON_VTABLE + 4)
        assert choose(True) == direct
        r.word(gun, WEAPON_VTABLE)
        expect(True, "the simulation's pair, view selection, the drawn clip by the gun's set, retention, the lobby's idle")


def jump_step_ends(r):
    """A rifle's jump on the game's own path: `jump_clip_pair` (0x336AC0) of a set whose jump 0 has a
    clip of the pack over its body clip, the pair kept by a jump step (+1Ch, as 0x341440 copies it),
    and `short_jump_start_state::on_animation_end` (0x341780) given the event of the body clip, the
    one the tree plays. Whether the step ended (+28h and the event's +24h)."""
    at = 0x42000000
    r.emu.mem_map(at, 0x10000)
    clips, pair, step, event, first, body, entry, name = (at + v for v in range(0, 0x8000, 0x1000))
    r.word(clips + 0x480, first)
    r.word(clips + 0x910, body)
    r.word(first + 0xB0, entry)
    r.word(entry + 8, name)
    r.emu.mem_write(name, b"resources/animations/single/weapons/srp_handling_021/rifles/stand/jump/on_site" + bytes(1))
    for res in (first, body):
        r.word(res + 0xDC, 3)
    regs, advance = r.call_at(0x336AC0, (clips,), {EAX: 0, ECX: pair})
    assert advance == 8 and regs[EAX] == pair and r.read(pair + 4) == body
    assert r.read(first + 0xDC) + r.read(body + 0xDC) == 8
    r.word(step + 0x1C, r.read(pair))
    r.word(step + 0x20, r.read(pair + 4))
    r.word(event + 4, body)
    r.emu.mem_write(event + 0x22, b"\x01")
    regs, advance = r.call_at(0x341780, (event,), {ECX: step})
    assert advance == 8 and regs[EAX] == 0
    ended = r.read(step + 0x28, 1), r.read(event + 0x24, 1)
    assert ended in ((b"\x00", b"\x00"), (b"\x01", b"\x01")), ended
    return ended[0] == b"\x01"


def registry_entries(r):
    """`register_animation` (0x2EF130) of a rifle's run and its fire slot, each a clip of the pack over one
    body clip, and of a slot the pack does not convert, on a registry fresh from its constructor (0x1F6430;
    its pool at +20h a free list of 1Ch entries from +30h, +24h the entries taken), then the id lookup
    (0x2D6590) of the run's pair as the states make it (animations_pair). The entries taken, each the pair
    of its two clips, and whether the lookup found one (not FFFFh)."""
    registry, at = 0x2247D00, 0x43000000
    r.emu.mem_map(at, 0x10000)
    run, fire, body, other, entry, name, handles, key = (at + v for v in range(0, 0x8000, 0x1000))
    for res in (run, fire):
        r.word(res + 0xB0, entry)
    r.word(entry + 8, name)
    r.emu.mem_write(name, b"resources/animations/single/weapons/srp_handling_021/rifles/stand/run/forward" + bytes(1))
    for res in (run, fire, body, other):
        r.word(res + 0xDC, 3)
    regs, _ = r.call_at(0x1F6430, ())
    assert regs[EAX] == registry and r.read(registry + 0x24) == 0
    for k, slot in enumerate(((run, body), (fire, body), (other, other))):
        r.word(handles + 8 * k, slot[0])
        r.word(handles + 8 * k + 4, slot[1])
        _, advance = r.call_at(0x2EF130, (registry, handles + 8 * k, handles + 8 * k + 4))
        assert advance == 16
    taken = [(r.read(registry + 0x30 + 0x1C * k), r.read(registry + 0x34 + 0x1C * k))
             for k in range(r.read(registry + 0x24))]
    r.call_at(0x296F60, (handles + 4,), {EAX: handles, ESI: key})
    regs, advance = r.call_at(0x2D6590, (registry,), {EAX: key})
    assert advance == 8
    names = {run: "run", fire: "fire", body: "body", other: "other"}
    return [tuple(names[res] for res in pair) for pair in taken], regs[EAX] & 0xFFFF != 0xFFFF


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
    expect(jump_step_ends(new) and not jump_step_ends(old),
           "a jump's pair from jump_clip_pair ends its step on the body clip's event; the original exe's does not")
    entries, found = registry_entries(new)
    expect(entries == [("body", "body"), ("other", "other")] and found,
           f"register_animation: one entry of the body clip twice for a run and its fire slot of the pack, "
           f"which the states' pair finds; entries {entries}, found {found}")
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
