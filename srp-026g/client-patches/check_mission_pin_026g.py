#!/usr/bin/env python3
"""Run patch 602, the goal's pin in the world (rust/patches/src/mission_pin.rs; ../docs/notes/mission_panel.md), and
patch 612, a mission's named friends in the world (mission_friends.rs), in the default build beside the original exe, on
made-up game objects. Both are told by the hud movie and tell the icons movie, at the same two sites.

    python check_mission_pin_026g.py <original survarium.exe>

Requires Python `unicorn`. check_blackout_026g.py's harness. Two of the game's sites run from their own code:

- a call of the hud movie (scaleform_callback 0x233D30): srp_mission_pin, with no value, a point or a person's place,
  srp_mission_keep, with where the hud's words stand, and srp_mission_friends, with the named friends' places, who
  of them are left behind or near and the one who waits, leave at the callback's end (0x233D73); another name goes on
  (0x233D36) as in the original;
- a frame of the icons (update_ui's call 0x23B206 to past update_player_icons' prologue): what the icons movie is told
  by Scaleform's Invoke, a stub that records it. The game's own point_to_screen (0x23DEC0) finds the place on the
  screen, on a camera away from the world's origin that looks along +z, 90 degrees wide, on a screen of 1000 x 1000.
  get_active_player (0x27A9C0) and the translator (0x1FF0F0) are stubs.
"""
import os
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESP

import check_blackout_026g as frame
import check_hide_ui_026g as hide
import patch_026g as base

CALLBACK, CALLED, ANSWERED = 0x233D30, 0x233D36, 0x233D73
ACTIVE_PLAYER, TRANSLATE = 0x27A9C0, 0x1FF0F0
LIVE_CLIENT, WEAPON = 0x9FFB14, 0xA04174           # the vtables of a live match's client and of a client weapon
GFX_UINT, GFX_NUMBER, GFX_STRING = 4, 5, 6
OBJECTS = 0x31000000
WORLD, GAME, CLIENT, VIEWPORT, HANDLER, GUN, CALL = (OBJECTS + 0x10000 * i for i in range(7))
VIEWER, PERSON = OBJECTS + 0x100000, OBJECTS + 0x120000
PLAYERS = {0: VIEWER, 3: PERSON}
UNIT = "root.mission_pin_unit"
PIN = "root.mission_pin"
LABEL = "root.mission_pin_label"
FRIENDS = "root.mission_friends"
KEEP = "root.mission_keep_clear"
# Where the camera is: away from the origin, so that nothing measured from there passes for measured from the eye.
EYE = (30.0, 12.0, -40.0)


def from_eye(x, y, z):
    return EYE[0] + x, EYE[1] + y, EYE[2] + z


class Run(frame.Run):
    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(OBJECTS, 0x200000, UC_PROT_ALL)
        for at in (ACTIVE_PLAYER, TRANSLATE):
            emu.hook_add(UC_HOOK_CODE, self.game_call, begin=at, end=at)
        self.word(hide.HUD + 0x18, WORLD)
        self.word(WORLD + 0x9C, GAME)
        rows = (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0)
        emu.mem_write(WORLD + 0xC, struct.pack("<16f", *rows, *EYE, 1))                     # where the camera stands
        emu.mem_write(HANDLER + 0x48, struct.pack("<16f", *rows, *EYE, 1))                  # the camera's own place
        near, far = 0.1, 1000.0
        emu.mem_write(WORLD + 0x4C, struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, far / (far - near), 1,
                                                0, 0, -near * far / (far - near), 0))
        self.word(GAME + 0x53B0, VIEWPORT)
        self.word(VIEWPORT + 0x108, 1000)
        self.word(VIEWPORT + 0x10C, 1000)
        self.word(GAME + 0x53AC, CLIENT)
        self.word(CLIENT, LIVE_CLIENT)
        self.word(GUN, WEAPON)
        for place, player in PLAYERS.items():
            self.word(player + 0xD0, 1)
            emu.mem_write(player + 0x114, bytes([place]))
            emu.mem_write(player + 0x33C, bytes([1, 0, 0, 1]))       # alive, inserted
        self.word(VIEWER + 0x128, GUN)
        self.word(VIEWER + 0xF470, HANDLER)                          # the camera is on him
        self.told = []

    def game_call(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        out, asked = self.read(sp + 4), self.read(sp + 8)
        if address == ACTIVE_PLAYER:                                 # (out, place), ret 8: a reference added
            player = PLAYERS.get(asked, 0)
            self.word(out, player)
            if player:
                self.word(player + 0xD0, self.read(player + 0xD0) + 1)
            emu.reg_write(UC_X86_REG_EAX, out)
        else:                                                        # (key, out), ret 8
            emu.mem_write(asked, b"m\0" if self.text(out) == b"st_srp_hud_metres" else b"?\0")
        emu.reg_write(UC_X86_REG_ESP, sp + 12)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def stub(self, emu, address, size, user):
        if address == hide.INVOKE:
            name, _, values, count = (self.read(emu.reg_read(UC_X86_REG_ESP) + 4 * i) for i in range(1, 5))
            name = self.text(name).decode()
            if name in (UNIT, PIN, LABEL, FRIENDS, KEEP):
                self.told.append((emu.reg_read(UC_X86_REG_ECX), name, [self.value(values + 24 * i) for i in range(count)]))
        super().stub(emu, address, size, user)

    def value(self, at):
        kind = self.read(at + 4)
        if kind == GFX_NUMBER:
            return struct.unpack("<d", self.read(at + 8, 8))[0]
        return self.text(self.read(at + 8)).decode() if kind == GFX_STRING else self.read(at + 8)

    def frame(self, icons=hide.ICONS_MOVIE):
        """A frame of the icons: whether it went on as the game's, and what the pin's functions were told."""
        self.told = []
        back, _ = self.icons_fed(icons)
        return back, self.told

    def says(self, name, *values):
        """The hud movie's ExternalInterface.call(name, ...): where it came out, with the stack as it was."""
        self.emu.mem_write(CALL, bytes(0x1000))
        self.emu.mem_write(CALL + 0x100, name.encode() + b"\0")
        for i, value in enumerate(values):
            at = CALL + 0x200 + 24 * i
            if isinstance(value, str):
                text = CALL + 0x800 + 0x80 * i
                self.emu.mem_write(text, value.encode() + b"\0")
                self.word(at + 4, GFX_STRING)
                self.word(at + 8, text)
                continue
            whole = isinstance(value, int)
            self.word(at + 4, GFX_UINT if whole else GFX_NUMBER)
            self.emu.mem_write(at + 8, struct.pack("<Q", value) if whole else struct.pack("<d", value))
        sp = hide.STACK + 0x8000
        for i, value in enumerate((0x3E000F00, hide.HUD_MOVIE, CALL + 0x100, CALL + 0x200, len(values))):
            self.word(sp + 4 * i, value)
        _, esp = self.run(CALLBACK, (CALLED, ANSWERED), sp, {**hide.GAME, UC_X86_REG_ECX: hide.HUD})
        return self.stopped, esp

    def stands(self, player, x, y, z):
        """`player`'s feet, as seen from the eye."""
        self.emu.mem_write(player + 0x43C, struct.pack("<3f", *from_eye(x, y, z)))

    def aims(self, aims):
        self.emu.mem_write(GUN + 0x5E8, bytes([aims]))

    def camera_mode(self, mode):
        """The camera on the viewed player: 0 through its eyes, 3 around it."""
        self.word(HANDLER + 0x358, mode)


def main():
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok else ""))

    def pin(*values, slot=0, movie=hide.ICONS_MOVIE):
        return [(movie, PIN, [float(value) for value in (slot, *values)])]

    def label(slot, text, movie=hide.ICONS_MOVIE):
        return [(movie, LABEL, [str(slot), text])]

    def frame_tells(what, want, icons=hide.ICONS_MOVIE):
        back, told = patched.frame(icons)
        case(f"{what}: " + ("nothing told" if not want else str([value for _, _, value in want])), back and told == want, told)

    def say(what, slot, label, *place):
        where, esp = patched.says("srp_mission_pin", slot, label, *place)
        case(f"{what}: answered (0x233D73)", where == ANSWERED and esp == hide.STACK + 0x8000, f"{where} {esp:#x}")

    unit = [(hide.ICONS_MOVIE, UNIT, ["m"])]
    frame_tells("no pin yet", [])
    say("a point 10 m ahead, 2 m under the eye", 0, "", *from_eye(0.0, -2.0, 10.0))
    frame_tells("its first frame: the word for metres, then the middle of the screen, 10 m", unit + pin(500, 500, 10, 0))
    frame_tells("the next frame", [])
    patched.aims(1)
    frame_tells("the player aims", pin(500, 500, 10, 1))
    patched.aims(0)
    frame_tells("he aims no more", pin(500, 500, 10, 0))
    patched.aims(1)
    patched.camera_mode(3)
    frame_tells("he aims, seen from outside", [])
    patched.camera_mode(0)
    frame_tells("seen through his eyes again", pin(500, 500, 10, 1))
    patched.aims(0)
    frame_tells("he aims no more", pin(500, 500, 10, 0))
    say("a person's place", 0, "", 3)
    patched.stands(PERSON, 5.0, -2.0, 10.0)
    frame_tells("he stands 5 m to the right, 11.2 m away", pin(750, 500, 11, 0))
    patched.stands(PERSON, -5.0, -2.0, 10.0)
    frame_tells("he has walked to the left", pin(250, 500, 11, 0))
    patched.stands(PERSON, -5.0, -2.0, -10.0)
    frame_tells("he is behind the camera", pin())
    frame_tells("he still is", [])
    say("a place where nobody plays", 0, "", 7)
    frame_tells("nobody there", [])
    say("a point again", 0, "", *from_eye(0.0, -2.0, 20.0))
    frame_tells("20 m ahead", pin(500, 500, 20, 0))
    other = frame.OTHER_ICONS
    frame_tells("another icons movie", [(other, UNIT, ["m"])] + pin(500, 500, 20, 0, movie=other), other)
    say("a second pin, with what it is called", 2, "Water tower", *from_eye(0.0, -2.0, 10.0))
    frame_tells("its label, then it", label(2, "Water tower", other) + pin(500, 500, 10, 0, slot=2, movie=other), other)
    say("the last one", 8, "The drifter", 3)
    patched.stands(PERSON, 5.0, -2.0, 10.0)
    frame_tells("on a person", label(8, "The drifter", other) + pin(750, 500, 11, 0, slot=8, movie=other), other)
    say("the second is called anew", 2, "Cabinet", *from_eye(0.0, -2.0, 10.0))
    frame_tells("the new label alone", label(2, "Cabinet", other), other)
    patched.aims(1)
    frame_tells("aiming is told of every pin that shows",
                pin(500, 500, 20, 1, movie=other) + pin(500, 500, 10, 1, slot=2, movie=other)
                + pin(750, 500, 11, 1, slot=8, movie=other), other)
    patched.aims(0)
    frame_tells("and its end", pin(500, 500, 20, 0, movie=other) + pin(500, 500, 10, 0, slot=2, movie=other)
                + pin(750, 500, 11, 0, slot=8, movie=other), other)
    say("a slot no mission has", 9, "x", 3)
    frame_tells("nothing changes", [], other)
    third = other + 0x100                                        # any other address is another movie
    frame_tells("a new movie is told all anew",
                [(third, UNIT, ["m"])] + pin(500, 500, 20, 0, movie=third) + label(2, "Cabinet", third)
                + pin(500, 500, 10, 0, slot=2, movie=third) + label(8, "The drifter", third)
                + pin(750, 500, 11, 0, slot=8, movie=third), third)
    say("the second goes", 2, "")
    say("and the last", 8, "")
    frame_tells("their labels and they", label(2, "", third) + pin(slot=2, movie=third) + label(8, "", third)
                + pin(slot=8, movie=third), third)
    frame_tells("back to the other movie", [(other, UNIT, ["m"])] + pin(500, 500, 20, 0, movie=other), other)
    patched.match_closes()
    frame_tells("the match closed: its pin is gone, though no hud movie said so", [], other)
    say("the next match's point", 0, "", *from_eye(0.0, -2.0, 20.0))
    frame_tells("its icons movie stands where the last did: the word anew", [(other, UNIT, ["m"])] + pin(500, 500, 20, 0, movie=other), other)
    say("the goal is gone", 0, "")
    frame_tells("no pin any more", pin(movie=other), other)
    frame_tells("the next frame", [], other)
    print("the hud's words (patch 602)")

    def keeps(what, *values):
        where, esp = patched.says("srp_mission_keep", *values)
        case(f"{what}: answered (0x233D73)", where == ANSWERED and esp == hide.STACK + 0x8000, f"{where} {esp:#x}")

    def kept(*values, movie=hide.ICONS_MOVIE):
        return [(movie, KEEP, [float(value) for value in (*values, *[0] * (34 - len(values)))])]

    keeps("the screen and one box", 1000, 1000, 10, 20, 300, 40)
    frame_tells("told with no pin", unit + kept(1000, 1000, 10, 20, 300, 40))
    frame_tells("the next frame", [])
    keeps("a part of a box", 1000, 1000, 10)
    frame_tells("nothing changes", [])
    keeps("no box", 1000, 1000)
    frame_tells("told again", kept(1000, 1000))
    patched.match_closes()
    frame_tells("the match closed: nothing is told for it", [])

    print("the mission's friends (patch 612)")

    def friends(named, neutral, *waits, behind=0, near=0):
        return [(hide.ICONS_MOVIE, FRIENDS, [named, neutral, behind, near, *waits])]

    def told(what, named, neutral, *waits, behind=0, near=0):
        where, esp = patched.says("srp_mission_friends", named, neutral, behind, near, *waits)
        case(f"{what}: answered (0x233D73)", where == ANSWERED and esp == hide.STACK + 0x8000, f"{where} {esp:#x}")

    frame_tells("no friends said", [])
    told("named friends at the places 3 and 5", 0b101000, 0)
    frame_tells("who they are", friends(0b101000, 0))
    frame_tells("the next frame", [])
    told("the one at 3 waits", 0b101000, 0, 3)
    frame_tells("over whom the bars stand, too", friends(0b101000, 0, 3))
    told("he comes", 0b101000, 0)
    frame_tells("no bars", friends(0b101000, 0))
    told("nobody", 0, 0)
    frame_tells("no friends", friends(0, 0))
    frame_tells("the next frame", [])
    told("a neutral at the place 5", 0, 1 << 5)
    frame_tells("who is neither", friends(0, 1 << 5))
    told("one left behind, one near", 0b101000, 0, behind=0b1000, near=0b100000)
    frame_tells("who may be named", friends(0b101000, 0, behind=0b1000, near=0b100000))
    told("a neutral again", 0, 1 << 5)
    frame_tells("as before", friends(0, 1 << 5))
    told("a place no match has", 1 << 20, 0)
    told("a neutral at no place of a match", 0, 1 << 20)
    told("waiting at a place no match has", 0b1000, 0, 20)
    frame_tells("still none", [])
    told("one waits", 0b1000, 0, 3)
    frame_tells("there again", friends(0b1000, 0, 3))
    patched.match_closes()
    frame_tells("the match closed: nothing is told for it", [])
    told("the next match's friend, the same place", 0b1000, 0, 3)
    frame_tells("its icons movie stands where the last did: told anew", friends(0b1000, 0, 3))

    want, got = stock.says("profile_changed", 1), patched.says("profile_changed", 1)
    case("another call of the hud: on to the callback, as the original", want == got and got[0] == CALLED, f"{want} {got}")
    back, told = stock.frame()
    case("the original's frame: nothing told", back and not told, told)
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
