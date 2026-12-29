#!/usr/bin/env python3
"""check_demorecord_026g.py <original 0.26g exe>

Exercise patch 441 in the linked image. Run the real console, live and replay
options chains, game_world::tick through its player input test, camera director,
input registration and dispatch, motion and player::update_camera. Stand in
for the physical devices, display and the rest of the world simulation.
"""
import math
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESP)

import patch_026g as base
import check_collision_view_026g as collision
import check_console_where_026g as where
import check_hide_ui_026g as hide
import check_language_026g as language


GAME, CLIENT, PLAYER, HANDLER = where.GAME, where.CLIENT, where.PLAYER, where.HANDLER
WORLD = GAME + 0x18
DIRECTOR, FREE, INPUT, WINDOW, BINDER, CORE = [GAME + 0x10000 * i for i in range(1, 7)]
PLAYER_CAMERA, FREE_INPUT = HANDLER + 4, FREE + 0x94
GET_INPUT, ADD, REMOVE = INPUT + 0x100, 0x3B7D60, 0x3B7E70
HANDLERS, KEYBOARD, MOUSE = INPUT + 0x1000, INPUT + 0x2000, INPUT + 0x3000
WORLD_INPUT = WORLD + 0x1F8
EYES = where.transform(0.5, -0.1, (1.2, 3.8, 4.0))
PIN = b"SRPX\x08\x01\x01"
SP = hide.STACK + 0x8000
EYE = (5.0, 50.0, 100.0)
LEFT, RIGHT = 0x151, 0x152
W, A, S, D, CTRL, SHIFT, ALT = 0x11, 0x1E, 0x1F, 0x20, 0x1D, 0x2A, 0x38
TRACK, EFFECT, PRESENTER, DETACH = (FREE + i for i in (0x400, 0x500, 0x600, 0x700))
EMIT, PLAY, STOP = 0x299FF0, 0x2DE090, 0x2DE7F0
DEMO_PLAY = 0xA2B3E08
VIRTUAL_FREE, FREE_STUB = 0x870160, collision.STUB + 0x120


class Run(collision.Run):
    def __init__(self, data):
        super().__init__(data)
        self.transfers, self.submitted = [], []
        for entry in (ADD, REMOVE):
            self.emu.hook_add(UC_HOOK_CODE, self.input_handler, begin=entry, end=entry)
        self.emu.hook_add(UC_HOOK_CODE, self.submit, begin=0x1EEDE0, end=0x1EEDE0)
        self.word(VIRTUAL_FREE, FREE_STUB)
        self.emu.mem_write(FREE_STUB, b"\xb8\x01\0\0\0\xc2\x0c\0")
        self.emu.hook_add(UC_HOOK_CODE, self.release, begin=FREE_STUB, end=FREE_STUB)
        self.freed = []

    def release(self, emu, *_):
        address, size, mode = struct.unpack("<3I", self.read(emu.reg_read(UC_X86_REG_ESP) + 4, 12))
        assert size == 0 and mode == 0x8000
        self.freed.append(address)
        # Reuse the released pages on the next VirtualAlloc in this fixture.
        if address + 0x100000 == self.room:
            self.room = address

    def register_play(self):
        # The console fixture starts at configs.start, after the game's
        # built-in commands. Run demo_play's real registration, with an
        # empty file delegate. Startup dispatch stops at the virtual call.
        self.emu.mem_write(FREE + 0x800, bytes(32))
        self.run(0x1E97F3, (0x1E9809,), SP, {**hide.GAME, UC_X86_REG_EDI: FREE + 0x800})
        assert self.stopped == 0x1E9809 and self.commands()["demo_play"] == DEMO_PLAY
        assert self.read(DEMO_PLAY + 0x14) == 1

    def startup_play(self):
        self.emu.mem_write(where.TEXT, b"demo_play scene\0")
        self.emu.mem_write(SP, struct.pack("<4I", hide.SENTINEL, where.TEXT, 2, 1))
        regs, _ = self.run(where.EXECUTE, (0xEBB90, hide.SENTINEL), SP, hide.GAME)
        assert self.stopped == 0xEBB90 and regs[UC_X86_REG_EAX] == DEMO_PLAY

    def submit(self, emu, *_):
        # game_world::change_local_input. Capture the turn and actions at
        # the handoff to simulation, then let tick remember what it sent.
        self.submitted.append(struct.unpack("<II", self.read(emu.reg_read(UC_X86_REG_ECX), 8)))
        self.ret(12)

    def project_track(self):
        """A project emitter and presenter. The native camera methods still run."""
        self.track_calls = []
        self.word(WORLD + 0x1D8C, TRACK)
        self.word(TRACK, 0xA0BC7C)  # real HUD emitter vtable
        self.word(EFFECT + 0xC, TRACK)
        self.word(WORLD + 0x1D90, PRESENTER)
        self.word(PRESENTER, PRESENTER + 0x40)
        self.word(PRESENTER + 0x60, DETACH)
        self.emu.mem_write(DETACH, b"\xc2\x04\x00")
        for entry in (EMIT, PLAY, STOP, DETACH):
            self.emu.hook_add(UC_HOOK_CODE, self.track_call, begin=entry, end=entry)

    def track_call(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        owner = emu.reg_read(UC_X86_REG_EDI)
        count = self.read(EFFECT + 0x1C)
        if address == STOP and owner == FREE + 0xA0:
            self.track_calls.append(("stop", count))
            self.word(EFFECT + 0x1C, 0)
            self.ret(0)
        elif address == DETACH:
            self.track_calls.append(("presenter", self.read(sp + 4)))
        elif address == EMIT:
            out, a, b = struct.unpack("<Iff", self.read(sp + 4, 12))
            self.track_calls.append(("emit", emu.reg_read(UC_X86_REG_ECX), a, b))
            assert count == 0
            self.word(out, EFFECT)
            self.word(EFFECT + 0x1C, 1)
            self.ret(12, out)
        elif address == PLAY:
            slot, start, loop, mode, listener = struct.unpack("<5I", self.read(sp + 4, 20))
            self.track_calls.append(("play", owner, self.read(slot), start, loop, mode, listener))
            assert count == 1
            self.word(EFFECT + 0x1C, 2)  # play keeps one reference, the caller owes its own
            self.ret(20)

    def input_handler(self, emu, address, *_):
        assert emu.reg_read(UC_X86_REG_ECX) == INPUT
        self.transfers.append((address, self.read(emu.reg_read(UC_X86_REG_ESP) + 4)))

    def setup(self):
        self.in_match()
        self.word(WORLD + 0x98, DIRECTOR)
        self.word(WORLD + 0x9C, GAME)
        self.word(WORLD + 0x4D4C, CORE - 0x1F8)
        self.word(WORLD + 0x4D50, FREE)
        self.word(WORLD + 0x4D58, HANDLER)
        self.word(GAME, GAME + 0x8000)
        self.word(GAME + 0x8000 + 0x38, GET_INPUT)
        self.word(GAME + 0x5344, BINDER)
        self.word(GAME + 0x53B0, WINDOW)
        self.word(GAME + 0x584C, 100_000)
        self.word(CLIENT + 4, PLAYER)
        self.word(PLAYER + 0x120, CORE)
        self.word(PLAYER + 0xF470, HANDLER)
        self.word(PLAYER + 0xF474, WORLD)
        self.word(PLAYER + 0xF478, where.PRESENTERS)
        self.word(where.PRESENTERS + 0xB0, DIRECTOR)
        self.word(CORE + 0x18FE4, 3)  # in process
        self.word(CORE - 0x1F8 + 0x31B4, 1)
        self.emu.mem_write(PLAYER + 0x33C, b"\x01")
        self.emu.mem_write(HANDLER + 0x35D, b"\x01")
        self.emu.mem_write(PLAYER + 0x40C, where.transform(0, 0, (1, 2, 3)))
        self.emu.mem_write(PLAYER + 0x44C, EYES)
        self.word(HANDLER, 0xA04048)
        self.word(HANDLER + 0x334, WORLD)
        self.word(HANDLER + 0x358, 0)
        self.word(PLAYER_CAMERA, 0xA0406C)
        self.word(DIRECTOR + 0x84, PLAYER_CAMERA)
        self.word(DIRECTOR + 0x88, WORLD)
        self.emu.mem_write(DIRECTOR + 4, where.transform(0, 0, EYE))
        self.word(FREE, 0xA047F0)
        self.word(FREE_INPUT, 0xA04808)
        self.word(FREE + 0x84, WORLD)
        self.word(FREE + 0xE0, DIRECTOR)
        for offset, start in ((0xEC, FREE + 0x200), (0xF8, FREE + 0x300)):
            self.emu.mem_write(FREE + offset, struct.pack("<III", start, start, start + 0x100))
        # A real handler list with the world ahead of the player. The
        # director removes/adds the two cameras by their actual priority.
        self.word(INPUT, 0xA252D4)
        self.word(GAME + 0x5358, INPUT)
        self.word(WORLD_INPUT, 0x9FC588)
        self.emu.mem_write(INPUT + 0xC, struct.pack("<3I", HANDLERS, HANDLERS + 8, HANDLERS + 0x80))
        self.emu.mem_write(HANDLERS, struct.pack("<2I", WORLD_INPUT, HANDLER))
        self.emu.mem_write(GET_INPUT, b"\xb8" + struct.pack("<I", INPUT) + b"\xc3")
        self.word(INPUT + 0x24, KEYBOARD)
        self.word(KEYBOARD, 0xA25478)
        self.word(KEYBOARD + 0x918, INPUT)
        self.word(MOUSE + 0x2C, INPUT)
        # Platform cursor position and its handoff to the UI.
        self.word(WORLD + 0x4D68, WINDOW)
        self.word(WINDOW, WINDOW + 0x40)
        self.word(WINDOW + 0x40, WINDOW + 0x140)
        self.word(WORLD, WINDOW + 0x80)
        self.word(WINDOW + 0xB0, WINDOW + 0x150)
        self.emu.mem_write(WINDOW + 0x140, b"\xc2\x08\x00")
        self.emu.mem_write(WINDOW + 0x150, b"\xc2\x0c\x00")
        # A toggle binding for Ctrl. W/A/S/D unbound (the real binder
        # leaves its toggle out parameter untouched for those keys).
        self.word(BINDER, BINDER + 0x500)
        self.word(BINDER + 4, BINDER + 0x520)
        self.word(BINDER + 0x508, 1)
        self.word(BINDER + 0x50C, 1)
        self.word(BINDER + 0x524, CTRL)
        self.transfers.clear()

    def flight(self):
        return (self.read(DIRECTOR + 0x84) == FREE and self.read(HANDLER + 0x358) == 1
                and self.read(HANDLERS + 4) == FREE_INPUT)

    def player_view(self):
        return (self.read(DIRECTOR + 0x84) == PLAYER_CAMERA and self.read(HANDLER + 0x358) == 0
                and self.read(HANDLERS + 4) == HANDLER)

    def advance(self, ms=20):
        """One frame up to the world simulation, then update the view."""
        self.writes, self.submitted = [], []
        self.word(GAME + 0x584C, (self.read(GAME + 0x584C) + ms) & 0xFFFFFFFF)
        self.emu.mem_write(SP, bytes(16))
        self.run(0x1F77E0, (0x1F794A,), SP, {**hide.GAME, UC_X86_REG_ECX: WORLD})
        assert self.stopped == 0x1F794A
        self.mode_changed = self.read(HANDLER + 0x35C, 1)
        if self.flight() or self.player_view():
            # Full view update including the call camera_director::apply,
            # up to its query of the renderer.
            self.word(SP, hide.SENTINEL)
            self.word(SP + 4, PLAYER)
            self.run(where.UPDATE_CAMERA, (0x243470,), SP, hide.GAME)
            assert self.stopped == 0x243470
            want = self.read(FREE + 0x44, 64) if self.flight() else EYES
            assert self.read(DIRECTOR + 4, 64) == want
        return [w["argument"].decode() for w in self.writes]

    def move(self, keys=(), buttons=(), mouse=None):
        assert self.flight()
        self.emu.mem_write(KEYBOARD + 4, bytes(0x404))
        for key in keys:
            self.word(KEYBOARD + 4 + 4 * key, 0x80)
        self.call(0x3B9AF0, (INPUT + 0xC,), {UC_X86_REG_ECX: KEYBOARD}, 4)
        mask = int(LEFT in buttons) + 2 * int(RIGHT in buttons)
        self.emu.mem_write(MOUSE + 4, struct.pack("<iiiB", *(mouse or (0, 0)), 0, mask))
        self.word(MOUSE + 0x20, mask)
        self.call(0x3B9D90, (INPUT + 0xC,), {UC_X86_REG_ECX: MOUSE}, 4)
        self.advance()
        assert not self.submitted and self.flight()
        return struct.unpack("<16f", self.read(DIRECTOR + 4, 64))

    def key_taken(self, key, kind):
        self.emu.mem_write(SP, struct.pack("<4I", hide.SENTINEL, INPUT, key, kind))
        regs, end = self.run(0x25CD00, (0x25CD09, hide.SENTINEL), SP,
                             {**hide.GAME, UC_X86_REG_ECX: WORLD + 0x1F8})
        if self.stopped == 0x25CD09:
            return False
        assert self.stopped == hide.SENTINEL and end == SP + 16 and regs[UC_X86_REG_EAX] & 0xFF == 1
        return True

    def leave(self, start, past, register, value):
        """Run the entire chain at the entry of a match teardown."""
        self.emu.mem_write(SP, struct.pack("<II", hide.SENTINEL, 0))
        self.run(start, (past,), SP, {**hide.GAME, register: value})
        assert self.stopped == past

    def run(self, start, stops, sp, regs):
        try:
            return super().run(start, stops, sp, regs)
        except Exception:
            print(f"From {start:#x}, stopped at {self.emu.reg_read(UC_X86_REG_EIP):#x}")
            raise


def near(got, want):
    assert all(math.isclose(a, b, abs_tol=0.00005) for a, b in zip(got, want, strict=True)), (got, want)


def check(new):
    new.setup()
    for block in (b"", b"SRPX\x02\x01\x01", b"SRPX\x08\x01\x00", PIN[:-1], PIN + b"\x01", PIN + PIN[4:], None):
        new.options_read(block)
        assert "PIN" in new.said("demo_record 1")[0]
        new.advance()
        assert new.player_view() and not new.transfers
    print("Public, malformed, missing and replay permissions denied")

    new.options_read(b"SRPX\x27\x03xyz\x08\x01\x01\x04\x02\x2c\x01")
    assert not new.key_taken(1, 1)
    assert "Use demorecord" in new.said("demorecord nonsense")[0]
    for field, value in ((HANDLER + 0x358, 3), (HANDLER + 0x358, 4), (CORE + 0x18FE4, 2),
                         (CLIENT, where.REPLAY_CLIENT_VTABLE), (WORLD + 0x4D50, 0)):
        saved = new.read(field)
        new.word(field, value)
        new.said("demorecord")
        assert "spawn" in new.advance()[0] and not new.transfers
        new.word(field, saved)
        new.advance()
        assert new.player_view() and not new.transfers
    print("Warmup, spectator, countdown, replay client and missing camera never arm a later frame")
    new.emu.mem_write(DIRECTOR + 4, where.transform(0, 0, EYE))
    new.word(HANDLER + 0x338, 0x38003800)
    new.word(HANDLER + 0x33C, 0x41)
    new.word(HANDLER + 0x344, 0x41)
    new.word(HANDLER + 0x348, 0x3F800000)
    assert not new.said("demorecord") and not new.transfers
    assert "Esc" in new.advance()[0] and new.flight()
    assert new.transfers == [(REMOVE, HANDLER), (ADD, FREE_INPUT)]
    assert new.mode_changed == b"\x01"
    assert new.read(HANDLER + 0x338, 20) == bytes(20) and new.submitted == [(0, 0)]
    assert new.read(DIRECTOR + 4, 64) == where.transform(0, 0, EYE)
    assert "Esc" in new.said("demo_record 1")[0] and len(new.transfers) == 2
    print("First-person handoff after dispatch, input release visible to the native change test")

    near(new.move([W])[12:15], (5, 50.12, 100))
    near(new.move([S])[12:15], EYE)
    near(new.move([A])[12:15], (4.88, 50, 100))
    near(new.move([D])[12:15], EYE)
    near(new.move(buttons=[LEFT])[12:15], (5, 50, 100.12))
    near(new.move(buttons=[RIGHT])[12:15], EYE)
    near(new.move([CTRL, W])[12:15], (5, 52.4, 100))
    near(new.move([SHIFT, A])[12:15], (4.988, 52.4, 100))
    turned = new.move(mouse=(20, 30))
    near(turned[8:11], (0.12608, -0.25882, 0.95766))
    near(new.move(), turned)
    moved = new.move(buttons=[LEFT])
    near(moved[12:15], [turned[i + 12] + 0.12 * turned[i + 8] for i in range(3)])
    assert "pos 1.000 2.000 3.000 eye 5.003 52.369 100.115" in new.said("where")[0]
    fine = new.move([ALT], mouse=(-200, -300))
    near(fine[8:11], (0, 0, 1))
    assert new.read(PLAYER + 0x40C, 64) == where.transform(0, 0, (1, 2, 3))
    print("Native six-way flight, both speeds, mouse look, stationary on release, body stays put")

    assert not new.key_taken(W, 1) and not new.key_taken(1, 2)
    assert new.key_taken(1, 1) and new.flight()
    assert "Off" in new.advance()[0] and new.player_view()
    assert new.transfers[2:] == [(REMOVE, FREE_INPUT), (ADD, HANDLER)]
    assert not new.key_taken(1, 1)
    assert "eye 1.200 3.800 4.000" in new.said("where")[0]
    print("Escape exits after dispatch, normal keys and the next Escape pass through")

    for stop in ("demorecord", "demorecord off", "demo_record 0"):
        new.said("demo_record 1")
        new.advance()
        assert new.flight() and new.read(DIRECTOR + 4, 64) == EYES  # preserve pitch from the first frame
        new.said(stop)
        assert new.flight()
        new.advance()
        assert new.player_view()

    # Native switches, such as a new round taking the camera, win over
    # an outstanding return. The warmup view stays in charge.
    new.said("demorecord")
    new.advance()
    new.said("demorecord off")
    new.call(0x1F8190, (), {UC_X86_REG_EDX: WORLD})
    new.advance()
    assert new.read(HANDLER + 0x358) == 3 and not new.key_taken(1, 1)
    new.call(0x1F8200, (1,), {UC_X86_REG_EAX: WORLD}, 4)
    print("Both commands toggle or set flight, preserve pitch and respect the warmup camera")

    for block in (PIN, None, b""):
        new.options_read(PIN)
        new.said("demorecord")
        new.advance()
        assert new.flight()
        new.options_read(block)
        new.advance()
        assert new.player_view()
        if block != PIN:
            assert "PIN" in new.said("demorecord")[0]
    for leave in ((0x1F96F0, 0x1F96F9, UC_X86_REG_EAX, WORLD),   # finish
                  (0x1F9520, 0x1F9525, UC_X86_REG_ECX, WORLD),   # deactivate
                  (0x27A790, 0x27A796, UC_X86_REG_ECX, CLIENT)):  # close_current_match
        new.options_read(PIN)
        new.said("demorecord")
        new.advance()
        assert new.flight()
        new.leave(*leave)
        assert new.player_view() and "PIN" in new.said("demorecord")[0]
    print("Fresh options, replay, finish, deactivation and disconnect release the camera and clear requests")


def check_track(old, new):
    """Compare the camera track with switch_to_free_fly_camera, except for clearing the player's presenter."""
    for r in (old, new):
        r.setup()
        r.project_track()
    old.word(GAME + 0x584C, 100_020)
    old.call(0x1F8270, (WORLD,), pops=4)
    assert old.track_calls == [("stop", 0), ("presenter", 0), ("emit", TRACK, 0.0, 1.0),
                               ("play", FREE + 0x98, EFFECT, 100_020, 1, 0, WORLD + 0x4D34)]
    new.options_read(PIN)
    new.said("demorecord on")
    new.advance()
    assert new.flight() and new.track_calls == old.track_calls[:1] + old.track_calls[2:]
    assert new.read(EFFECT + 0x1C) == 1
    new.move([W])
    new.said("demorecord off")
    new.advance()
    assert new.player_view() and new.track_calls[3:] == [("stop", 1)]
    new.word(WORLD + 0x1D8C, 0)
    new.said("demorecord on")
    new.advance()
    assert new.flight() and new.track_calls[4:] == [("stop", 0)]
    new.said("demorecord off")
    new.advance()
    assert new.player_view()
    print("The native project's track plays once with its own clock, stops on return and leaves the player attached")


def check_path(new):
    """A take and playback with native input, console and director. The local body stays put."""
    new.setup()
    new.register_play()
    new.options_read(b"")
    assert not new.said("demo_play") and new.player_view()
    new.options_read(PIN)
    new.startup_play()
    assert "Record a path" in new.said("demo_play")[0]
    assert "no arguments" in new.said("demo_play scene")[0]
    assert "demoplay" not in new.commands()
    new.emu.mem_write(DIRECTOR + 4, where.transform(0, 0, EYE))
    before = len(new.allocations)
    new.said("demorecord")
    new.advance()
    start = new.read(DIRECTOR + 4, 64)
    first = new.move([W])
    last = new.move(buttons=[LEFT], mouse=(20, 30))
    assert new.key_taken(1, 1)
    new.advance()
    assert new.player_view() and len(new.allocations) == before + 1
    assert not new.said("demo_play") and new.player_view()
    assert "Playing camera path" in new.advance()[0] and new.flight()
    near(struct.unpack("<16f", new.read(DIRECTOR + 4, 64)), struct.unpack("<16f", start))
    new.advance(10)
    near(struct.unpack("<16f", new.read(DIRECTOR + 4, 64))[12:15], (5, 50.06, 100))
    new.advance(10)
    near(struct.unpack("<16f", new.read(DIRECTOR + 4, 64)), first)
    # Live input during playback must not affect the pose or the player's actions.
    near(new.move([A], mouse=(-45, 98)), last)
    new.advance()
    assert new.player_view() and not new.submitted
    assert new.read(PLAYER + 0x40C, 64) == where.transform(0, 0, (1, 2, 3))
    # Start it again, interrupt, then replace the recording and play it
    # straight from free flight without a second camera transfer.
    new.said("demo_play")
    new.advance()
    assert new.flight() and new.key_taken(1, 1)
    new.advance()
    assert new.player_view()
    new.said("demo_record 1")
    new.advance()
    second = new.move([D])
    transfers = new.transfers.copy()
    new.said("demo_play")
    new.advance()
    assert new.flight() and new.transfers == transfers
    near(new.move(), second)
    new.advance()
    assert new.player_view() and len(new.allocations) == before + 1
    new.said("demo_play")
    new.advance()
    released = len(new.freed)
    new.options_read(PIN)
    assert new.player_view() and len(new.freed) == released + 1
    assert "Record a path" in new.said("demo_play")[0]
    print("demo_play preserves startup, plays the path at the recorded speed, stops, rewinds and forgets on exit")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    old, new = Run(original), Run(bytes(built))
    old.start()
    new.start()
    for name in ("demorecord", "demo_record"):
        assert name not in old.commands() and name in new.commands()
        assert "PIN" in new.said(name)[0]
    head = new.read(language.LIST_HEAD)
    new.start()
    assert new.read(language.LIST_HEAD) == head
    print("demorecord and demo_record through console_commands::execute, registered once and denied before any match")
    check(new)
    check_track(old, new)
    check_path(new)


if __name__ == "__main__":
    main()
