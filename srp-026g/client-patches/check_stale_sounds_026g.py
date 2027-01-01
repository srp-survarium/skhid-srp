#!/usr/bin/env python3
"""Run patch 494 (rust/patches/src/stale_sounds.rs over vostok/stale_sound.rs: a sound already over
when the game plays it after a stall is not started, one partly over starts where it would be) in
the default build and the original, on made-up game objects.

    python check_stale_sounds_026g.py <original survarium.exe> [--patched <exe>]

Requires Python `unicorn`. The exe's sections are loaded as they are, the arena with them. Stubs:
GetCurrentThreadId (its answer set by the case), GetEnvironmentVariableA, the log's kernel32, the
global allocator's allocate (0x1F1D35C's vtable +10h: the finished order's room) and a composite
item's sound (its vtable +1Ch: the single sound it holds). Everything else is the game's own code.
Checked:

- the game's side: its sites one at a time (game.frame_clock 0x1ECB56, sound_scene.order_made
  0x5CEF5, game.frame_end 0x1ECC47), each returning with the registers its span leaves, and the
  world's steps by the game's whole tick_events (0x2D21E0, Rust in the build: patch 522, which
  tells patch 494 of each step and of the move's end), in both exes: a world with one thing in its
  tick lists goes on to a time from a millisecond before, and the thing plays sounds through the
  order site while it is called. In a frame after a stall (game+586Bh 1, its clock [esp+10h]) a
  one-shot sound's order (the proxy's mode +2Ch 0) played in a step gets the clock less the step's
  end in its data +24h ([esp+68h]); a looped one, one before the first step, one of the present
  step, one past the clock, one played once the move's steps are done, one played on another
  thread, and every one after the frame's end or in a frame on time keep the game's 0; the
  original writes nothing. The world's first step ends at 7 ms here, so that none ends in a move:
  the state a step's end keeps is check_world_026g.py's;
- the sound thread: emit_sound_propagators_impl (0x5CFF0) run whole, the original's and the
  build's, on a proxy whose emitter is a composite of three items (delay 0 length 500, delay 0
  length 9500, delay 3000 length 200; the game's composite_sound::emit_sound_propagators 0x63D60,
  single_sound::emit_sound_propagators 0x64280, create_sound_propagator 0x5D2A0 over a pool of
  propagators) or a single sound: an order stamped 0, the build's propagators and pool byte for
  byte the original's; stamped 2000, the first layer not made, the others made with elapsed 2000
  (the original: all three, elapsed 0), which the proxy's first tick (0x5B470) keeps whatever its
  ms and the next adds to, as it leaves an order on time's 0, the propagator that ends last the
  one the proxy's callback waits for in both; stamped past every layer, no propagator taken
  from the pool and the proxy's finished order queued to its world user at once (the engine's
  way for a sound with no propagator); a single sound the same;
- SKHID_STALE_SOUND_LOG: on, one line for the frame after a stall, written at the sound thread's
  tick (sound_world.tick 0x59AB1) once a tick has emitted no late order after the frame's end:
  the frame's gap, steps, sounds stamped and their lateness, and its layers; off, nothing.
"""
import argparse
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_EIP, UC_X86_REG_ESP)

import patch_026g as base

FRAME_CLOCK, FRAME_END, ORDER_MADE, SOUND_TICK = 0x1ECB56, 0x1ECC47, 0x5CEF5, 0x59AB1
RUN = 0x2D21E0                          # game_world_core::tick_events: EAX a kept state; the world, an input's event, until when; ret 0Ch
# the world's: when its first step ends, its time, the farthest it has been, and its seven tick lists (16 bytes each)
FIRST_STEP, NOW, FARTHEST, TICK_LISTS = 0x18FBC, 0x18FC0, 0x18FC4, 0x18840
# the original's switches for a developer (tick_events reads its command line for them once): read, and off
SWITCHES_READ, HASHES = 0xA2B394C, 0xA2B3948
PROXY_TICK = 0x5B470                    # sound_instance_proxy_internal::tick: EAX a position, the proxy, the ms; ret 8
IMPL = 0x5CFF0                          # emit_sound_propagators_impl: thiscall, the scene; its data; ret 4
SINGLE_VTABLE, COMPOSITE_VTABLE = 0x9E1FFC, 0x9E1FC0
FINISHED_ORDER_VTABLE = 0x9E04A0
GLOBAL_ALLOCATOR = 0x1F1D35C
THREAD_SLOT = 0x870118
CREATE_FILE_SLOT, WRITE_FILE_SLOT, CLOSE_SLOT = 0x870048, 0x870108, 0x870040
ENVIRONMENT_SLOT = 0x8701B4
HEAP, STUBS, STACK, STATE = 0x30000000, 0x31000000, 0x32000000, 0x33000000
CORE, NODE_AT = HEAP + 0x60000, HEAP + 0x5F000      # the world (19040h bytes), and the thing in its tick lists
GAME = HEAP                             # 0x10000 bytes: +5358h, +5854h, +586Bh
SCENE, POOL, PROXY, USER, TAIL, ORDER, DATA, WORLD = (HEAP + 0x10000 + 0x1000 * i for i in range(8))
NODES = HEAP + 0x20000                  # the propagators' pool: 16 of 50h
SINGLES = HEAP + 0x30000                # single sounds: 400h each, their emitter at +108h
ENCODED = HEAP + 0x38000                # their encoded sounds: 200h each
COMPOSITE, ITEMS, ITEM_SOUNDS = HEAP + 0x40000, HEAP + 0x40100, HEAP + 0x40200
SOUND_VTABLE, GET_EMITTER, ALLOCATOR, ALLOCATOR_VTABLE, ALLOCATE = (STUBS + 0x100 + 0x20 * i for i in range(5))
DONE, CALLED = STUBS + 0xF00, STUBS + 0xE00     # where a call comes back to; what the world calls each step
NODE, CAPACITY = 0x50, 16
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP)

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Game:
    def __init__(self, data, environment=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (HEAP, STUBS, STACK - 0x100000, STATE):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        self.word(THREAD_SLOT, STUBS + 0x80)
        self.thread(1)
        self.logged = b""
        for slot, stub, code in ((CREATE_FILE_SLOT, STUBS + 0x90, b"\xB8\x07\x00\x00\x00\xC2\x1C\x00"),
                                 (WRITE_FILE_SLOT, STUBS + 0xA0, b"\xB8\x01\x00\x00\x00\xC2\x14\x00"),
                                 (CLOSE_SLOT, STUBS + 0xB0, b"\xB8\x01\x00\x00\x00\xC2\x04\x00")):
            self.word(slot, stub)
            emu.mem_write(stub, code)
        emu.hook_add(UC_HOOK_CODE, self.write_file, begin=STUBS + 0xA0, end=STUBS + 0xA0)
        self.environment = environment or {}
        self.word(ENVIRONMENT_SLOT, STUBS + 0xC0)
        emu.mem_write(STUBS + 0xC0, b"\xC2\x0C\x00")
        emu.hook_add(UC_HOOK_CODE, self.getenv, begin=STUBS + 0xC0, end=STUBS + 0xC0)
        # a composite item's sound: its vtable +1Ch answers the single sound's emitter it holds at +4
        self.word(SOUND_VTABLE + 0x1C, GET_EMITTER)
        emu.mem_write(GET_EMITTER, b"\x8B\x41\x04\xC3")                      # mov eax,[ecx+4] / ret
        # the global allocator: allocate (thiscall, five arguments) answers the finished order's room
        self.word(GLOBAL_ALLOCATOR, ALLOCATOR)
        self.word(ALLOCATOR, ALLOCATOR_VTABLE)
        self.word(ALLOCATOR_VTABLE + 0x10, ALLOCATE)
        emu.mem_write(ALLOCATE, b"\xB8" + struct.pack("<I", ORDER) + b"\xC2\x14\x00")
        # a world at no step's end with one thing in its third tick list, which is called with (ms, the step's end, whether
        # a whole step ends): ret 0Ch, after the sounds it plays (`called`, `played`)
        emu.mem_write(SWITCHES_READ, b"\x01")
        emu.mem_write(HASHES, b"\x00")
        self.word(CORE + FIRST_STEP, 7)
        emu.mem_write(NODE_AT, struct.pack("<5IB", 0x0B1EC7, CALLED, 0, 0, 0, 2))
        emu.mem_write(CORE + TICK_LISTS + 0x10 * 2, struct.pack("<3I", 1, NODE_AT, NODE_AT))
        emu.mem_write(CALLED, b"\xC2\x0C\x00")
        self.plays, self.stamps, self.called, self.step = [], [], None, None
        emu.hook_add(UC_HOOK_CODE, self.is_called, begin=CALLED, end=CALLED)
        emu.hook_add(UC_HOOK_CODE, self.played, begin=ORDER_MADE + 5, end=ORDER_MADE + 5)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at, size=4):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0] if size == 4 else bytes(self.emu.mem_read(at, size))

    def thread(self, id):
        """GetCurrentThreadId answers `id` from now on (its stub reads a cell: code once run is not
        written again, Unicorn keeps its translation)."""
        self.emu.mem_write(STUBS + 0x80, b"\xA1" + struct.pack("<I", STUBS + 0x7C) + b"\xC3")
        self.word(STUBS + 0x7C, id)

    def write_file(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.logged += self.read(self.read(sp + 8), self.read(sp + 12))

    def getenv(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        name = bytes(emu.mem_read(self.read(sp + 4), 64)).split(b"\0")[0].decode()
        value = self.environment.get(name, "")
        if value and len(value) < self.read(sp + 12):
            emu.mem_write(self.read(sp + 8), value.encode() + b"\0")
        emu.reg_write(UC_X86_REG_EAX, len(value))

    def site(self, at, stop, regs, frame=b"", changed=lambda sp: {}):
        """Runs a lohook site to `stop`: whether the registers come back as given but those its
        replayed span changes (`changed`, from the site's ESP: {register: value})."""
        sp = STACK - 0x8000
        self.emu.mem_write(sp, frame + bytes(0x100))
        given = dict(zip(REGS, (0x0A0A0A0A, 0x0B0B0B0B, 0x0C0C0C0C, 0x0D0D0D0D, 0x05050505, 0x0E0E0E0E,
                                0x0019FF00)))
        given.update(regs)
        for reg, value in given.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(at, stop, count=5_000_000)
        expect = {**given, UC_X86_REG_ESP: sp, **changed(sp)}
        return {r: self.emu.reg_read(r) for r in expect} == expect

    # ---- the game's side
    def frame(self, clock, stalled):
        self.emu.mem_write(GAME + 0x586B, bytes([stalled]))
        self.word(GAME + 0x5358, 0x5358ABCD)
        kept = self.site(FRAME_CLOCK, FRAME_CLOCK + 6, {UC_X86_REG_EBX: GAME}, struct.pack("<5I", 0, 0, 0, 0, clock),
                         lambda sp: {UC_X86_REG_ECX: 0x5358ABCD})
        assert kept, "game.frame_clock returns with its span's registers"

    def frame_end(self, clock):
        kept = self.site(FRAME_END, FRAME_END + 6, {UC_X86_REG_EBX: GAME, UC_X86_REG_ECX: clock})
        assert kept and self.read(GAME + 0x5854) == clock, "game.frame_end replays its store"

    def move(self, until, plays=((0, 1),)):
        """The world goes on to `until` from a millisecond before, by the game's whole tick_events: one step, in which a
        thing of the world plays a sound for each of `plays` (the proxy's mode, the thread that plays). Their stamps."""
        self.word(CORE + NOW, until - 1)
        self.plays, self.stamps, self.step = list(plays), [], (0x0B1EC7, 1, until)
        self.comes_back(RUN, STATE, (CORE, 0, until), "tick_events")
        assert self.read(CORE + NOW) == until and self.step is None, "the world went its step, and called its thing in it"
        return self.stamps

    def comes_back(self, function, eax, arguments, name):
        """A call of the game's: it comes back with its caller's registers, its arguments taken off."""
        emu, sp = self.emu, STACK - 0x8000
        emu.mem_write(sp - 0x1000, bytes(0x1000))
        emu.mem_write(sp, struct.pack(f"<{1 + len(arguments)}I", DONE, *arguments))
        given = dict(zip(REGS, (eax, 0x0B0B0B0B, 0x0C0C0C0C, 0x0D0D0D0D, 0x05050505, 0x0E0E0E0E, 0x0019FF00)))
        for reg, value in given.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(function, DONE, count=5_000_000)
        kept = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 4 + 4 * len(arguments) and all(emu.reg_read(reg) == given[reg] for reg in kept), \
            f"{name} comes back with its caller's registers, its arguments taken off"
        assert not self.plays and self.called is None, "every sound was played"

    def is_called(self, emu, *_):
        """The world calls its thing: the next of the sounds it plays goes to the order site, as the game's play gets
        there (EBX the proxy, EAX the order's data, the proxy at [esp+64h]), or it comes back."""
        if self.called is None:
            sp = emu.reg_read(UC_X86_REG_ESP)
            if self.step:
                assert (emu.reg_read(UC_X86_REG_ECX), *struct.unpack("<2I", emu.mem_read(sp + 4, 8))) == self.step, \
                    "the thing is called with itself, the step's length and its end"
                self.step = None
            self.called = {reg: emu.reg_read(reg) for reg in (*REGS, UC_X86_REG_ESP)}
        if not self.plays:
            for reg, value in self.called.items():
                emu.reg_write(reg, value)
            self.called = None
            return
        mode, thread = self.plays[0]
        self.word(PROXY + 0x2C, mode)
        self.word(STUBS + 0x7C, thread)
        sp = self.called[UC_X86_REG_ESP] - 0x100
        frame = bytearray(0x70)
        frame[0x64:0x68] = struct.pack("<I", PROXY)
        emu.mem_write(sp, bytes(frame))
        for reg, value in ((UC_X86_REG_EBX, PROXY), (UC_X86_REG_EAX, DATA + 0x100), (UC_X86_REG_ESI, 0x05050505),
                           (UC_X86_REG_EDI, 0x0E0E0E0E), (UC_X86_REG_ESP, sp)):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_EIP, ORDER_MADE)

    def played(self, emu, *_):
        """Past the order site within a step: the stamp it left, and back to the thing that played."""
        if self.called is None:
            return
        sp = self.called[UC_X86_REG_ESP] - 0x100
        kept = {UC_X86_REG_EBX: PROXY, UC_X86_REG_EAX: DATA + 0x100, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
                UC_X86_REG_ESP: sp}
        assert all(emu.reg_read(reg) == value for reg, value in kept.items()), "sound_scene.order_made returns with its span's registers"
        self.stamps.append(self.read(sp + 0x68))
        self.plays.pop(0)
        self.word(STUBS + 0x7C, 1)
        emu.reg_write(UC_X86_REG_ESP, self.called[UC_X86_REG_ESP])
        emu.reg_write(UC_X86_REG_EIP, CALLED)

    def play(self, mode=0):
        """The order site on a proxy of `mode`, in no step of the world: the data's +24h as the site leaves it."""
        self.plays, self.stamps = [(mode, 1)], []
        self.comes_back(CALLED, 0, (0, 0, 0), "what plays")
        return self.stamps[0]

    def sound_tick(self):
        kept = self.site(SOUND_TICK, SOUND_TICK + 6, {UC_X86_REG_EDI: WORLD, UC_X86_REG_EBX: 10},
                         changed=lambda sp: {UC_X86_REG_ESI: 0})
        assert kept, "sound_world.tick returns with its span's registers"

    # ---- the sound thread
    def single(self, i, length):
        """A single sound of `length` ms: its propagator emitter."""
        emitter = SINGLES + 0x400 * i + 0x108
        encoded = ENCODED + 0x200 * i
        self.emu.mem_write(SINGLES + 0x400 * i, bytes(0x400))
        self.word(emitter, SINGLE_VTABLE)
        self.word(emitter + 4, encoded)
        self.word(encoded + 0x110, length)
        return emitter

    def composite(self, layers):
        """A composite of single sounds [(delay, length)]: its propagator emitter."""
        self.emu.mem_write(COMPOSITE, struct.pack("<IHHIII", COMPOSITE_VTABLE, 0xFFFF, 0, ITEMS,
                                                  ITEMS + 0x18 * len(layers), 1))
        for i, (delay, length) in enumerate(layers):
            sound = ITEM_SOUNDS + 0x10 * i
            self.word(sound, SOUND_VTABLE)
            self.word(sound + 4, self.single(i, length))
            self.emu.mem_write(ITEMS + 0x18 * i, struct.pack("<IIIffBBH", sound, delay, delay, 0.0, 2000.0, 1, 0, 0))
        return COMPOSITE

    def emit(self, emitter, lateness):
        """emit_sound_propagators_impl on a fresh proxy of `emitter` and an order stamped `lateness`:
        the proxy's propagators in its list's order ({delay, elapsed, end, length, state, the
        callback's}), the pool's count and the propagators' bytes, and whether its finished order
        was queued."""
        emu = self.emu
        for at, size in ((SCENE, 0x400), (POOL, 0x40), (PROXY, 0x100), (USER, 0x10), (TAIL, 0x10), (ORDER, 0x40),
                         (DATA, 0x40), (NODES, NODE * CAPACITY)):
            emu.mem_write(at, bytes(size))
        self.word(SCENE + 0x1D0, POOL)
        emu.mem_write(SCENE + 0x2FA, b"\x01")      # its listener set: no listener position asked
        self.word(POOL + 0x20, NODES)
        for i in range(CAPACITY):
            self.word(NODES + NODE * i, NODES + NODE * (i + 1) if i + 1 < CAPACITY else 0)
        self.word(POOL + 0x28, CAPACITY)
        self.word(PROXY + 0x64, USER)
        self.word(PROXY + 0x68, SCENE)
        self.word(PROXY + 0x70, emitter)
        self.word(PROXY + 0x7C, 5)
        self.word(USER, TAIL)
        self.word(DATA + 0x18, 5)
        self.word(DATA + 0x20, PROXY)
        self.word(DATA + 0x24, lateness)
        sp = STACK - 0x8000
        emu.mem_write(sp, struct.pack("<II", DONE, DATA))
        emu.reg_write(UC_X86_REG_ECX, SCENE)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(IMPL, DONE, count=5_000_000)
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 8, "ret 4"
        made, at = [], self.read(PROXY + 0x58)
        while at:
            made.append({"delay": self.read(at + 0x1C), "elapsed": self.read(at + 0x24), "end": self.read(at + 0x28),
                         "length": self.read(at + 0x2C), "state": self.read(at + 0x30),
                         "last": self.read(at + 0x34, 1)[0]})
            at = self.read(at)
        queued = self.read(USER) == ORDER and self.read(ORDER) == FINISHED_ORDER_VTABLE
        return made, self.read(POOL + 0x24), self.read(NODES, NODE * CAPACITY), queued

    def proxy_tick(self, ms):
        """The proxy's tick on what `emit` left: its first propagator's elapsed and state."""
        sp = STACK - 0x8000
        self.emu.mem_write(sp, struct.pack("<III", DONE, PROXY, ms))
        self.emu.reg_write(UC_X86_REG_EAX, HEAP + 0x50000)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(PROXY_TICK, DONE, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 12, "ret 8"
        first = self.read(PROXY + 0x58)
        return self.read(first + 0x24), self.read(first + 0x30)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("original")
    parser.add_argument("--patched", help="use this prebuilt client image")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    if args.patched:
        built = open(args.patched, "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    old, new = Game(original), Game(bytes(built))

    print("the game's side: an order's stamp")
    for game in (old, new):
        game.frame(153_363, 0)
        game.frame_end(153_363)
        game.frame(171_002, 1)
    check(new.play() == 0 and old.play() == 0, "a frame after a stall, before its first step: 0")
    # in one step: a one-shot sound, a looped one, a stopped proxy's, and one played on another thread
    plays = ((0, 1), (1, 1), (2, 1), (0, 2))
    was, now = old.move(156_300, plays), new.move(156_300, plays)
    check(now[0] == 14_702, "a one-shot sound of the step ending at 156300 ms, the frame's clock 171002: 14702")
    check(was == [0, 0, 0, 0], "the original: 0, whatever is played")
    check(now[1] == 0, "a looped sound: 0")
    check(now[2] == 0, "a stopped proxy's: 0")
    check(now[3] == 0, "a sound played on another thread than the frame's (an mt_draw task's): 0")
    check(new.move(170_950) == [52], "the step ending at 170950: 52")
    check(new.play() == 0, "once the move's steps are done, behind the clock (a packet's, the interface's): 0")
    check(new.move(171_002) == [0], "the present step's: 0")
    check(new.move(171_050) == [0], "a step past the clock (a replay reads to the next 50 ms): 0")
    new.frame_end(171_002)
    check(new.play() == 0 and new.move(170_990) == [0], "after the frame's end, also in a step behind its clock: 0")
    new.frame(171_018, 0)
    check(new.move(171_000) == [0], "a frame on time, a step behind it: 0")
    new.frame_end(171_018)

    print("the sound thread: a composite's layers")
    layers = [(0, 500), (0, 9500), (3000, 200)]
    a, b = old.emit(old.composite(layers), 0), new.emit(new.composite(layers), 0)
    check(len(a[0]) == 3 and a[1:] == b[1:] and a[0] == b[0],
          "stamped 0: the build's propagators, pool and list the original's (three, elapsed 0, state 3)")
    a, b = old.emit(old.composite(layers), 2000), new.emit(new.composite(layers), 2000)
    check([(p["elapsed"], p["state"]) for p in a[0]] == [(0, 3)] * 3 and a[1] == 3,
          "stamped 2000, the original: all three made, elapsed 0, state 3")
    check([(p["delay"], p["length"], p["end"], p["elapsed"], p["state"]) for p in b[0]]
          == [(0, 9500, 9500, 2000, 3), (3000, 200, 3200, 2000, 3)] and b[1] == 2,
          "the build: the layer over (0 + 500 <= 2000) not made; the others elapsed 2000, their delays and ends "
          "the game's")
    check([p["last"] for p in a[0]] == [0, 1, 0] and [p["last"] for p in b[0]] == [1, 0],
          "the proxy's callback waits for the 9500 ms layer in both")
    check(not a[3] and not b[3], "no finished order queued at once in either")
    a, b = old.emit(old.composite(layers), 20_000), new.emit(new.composite(layers), 20_000)
    check(a[1] == 3 and not a[3], "stamped 20000, the original: three made")
    check(b[0] == [] and b[1] == 0 and b[2] == new.emit(new.composite([]), 0)[2] and b[3],
          "the build: no propagator taken from the pool, the proxy's finished order queued to its world user")

    print("the sound thread: a single sound")
    a, b = old.emit(old.single(0, 500), 100), new.emit(new.single(0, 500), 100)
    check([(p["elapsed"], p["state"]) for p in a[0]] == [(0, 3)] and
          [(p["elapsed"], p["state"], p["end"], p["last"]) for p in b[0]] == [(100, 3, 500, 1)],
          "stamped 100, 500 ms long: made 100 ms into its life (the original from its start)")
    b = new.emit(new.single(0, 500), 500)
    check(b[0] == [] and b[1] == 0 and b[3], "stamped 500: not made, its finished order queued")
    b = new.emit(new.single(0, 500), 0)
    check([(p["elapsed"], p["state"]) for p in b[0]] == [(0, 3)], "stamped 0: as the game makes it")

    print("the proxy's first ticks")
    for lateness, name in ((0, "stamped 0"), (100, "stamped 100")):
        old.emit(old.single(0, 500), 0), new.emit(new.single(0, 500), lateness)
        # a first tick longer than the sound (the sound thread was held too), then one of 10 ms
        a, b = [[game.proxy_tick(ms) for ms in (30_000, 10)] for game in (old, new)]
        check(a == [(0, 0), (10, 0)] and b == [(lateness, 0), (lateness + 10, 0)],
              f"{name}: elapsed {lateness} after a first tick of 30000 ms, {lateness + 10} after the next of 10")

    print("SKHID_STALE_SOUND_LOG")
    check(b"stale sound" not in new.logged, "off: no line")
    on = Game(bytes(built), {"SKHID_STALE_SOUND_LOG": "on"})
    on.frame(153_363, 0)
    on.frame_end(153_363)
    on.frame(171_002, 1)
    first, = on.move(156_300)
    second, = on.move(170_000)
    on.move(171_002, ())
    on.emit(on.composite(layers), first)
    on.emit(on.composite(layers), second)
    on.emit(on.single(0, 300), 0)
    on.sound_tick()
    check(b"stale sounds: a frame" not in on.logged, "the frame not over: no line yet")
    on.frame_end(171_002)
    on.sound_tick()
    check(b"stale sounds: a frame" not in on.logged, "a tick more for the frame's orders still waiting")
    on.sound_tick()
    want = (b"stale sounds: a frame 17639 ms after the one before caught up to 171002 ms in 3 steps: 2 sounds played "
            b"late, 1002 to 14702 ms after their step; the sound thread: 2 late orders, their layers 4 not made "
            b"(over), 1 started into their sample, 1 with a shorter delay; 1 other layers made as usual")
    check(b"stale sound log: on (SKHID_STALE_SOUND_LOG)" in on.logged and want in on.logged,
          "on: the switch said, then the frame's line:\n      " + want.decode())
    on.sound_tick()
    check(on.logged.count(b"stale sounds: a frame") == 1, "once")

    print("all checks passed" if not failed else f"{failed} check(s) FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
