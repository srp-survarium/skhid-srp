#!/usr/bin/env python3
"""Patch 496 (rust/patches/src/storm.rs): the Storm and its console command
`storm` (docs/notes/storm.md).

    python check_storm_026g.py <original survarium.exe>

Requires Python `unicorn`. check_console_where_026g.py's harness, the original
beside the build. The game's own code runs post_process_game_effect_presenter::
blend_environment from the storm's site (0x2A83E1) to its call of
set_environment_properties (0x2A83FF), on a made-up presenter, game world and
match; the clock (QueryPerformanceCounter) is the check's, query_resources
(0xE5B60) and game_world::play_sound (0x25B940) are answered here. Checked:

- `storm` registered once, a line of it answered, a wrong word refused in red;
- off (the default), in the lobby's scene, in a Team Deathmatch, or before the
  last two minutes: every byte of the presenter, the world and the match as
  the original leaves them, nothing asked for or played;
- on, in both battery modes: the grading and six thunders asked for once; the
  sun, the clouds and the fog turned at their luminance; the grading added
  with its reference and its weight, the weights still 1 together; the sun's
  direction and strength, the shadows and the fog's density untouched; the
  match and the world never written;
- four gradings already there: they stay as they are;
- the blast's blur once the time has run out, gone after it, the crimson kept;
- the thunder played through a match's last two minutes, one a strike;
- a grading or a thunder the game's data lacks: told once, in red, the rest
  drawn as before.
Says nothing about how it looks or sounds.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base
import check_hide_ui_026g as hide
import check_console_where_026g as where

BLENDED, SET_ENVIRONMENT = 0x2A83E1, 0x2A83FF
QUERY, PLAY_SOUND = 0xE5B60, 0x25B940
COUNTER_SLOT, FREQUENCY_SLOT = 0x870158, 0x870150
GAME = 0xA96848
WORLD, WORLD_END = GAME + 0x18, GAME + 0x18 + 0x4E40
GATHER, VI_SPAWN, TDM = 0xA06AB4, 0xA06C04, 0xA06CBC
MATCH = where.MAPS + 0x200000                   # the match's core wrapper, then its rules
CORE, RULES = MATCH + 0x1F8, MATCH + 0x20000
MATCH_BYTES = 0x21000
PRESENTER = where.MAPS + 0x300000
ENVIRONMENT, ENVIRONMENT_BYTES = PRESENTER + 8, 0x268
LOBBY = where.MAPS + 0x310000
TEXTURES, RESULTS, CODE = (where.MAPS + 0x330000 + 0x10000 * i for i in range(3))
RENDERER = where.MAPS + 0x320000 - 0x200064     # only its word at +200064h is read
GRADING, SOUNDS = TEXTURES, TEXTURES + 0x1000
MATCH_MS, START = 900_000, 20_000
LUMINANCE = (0.2126, 0.7152, 0.0722)
TURNED = {"sun": 0x4C, "clouds": 0xEC, "clouds' haze": 0x108, "fog": 0x140}
RED = 2


class Run(where.Run):
    def __init__(self, data):
        super().__init__(data)
        self.clock, self.queries, self.played = 5_000, [], []
        for i, slot in enumerate((COUNTER_SLOT, FREQUENCY_SLOT)):
            self.word(slot, CODE + 0x40 * i)
            self.emu.mem_write(CODE + 0x40 * i, b"\xB8\x01\x00\x00\x00\xC2\x04\x00")
            self.emu.hook_add(UC_HOOK_CODE, self.count, begin=CODE + 0x40 * i, end=CODE + 0x40 * i)
        self.emu.hook_add(UC_HOOK_CODE, self.query, begin=QUERY, end=QUERY)
        self.emu.hook_add(UC_HOOK_CODE, self.play, begin=PLAY_SOUND, end=PLAY_SOUND)

    def count(self, emu, address, *_):
        at = self.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        emu.mem_write(at, struct.pack("<Q", self.clock if address == CODE else 1000))

    def query(self, emu, *_):
        sp, request = emu.reg_read(UC_X86_REG_ESP), emu.reg_read(UC_X86_REG_EAX)
        function, user = self.read(sp + 4), self.read(sp + 12)
        assert emu.reg_read(UC_X86_REG_ECX) == 1
        self.queries.append((self.text(self.read(request)).decode(), self.read(request + 4),
                             self.read(user) if user else 0, self.read(function + 8), self.read(function + 12)))
        self.ret(0)

    def play(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.played.append((self.read(self.read(sp + 4)), struct.unpack("<3f", emu.mem_read(self.read(sp + 8), 12))))
        self.ret(8)

    def floats(self, at, count=1):
        return struct.unpack(f"<{count}f", self.emu.mem_read(at, 4 * count))

    def match(self, rule, left):
        """A match of `rule` with `left` ms to play (0: over), the listener at (10, 20, 30)."""
        self.emu.mem_write(MATCH, bytes(MATCH_BYTES))
        self.word(WORLD + 0x9C, GAME)
        self.word(WORLD + 0x4D4C, MATCH)
        self.emu.mem_write(WORLD + 0x3C, struct.pack("<3f", 10, 20, 30))
        timer, mode, vector = RULES, RULES + 0x400, RULES + 0x800
        self.word(timer + 0x10C, 2)
        for offset, value in ((0x12C, START), (0x138, MATCH_MS), (0x148, 3)):
            self.word(timer + offset, value)
        self.word(mode, rule)
        self.word(mode + 0x10C, 1)
        self.word(vector, mode)
        self.word(vector + 4, timer)
        self.word(CORE + 0x18824, vector)
        self.word(CORE + 0x18828, vector + 8)
        self.word(CORE + 0x18FC4, START + MATCH_MS - left)

    def frame(self, gradings=1, scene=WORLD):
        """A frame's environment through the site: its bytes as the renderer gets them."""
        self.emu.mem_write(PRESENTER, bytes(0x300))
        self.word(PRESENTER + 4, scene)
        self.word(scene + 0x9C, GAME)
        self.word(GAME + 0x5360, RENDERER)
        self.emu.mem_write(ENVIRONMENT, struct.pack("<154f", *(0.5 + i / 100 for i in range(154))))
        self.emu.mem_write(ENVIRONMENT + 0x18, bytes(0x24))
        for i in range(gradings):
            self.word(ENVIRONMENT + 0x18 + 4 * i, TEXTURES + 0x4000 + 0x200 * i)
            self.emu.mem_write(ENVIRONMENT + 0x28 + 4 * i, struct.pack("<f", 1 / gradings))
        self.word(ENVIRONMENT + 0x38, gradings)
        for at in (0xA0, 0xA4, 0xA8, 0xAC, 0xB0, 0xB4, 0x230):
            self.word(ENVIRONMENT + at, 0)
        self.before = self.read(ENVIRONMENT, ENVIRONMENT_BYTES)
        kept = self.read(WORLD, 0x4E28), self.read(MATCH, MATCH_BYTES)
        sp = hide.STACK + 0x8000
        saved = {UC_X86_REG_EBX: PRESENTER, UC_X86_REG_ESI: 0x51515151, UC_X86_REG_EDI: 0xD1D1D1D1}
        regs, end = self.run(BLENDED, (SET_ENVIRONMENT,), sp, saved)
        assert self.stopped == SET_ENVIRONMENT and end == sp - 12
        assert regs[UC_X86_REG_EBP] == ENVIRONMENT and regs[UC_X86_REG_EDX] == GAME
        assert all(self.emu.reg_read(reg) == value for reg, value in saved.items())
        assert (self.read(WORLD, 0x4E28), self.read(MATCH, MATCH_BYTES)) == kept, "the match is only read"
        return self.read(ENVIRONMENT, ENVIRONMENT_BYTES)

    def answer(self, missing=()):
        """The queries asked, answered: a texture or a sound each, 0 for one of `missing`."""
        for i, (path, _, _, entry, word) in enumerate(self.queries):
            resource = 0 if path in missing else GRADING if path.startswith("color") else SOUNDS + 0x200 * i
            self.emu.mem_write(RESULTS, bytes(0x500))
            self.word(RESULTS + 0x38, 1)
            self.word(RESULTS + 0x12C, resource)
            if resource:
                self.word(resource + 0xD0, 1)
            self.call(entry, (RESULTS, word))
            assert not resource or self.read(resource + 0xD0) == 2, "one reference kept"


def value(environment, at, count=1):
    return struct.unpack_from(f"<{count}f", environment, at)


def luminance(color):
    return sum(c * w for c, w in zip(color, LUMINANCE))


check = where.check


def build(original):
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    return bytes(built)


def loaded(data, missing=()):
    """A run with the storm on and its parts answered."""
    run = Run(data)
    run.start()
    run.execute("storm on")
    run.match(GATHER, 20_000)
    run.frame()
    run.writes = []
    run.answer(missing)
    return run


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built = build(original)
    old, new = Run(original), Run(built)
    old.start()
    new.start()
    check("storm" not in old.commands() and "storm" in new.commands(), "`storm` in the console's list")

    def said(line):
        writes, _ = new.execute(line)
        assert len(writes) == 1
        return writes[0]["argument"].decode(), writes[0]["level"]

    check(said("storm") == ("storm: off", 4), "off by default")
    text, level = said("storm red")
    check(level == RED and said("storm") == ("storm: off", 4), f"a wrong word, in red: {text}")

    def untouched(name):
        got = new.frame()
        check(got == new.before == old.frame() and not new.queries and not new.played, f"{name}: as the original's")

    for run in (old, new):
        run.match(GATHER, 20_000)
    untouched("off, 20 s left")
    check(said("storm on")[1] == 4, "storm on")
    for run in (old, new):
        run.match(TDM, 20_000)
    untouched("on, a Team Deathmatch with 20 s left")
    for run in (old, new):
        run.match(GATHER, 120_050)
    untouched("on, batteries, 120.05 s left")
    for run in (old, new):
        run.match(GATHER, 20_000)
    check(new.frame(scene=LOBBY) == new.before and not new.queries, "on, a scene that is not the world's: untouched")

    new.match(GATHER, 20_000)
    new.frame()
    new.frame()
    paths = [(path, kind) for path, kind, *_ in new.queries]
    check(len(paths) == 7 and paths[0] == ("color_grading/storm", 0x67) and new.queries[0][2] == 0x22591F8
          and all(kind == 256 and path.startswith("weather/thunder/thunder_") for path, kind in paths[1:]),
          "its parts asked for once: the grading as an environment's own, six thunders")
    new.answer()

    for name, rule in (("batteries", GATHER), ("timed batteries", VI_SPAWN)):
        new.match(rule, 1)
        references = new.read(GRADING + 0xD0)
        got, was = new.frame(), new.before
        for part, at in TURNED.items():
            a, b = value(was, at, 3), value(got, at, 3)
            check(b[0] / b[2] > 1.5 * a[0] / a[2], f"{name}: the colour of the {part} turned")
        check(all(abs(luminance(value(got, at, 3)) / luminance(value(was, at, 3)) - 1) < 2e-3
                  for at in (0x4C, 0x108, 0x140)), f"{name}: the sun and the fog as bright as before")
        weights = value(got, 0x28, 2)
        check(struct.unpack_from("<I", got, 0x38)[0] == 2 and struct.unpack_from("<I", got, 0x1C)[0] == GRADING
              and new.read(GRADING + 0xD0) == references + 1 and got[0x1F4] == 1
              and abs(sum(weights) - 1) < 1e-6 and 0.4 < weights[1] < 0.86, f"{name}: the grading at {weights[1]:.2f}")
        changed = {at & ~3 for at in range(ENVIRONMENT_BYTES) if got[at] != was[at]}
        allowed = {at + 4 * k for at in TURNED.values() for k in range(3)} | {0x1C, 0x28, 0x2C, 0x38, 0xFC, 0x1F4}
        check(changed <= allowed, f"{name}: nothing else (the sun's direction and strength, the fog's density)")

    new.match(GATHER, 1)
    got = new.frame(gradings=4)
    check(got[0x18:0x3C] == new.before[0x18:0x3C], "four gradings there: they stay as they are")

    # the end, then the blast to its end
    new.match(GATHER, 0)
    radial = []
    for _ in range(400):
        new.clock += 16
        got = new.frame()
        radial.append(value(got, 0xB0)[0])
    check(max(radial) > 2.4 and radial[-1] == 0 and struct.unpack_from("<I", got, 0x38)[0] == 2,
          "the time run out: the blast's blur up to the developers' 2.5 and gone, the crimson kept")

    new.played.clear()
    for left in range(119_950, -1, -50):
        new.match(GATHER, left)
        new.clock += 50
        new.frame()
    for _ in range(100):
        new.clock += 16
        new.frame()
    away = [sum((a - b) ** 2 for a, b in zip(at, (10, 20, 30))) ** 0.5 for _, at in new.played]
    check(len(new.played) in (24, 25) and max(away) < 300,
          f"two minutes: {len(new.played)} thunders, {min(away):.0f} to {max(away):.0f} m away")

    bare = loaded(built, ("color_grading/storm", "weather/thunder/thunder_04"))
    lines = [(line["argument"].decode(), line["level"]) for line in bare.writes]
    check(len(lines) == 2 and all(level == RED for _, level in lines), "parts missing, in red: " + " | ".join(l for l, _ in lines))
    bare.writes = []
    got = bare.frame()
    check(got[0x18:0x3C] == bare.before[0x18:0x3C] and got[0x4C:0x58] != bare.before[0x4C:0x58] and not bare.writes,
          "without the grading: the frame's own stays, the light still turns, told once")


if __name__ == "__main__":
    main()
