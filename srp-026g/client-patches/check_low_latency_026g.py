#!/usr/bin/env python3
"""Patch 349 (low_latency): "Reduce input lag" with either renderer, the logic
ticking no frame ahead of the render (rust/patches/src/low_latency.rs,
docs/notes/low-latency.md), in the default build on a made-up engine world,
beside the original exe.

    python check_low_latency_026g.py <original survarium.exe>

Requires Python `unicorn`. check_hud_options_026g.py's harness (the console
variables registered by on_configs_loaded's start, 0x1EA210, patch 83's
`srp_dxvk_low_latency` among them, set as a user.cfg line sets it: its
cc_bool's byte), kernel32's CreateEventA, SetEvent, WaitForSingleObject,
Sleep and QueryPerformanceCounter (a clock the check sets) stubbed. The
game's own code runs:

1. engine_world::logic after its tick (0x1A3F3 to the wait 0x1A41F or on
   0x1A5AC; the engine world in EBP: its render world +2B8h, that one's
   renderer +164h, its engine world +0, the frames ended +28h; the logic's
   frame id +2ECh): the original and the setting off go on while the logic is
   at most one frame past the render's frames ended, on it goes on only while
   it is past none, the ids wrapping at 2^32 as the game's do; the engine
   world being destroyed (+2F8h) goes on;
2. its wait's test again (0x1A582 to the end 0x1A5F3 or the wait 0x1A41F):
   the same;
3. the wait's poll (from its try of an apc call, 0x1A4FF, to its test again
   0x1A582): the original and off Sleep(1); on, the first poll makes an
   auto-reset event (CreateEventA(0, 0, 0, 0)) and every poll waits on it at
   most 1 ms instead of the Sleep; an apc call queued goes to the call
   (0x1A509) as in the original, no wait; Windows refusing the event: said
   once, then the Sleep, not asked again; the stack and EBP as the original's;
4. the render's end of a frame (render::world::end_frame_logic from 0x1F1A5
   to its ret 0x1F1D4, EDI the render world): its frames ended up by one, then
   SetEvent on that event once it is made (never before, nor in the
   original); a frame that does not end (the editor's not ended, +178h) sets
   nothing;
5. the log: "on" at the first tick with the setting on, "off" when it goes
   off again, nothing in a game that never had it on; with
   SKHID_LOW_LATENCY_STATS=1, every 1000 ticks a line of how far the logic
   was ahead of the render after its tick;
6. the tick started just in time (the setting off, SKHID_LOGIC_JUST_IN_TIME=on):
   the two tests and the render's end of a frame in turn as engine_world::logic
   and end_frame_logic meet them, with ticks of 1 ms, render frames of 10 ms
   and the wait's turns of 1 ms on the clock. The variable unset (the
   default): every test the original exe's, run at the same test, and
   nothing said. On: said once; no test lets the logic go where the
   original's would wait; once measured, ticks are held where the original's
   would go, each in before the render ends the frame before it. On with the
   setting on: every test the lead none's.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base
import check_hide_ui_026g as hide
import check_hud_options_026g as hud

TICK_END, WAIT, GO_ON = 0x1A3F3, 0x1A41F, 0x1A5AC      # engine_world::logic after the tick
AGAIN, WAIT_DONE = 0x1A582, 0x1A5F3                    # its wait's test again
POLL, TEST_AGAIN, APC_CALL = 0x1A4FF, 0x1A582, 0x1A509   # the wait's try of an apc call; its poll
FRAME, FRAME_END = 0x1F1A5, 0x1F1D4                    # end_frame_logic's end of a frame, its ret
IMPORTS = {"CreateEventA": (0x8700EC, 4), "SetEvent": (0x8700E8, 1), "WaitForSingleObject": (0x8700A8, 2),
           "Sleep": (0x87011C, 1)}
ENGINE = 0x33000000           # the engine world
RENDER_WORLD = ENGINE + 0x1000
RENDERER = ENGINE + 0x2000    # engine::renderer: its +0 the render engine world
RENDER_ENGINE = ENGINE + 0x3000
CALLS = ENGINE + 0x4000       # the logic thread's apc calls: +28h a call queued
CLOCK = ENGINE + 0x5000       # QueryPerformanceCounter's value (10 MHz, the harness's QueryPerformanceFrequency)
STUBS = ENGINE + 0x8000
MS = 10_000                   # the clock's ticks a millisecond
EVENT = 0x4E4E
WRAP = 1 << 32


class Game(hud.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(ENGINE, 0x10000, UC_PROT_ALL)
        self.kernel_calls, self.event = [], EVENT
        for i, (name, (slot, pops)) in enumerate(IMPORTS.items()):
            at = STUBS + 0x10 * i
            self.emu.mem_write(at, b"\xC2" + struct.pack("<H", 4 * pops))
            self.word(slot, at)
            self.emu.hook_add(UC_HOOK_CODE, self.pace_import, begin=at, end=at, user_data=name)
        self.word(ENGINE + 0x2B8, RENDER_WORLD)
        self.word(RENDER_WORLD + 0x164, RENDERER)
        self.word(RENDERER, RENDER_ENGINE)
        self.word(RENDER_WORLD + 0x160, RENDER_ENGINE)
        # QueryPerformanceCounter: the 8 bytes at CLOCK
        clock = STUBS + 0x100
        self.emu.mem_write(clock, b"\x8B\x44\x24\x04" + b"\x8B\x0D" + struct.pack("<I", CLOCK) + b"\x89\x08"
                           + b"\x8B\x0D" + struct.pack("<I", CLOCK + 4) + b"\x89\x48\x04"
                           + b"\xB8\x01\x00\x00\x00\xC2\x04\x00")
        self.word(0x870158, clock)

    def clock(self, ticks):
        self.emu.mem_write(CLOCK, struct.pack("<Q", ticks))

    def pace_import(self, emu, address, size, name):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = tuple(self.read(sp + 4 + 4 * i) for i in range(IMPORTS[name][1]))
        if name == "SetEvent":     # what the render's count is when it is set
            args += (self.read(RENDER_ENGINE + 0x28),)
        self.kernel_calls.append((name,) + args)
        emu.reg_write(UC_X86_REG_EAX, self.event if name == "CreateEventA" else 0)

    def setting(self, value_at, on):
        self.emu.mem_write(value_at, bytes([on]))

    def lead(self, start, ticked, rendered, destroying=0):
        """The test from `start`: 'wait' or 'on' (go on), and whether the registers and stack the code
        after reads are as given."""
        self.word(ENGINE + 0x2EC, ticked % WRAP)
        self.word(RENDER_ENGINE + 0x28, rendered % WRAP)
        self.word(ENGINE + 0x2F8, destroying)
        given = {**hide.GAME, UC_X86_REG_EBP: ENGINE}
        sp = hide.STACK + 0x8000
        stops = (WAIT, GO_ON) if start == TICK_END else (WAIT, WAIT_DONE)
        regs, esp = self.run(start, stops, sp, given)
        kept = esp == sp and all(regs[r] == given[r] for r in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
                                                                UC_X86_REG_EBP))
        return {WAIT: "wait", GO_ON: "on", WAIT_DONE: "on"}.get(self.stopped), kept

    def poll(self, queued=0):
        """The wait from its try of an apc call to its test again (or to the call, one queued): the
        kernel32 calls, and whether it got there with the stack and EBP as given."""
        self.kernel_calls = []
        self.word(CALLS + 0x28, queued)
        given = {**hide.GAME, UC_X86_REG_EDI: CALLS, UC_X86_REG_EBP: ENGINE}
        sp = hide.STACK + 0x8000
        regs, esp = self.run(POLL, (TEST_AGAIN, APC_CALL), sp, given)
        kept = self.stopped == (APC_CALL if queued else TEST_AGAIN) and esp == sp \
            and regs[UC_X86_REG_EBP] == ENGINE and regs[UC_X86_REG_ESI] == given[UC_X86_REG_ESI]
        return list(self.kernel_calls), kept

    def frame(self, rendered, ended=True):
        """end_frame_logic's end of a frame: the frames ended after it, the kernel32 calls."""
        self.kernel_calls = []
        self.word(RENDER_ENGINE + 0x28, rendered)
        self.emu.mem_write(RENDER_WORLD + 0x170, struct.pack("<I", 1))
        self.emu.mem_write(RENDER_WORLD + 0x178, bytes([1 if ended else 0, 0]))
        sp = hide.STACK + 0x8000
        self.word(sp, 0x0F0F0F0F)     # the ret's return, past the pop edi
        self.word(sp - 4, 0x0E0E0E0E)
        given = {**hide.GAME, UC_X86_REG_EDI: RENDER_WORLD, UC_X86_REG_ECX: 1, UC_X86_REG_EDX: 0}
        self.run(FRAME, (FRAME_END,), sp - 4, given)
        assert self.stopped == FRAME_END
        return self.read(RENDER_ENGINE + 0x28), list(self.kernel_calls)


def low_latency_value(run):
    """configs.start: `srp_dxvk_low_latency`'s cc_bool's value (its byte), None when not registered."""
    before = run.read(hud.language.LIST_HEAD)
    _, _, head = run.start()
    for node in hud.registered(run, head, before):
        if run.text(run.read(node + 0x10)) == b"srp_dxvk_low_latency":
            return hud.console_bool(run, node)[3]
    return None


# (ticked, rendered): the logic's frames ticked and the render's ended
LEADS = [(5, 3), (5, 4), (5, 5), (6, 7), (0, WRAP - 1), (1, WRAP - 1), (0, 0), (1, 0), (2, 0)]


def stock_lead(ticked, rendered):
    return "on" if ticked % WRAP <= (rendered + 1) % WRAP else "wait"


def none_lead(ticked, rendered):
    return "on" if ticked % WRAP <= rendered % WRAP else "wait"


def paced(game, value_at, on, frames=60, original=None):
    """engine_world::logic's tests and end_frame_logic in turn, as the two threads meet them: tick f
    takes 1 ms from the test that let it go, the render ends frame f 10 ms after it ended f-1 and
    tick f is in, the wait's turns take 1 ms. Each test: (frame, the stock's verdict, ours, the
    `original` exe's at the same test if given); and the ticks' ends against the render's end of the
    frame before them."""
    game.setting(value_at, on)
    lead = none_lead if on else stock_lead
    tests, in_time, pending, ends = [], [], [], {0: 0}
    rendered = now = 0
    for f in range(1, frames):
        now += MS
        ends[f] = max(ends[f - 1], now) + 10 * MS
        pending.append((ends[f], f))
        if f >= 2:
            in_time.append((f, now <= ends[f - 1]))
        site = TICK_END
        while True:
            for end, n in sorted(p for p in pending if p[0] <= now):
                game.clock(end)
                assert game.frame(n - 1)[0] == n
                rendered = n
                pending.remove((end, n))
            game.clock(now)
            got, kept = game.lead(site, f, rendered)
            assert kept
            theirs = original.lead(site, f, rendered)[0] if original else None
            tests.append((f, lead(f, rendered), got, theirs))
            if got == "on":
                break
            site, now = AGAIN, now + MS
    return tests, in_time


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built = bytes(base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())[0])
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    stock, ours = Game(original), Game(built)
    value = low_latency_value(ours)
    report(value is not None and ours.read(value, 1) == b"\0", "srp_dxvk_low_latency registered (configs.start), off")

    print("1, 2. the logic's lead: after the tick, and its wait's test again")
    for start, what in ((TICK_END, "after the tick"), (AGAIN, "the wait's test again")):
        for on in (0, 1):
            ours.setting(value, on)
            for ticked, rendered in LEADS:
                want = none_lead(ticked, rendered) if on else stock_lead(ticked, rendered)
                got, kept = ours.lead(start, ticked, rendered)
                orig, orig_kept = stock.lead(start, ticked, rendered)
                report(kept and orig_kept and got == want and orig == stock_lead(ticked, rendered),
                       f"{what}, {'on' if on else 'off'}: ticked {ticked % WRAP:#x}, rendered {rendered % WRAP:#x}: "
                       f"{got} (want {want}, the original {orig})")
        ours.setting(value, 1)
        got, kept = ours.lead(start, 9, 0, destroying=1)
        report(kept and got == "on", f"{what}, on, the world destroyed: {got} (the loop ends, as the original's)")
    ours.setting(value, 0)
    ours.lead(TICK_END, 1, 1)
    logged = ours.logged.decode(errors="replace")
    report(logged.count("low latency: on:") == 1 and logged.count("low latency: off:") == 1,
           "the log: on once at the first tick with it on, off once when it went off")

    print("3. the wait's poll")
    calls, kept = stock.poll()
    report(kept and calls == [("Sleep", 1)], f"the original: {calls}")
    calls, kept = ours.poll()
    report(kept and calls == [("Sleep", 1)], f"off: {calls}")
    frames, calls = ours.frame(41)
    report(frames == 42 and calls == [], f"the render's end of a frame before any event: {frames}, {calls}")
    ours.setting(value, 1)
    calls, kept = ours.poll()
    report(kept and calls == [("CreateEventA", 0, 0, 0, 0), ("WaitForSingleObject", EVENT, 1)],
           f"on, the first poll: {calls}")
    calls, kept = ours.poll()
    report(kept and calls == [("WaitForSingleObject", EVENT, 1)], f"on, the next: {calls}")
    calls, kept = ours.poll(queued=1)
    report(kept and calls == [], f"on, an apc call queued: the call, no wait ({calls})")
    ours.setting(value, 0)
    calls, kept = ours.poll()
    report(kept and calls == [("Sleep", 1)], f"off again: {calls}")

    print("4. the render's end of a frame")
    frames, calls = ours.frame(42)
    report(frames == 43 and calls == [("SetEvent", EVENT, 43)], f"the event made: {frames}, {calls} (set after the count)")
    frames, calls = ours.frame(WRAP - 1)
    report(frames == 0 and calls == [("SetEvent", EVENT, 0)], f"the count wrapping: {frames}, {calls}")
    frames, calls = ours.frame(50, ended=False)
    report(frames == 50 and calls == [], f"no end of a frame (the editor's frame not ended): {frames}, {calls}")
    frames, calls = stock.frame(42)
    report(frames == 43 and calls == [], f"the original: {frames}, {calls}")

    refused = Game(built)
    refused.event = 0
    at = low_latency_value(refused)
    refused.setting(at, 1)
    first, kept1 = refused.poll()
    then, kept2 = refused.poll()
    frames, sets = refused.frame(7)
    report(kept1 and kept2 and first == [("CreateEventA", 0, 0, 0, 0), ("Sleep", 1)] and then == [("Sleep", 1)]
           and sets == [] and refused.logged.count(b"no event for the render") == 1,
           f"Windows refusing the event: {first}, then {then}, said once, nothing set")

    print("5. the stats (SKHID_LOW_LATENCY_STATS=1)")
    counted = Game(built)
    counted.env = {"SKHID_LOW_LATENCY_STATS": "1"}
    at = low_latency_value(counted)
    counted.setting(at, 1)
    for i in range(1000):
        counted.lead(TICK_END, 10 + [0, 1, 1, 2][i % 4], 10)
    logged = counted.logged.decode(errors="replace")
    line = [l.split("srp: ", 1)[-1] for l in logged.splitlines() if "ticks (lead" in l]
    report(line == ["low latency: 1000 ticks (lead none): the logic ahead of the render after its tick by "
                    "0 frames 250, 1 500, 2 250, more 0; 0 frames of 0 us, the tick in 0 us after the frame "
                    "before ended; input to its frame's end 0 us (worst 0); held 0, late 0"], f"the line: {line}")
    quiet = Game(built)
    at = low_latency_value(quiet)
    for i in range(1000):
        quiet.lead(TICK_END, 11, 10)
    report(quiet.logged.count(b"low latency") == 0, "without it, and never on: no line of the patch's")

    print("6. the tick started just in time (ticks of 1 ms, render frames of 10 ms, turns of 1 ms)")
    default = Game(built)
    tests, _ = paced(default, low_latency_value(default), 0, original=stock)
    differ = [t for t in tests if not t[1] == t[2] == t[3]]
    report(not differ and default.logged.count(b"low latency") == 0,
           f"SKHID_LOGIC_JUST_IN_TIME unset (the default): every test the original exe's ({len(tests)} tests, "
           f"differing {differ[:3]}), nothing said")
    timed = Game(built)
    timed.env = {"SKHID_LOGIC_JUST_IN_TIME": "on"}
    tests, in_time = paced(timed, low_latency_value(timed), 0)
    earlier = [t for t in tests if t[1] == "wait" and t[2] == "on"]
    held = [t for t in tests if t[1] == "on" and t[2] == "wait"]
    held_frames = sorted({t[0] for t in held})
    late = [f for f, ok in in_time if f > 25 and not ok]
    report(timed.logged.count(b"SKHID_LOGIC_JUST_IN_TIME=on") == 1, "on: said once")
    report(not earlier, f"on: no test lets the logic go where the original's waits ({earlier[:3]})")
    report(len(held_frames) > 30 and held_frames[0] > 16 and not late,
           f"on: ticks held in {len(held_frames)} frames from frame {held_frames[:1]}, "
           f"each in before the render ended the frame before it (late: {late[:5]})")
    lagless = Game(built)
    lagless.env = {"SKHID_LOGIC_JUST_IN_TIME": "on"}
    tests, _ = paced(lagless, low_latency_value(lagless), 1)
    differ = [t for t in tests if t[1] != t[2]]
    report(not differ, f"on, the setting on: every test the lead none's ({len(tests)} tests, differing {differ[:3]})")

    if failed:
        sys.exit(f"FAIL: {failed}")
    print("PASS: patch 349, the logic's lead over the render, the wait's event and the render's end of a frame")


if __name__ == "__main__":
    main()
