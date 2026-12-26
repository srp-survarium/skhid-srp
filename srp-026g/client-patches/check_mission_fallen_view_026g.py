#!/usr/bin/env python3
"""Patch 640 (mission_fallen_view): what a player of a mission sees from the moment of falling until up again or reborn
(docs/notes/client_patch.md).

    python check_mission_fallen_view_026g.py <original survarium.exe>

Requires Python `unicorn`. The two players of check_mission_squad_026g.py in the game of one. The game's own code runs
around the patch's places: the end of the simulation's move (0x1F7C3C), the camera's view once written (0x1F3650),
set_head_visibility before it reads its argument (0x1F37A7) and the kits' show (0x2383D8). The map has nothing in any
ray's way; where the camera goes among walls is the crate's tests'.

1. One who stands keeps the game's view and its word on his head.
2. One who falls sees from the view he had at the fall, then from farther and farther off his head, which is drawn once
   the camera is clear of it; standing again, he is back in the game's view.
3. One who is dead is seen from outside too.
4. The kits of a death screen are shown while a mate stands, and not when none does. A live player's are left alone.
5. The mouse turns the view of one who lies (the warmup camera's turn, taken back to 0), not under the main menu, the
   chat, the Tab list or the hud's cursor; of one who is dead a death screen's drag turns it, under its cursor too, and
   not under the menu, the chat or the list. None of it is in
   his input, and the hold to give up works as before.
6. In another match nothing is touched.
"""
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESI

import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_squad_026g as squad
import check_mission_squad_view_026g as view
import patch_026g as base

FALLEN, MATE = view.FALLEN, view.MATE
VIEWED, HEAD, KITS = (0x1F3650, 0x1F3656), (0x1F37A7, 0x1F37B1), (0x2383D8, 0x2383DE)
NO_KITS = 0x2384A9
SPAWNED, CAMERA_HANDLER, HANDLER_VIEW = 0x328, 0xF470, 0x48
UI, GAME_OF_HUD = squad.SCRATCH + 0x3000, squad.SCRATCH + 0x4000
# The game in the image: the hud's cursor, the main menu's flag, the text inputs that have the keyboard.
GAME_IMAGE = 0xA96848
HUD_CURSOR = GAME_IMAGE + 0x18 + 0x1FC + 0x2DC
MENU_SHOWN, TEXT_INPUTS = GAME_IMAGE + 0x57F4 + 0x44, GAME_IMAGE + 0x586C
TAB_LIST = GAME_IMAGE + 0x18 + 0x1FC + 0xBA
WARMUP_YAW, DRAG_YAW = view.HANDLER + 0x34C, 0xA428E60
FRAME = view.FRAME_STACK + view.FRAME_STACK_SIZE - 0x1000
HIS_EYE = (0.0, 1.6, 0.0)
# The game's view: right, up, forward and the place.
EYES = (1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, *HIS_EYE, 1.0)


def distance(one, other):
    return sum((a - b) ** 2 for a, b in zip(one, other)) ** 0.5


class Seeing(view.Match):
    """The match as the player who falls sees it."""

    def __init__(self, exe, entries=squad.MISSION):
        super().__init__(exe, FALLEN, entries)
        game = self.game
        game.ground = -100.0
        for place in (FALLEN, MATE):
            game.word(game.at(place, SPAWNED), 1)
            game.word(game.at(place, CAMERA_HANDLER), view.HANDLER)
        game.place(FALLEN, squad.EYE, *HIS_EYE)

    def draws(self, ms=20):
        """A frame `ms` after the last: the camera's place that the game gives on."""
        game = self.game
        game.ticks += ms
        game.looks_on()
        game.emu.mem_write(view.HANDLER + HANDLER_VIEW, struct.pack("<16f", *EYES))
        game.goes_past(VIEWED, {UC_X86_REG_EBX: game.at(FALLEN, 0)})
        written = struct.unpack("<16f", game.emu.mem_read(view.HANDLER + HANDLER_VIEW, 64))
        assert all(abs(n) < 1000 for n in written), written
        return written[12:15]

    def head_drawn(self, asked):
        """What set_head_visibility goes on with when the game asks `asked` for his head."""
        game = self.game
        frame = hide.STACK + 0x9000
        game.word(frame + 8, int(asked))
        after, _ = game.run(HEAD[0], (HEAD[1],), FRAME, {**hide.GAME, UC_X86_REG_ESI: game.at(FALLEN, 0),
                                                        UC_X86_REG_EBP: frame})
        assert game.stopped == HEAD[1], hex(game.stopped or 0)
        return bool(after[UC_X86_REG_EBX] & 0xFF)

    def turns(self, at, yaw):
        """The mouse turns `yaw` rad where `at` keeps it; the camera's place a second later."""
        game = self.game
        game.emu.mem_write(at, struct.pack("<f", yaw))
        eye = self.draws()
        assert struct.unpack("<f", game.emu.mem_read(at, 4))[0] == 0.0, "taken once"
        for _ in range(50):
            eye = self.draws()
        return eye

    def shows_kits(self, show=True):
        game = self.game
        game.word(UI + 0x18, respawn.UI_WORLD)
        game.run(KITS[0], (KITS[1], NO_KITS), FRAME, {**hide.GAME, UC_X86_REG_EDI: UI, UC_X86_REG_EAX: GAME_OF_HUD,
                                                      UC_X86_REG_EBX: int(show)})
        assert game.stopped in (KITS[1], NO_KITS), hex(game.stopped or 0)
        return game.stopped == KITS[1]


def standing_and_falling(exe):
    match = Seeing(exe)
    assert [match.draws() for _ in range(3)] == [HIS_EYE_F] * 3
    assert match.head_drawn(False) is False and match.head_drawn(True) is True
    match.he_falls()
    seen = [match.draws() for _ in range(100)]
    assert distance(seen[0], HIS_EYE) < 0.05, "no cut at the fall"
    assert max(distance(a, b) for a, b in zip(seen, seen[1:])) < 0.3, "no jump on the way out"
    head = (0.0, 1.6, 0.0)
    assert distance(seen[-1], head) > 1.5, seen[-1]
    assert match.head_drawn(False) is True, "outside, his head is drawn"
    match.game.holds(MATE, squad.USE)
    match.step(squad.HELP + squad.RISE + 2 * 50)
    back = [match.draws() for _ in range(60)]
    assert distance(back[0], seen[-1]) < 0.3 and back[-1] == HIS_EYE_F, (back[0], back[-1])
    assert match.head_drawn(False) is False and match.head_drawn(True) is True, "the game's word again"
    print("ok: one who falls is seen from outside with his head, and is back in his eyes once he stands, with no cut")


def dead(exe):
    match = Seeing(exe)
    match.draws()
    match.game.byte(FALLEN, squad.ALIVE, 0)
    seen = [match.draws() for _ in range(100)]
    assert distance(seen[-1], HIS_EYE) > 1.5 and match.head_drawn(False) is True, seen[-1]
    print("ok: one who is dead is seen from outside too")


def mouse(exe):
    match = Seeing(exe)
    match.draws()
    match.he_falls()
    before = [match.draws() for _ in range(100)][-1]
    turned = match.turns(WARMUP_YAW, -1.0)
    assert distance(turned, before) > 1.0, (before, turned)
    for what, at in (("the main menu", MENU_SHOWN), ("the chat", TEXT_INPUTS), ("the Tab list", TAB_LIST),
                     ("the hud's cursor", HUD_CURSOR)):
        match.game.emu.mem_write(at, b"\x01")
        held = match.turns(WARMUP_YAW, -1.0)
        match.game.emu.mem_write(at, b"\x00")
        assert distance(held, turned) < 0.05, (what, turned, held)
    assert match.game.input_after(16, False) == 0, "nothing of the mouse in his input"
    assert match.game.input_after(16, True) == 0 and match.game.input_after(1000, True) == view.SUICIDE

    match = Seeing(exe)
    match.draws()
    match.game.byte(FALLEN, squad.ALIVE, 0)
    before = [match.draws() for _ in range(100)][-1]
    match.game.emu.mem_write(HUD_CURSOR, b"\x01")
    turned = match.turns(DRAG_YAW, -1.0)
    assert distance(turned, before) > 1.0, (before, turned)
    # a drag over the Tab list, the main menu or the chat is theirs
    for what, at in (("the Tab list", TAB_LIST), ("the main menu", MENU_SHOWN), ("the chat", TEXT_INPUTS)):
        match.game.emu.mem_write(at, b"\x01")
        held = match.turns(DRAG_YAW, -1.0)
        match.game.emu.mem_write(at, b"\x00")
        assert distance(held, turned) < 0.05, (what, turned, held)
    assert distance(match.turns(DRAG_YAW, -1.0), turned) > 1.0, "his again once they are shut"
    match.game.emu.mem_write(HUD_CURSOR, b"\x00")
    print("ok: the mouse turns the view of one who lies or is dead, not under a menu or the chat, and into no input")


def kits(exe):
    match = Seeing(exe)
    assert match.shows_kits(), "a live player's are his own affair"
    match.game.byte(FALLEN, squad.ALIVE, 0)
    assert match.shows_kits(), "a mate stands: a rebirth comes"
    match.game.byte(MATE, squad.ALIVE, 0)
    assert not match.shows_kits(), "nobody stands: the run begins anew"
    assert match.shows_kits(False), "they are hidden as ever"
    print("ok: a death screen has the kits only when a rebirth is what comes next")


def another_match(exe):
    match = Seeing(exe, entries=())
    match.game.byte(FALLEN, squad.ALIVE, 0)
    match.game.byte(MATE, squad.ALIVE, 0)
    assert [match.draws() for _ in range(5)] == [HIS_EYE_F] * 5
    assert match.head_drawn(False) is False and match.shows_kits()
    print("ok: in another match the view, the head and the kits are the game's")


HIS_EYE_F = tuple(struct.unpack("<3f", struct.pack("<3f", *HIS_EYE)))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    standing_and_falling(exe)
    dead(exe)
    mouse(exe)
    kits(exe)
    another_match(exe)


if __name__ == "__main__":
    main()
