#!/usr/bin/env python3
"""Patches 628, 629 (mission_light), 641 (mist_sheets) and 635 (water_light): a mission's light reaches the environment
that the frame hands to the renderer, the colour of the map's mist volumes and of its sheets of mist, and the water
(docs/notes/client_patch.md).

    python check_mission_light_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_sounds_026g.py with two lights in its tables. The rule's tick and
the end of the simulation's move run as the game's own code; the presenter runs from the hooked instruction to its call,
on an environment of made-up bytes, and the ambient lights' loop over the hooked instructions, for a light that is
added and one that is not. The forward compile runs from its hooked instruction past the two it replays, on a made-up
material, compiler and frame.

1. A mission with a light has its sky in every frame from the first: the knobs at their places, the switches as the
   sky says, and nothing else of the environment written.
   A mist volume takes the light's fog colour.
2. A light that the match server turns to comes evenly over its fade; a game that comes in during it shows what the
   others show, and so does one whose world is sent anew.
3. The added ambient lights take the light's share of their strength, the others their own.
4. A mission that names no light, and another match, change nothing; so does the game after the match has closed.
5. A sheet of mist whose material is marked is read from the patch: its own colour without a mission's sky, never
   brighter than the hour's fog with one; an unmarked material's constant is left as compiled.
6. The water's effect compiles its two techniques again, technique 0 of those with the lit program's name; a water
   surface is drawn with that twin in a mission's light and with the game's technique otherwise.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0)

import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import check_mission_sounds_026g as sounds
import check_mission_squad_026g as squad
import patch_026g as base

# The presenter from the hooked instruction to its call; the ambient lights' loop over the two hooked instructions.
PRESENT, PRESENT_CALL = 0x2A83F8, 0x2A83FE
AMBIENT, AMBIENT_PAST = 0x1816C0, 0x1816CA
# The mist volumes' loop over its hooked instruction.
MIST, MIST_PAST = 0x1AF0BF, 0x1AF0C8
MIST_COLOUR = squad.SCRATCH + 0x3900
OWN_MIST = (0.4375, 0.65625, 0.625, 0.5)
# The forward compile before its emissive colour's set_constant: the hooked instruction, and past the replayed ones.
SHEET, SHEET_PAST = 0x1D964D, 0x1D9652
CFG_HAS, CFG_CHILD, SET_FLOAT4 = 0xF6C00, 0xF6B10, 0x1A8900
# A made-up compile: the compiler (its bindings and the caching byte), the material's tree and the bound colour.
COMPILE, BINDINGS, CACHING = 0x3A000000, 0x61C1C, 0x61F4C
TREE, CHILD, BINDING, VALUE = (COMPILE + 0x70000 + at for at in (0, 0x40, 0x100, 0x200))

# The water's compile: its loop's choice of the pass's program, its start and its end; a surface's technique.
FAMILY, FAMILY_PAST = 0x1E6023, 0x1E6029
LOOP_START, COMPILED, RETURNS = 0x1E6013, 0x1E6479, 0x1E647F
APPLY_TECHNIQUE, APPLY = 0x1ACED2, 0x1ACEDC
TECHNIQUE, LIT = 0x5620, 2
EFFECT, COMPILER, WATER_FRAME = squad.SCRATCH + 0x4000, squad.SCRATCH + 0xA000, squad.SCRATCH + 0xA100
SHIPPED_NAME = squad.SCRATCH + 0xA200
LIGHT, DATA_BITS = 0x30, 6                               # mission_rule::Value
NUMBER = 0x40
ENVIRONMENT, SIZE = squad.SCRATCH + 0x2000, 0x26C
RENDERER, AMBIENT_LIGHT, FRAME = squad.SCRATCH + 0x3800, squad.SCRATCH + 0x3400, squad.SCRATCH + 0x3000
UNWRITTEN = 0x5A

# The knobs in their order (mission_rule::light::knobs), each with its units in one.
KNOBS = (("height", 10), ("turn", 10), ("red", 1000), ("green", 1000), ("blue", 1000), ("strength", 100), ("size", 100),
         ("disc", 100), ("sky", 100), ("stars", 1000), ("cloud_red", 1000), ("cloud_green", 1000), ("cloud_blue", 1000),
         ("moonlight", 1000), ("skylight", 1000), ("probes", 1000), ("shine", 1000), ("indoors", 1000),
         ("fog_red", 10000), ("fog_green", 10000), ("fog_blue", 10000), ("density", 1000), ("near", 1), ("far", 1),
         ("blueshift", 10), ("bloom", 1000), ("fine", 100), ("fine_around", 100), ("coarse", 100),
         ("coarse_around", 100), ("god_rays", 100))
OFFSETS = {"turn": 0x40, "height": 0x44, "strength": 0x48, "red": 0x4C, "green": 0x50, "blue": 0x54, "size": 0x6C,
           "disc": 0x70, "sky": 0x100, "god_rays": 0x98, "fine": 0xB8, "coarse": 0xBC, "fine_around": 0xC0, "coarse_around": 0xC4,
           "stars": 0xDC, "cloud_red": 0xEC, "cloud_green": 0xF0, "cloud_blue": 0xF4, "skylight": 0xFC,
           "moonlight": 0x104, "fog_red": 0x140, "fog_green": 0x144, "fog_blue": 0x148, "far": 0x150, "near": 0x154,
           "density": 0x158, "probes": 0x178, "shine": 0x17C, "blueshift": 0x1F8, "bloom": 0x22C}
SWITCHES = {"sun": 0x3C, "shadows": 0x5D, "disc": 0x68, "stars": 0xD4, "height ambient": 0x180, "flare": 0x200}
MOONLIT = dict(height=35, turn=141, red=0.045, green=0.065, blue=0.11, strength=2, size=1, disc=1, sky=0.8, stars=0.85,
               cloud_red=0.16, cloud_green=0.19, cloud_blue=0.25, moonlight=0.35, skylight=0.25, probes=0.22,
               shine=0.18, indoors=0.25, fog_red=0.025, fog_green=0.038, fog_blue=0.065, density=0.85, near=35, far=520,
               blueshift=55, bloom=0.2, fine=0.35, fine_around=0.18, coarse=1, coarse_around=6, god_rays=0)
DARK = dict(MOONLIT, red=0, green=0, blue=0, disc=0, sky=0, height=-1.5, probes=0.04)


def row(light):
    return struct.pack(f"<{len(KNOBS)}h", *(round(light[name] * units) for name, units in KNOBS))


MISSION = (squad.MISSION[0], *rule.mission(2, 1)[1:], (27, row(MOONLIT)), (27, row(DARK)))
NO_LIGHT = (squad.MISSION[0], *rule.mission(2, 1)[1:])


class Looker(sounds.Ears):
    """A game whose presenter and ambient lights can be run."""

    def presents(self):
        """The environment as the renderer gets it: of made-up bytes before."""
        self.emu.mem_write(ENVIRONMENT, bytes([UNWRITTEN]) * SIZE)
        # The hooked instruction reads [eax+200064h]: EAX stands that far before a word of the scratch.
        self.word(RENDERER, RENDERER)
        self.run(PRESENT, (PRESENT_CALL,), hide.STACK + 0x8000,
                 {**hide.GAME, UC_X86_REG_EAX: RENDERER - 0x200064, UC_X86_REG_EBP: ENVIRONMENT})
        assert self.stopped == PRESENT_CALL, hex(self.stopped or 0)
        return bytes(self.emu.mem_read(ENVIRONMENT, SIZE))

    def shines(self, intensity):
        """The strength by which an ambient light of this intensity is drawn, 1 before."""
        self.emu.mem_write(AMBIENT_LIGHT + 0x5C, struct.pack("<f", intensity))
        self.emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", 1.0))[0])
        self.run(AMBIENT, (AMBIENT_PAST,), hide.STACK + 0x8000, {**hide.GAME, UC_X86_REG_EBP: AMBIENT_LIGHT})
        assert self.stopped == AMBIENT_PAST, hex(self.stopped or 0)
        return struct.unpack("<f", struct.pack("<I", self.emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF))[0]

    def mists(self):
        """The four floats that a mist volume's shader gets, of OWN_MIST before."""
        self.emu.mem_write(MIST_COLOUR, struct.pack("<4f", *OWN_MIST))
        self.run(MIST, (MIST_PAST,), hide.STACK + 0x8000, {**hide.GAME, UC_X86_REG_ECX: MIST_COLOUR})
        assert self.stopped == MIST_PAST, hex(self.stopped or 0)
        return struct.unpack("<4f", bytes(self.emu.mem_read(MIST_COLOUR, 16)))

    def water_technique(self):
        """The technique of a water surface's effect as apply_pass reads it."""
        self.word(EFFECT + TECHNIQUE, 0x77)
        self.run(APPLY_TECHNIQUE, (APPLY,), hide.STACK + 0x8000, {**hide.GAME, UC_X86_REG_EAX: EFFECT})
        assert self.stopped == APPLY, hex(self.stopped or 0)
        return struct.unpack("<I", bytes(self.emu.mem_read(EFFECT + TECHNIQUE, 4)))[0]

    def family(self, technique):
        """The name of the pixel shader that the water's compile begins the pass of `technique` with."""
        frame = hide.STACK + 0x8000
        self.word(frame + 0x10, technique)
        self.word(WATER_FRAME + 0x0C, 0)        # a material without a config
        self.run(FAMILY, (FAMILY_PAST,), frame, {**hide.GAME, UC_X86_REG_EAX: SHIPPED_NAME,
                                                  UC_X86_REG_EBX: COMPILER, UC_X86_REG_EBP: WATER_FRAME})
        assert self.stopped == FAMILY_PAST, hex(self.stopped or 0)
        name = self.emu.reg_read(UC_X86_REG_EAX)
        return "shipped" if name == SHIPPED_NAME else bytes(self.emu.mem_read(name, 64)).split(b"\0")[0].decode()

    def compiled(self):
        """Where the water's compile goes from its end, and the technique it then has."""
        frame = hide.STACK + 0x8000
        self.word(frame + 0x10, 2)
        self.run(COMPILED, (LOOP_START, RETURNS), frame, {**hide.GAME, UC_X86_REG_EAX: 2, UC_X86_REG_EBX: COMPILER,
                                                          UC_X86_REG_EBP: frame + 0x100})
        if self.stopped == RETURNS:
            return "returns"
        assert self.stopped == LOOP_START, hex(self.stopped or 0)
        assert self.emu.reg_read(UC_X86_REG_ESP) == frame
        again = struct.unpack("<I", bytes(self.emu.mem_read(frame + 0x10, 4)))[0]
        return again, self.emu.reg_read(UC_X86_REG_EAX)


    def compiles(self, colour, marked, key=b"srp_hour_lit"):
        """The address the compiled effect reads its emissive colour from, after the compile of a material of this
        colour; None when the patch bound nothing and left the game's call to."""
        if not getattr(self, "compiler_mapped", False):
            self.compiler_mapped = True
            self.emu.mem_map(COMPILE, 0x80000, UC_PROT_ALL)
            self.marked = False
            for at, answer in ((CFG_HAS, self._has), (CFG_CHILD, self._child), (SET_FLOAT4, self._set)):
                self.emu.hook_add(UC_HOOK_CODE, answer, begin=at, end=at)
        self.marked, self.key = marked, key
        # a table of one child: +0 the children, +14h the type, +16h their count; the child a boolean
        self.emu.mem_write(TREE, struct.pack("<I16xHH", CHILD, 3, 1))
        self.emu.mem_write(CHILD, struct.pack("<I16xHH", 1, 0, 0))
        self.emu.mem_write(COMPILE + BINDINGS, struct.pack("<2I", BINDING, BINDING))
        self.emu.mem_write(COMPILE + CACHING, b"\0")
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp + 0x64, struct.pack("<4f", *colour))
        self.run(SHEET, (SHEET_PAST,), sp, {**hide.GAME, UC_X86_REG_EDI: COMPILE, UC_X86_REG_EBX: TREE})
        assert self.stopped == SHEET_PAST, hex(self.stopped or 0)
        source, end = (struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0] for at in (BINDING, COMPILE + BINDINGS + 4))
        return source if end != BINDING else None

    def reads(self, at):
        return struct.unpack("<4f", bytes(self.emu.mem_read(at, 16)))

    def _set(self, *_):
        """set_constant<float4> as far as the patch sees it: a copy of the value, and a binding of it at the end."""
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        compiler, name = struct.unpack("<2I", bytes(self.emu.mem_read(sp + 4, 8)))
        assert compiler == COMPILE and bytes(self.emu.mem_read(name, 21)) == b"solid_color_specular\0"
        self.emu.mem_write(VALUE, bytes(self.emu.mem_read(self.emu.reg_read(UC_X86_REG_ECX), 16)))
        self.emu.mem_write(BINDING, struct.pack("<5I", VALUE, 16, 0, 0, 16))
        self.emu.mem_write(COMPILE + BINDINGS + 4, struct.pack("<I", BINDING + 0x14))
        self._answers(0, 8)

    def _answers(self, value, takes=0):
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        self.emu.reg_write(UC_X86_REG_EAX, value)
        self.emu.reg_write(UC_X86_REG_EIP, struct.unpack("<I", bytes(self.emu.mem_read(sp, 4)))[0])
        self.emu.reg_write(UC_X86_REG_ESP, sp + 4 + takes)

    def _named(self, register):
        key = self.key + b"\0"
        return bytes(self.emu.mem_read(self.emu.reg_read(register), len(key))) == key

    def _has(self, *_):
        self._answers(int(self.marked and self.emu.reg_read(UC_X86_REG_EAX) == TREE and self._named(UC_X86_REG_ESI)))

    def _child(self, *_):
        assert self._named(UC_X86_REG_EDI)
        self._answers(CHILD)


class Match(sounds.Match):
    game = Looker

    def turns(self, row, over_s):
        """The server's command of a light: its code and two values of data, the lowest bits first."""
        bits = row | over_s << 4
        data = [NUMBER + (bits >> DATA_BITS * at & 0x3F) for at in range(2)]
        self.values += [(self.time + 50 * (at + 1), value) for at, value in enumerate((LIGHT, *data))]
        for game in self.games:
            game.lanes({sounds.LANE: self.values})
        return self.time + 150


def of(environment, name):
    return struct.unpack_from("<f", environment, OFFSETS[name])[0]


def check_sky(environment, light, dark=False):
    # A sky with no moon in it has a disc of no size.
    written_as = dict(light, size=0) if light["disc"] == 0 else light
    for name in OFFSETS:
        assert abs(of(environment, name) - written_as[name]) < 2e-3, (name, of(environment, name), light[name])
    expected = {"sun": 1, "shadows": not dark, "disc": not dark, "stars": 1, "height ambient": 0, "flare": 0}
    for name, at in SWITCHES.items():
        assert environment[at] == expected[name], (name, environment[at])
    written = {at for start in OFFSETS.values() for at in range(start, start + 4)} | set(SWITCHES.values())
    others = [hex(at) for at in range(SIZE) if at not in written and environment[at] != UNWRITTEN]
    assert not others, others


def the_first_light(exe):
    match = Match(exe, *MISSION)
    match.plays(200)
    game = match.games[0]
    check_sky(game.presents(), MOONLIT)
    assert abs(game.shines(3.0) - 0.25) < 1e-6 and game.shines(1.0) == 1.0
    mist = game.mists()
    fog = tuple(MOONLIT[name] for name in ("fog_red", "fog_green", "fog_blue"))
    assert all(abs(got - want) < 1e-4 for got, want in zip(mist, fog)) and mist[3] == OWN_MIST[3], mist
    print("ok: a mission's first light is in the frame's environment, and dims the added ambient lights alone")


def a_fade(exe):
    match = Match(exe, *MISSION)
    match.plays(200)
    begun = match.turns(1, 4)
    levels = []
    for _ in range(10):
        match.plays(500)
        levels.append(of(match.games[0].presents(), "blue"))
    assert all(after <= before for before, after in zip(levels, levels[1:])), levels
    assert abs(levels[3] - MOONLIT["blue"] * (1 - (match.time - 3_000 - begun) / 4_000)) < 3e-3, (levels, begun)
    check_sky(match.games[0].presents(), DARK, dark=True)
    print("ok: a light that the server turns to comes evenly over its fade")


def who_comes_in(exe):
    match = Match(exe, *MISSION)
    match.plays(200)
    match.turns(1, 10)
    match.plays(3_000)
    match.comes_in()
    match.plays(1_000)
    first, came = (game.presents() for game in match.games)
    assert first == came and 0 < of(first, "blue") < MOONLIT["blue"]
    print("ok: a game that comes in during a fade shows the sky that the others show")


def who_has_none(exe):
    for entries in (NO_LIGHT, ()):
        match = Match(exe, *entries)
        match.plays(200)
        game = match.games[0]
        assert game.presents() == bytes([UNWRITTEN]) * SIZE and game.shines(3.0) == 1.0, entries
        assert game.mists() == OWN_MIST, entries
    match = Match(exe, *MISSION)
    match.plays(200)
    game = match.games[0]
    game.presents()
    game.match_closes()
    assert game.presents() == bytes([UNWRITTEN]) * SIZE and game.shines(3.0) == 1.0 and game.mists() == OWN_MIST
    print("ok: a mission without a light, another match, and the game after the match are as the game has them")


def the_sheets(exe):
    match = Match(exe, *MISSION)
    match.plays(200)
    game = match.games[0]
    day, rein, dim = (1.0, 1.0, 1.0, 1.0), (0.25, 0.25, 0.25, 1.0), (0.015625, 0.015625, 0.015625, 0.5)
    assert game.compiles(day, marked=False) is None
    shown = {}
    for colour in (day, rein, dim):
        shown[colour] = game.compiles(colour, marked=True)
        assert shown[colour] not in (None, VALUE) and game.reads(shown[colour]) == colour, (colour, game.reads(shown[colour]))
    assert game.compiles(day, marked=True) == shown[day]
    # A sign of danger is its own kind, whatever the colour (its least colour is under a moonlit sky's fog).
    danger = game.compiles(day, marked=True, key=b"srp_hour_lit_danger")
    assert danger not in (None, VALUE, *shown.values()) and game.reads(danger) == day, game.reads(danger)
    game.presents()
    # mission_rule::SHEET_LIFT
    fog = tuple(6 * MOONLIT[name] for name in ("fog_red", "fog_green", "fog_blue"))
    for colour, at in shown.items():
        want = (*(min(own, lit) for own, lit in zip(colour, fog)), colour[3])
        assert all(abs(got - w) < 1e-4 for got, w in zip(game.reads(at), want)), (colour, game.reads(at), want)
    assert game.reads(danger) == game.reads(shown[day])
    game.match_closes()
    game.presents()
    assert all(game.reads(at) == colour for colour, at in shown.items()) and game.reads(danger) == day
    print("ok: a marked sheet of mist takes the hour's fog colour lifted, never brighter than its own; another is left alone")
def the_water(exe):
    match = Match(exe, *MISSION)
    match.plays(200)
    game = match.games[0]
    assert game.family(0) == "shipped"
    assert game.compiled() == (0, 0)
    assert game.family(0) == "forward_water_srp_light" and game.family(1) == "shipped"
    assert game.compiled() == "returns"
    assert game.family(0) == "shipped"
    game.presents()
    assert game.water_technique() == LIT
    game.match_closes()
    game.presents()
    assert game.water_technique() == 0
    match = Match(exe, *NO_LIGHT)
    match.plays(200)
    match.games[0].presents()
    assert match.games[0].water_technique() == 0
    print("ok: the water has a lit twin of its effect, drawn in a mission's light alone")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    the_first_light(exe)
    a_fade(exe)
    who_comes_in(exe)
    who_has_none(exe)
    the_sheets(exe)
    the_water(exe)


if __name__ == "__main__":
    main()
