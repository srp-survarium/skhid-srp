#!/usr/bin/env python3
"""Patch 633 (mission_actors): a player who is an actor of a mission's short scene moves as its rule says
(docs/notes/client_patch.md).

    python check_mission_actors_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_scene_026g.py. The match server's commands come on a lane,
and the game's own code runs around the patch's two places: the start of the frame's handling of the held keys
(0x241170) and the end of the input builder (0x2421B0). Each is run at 20 and at 25 ms a frame.

1. One who is no actor keeps his keys and his mouse, and so does a player beside an actor.
2. An actor who is told to stand has no key and no turn.
3. Told to walk to a point he goes forward once he faces it, turns toward it first if he does not, and stands and
   turns to the point's heading when he is there. After a hitch his turn is a tenth of a second's, no more.
4. Told to look he turns the shorter way and tips his head; told to crouch he holds the crouch key.
5. Camera from outside or own eyes, the same stands in what the game sends and in what its builder made.
6. When the scene lets him go, when he dies and when the run begins anew, his input is his own again.
7. In another match nothing of it happens.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_EBX

import check_mission_rule_026g as rule
import check_mission_scene_026g as scene
import check_mission_squad_view_026g as view
import patch_026g as base

FALLEN, MATE = scene.FALLEN, scene.MATE
DIRECT, RESTART, FORWARD, CROUCH = 0x31, 0x21, 0x1, 0x100
STAY, WALK, LOOK = 0, 1, 2
OWN_KEYS = (FORWARD, 0x12341234)                 # what built() leaves in the input of one who plays
FRAMES = (20, 25)


def direct(place, aim=STAY, value=0, crouched=False, released=False):
    """mission_rule::Command::Direct: the place, whether he is told anything, then crouched, the aim and its value."""
    told = 0 if released else 1 | (int(crouched) | aim << 1 | value << 3) << 1
    return scene.values(DIRECT, place | told << 5, 4)


def gaze(turns, pitch_deg):
    """mission_rule::Gaze::toward's writing: 512ths of a turn, and steps of two degrees from 32 below."""
    return round(turns * 512) % 512 | (round(pitch_deg / 2) + 32) << 9


class Actors(scene.Scene):
    def __init__(self, exe, frame_ms, entries=scene.ENTRIES):
        super().__init__(exe, MATE, entries)
        self.frame_ms = frame_ms

    def stands(self, feet, ahead):
        self.game.place(MATE, view.squad.FEET, *feet)
        self.game.looks(MATE, *ahead)

    def keys(self, ms=None):
        """A frame's keys, `ms` after the last: what stands in the input that the game sends; W is down and the mouse
        moves until the patch says otherwise."""
        self.game.ticks += self.frame_ms if ms is None else ms
        self.game.word(view.HANDLER + view.MASK, OWN_KEYS[0])
        self.game.word(view.HANDLER + scene.TURN, OWN_KEYS[1])
        self.game.goes_past(view.KEYS, {view.UC_X86_REG_ECX: view.HANDLER})
        mask, turn = self.game.read(view.HANDLER + view.MASK), self.game.read(view.HANDLER + scene.TURN)
        if (mask, turn) == OWN_KEYS:
            return None
        return mask, struct.unpack("<2e", struct.pack("<I", turn))

    def builder(self):
        """The same frame's input as the builder ends it."""
        self.game.word(view.HANDLER + view.MASK, OWN_KEYS[0])
        self.game.word(view.HANDLER + scene.TURN, OWN_KEYS[1])
        self.game.goes_past(scene.BUILT, {UC_X86_REG_EBX: view.HANDLER})
        return self.game.read(view.HANDLER + view.MASK), self.game.read(view.HANDLER + scene.TURN)


def near(value, expected):
    return abs(value - expected) <= 1e-3 + abs(expected) * 2e-3      # a half float


def an_actor_stands(exe, ms):
    actors = Actors(exe, ms)
    assert actors.keys() is None and actors.builder() == OWN_KEYS
    actors.is_told(direct(FALLEN))
    assert actors.keys() is None and actors.builder() == OWN_KEYS, "another man is the actor"
    actors.is_told(direct(MATE))
    assert actors.keys() == (0, (0.0, 0.0)) and actors.builder() == (0, 0)
    actors.is_told(direct(MATE, released=True))
    assert actors.keys() is None and actors.builder() == OWN_KEYS
    print(f"ok ({ms} ms): an actor who stands has no key and no turn, and nobody else is touched")


def an_actor_walks(exe, ms):
    actors = Actors(exe, ms)
    target = scene.point(0)                              # looks along +z
    far = (target[0], target[1], target[2] - 5.0)
    actors.stands(far, (0.0, 0.0, 1.0))
    actors.is_told(direct(MATE, WALK, 0))
    assert actors.keys() == (FORWARD, (0.0, 0.0))
    assert actors.builder()[0] == FORWARD

    actors.stands(far, (0.0, 0.0, -1.0))                 # his back to it
    mask, (yaw, pitch) = actors.keys()
    assert mask == 0 and near(abs(yaw), 2.5 * ms / 1000) and pitch == 0, (mask, yaw, pitch)
    built = struct.unpack("<2e", struct.pack("<I", actors.builder()[1]))
    assert built == (yaw, pitch), "the builder's input is the frame's own"
    _, (hitch, _) = actors.keys(2_000)
    assert near(abs(hitch), 0.25), hitch

    actors.stands((target[0], target[1], target[2] - 0.1), (1.0, 0.0, 0.0))
    mask, (yaw, _) = actors.keys()
    assert mask == 0 and near(yaw, 2.5 * ms / 1000), (mask, yaw)    # from +x to +z is to the left
    actors.stands((target[0], target[1], target[2] - 0.6), (0.0, 0.0, 1.0))
    assert actors.keys() == (0, (0.0, 0.0)), "a little pushed, he does not start again"
    actors.stands((target[0], target[1], target[2] - 3.0), (0.0, 0.0, 1.0))
    assert actors.keys()[0] == FORWARD, "set far off, he walks again"
    print(f"ok ({ms} ms): he faces the point, goes, and at it turns to its heading")


def an_actor_looks_and_crouches(exe, ms):
    actors = Actors(exe, ms)
    actors.stands((0.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    actors.is_told(direct(MATE, LOOK, gaze(0.25, 20), crouched=True))      # a quarter turn on is toward -x
    mask, (yaw, pitch) = actors.keys(0)
    assert mask == CROUCH and (yaw, pitch) == (0.0, 0.0), "the first frame has no length"
    mask, (yaw, pitch) = actors.keys()
    speed = min(math.sin(math.radians(20)) * 5, 2.5)       # the tip is by the height of the look, not its angle
    assert mask == CROUCH and near(abs(yaw), 2.5 * ms / 1000), (mask, yaw)
    assert near(pitch, speed * ms / 1000 / 1.05), pitch
    actors.stands((0.0, 0.0, 0.0), (-1.0, 0.0, 0.0))
    _, (yaw, _) = actors.keys()
    assert abs(yaw) < 1e-3, "he looks there"
    print(f"ok ({ms} ms): he turns and tips his head toward what he is told to look at, crouched if so")


def he_is_let_go(exe, ms):
    for over in ("the scene ends", "he dies", "the run begins anew"):
        actors = Actors(exe, ms)
        actors.is_told(direct(MATE, crouched=True))
        assert actors.keys() == (CROUCH, (0.0, 0.0)), over
        if over == "the scene ends":
            actors.is_told(scene.GOES_ON)
        elif over == "he dies":
            actors.game.killed(MATE, actors.time)
            actors.step()
        else:
            # mission_rule::Command::Restart: the first time, from point row 0
            actors.is_told(scene.values(RESTART, 1, 3))
        assert actors.keys() is None, over
    print(f"ok ({ms} ms): after the scene, dead, or in a run begun anew his input is his own")


def in_another_match(exe, ms):
    actors = Actors(exe, ms, entries=())
    actors.is_told(direct(MATE, crouched=True))
    assert actors.keys() is None and actors.builder() == OWN_KEYS
    print(f"ok ({ms} ms): in another match nothing of it happens")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    for ms in FRAMES:
        an_actor_stands(exe, ms)
        an_actor_walks(exe, ms)
        an_actor_looks_and_crouches(exe, ms)
        he_is_let_go(exe, ms)
        in_another_match(exe, ms)


if __name__ == "__main__":
    main()
