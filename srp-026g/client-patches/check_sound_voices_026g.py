#!/usr/bin/env python3
"""Run patch 96 (the Rust patch `sound_voices`) in the
default build: how the world finds a free voice.

    python check_sound_voices_026g.py <original survarium.exe> [--patched <built exe>]

Requires Python `unicorn`. The exe's sections are loaded as they are. That a
refused sound takes a quieter one's voice is patch 540's since that is Rust:
check_listening_026g.py.

The bound (sound_voices_026g.asm): voice_factory::new_voice (0x5E5C0) runs
on a made-up factory (mono and stereo voices, their owners +0Ch, the
cursors): with a voice free it returns that one, its owner written, the
cursor past it (as the original); with every voice owned it returns 0 after
one pass, the registers and the stack as a return leaves them (the
original never returns: it is stopped after 100000 instructions inside its
walk). create_sound_voice (0x59E70) runs whole, with the game's own
sound_voice constructor and pool code, on a made-up world, scene,
propagator and sound: with a source voice free it makes the voice (the
pool's count up by one, the voice in the scene's active list); with every
source voice owned it answers 0, the pool's count and free list as before,
the sound's reference count as before and its two calls (+24h, +28h) made
once each.
"""
import argparse
import os
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_EBP, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

CREATE = 0x59E70
OBJ, STACK = 0x20000000, 0x21000000
WORLD, SCENE, USER = OBJ + 0x100, OBJ + 0x400, OBJ + 0x800


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(OBJ, 0x10000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def ret(self, value, pop):
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pop)
        emu.reg_write(UC_X86_REG_EAX, value)


FACTORY, SOURCES, SOUND, SOUND_VT, EMIT_VT = OBJ + 0x9000, OBJ + 0xB000, OBJ + 0xC000, OBJ + 0xC800, OBJ + 0xC900
POOL, WRAPPERS, PROP, PROXY_OBJ, ACTIVE = OBJ + 0xD000, OBJ + 0xD100, OBJ + 0xE000, OBJ + 0xE100, OBJ + 0xE400
STUB = OBJ + 0xF000                     # ret 4 (the emitter's +4), ret (the sound's +24h and +28h)
NEW_VOICE, ADD_ACTIVE = 0x5E5C0, 0x58940


class Voices(Run):
    """The factory and the world's sound voice pool, the game's own code."""

    def __init__(self, data):
        super().__init__(data)
        self.emu.hook_add(UC_HOOK_CODE, self.stubs, begin=STUB, end=STUB + 0x20)
        self.emu.hook_add(UC_HOOK_CODE, self.stubs, begin=ADD_ACTIVE, end=ADD_ACTIVE)

    def stubs(self, emu, address, _size, _data):
        if address == ADD_ACTIVE:
            self.added.append(self.read(emu.reg_read(UC_X86_REG_ESP) + 4))
            self.ret(0, 4)
        elif address == STUB:                         # emitter vtable +4: the sound resource's pointer
            self.ret(SOUND_VT - 8, 4)
        else:
            self.sound_calls.append(address - STUB)
            self.ret(0, 0)

    def factory(self, owned_mono, owned_stereo, count=4):
        emu = self.emu
        emu.mem_write(OBJ, bytes(0x10000))
        self.word(FACTORY, count)
        self.word(FACTORY + 4, count)
        for kind, owned in ((0, owned_mono), (1, owned_stereo)):
            for i in range(count):
                v = SOURCES + 0x40 * (kind * count + i)
                self.word(FACTORY + 8 + 0x200 * kind + 4 * i, v)
                self.word(v + 0xC, 0x5555 if i in owned else 0)

    def pick(self, channels, owned, cursor):
        emu = self.emu
        self.factory(owned if channels == 1 else [], owned if channels != 1 else [])
        self.word(FACTORY + 0x408 + (0 if channels == 1 else 4), cursor)
        sp = STACK + 0x6000
        for i, value in enumerate((STACK + 0x10, 0xCAFE, channels)):
            self.word(sp + 4 * i, value)
        regs = {UC_X86_REG_EBX: 0x1111, UC_X86_REG_EBP: 0x2222, UC_X86_REG_ESI: 0x3333, UC_X86_REG_EDI: 0x4444}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_EAX, FACTORY)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(NEW_VOICE, STACK + 0x10, count=100000)
        back = emu.reg_read(UC_X86_REG_EIP) == STACK + 0x10
        kept = back and all(emu.reg_read(r) == v for r, v in regs.items()) and emu.reg_read(UC_X86_REG_ESP) == sp + 12
        return back, emu.reg_read(UC_X86_REG_EAX), kept, self.read(FACTORY + 0x408 + (0 if channels == 1 else 4))

    def create(self, all_owned):
        emu = self.emu
        self.factory(range(4) if all_owned else [], range(4) if all_owned else [])
        self.added, self.sound_calls = [], []
        self.word(WORLD + 0x48D9, 1)                  # the device exists (byte)
        self.word(WORLD + 0xA0, POOL)
        self.word(WORLD + 0xB8, FACTORY)
        self.word(USER + 0x118, WORLD)
        for i in range(3):                            # three wrappers of 28h, free-listed
            self.word(WRAPPERS + 0x28 * i, WRAPPERS + 0x28 * (i + 1) if i < 2 else 0)
        self.word(POOL + 0x20, WRAPPERS)
        self.word(POOL + 0x24, 1)
        self.word(POOL + 0x28, 4)
        self.word(PROXY_OBJ + 0x64, USER)
        self.word(PROXY_OBJ + 0x68, SCENE)
        self.word(PROP + 8, PROXY_OBJ)
        self.word(EMIT_VT, STUB)                      # the emitter: its vtable, +4 the stub
        self.word(OBJ + 0xCA00, EMIT_VT - 4)
        self.word(SOUND_VT - 8, SOUND)                # the resource pointer the stub hands back
        self.word(SOUND, SOUND_VT)
        self.word(SOUND_VT + 0x24, STUB + 0x10)
        self.word(SOUND_VT + 0x28, STUB + 0x14)
        self.word(SOUND + 0xD0, 5)
        emu.mem_write(SOUND + 0x120, bytes([1]))      # mono
        emu.mem_write(STUB, b"\xc3" * 0x20)
        sp = STACK + 0x6000
        for i, value in enumerate((STACK + 0x10, SCENE, PROP, OBJ + 0xCA00)):
            self.word(sp + 4 * i, value)
        regs = {UC_X86_REG_EBX: 0x1111, UC_X86_REG_EBP: 0x2222, UC_X86_REG_ESI: 0x3333, UC_X86_REG_EDI: 0x4444}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_EAX, WORLD)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(CREATE, STACK + 0x10, count=200000)
        kept = emu.reg_read(UC_X86_REG_EIP) == STACK + 0x10 and emu.reg_read(UC_X86_REG_ESP) == sp + 16 \
            and all(emu.reg_read(r) == v for r, v in regs.items())
        return {"voice": emu.reg_read(UC_X86_REG_EAX), "kept": kept, "taken": self.read(POOL + 0x24),
                "head": self.read(POOL + 0x20), "refs": self.read(SOUND + 0xD0), "calls": sorted(self.sound_calls),
                "added": self.added}


def check_bound(stock, patched):
    failed = 0
    for what, channels, owned, cursor, want in [
        ("a free mono voice after two owned", 1, [1, 2], 1, 3),
        ("a free stereo voice past the end, round", 2, [3, 0], 3, 1),
        ("every mono voice owned", 1, [0, 1, 2, 3], 2, None),
        ("every stereo voice owned", 2, [0, 1, 2, 3], 0, None)]:
        back, voice, kept, after = patched.pick(channels, owned, cursor)
        sback, svoice, _, safter = stock.pick(channels, owned, cursor)
        base_kind = 0 if channels == 1 else 4
        if want is None:
            ok = back and voice == 0 and kept and not sback
        else:
            expect = SOURCES + 0x40 * (base_kind + want)
            ok = back and kept and voice == expect == svoice and after == safter and patched.read(expect + 0xC) == 0xCAFE
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  new_voice, {what}: {voice:#x}"
              + (", the original never returns" if want is None and not sback else ""))
    for what, owned in (("a source voice free", False), ("every source voice owned", True)):
        r = patched.create(owned)
        if owned:
            ok = (r["kept"] and r["voice"] == 0 and r["taken"] == 1 and r["head"] == WRAPPERS and r["refs"] == 5
                  and r["calls"] == [0x10, 0x14] and not r["added"])
        else:
            ok = r["kept"] and r["voice"] == WRAPPERS and r["taken"] == 2 and r["refs"] == 6 and r["added"] == [WRAPPERS]
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  create_sound_voice, {what}: {r}")
    return failed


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
    hooks = [h for h in base.RUST_HOOKS if h[2].startswith("sound_voices_")]
    if sorted(h[0] for h in hooks) != sorted([0x5E5E7, 0x631D9, 0x59F8E]):
        sys.exit(f"the build hooks {[hex(h[0]) for h in hooks]}, not the three sites")
    failed = check_bound(Voices(original), Voices(bytes(built)))
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
