#!/usr/bin/env python3
"""Patch 647 (mission_near): a friend the eye is in is not drawn, nor the case in both his hands (docs/notes/
client_patch.md, "A friend the eye is in").

    python check_mission_near_026g.py <original survarium.exe>

Requires Python `unicorn`. The match and its two players of one side are check_mission_squad_view_026g.py's; what the
scene's renderer is told of a model's views is written down.

1. While the eye is in the friend, his body and the case in his hands are left to their shadows; a little farther off
   both are drawn again, in the same frame.
2. A case that was hidden and left his hands is told that it is drawn when he holds it again.
3. Where nobody was hidden, and in a match that is no mission, the case is told nothing.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP

import check_blackout_026g as blackout
import check_free_for_all_026g as respawn
import check_hide_ui_026g as hide
import check_mission_squad_026g as squad
import check_mission_squad_view_026g as view
import patch_026g as base

HIM, VIEWER = squad.FALLEN, squad.MATE
SET_VIEWS = 0x253E0
VICTORY_ITEM_VTABLE = 0xA042AC
VIEWED_PLACE = hide.HUD + 0x24
HELD, MODEL, CAMERA_HANDLER, GAME_WORLD = 0x128, 0xF290, 0xF470, 0xF474
HANDLER_VIEW, FEET, HELD_MODEL, REFERENCE = 0x48, 0x43C, 0x2E0, 0x108
PLAIN_SURFACE = 0xFFFFFFFF
SHADOW, DRAWN = 2, 3
OURS, OURS_SIZE = 0x37000000, 0x300000
HANDLER, ITEM, CASE, BODY, WORLD = (OURS + 0x10000 * at for at in range(5))


class Eyes(view.Screen):
    def __init__(self, exe, *entries):
        super().__init__(exe, VIEWER, *entries)
        self.views = []
        self.emu.mem_map(OURS, OURS_SIZE)
        game, renderer, scene_renderer = OURS + 0x50000, OURS + 0x60000, OURS + 0x70000
        self.word(WORLD + 0x9C, game)
        self.word(game + 0x5360, renderer)
        self.word(renderer + 0x200064, scene_renderer)
        self.time = 100_000
        self.tick(self.time)                             # the mission is under way from the first
        self.word(self.at(HIM, GAME_WORLD), WORLD)
        self.word(self.at(HIM, MODEL), BODY)
        self.word(self.at(VIEWER, CAMERA_HANDLER), HANDLER)
        self.word(respawn.CLIENT + 0x1F1C48, blackout.OPTIONS - 0xC)     # the client has the match's options
        self.word(ITEM, VICTORY_ITEM_VTABLE)
        self.word(ITEM + HELD_MODEL, CASE)
        self.emu.mem_write(VIEWED_PLACE, bytes([VIEWER]))
        self.emu.hook_add(UC_HOOK_CODE, self._views, begin=SET_VIEWS, end=SET_VIEWS)
        self.holds_the_case(True)

    def _views(self, emu, *_):
        _, _, model, surface, views = struct.unpack("<5I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 20))
        self.views.append((model, surface, views))
        self.leave(emu, 16)

    def holds_the_case(self, holds):
        self.word(self.at(HIM, HELD), ITEM if holds else 0)

    def frame(self, across):
        """A frame of the hud with the viewer's eye `across` metres from the friend's upright axis: the views that the
        friend's body and the case are told, None for one that is told nothing."""
        x, y, z = struct.unpack("<3f", self.emu.mem_read(self.at(HIM, FEET), 12))
        eye = (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x + across, y + 1.6, z, 1)
        self.emu.mem_write(HANDLER + HANDLER_VIEW, struct.pack("<16f", *eye))
        self.views = []
        self.time += 100
        self.shows(self.time)
        body = {views for model, _, views in self.views if model == BODY + REFERENCE}
        case = [(surface, views) for model, surface, views in self.views if model == CASE + REFERENCE]
        assert len(body) <= 1 and len(case) <= 1, self.views
        assert all(surface == PLAIN_SURFACE for surface, _ in case), case
        return next(iter(body), None), case[0][1] if case else None


def goes_with_him(exe):
    game = Eyes(exe, *squad.MISSION)
    assert game.frame(1.0) == (None, None), game.views
    assert game.frame(0.5) == (SHADOW, SHADOW), game.views
    assert game.frame(0.6) == (SHADOW, SHADOW), "not yet far enough off"
    assert game.frame(0.7) == (DRAWN, DRAWN), game.views
    print("ok: the case is hidden and drawn with the man, at his two distances")
    assert game.frame(0.5) == (SHADOW, SHADOW)
    game.holds_the_case(False)
    assert game.frame(1.0) == (DRAWN, None), "a case that has left his hands is not touched"
    game.holds_the_case(True)
    assert game.frame(1.0) == (None, DRAWN), game.views
    print("ok: a case that was hidden and left his hands is drawn when he holds it again")


def otherwise_untouched(exe):
    for entries, across in ((squad.MISSION, 1.0), ((), 0.5)):
        game = Eyes(exe, *entries)
        assert [game.frame(across)[1] for _ in range(2)] == [None, None], (entries, game.views)
    print("ok: a case of a man who was never hidden, and of another match, is told nothing")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    goes_with_him(exe)
    otherwise_untouched(exe)


if __name__ == "__main__":
    main()
