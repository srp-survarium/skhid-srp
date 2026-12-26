#!/usr/bin/env python3
"""Patch 616 (mission_scene): the camera of a mission's short scenes, with its players held and safe
(docs/notes/client_patch.md).

    python check_mission_scene_026g.py <original survarium.exe>

Requires Python `unicorn`. The match of check_mission_squad_view_026g.py with two shots in its tables. The match server's
commands come on a lane, and the game's own code runs around the patch's places: the end of the simulation's move
(0x1F7C3C), the start of base_game_scene::apply_camera (0x23DDD0), the end of the input builder (0x2421B0), the icons'
update and, for the harm, check_mission_harm_026g.py's ways into a player's hit.

1. From the step in which a hold comes whole nobody takes anything that harms; from the one in which they go on, all of it.
2. While they are held the input built on a player's PC has no key and no turn.
3. The camera waits for a black to be whole, then stands where the shot says; the camera from outside is taken with it and
   given back as they go on. The movies are told the black as it comes and goes.
4. A shot by a man goes by where he stands and which way he faces.
5. A game that has just loaded the world draws the same camera.
6. A recording's viewer keeps his own camera and his keys.
7. In another match nothing of it happens.
8. srp_patches.log has a line as a scene begins, one for each shot and one as it ends, for whoever films or reads it.

Stubbed for 8: kernel32's CreateFileA / WriteFile (the log's bytes kept).
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_EDX, UC_X86_REG_ESP

import check_mission_harm_026g as harm
import check_mission_rule_026g as rule
import check_mission_squad_026g as squad
import check_mission_squad_view_026g as view
import patch_026g as base

FALLEN, MATE = squad.FALLEN, squad.MATE
HOLD, GO_ON = 0x3F, 0x22
APPLY, BUILT = (0x23DDD0, 0x23DDD8), (0x2421B0, 0x2421B5)
TURN, MASK = 0x338, view.MASK
TRANSFORM = 0x40C
DIRECTOR = squad.WORLD + 0x78000
VIEW, PROJECTION = 4, 0x44
REPLAY_CLIENT = 0x9FF344                 # the vtable of a recording's network client
# Two shots (mission_rule::Shot's bytes): from the first point at the second; behind a man, at another. 45 degrees.
STANDS = bytes((45, 45, 0, 1, 0, 0, 0, 0))
FOLLOWS = bytes((45, 45, 1, 20, 0, 1, 256 - 60, 0, 32))        # 3 m behind him and 1.6 m up, at 1 m of the other
ENTRIES = (*squad.MISSION[:1], *rule.mission(2, 1, motions=rule.MOTIONS)[1:], (20, STANDS), (20, FOLLOWS))
view.CALLS["root.mission_scene"] = "scene"
# kernel32's import slots the log writes through, and stand-ins for them
CREATE_SLOT, WRITE_SLOT, CLOSE_SLOT = 0x870048, 0x870108, 0x870040
FILES = 0x5F000000


def point(row):
    x, y, z, _ = struct.unpack("<3hB", rule.point(row))
    return x * 0.02, y * 0.02, z * 0.02


def values(code, bits, count):
    return (code, *(0x40 | bits >> 6 * at & 63 for at in range(count)))


def hold(black=False, shot=None, seconds=0, followed=None, looked_at=None):
    bits = int(black)
    if shot is not None:
        bits |= (shot + 1) << 1 | seconds * 10 << 8
        bits |= (0 if followed is None else followed + 1) << 16 | (0 if looked_at is None else looked_at + 1) << 21
    return values(HOLD, bits, 5)


GOES_ON = values(GO_ON, 0, 1)


def unit(vector):
    length = sum(n * n for n in vector) ** 0.5
    return tuple(n / length for n in vector)


def near(one, other):
    return all(abs(a - b) < 0.05 for a, b in zip(one, other, strict=True))


class Scene(view.Match):
    def __init__(self, *args, **more):
        super().__init__(*args, **more)
        self.logged = b""
        emu = self.game.emu
        emu.mem_map(FILES, 0x1000)
        stubs = ((CREATE_SLOT, b"\xB8\x07\x00\x00\x00\xC2\x1C\x00"),
                 (WRITE_SLOT, b"\xB8\x01\x00\x00\x00\xC2\x14\x00"),
                 (CLOSE_SLOT, b"\xB8\x01\x00\x00\x00\xC2\x04\x00"))
        for at, (slot, code) in enumerate(stubs):
            self.game.word(slot, FILES + 0x40 * at)
            emu.mem_write(FILES + 0x40 * at, code)
        emu.hook_add(UC_HOOK_CODE, self.written, begin=FILES + 0x40, end=FILES + 0x40)

    def written(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        data, length = struct.unpack("<2I", emu.mem_read(sp + 8, 8))
        self.logged += bytes(emu.mem_read(data, length))

    def said(self):
        """The scene's lines of srp_patches.log since the last look."""
        lines, self.logged = self.logged.decode("latin-1").splitlines(), b""
        return [line.split("mission scene: ")[1] for line in lines if "mission scene: " in line]

    def is_told(self, command):
        self.game.lanes({5: [(self.time + rule.TICK_MS * (at + 1), value) for at, value in enumerate(command)]})
        self.step(len(command) * rule.TICK_MS)

    def frame(self, later=0):
        """A frame `later` ms on: what becomes of the camera from outside."""
        self.time += later
        self.game.word(view.TIME, self.time)
        self.game.word(view.NEWEST, self.time)
        return self.game.looks_on()

    def drawn(self):
        """Where the game's camera is about to be drawn from, and which way; None while it is the game's own."""
        self.game.emu.mem_write(DIRECTOR, bytes(0x90))
        self.game.emu.mem_write(DIRECTOR + PROJECTION, struct.pack("<16f", 0.75, *[0] * 4, 1.5, *[0] * 10))
        self.game.goes_past(APPLY, {UC_X86_REG_EDX: DIRECTOR})
        camera = struct.unpack("<16f", self.game.emu.mem_read(DIRECTOR + VIEW, 64))
        lens = struct.unpack("<16f", self.game.emu.mem_read(DIRECTOR + PROJECTION, 64))
        if not any(camera):
            assert lens[5] == 1.5
            return None
        assert abs(lens[5] - 2.4142) < 1e-3 and abs(lens[0] - lens[5] / 2) < 1e-4, "45 degrees, the game's shape"
        return camera[12:15], camera[8:11]

    def built(self):
        """The input's keys and turn after a frame in which W is down and the mouse moves."""
        self.game.word(view.HANDLER + MASK, 1)
        self.game.word(view.HANDLER + TURN, 0x12341234)
        self.game.goes_past(BUILT, {UC_X86_REG_EBX: view.HANDLER})
        return self.game.read(view.HANDLER + MASK), self.game.read(view.HANDLER + TURN)


def nobody_is_hurt(exe):
    both = harm.Both(exe, entries=ENTRIES)
    both.step()
    assert both.hurts()
    both.is_told(*hold())
    both.step(len(hold()) - 1)
    assert both.hurts(), "part of a command holds nobody"
    both.step()
    assert not both.hurts()
    both.for_ms(2_000)
    assert not both.hurts()
    both.is_told(*GOES_ON)
    both.step(len(GOES_ON))
    assert both.hurts()
    print("ok: from the step in which a hold is whole nobody takes anything that harms, until they go on")


def a_scene(exe):
    scene = Scene(exe, MATE, ENTRIES)
    assert scene.frame() == [] and scene.drawn() is None and scene.built() == (1, 0x12341234)
    assert scene.said() == []
    scene.is_told(hold())
    assert scene.frame() == [] and scene.drawn() is None, "held, his own picture"
    assert scene.built() == (0, 0), "no key and no turn"
    assert scene.shows() == ([], [])

    scene.is_told(hold(black=True, shot=0, seconds=5))
    assert scene.frame() == [] and scene.drawn() is None, "the black is not whole yet"
    assert scene.frame(350) == [] and scene.drawn() is None
    seen = scene.shows()
    assert seen[0][0][:2] == ("scene", 1) and 0.4 < seen[0][0][2] <= 1 and seen[0] == seen[1], seen
    eye, forward = point(0), unit([b - a for a, b in zip(point(0), point(1))])
    assert scene.frame(400) == ["outside"], "behind the whole black the camera changes its place"
    drawn = scene.drawn()
    assert near(drawn[0], eye) and near(drawn[1], forward), drawn
    assert scene.shows() == ([("scene", 1, 1)], [("scene", 1, 1)])
    lines = scene.said()
    assert lines == ["begins", "shot of row 0"], lines

    scene.is_told(hold(shot=0, seconds=5))
    assert scene.frame() == [] and scene.drawn() == drawn
    assert scene.built() == (0, 0)
    print("ok: the camera waits for the black, stands where the shot says, and the movies are told the black")

    scene.is_told(hold(shot=1, seconds=5, followed=MATE, looked_at=FALLEN))
    scene.game.emu.mem_write(scene.game.at(MATE, TRANSFORM + 32), struct.pack("<3f", 0, 0, 1))
    scene.frame()
    eye = (1.0, 1.6, -3.0)
    drawn = scene.drawn()
    assert near(drawn[0], eye) and near(drawn[1], unit([b - a for a, b in zip(eye, (0.0, 1.0, 0.0))])), drawn
    assert scene.said() == ["shot of row 1"]
    print("ok: a shot by a man goes by where he stands and which way he faces")

    late = Scene(exe, MATE, ENTRIES)
    late.game.load(scene.game.serialize())
    late.time = scene.time
    late.game.emu.mem_write(late.game.at(MATE, TRANSFORM + 32), struct.pack("<3f", 0, 0, 1))
    assert late.frame() == ["outside"] and late.drawn() == drawn
    print("ok: a game that has just loaded the world draws the same camera")

    scene.is_told(GOES_ON)
    assert scene.frame() == ["his own"] and scene.drawn() is None and scene.built() == (1, 0x12341234)
    print("ok: as they go on the camera from outside is given back and the input is his own")
    # the scene's camera lives on until whatever black it had has faded
    scene.frame(2_000)
    lines = scene.said()
    assert lines == ["over"], lines
    print("ok: the log has a line as the scene begins, at each shot and as it ends")


def a_recording(exe):
    scene = Scene(exe, MATE, ENTRIES)
    scene.is_told(hold(black=True, shot=0, seconds=5))
    scene.game.word(rule.respawn.CLIENT, REPLAY_CLIENT)
    assert scene.frame() == [] and scene.frame(1_000) == []
    assert scene.drawn() is None and scene.built() == (1, 0x12341234) and scene.shows() == ([], [])
    print("ok: a recording's viewer keeps his own camera and his keys")


def in_another_match(exe):
    scene = Scene(exe, MATE, entries=())
    scene.is_told(hold(black=True, shot=0, seconds=5))
    assert scene.frame() == [] and scene.frame(1_000) == []
    assert scene.drawn() is None and scene.built() == (1, 0x12341234) and scene.shows() == ([], [])
    print("ok: in another match nothing of it happens")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    nobody_is_hurt(exe)
    a_scene(exe)
    a_recording(exe)
    in_another_match(exe)


if __name__ == "__main__":
    main()
