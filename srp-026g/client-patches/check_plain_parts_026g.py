#!/usr/bin/env python3
"""Run patch 497 (rust/patches/src/plain_parts.rs: a character's part with nothing to bake is not
asked to be baked), the rest of the bake of a surface with no camouflage of its own (weapon_camo.rs)
and the names quiet_log.rs gives a failed bake's line, in the default build, the original exe beside.

    python check_plain_parts_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's start (check_bake_cache_026g.py's Game) reads made-up game data,
so the patch knows which surfaces have a camouflage of their own; then the game's own code runs: the
cook data's constructor (0x127C30) and bake_decals' loop over its parts (0x1298CC..0x1299B8), whose
list of bakes is read back. A part's surface is reached as the baker reaches it, through
get_all_surfaces (0x159700, a made-up model's virtual +58h) and made-up effects, passes and shaders;
get_material_effects (0x158870) is a stub.

Checked:
- the original asks a bake for every flagged part; the build for all but the plain ones whose surface
  has none of `_camo`, `_camo_nmap`, `_camo_smap` in the game data: a part with a decal, one with a
  camouflage, a plain one with any of the three, one whose surface cannot be read, one past the
  model's surfaces and every one while the game data's textures are not known are asked for as before,
  each with its own parameters and surface;
- a build without the hook asks for all of them;
- on_base_texture_loaded with no named camouflage (0x12E124): a surface with none of its own goes to
  where a bake with no camouflage layer goes (0x12E25A), one with it is asked for as the original does;
- "cook of '' [quid N][class 108] failed" says which bake it was (0x13452B, then log_message), once;
  other failed cooks' words, and a long name's room, are left right.
"""
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBP,
                               UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_bake_cache_026g as bake
import patch_026g as base

COOK_CTOR, LOOP, LOOP_END = 0x127C30, 0x1298CC, 0x1299B8
PART, PART_SPAN = 0x1298EB, 7                       # bake.part
MATERIAL_EFFECTS = 0x158870
OWN, NAMED, NO_LAYER = 0x12E124, 0x12E158, 0x12E25A  # bake.own_camouflage, a name's way on, no layer
NONE_BAKED, FINISH_CALL = 0x13452B, 0x134531         # bake.none_baked, past its span
MESSAGE, WRITTEN, COOK_FAILED = 0x111ED0, 0x111ED9, 0x9E7FA4
RECORDS, RECORD, PARAMETERS, FLAG = 0x234, 0xC0C, 0x34C, 0xC04
DECAL, CAMOUFLAGE, SURFACE, NAME = 0x40, 0x4E0 + 0x40, 0x794, 0x7A8
COOK, OBJECTS, FRAME, SP = bake.OBJECTS, bake.OBJECTS + 0x20000, bake.STACK + 0x90000, bake.STACK + 0x80000
OUTFIT = "character/human/outfit/"
# the game data: one surface with a colour camouflage of its own, one with a relief's, one with a gloss's
OWN_TEXTURES = [(folder, None) for folder in ("textures", "textures/character", "textures/character/human",
                                             "textures/character/human/outfit")] \
    + [("textures/" + OUTFIT + name + ".dds", (32, 1)) for name in
                ("own_d", "own_d_camo", "own_n", "own_n_camo_nmap", "own_s", "own_s_camo_smap", "plain", "plain_aoac")]
# the model's parts: (its surface's diffuse, flagged, the layer it wears); None: no effect to read
PARTS = ((OUTFIT + "head", False, None), (OUTFIT + "plain", True, None), (OUTFIT + "plain", True, DECAL),
         (OUTFIT + "plain", True, CAMOUFLAGE), (OUTFIT + "own_d", True, None), (OUTFIT + "own_n", True, None),
         (OUTFIT + "own_s", True, None), (None, True, None), (OUTFIT + "plain", True, None),
         (OUTFIT + "plain", True, None))
SURFACES = len(PARTS) - 1                            # the last part has no surface
ASKED = [2, 3, 4, 5, 6, 7, 9]

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Model:
    """A game past its start, with the made-up combined model."""

    def __init__(self, exe, data):
        self.game = game = bake.Game(bytes(exe))
        if data:
            game.data({})
            game.files[bake.DATA + "resources.db"] = bake.archive(OWN_TEXTURES)
            game.dirs.add(bake.FOLDER)
            assert game.start()
        self.at = OBJECTS
        game.emu.mem_write(MATERIAL_EFFECTS, bytes.fromhex("8b4060c3"))     # mov eax,[eax+60h] / ret
        surfaces = [self.surface(diffuse) for diffuse, _, _ in PARTS[:SURFACES]]
        push = b"".join(b"\xC7\x41" + bytes([4 * i]) + struct.pack("<I", s) for i, s in enumerate(surfaces))
        stub = self.new(0x100, b"\x8B\x44\x24\x0C\x8B\x48\x04" + push + b"\x83\x40\x04" + bytes([4 * SURFACES])
                        + b"\xC2\x1C\x00")
        self.instance = self.new(0x200)
        vtable = self.new(0x80)
        game.word(vtable + 0x58, stub)
        game.word(self.instance, vtable)
        game.word(self.instance + 0xD0, 100)
        self.holder = self.new(0x200)
        game.word(self.holder + 0x108, self.instance)

    def new(self, size, data=b""):
        at, self.at = self.at, (self.at + size + 15) & ~15
        self.game.emu.mem_write(at, bytes(size))
        self.game.emu.mem_write(at, data)
        return at

    def text(self, text):
        return self.new(len(text) + 1, text.encode())

    def chain(self, *links):
        """Objects each pointing at the next: (size, offset of the pointer); the first's address."""
        at = [self.new(size) for size, _ in links]
        for here, there, (_, offset) in zip(at, at[1:], links):
            self.game.word(here + offset, there)
        return at

    def surface(self, diffuse):
        """A surface instance whose G-buffer shader calls its second texture t_base."""
        surface = self.chain((0x40, 0x38), (0x80, 0x60), (0x100, 0x2C))
        if diffuse is None:
            return surface[0]
        effect = self.chain((0x5700, 0x5624), (4, 0), (0x20, 8), (4, 0), (0x20, 0x10), (0x20, 0))
        self.game.word(surface[2] + 0x2C, effect[0])
        shader = effect[5]
        hardware, listed, names = self.new(0x900), self.new(0x10), self.new(3 * 0x54)
        textures = [self.new(0xA0) for _ in range(3)]
        for i, (name, texture) in enumerate(zip(("t_normal", "t_base", "t_smoothness"), textures)):
            self.game.word(names + 0x54 * i, self.text(name))
            self.game.word(texture + 0x98, self.text(diffuse if name == "t_base" else diffuse + name))
        array = self.new(12, struct.pack("<3I", *textures))
        for at, value in ((shader + 4, hardware), (shader + 0xC, listed), (hardware + 0x8F8, names),
                          (hardware + 0x8FC, names + 3 * 0x54), (listed + 4, array), (listed + 8, array + 12)):
            self.game.word(at, value)
        return surface[0]

    def assign(self, string, text):
        begin = self.game.read(string)
        self.game.emu.mem_write(begin, text.encode() + b"\0")
        self.game.word(string + 4, begin + len(text))

    def bakes(self):
        """bake_decals' loop over PARTS: each bake asked for, (the part of its parameters, its surface)."""
        game = self.game
        game.emu.mem_write(COOK, bytes(0xF328))
        game.word(SP, bake.STOP)
        game.run(COOK_CTOR, SP, {UC_X86_REG_ESI: COOK})
        for i, (_, flagged, layer) in enumerate(PARTS):
            record = COOK + RECORDS + i * RECORD
            game.emu.mem_write(record + FLAG, bytes([flagged]))
            if layer is not None:
                self.assign(record + PARAMETERS + layer, "character/human/some_texture")
        lists = self.new(0x1000)
        game.emu.mem_write(FRAME - 0x80, bytes(0x100))
        for offset, value in ((0x10, self.holder), (-0x34, lists), (-0x1C, lists + 0x400), (-0x28, lists + 0x200),
                              (-0x0C, COOK)):
            game.word(FRAME + offset, value)
        eip, esp = game.run(LOOP, FRAME - 0x80, {UC_X86_REG_EBX: len(PARTS), UC_X86_REG_EBP: FRAME},
                            until=[LOOP_END])
        assert (eip, esp) == (LOOP_END, FRAME - 0x80) and game.emu.reg_read(UC_X86_REG_EBX) == len(PARTS)
        asked = []
        for i in range(game.emu.reg_read(UC_X86_REG_EDI)):
            parameters = game.read(game.read(lists + 0x200 + 4 * i) + 8)
            part, rest = divmod(parameters - PARAMETERS - COOK - RECORDS, RECORD)
            assert rest == 0 and game.read(parameters + SURFACE) == part and game.read(parameters + 0x790) \
                == self.instance
            asked.append(part)
        return asked

    def own_camouflage(self, diffuse, kind):
        """on_base_texture_loaded where a character part's camouflage layer has no name: where it goes on."""
        game = self.game
        parameters = self.new(0x900)
        game.word(parameters + 0x7A0, kind)
        game.word(parameters + NAME, self.text("outfit_name"))
        game.emu.mem_write(FRAME - 0x100, bytes(0x200))
        game.word(FRAME + 0x10, self.text(diffuse))
        eip, _ = game.run(OWN, FRAME - 0x100, {UC_X86_REG_ESI: parameters, UC_X86_REG_EAX: kind,
                                             UC_X86_REG_EBP: FRAME}, until=[OWN + 7, NO_LAYER])
        return eip

    def none_baked(self, name):
        """on_type_textures_baked where none of a bake's four textures was made."""
        game = self.game
        parameters = self.new(0x900)
        game.word(parameters + NAME, self.text(name))
        game.word(SP + 0x14, 0x5150)
        game.word(SP + 0x18, parameters)
        eip, esp = game.run(NONE_BAKED, SP, {}, until=[FINISH_CALL])
        assert (eip, esp, game.read(esp), game.emu.reg_read(UC_X86_REG_EDX)) == (FINISH_CALL, SP - 4, 0xB, 0x5150)

    def line(self, query):
        """log_message at "cook of %s failed": the query's words when the line is written, and the
        bytes past their room."""
        game = self.game
        text = self.new(0x210, query.encode() + b"\0")
        game.emu.mem_write(text + 0x200, b"\xEE" * 16)
        game.emu.mem_write(SP, bytes(0x40))
        for offset, value in ((0x10, self.text("query.cpp")), (0x20, 3), (0x24, COOK_FAILED), (0x28, text)):
            game.word(SP + offset, value)
        eip, _ = game.run(MESSAGE, SP, {}, until=[WRITTEN, 0x111F73])
        assert game.read(SP + 0x20) == 3 and bytes(game.emu.mem_read(text + 0x200, 16)) == b"\xEE" * 16
        return game.ascii(text, 0x200) if eip == WRITTEN else None


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    broken = bytearray(built)
    at = base.file_offset(PART)
    broken[at:at + PART_SPAN] = original[at:at + PART_SPAN]
    flagged = [i for i, (_, flag, _) in enumerate(PARTS) if flag]

    stock, model = Model(original, True), Model(built, True)
    asked = stock.bakes()
    check(asked == flagged, f"the original asks a bake for every flagged part: {asked}")
    asked = model.bakes()
    check(asked == ASKED, f"the build asks for {asked}: not for the plain parts with no camouflage of their own")
    check(Model(built, False).bakes() == flagged, "with the game data's textures not known, for every flagged part")
    check(Model(broken, True).bakes() == flagged, "a build without the hook asks for every flagged part")

    for name, own in (("plain", ()), ("own_d", (0,)), ("own_n", (1,)), ("own_s", (3,))):
        went = [model.own_camouflage(OUTFIT + name, kind) for kind in (0, 1, 3)]
        check(went == [OWN + 7 if kind in own else NO_LAYER for kind in (0, 1, 3)]
              and {stock.own_camouflage(OUTFIT + name, kind) for kind in (0, 1, 3)} == {OWN + 7},
              f"{name}'s d, n and s with no named camouflage: {[hex(w) for w in went]}")

    query = "'' [quid 684359][class 108]"
    model.none_baked("multicam_512duty_03_torso_s1")
    check(model.line("'unused' [quid 1][class 5]") == "'unused' [quid 1][class 5]", "another cook's line as it was")
    said = model.line(query)
    check(said == query + " (camouflage bake of multicam_512duty_03_torso_s1)", f"the failed bake's line: {said}")
    check(model.line(query) == query, "the next with no bake known, as it was")
    model.none_baked("n" * 250)
    said = model.line(query)
    check(said == query + " (camouflage bake of " + "n" * 160 + ")", f"a long name is cut ({len(said)} letters)")
    check(model.line("'' [quid 9][class 107]") is None, "a type's own query stays quiet")
    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
