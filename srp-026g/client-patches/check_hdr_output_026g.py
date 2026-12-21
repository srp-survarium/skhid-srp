#!/usr/bin/env python3
"""Exercise the installed HDR option, swap chain, command lists and resize in Unicorn."""
from collections import Counter
from pathlib import Path
import struct
import sys
import zlib

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EDI as EDI,
                               UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP)

import check_borderless_026g as display
import check_language_026g as language
import patch_026g as base

WORLD, OUTPUT, CHAIN = display.WORLD, display.OUTPUT, display.NEW_CHAIN
DEVICE, FACTORY, D3D, PANEL = display.DEVICE, display.FACTORY, display.D3D, display.DXGI_OUTPUT
(OUTPUT6, SWAP3, IMMEDIATE, DEFERRED, BACK, COPY, RTV, SRV, VS, SCENE, FINAL,
 CONSTANTS, BLOB, FIRST, LAST) = (WORLD + 0x20000 + i * 0x400 for i in range(15))
STAGING, MAPPED, KEYBOARD, GAME = (WORLD + i for i in (0x25000, 0x26000, 0x40000, 0x50000))
HDR = "srp_hdr_output"
SOURCE = (Path(__file__).parent / "rust/patches/src/vostok/hdr_output.hlsl").read_bytes()
language.ENGLISH.update({"st_srp_hdr_output": b"HDR output", "st_srp_vulkan_off": b"Off"})


class Run(display.Run):
    def __init__(self, data, choice=200, windowed=False, fail=None, dxvk=False):
        super().__init__(data)
        cfg = ("srp_hdr_output %d\r\n" % choice).encode()
        if dxvk:
            cfg += b"srp_dxvk on\r\n"
        kept, _ = self.process_start(user_cfg=cfg, vulkan=(display.hud.vk_version(1, 4, 303), 2))
        assert kept
        self.world(chain=None, windowed=windowed, dxvk=dxvk)
        self.word(DEVICE + 0x180, IMMEDIATE)
        self.word(display.OUTPUT_WINDOW + 0x30AC, OUTPUT)
        self.held = Counter()
        self.creations, self.sequence, self.record, self.releases = [], [], [], []
        self.space, self.peak, self.fail = 12, 1000., fail
        self.cursor = WORLD + 0x30000
        self.load = self.stub_call(3, self.library)
        self.compile = self.stub_call(11, self.compiler)
        self.method(FACTORY, 0x28, 4, self.create_chain)
        self.method(CHAIN, 0, 3, lambda a: self.query(a, "db9bd994f8f1b04ab2367da0170edab1", SWAP3))
        self.method(CHAIN, 0x24, 4, lambda a: self.give(a[3], BACK))
        self.method(CHAIN, 0x34, 6, self.resize)
        self.method(CHAIN, 0x3c, 2, lambda a: self.give(a[1], PANEL))
        self.method(SWAP3, 0x94, 3, self.support)
        self.method(SWAP3, 0x98, 2, self.colour)
        self.method(PANEL, 0, 3, lambda a: self.query(a, "e8468306ecaa844badd7137f513f77a1", OUTPUT6))
        self.method(OUTPUT6, 0x6c, 2, self.describe)
        self.method(D3D, 0xc, 4, self.constants)
        self.method(D3D, 0x14, 4, self.texture)
        self.method(D3D, 0x1c, 4, lambda a: self.view(a, COPY, SRV))
        self.method(D3D, 0x24, 4, lambda a: self.view(a, BACK, RTV))
        self.method(D3D, 0x30, 5, lambda a: self.shader(a, VS))
        self.method(D3D, 0x3c, 5, lambda a: self.shader(a, self.program))
        self.method(D3D, 0x6c, 3, lambda a: self.give(a[2], DEFERRED))
        self.method(BACK, 0xc, 2, lambda a: self.give(a[1], D3D))
        self.method(D3D, 8, 1, self.release)
        self.method(BACK, 0x28, 2, self.format)
        self.method(BLOB, 0xc, 1, lambda a: self.program)
        self.method(BLOB, 0x10, 1, lambda a: 128)
        self.method(IMMEDIATE, 0xe8, 3, self.execute)
        self.method(IMMEDIATE, 0xbc, 3, self.copy)
        self.method(IMMEDIATE, 0x38, 6, self.map)
        self.method(IMMEDIATE, 0x3c, 3, self.unmap)
        self.method(STAGING, 8, 1, self.release)
        self.method(IMMEDIATE, 0xc0, 7, self.update)
        self.method(IMMEDIATE, 0x1bc, 1, lambda a: self.sequence.append("flush"))
        for slot, n in [(0xbc, 3), (0x84, 4), (0xb0, 3), (0x60, 2), (0x2c, 4),
                        (0x24, 4), (0x40, 4), (0x20, 4), (0x34, 3)]:
            self.method(DEFERRED, slot, n, lambda a, slot=slot: self.command(slot, a[1:]))
        self.method(DEFERRED, 0x1c8, 3, self.finish)
        for obj in (PANEL, SWAP3, OUTPUT6, CHAIN, BACK, COPY, RTV, SRV, VS, SCENE, FINAL,
                    CONSTANTS, BLOB, DEFERRED, FIRST, LAST):
            self.method(obj, 8, 1, self.release)

    def stub_call(self, count, fn):
        def call(emu, addr, size, data):
            sp = emu.reg_read(ESP)
            args = tuple(self.read(sp + 4 + 4*i) for i in range(count))
            emu.reg_write(EAX, fn(args) or 0)
        at = self.cursor
        self.cursor += 16
        self.emu.mem_write(at, b"\xc2" + struct.pack("<H", 4 * count))
        self.emu.hook_add(UC_HOOK_CODE, call, begin=at, end=at)
        return at

    def method(self, obj, slot, count, fn):
        if not self.read(obj):
            self.word(obj, obj + 0x10)

        def check(args):
            assert args[0] == obj
            return fn(args)
        self.word(self.read(obj) + slot, self.stub_call(count, check))

    def kernel(self, emu, address, size, name):
        sp = emu.reg_read(ESP)
        if name == "GetProcAddress":
            export = self.text(self.read(sp + 8))
            if export in (b"LoadLibraryExW", b"D3DCompile"):
                emu.reg_write(EAX, self.load if export == b"LoadLibraryExW" else self.compile)
                return
        if name == "FreeLibrary" and self.read(sp + 4) == WORLD + 0x18000:
            assert self.held[BLOB] == 0
            emu.reg_write(EAX, 1)
            return
        if name == "CreateFileA" and self.text(self.read(sp + 4)).endswith(b".png"):
            emu.reg_write(EAX, 0x71 if self.read(sp + 20) == 2 else 0xFFFFFFFF)
            return
        if name == "WriteFile" and self.read(sp + 4) == 0x71:
            n = self.read(sp + 12)
            self.png.extend(emu.mem_read(self.read(sp + 8), n))
            self.word(self.read(sp + 16), n)
            emu.reg_write(EAX, 1)
            return
        super().kernel(emu, address, size, name)

    def give(self, slot, obj):
        self.word(slot, obj)
        self.held[obj] += 1

    def release(self, args):
        obj, = args
        self.held[obj] -= 1
        self.releases.append(obj)
        assert self.held[obj] >= 0
        return self.held[obj]

    def library(self, args):
        p, file, flags = args
        assert (file, flags) == (0, 0x800)
        assert self.read(p, 38).decode("utf-16le") == "d3dcompiler_47.dll\0"
        return 0 if self.fail == "compiler" else WORLD + 0x18000

    def compiler(self, a):
        assert self.read(a[0], a[1]) == SOURCE
        assert a[2:5] == (0, 0, 0) and a[7:9] == (0x8008, 0)
        self.program = {b"draw_screen": VS, b"scene": SCENE, b"output_color": FINAL}[self.text(a[5])]
        assert self.text(a[6]) == (b"vs_4_0" if self.program == VS else b"ps_4_0")
        self.give(a[9], BLOB)

    def shader(self, a, program):
        assert a[1:4] == (program, 128, 0)
        self.give(a[4], program)

    def query(self, a, iid, obj):
        assert self.read(a[1], 16).hex() == iid
        if self.fail == "output6" and obj == OUTPUT6:
            return display.E_NOINTERFACE
        self.give(a[2], obj)

    def describe(self, a):
        desc = bytearray(144)
        struct.pack_into("<I", desc, 80, 1)
        struct.pack_into("<I", desc, 96, self.space)
        struct.pack_into("<f", desc, 136, self.peak)
        self.emu.mem_write(a[1], bytes(desc))

    def create_chain(self, a):
        assert a[1] == D3D
        desc = struct.unpack("<15I", self.read(a[2], 60))
        assert desc[12] == 1
        self.creations.append((desc[4], desc[10], desc[13], desc[14]))
        if desc[4] == 10 and self.fail == "chain":
            return display.E_INVALIDARG
        self.give(a[3], CHAIN)

    def resize(self, a):
        assert self.held[FIRST] == self.held[LAST] == 0
        self.sequence.append(("resize", *a[1:]))

    def support(self, a):
        assert a[1] in (0, 1)
        self.word(a[2], int(self.fail != "space"))

    def colour(self, a):
        self.sequence.append(("space", a[1]))
        if self.fail == "set":
            return display.E_INVALIDARG

    def format(self, a):
        self.emu.mem_write(a[1], struct.pack("<11I", *self.size, 1, 1, 10, 1, 0, 0, 32, 0, 0))

    def constants(self, a):
        assert self.read(a[1], 24) == struct.pack("<6I", 16, 0, 4, 0, 0, 0)
        self.give(a[3], CONSTANTS)

    def texture(self, a):
        if self.read(a[1] + 28) == 3:
            assert self.read(a[1], 44) == struct.pack("<11I", *self.size, 1, 1, 10, 1, 0, 3, 0, 0x30000, 0)
            return self.give(a[3], STAGING)
        assert self.read(a[1], 44) == struct.pack("<11I", *self.size, 1, 1, 10, 1, 0, 0, 8, 0, 0)
        if self.fail == "scratch":
            return display.E_INVALIDARG
        self.give(a[3], COPY)

    def copy(self, a):
        assert a[1:] == (STAGING, BACK)
        self.sequence.append("copy")

    def map(self, a):
        assert a[1:5] == (STAGING, 0, 3, 0)
        # F12 sees the expanded scene, F11 sees the movie's white.
        white = 1. if self.with_ui else 1. + self.gain
        row = struct.pack("<8e", white, white, white, 1., .50, .25, .125, 1.)
        self.emu.mem_write(MAPPED, row + b"~" * 16)
        self.emu.mem_write(a[5], struct.pack("<3I", MAPPED, 32, 32))

    def unmap(self, a):
        assert a[1:] == (STAGING, 0)
        self.sequence.append("unmap")
        assert self.read(MAPPED + 16, 16) == b"~" * 16

    def shot(self, with_ui, levels=(2.5, 12.5, 1., 1.), ui_code=216):
        self.gain = levels[2]
        scene = [levels, FIRST] if self.gain else []
        self.with_ui = with_ui
        self.png = bytearray()
        self.word(0x1F1D310, display.ENGINE_WORLD)
        self.word(display.ENGINE_WORLD + 0x2d0, GAME)
        self.word(GAME + 0x5344, display.hide.BINDER)
        self.word(KEYBOARD, 0xA25478)
        self.word(KEYBOARD + 0x408, display.hide.F11 if with_ui else display.hide.F12)
        self.word(KEYBOARD + 0x40c, 0x80)
        self.part(0x3B914B, 0x3B9151, {EAX: 1, EDI: KEYBOARD})
        self.sequence.clear()
        self.part(0x13CED0, 0x13CED6, args=(0, display.OUTPUT_WINDOW))
        assert self.sequence == scene + ([] if with_ui else ["copy", "unmap"]), self.sequence
        self.part(0x3CF8FF, 0x3CF905, {ESI: OUTPUT, EAX: 0})
        finish = [LAST] if self.gain else [levels, LAST]
        assert self.sequence == scene + ["copy", "unmap"] + finish, self.sequence
        assert self.held[STAGING] == 0
        assert self.png[:8] == b"\x89PNG\r\n\x1a\n", self.logged[-180:]
        assert struct.unpack_from(">IIBB", self.png, 16) == (2, 1, 8, 2)
        at, stream = 8, bytearray()
        while at < len(self.png):
            n, kind = struct.unpack_from(">I4s", self.png, at)
            if kind == b"IDAT":
                stream.extend(self.png[at+8:at+8+n])
            at += n + 12
        decoded = zlib.decompress(stream)
        # One Paeth row. Its second pixel is relative to the first.
        expected = ui_code if with_ui else 255
        assert decoded == bytes([4] + [expected] * 3 +
                                [(c - expected) % 256 for c in (128, 64, 32)]), decoded

    def view(self, a, texture, view):
        assert a[1:3] == (texture, 0)
        self.give(a[3], view)

    def command(self, slot, args):
        if slot in (0x84, 0x40, 0x20):
            args = (*args[:1], self.read(args[1]), 0) if slot == 0x84 else (*args[:2], self.read(args[2]))
        if slot == 0xb0:
            args = (args[0], *struct.unpack("<6f", self.read(args[1], 24)))
        self.record.append((slot, *args))

    def finish(self, a):
        pixel = self.record[5][1]
        assert a[1] == 0 and pixel in (SCENE, FINAL)
        assert self.record == [(0xbc, COPY, BACK), (0x84, 1, RTV, 0), (0xb0, 1, 0, 0, *self.size, 0, 1),
                               (0x60, 4), (0x2c, VS, 0, 0), (0x24, pixel, 0, 0),
                               (0x40, 0, 1, CONSTANTS), (0x20, 0, 1, SRV), (0x34, 3, 0)]
        self.record.clear()
        if self.fail == "second" and pixel == FINAL:
            return display.E_INVALIDARG
        self.give(a[2], FIRST if pixel == SCENE else LAST)

    def execute(self, a):
        assert a[2] == 1 and self.held[a[1]] == 1
        self.sequence.append(a[1])

    def update(self, a):
        assert a[1:4] == (CONSTANTS, 0, 0) and a[5:] == (0, 0)
        self.sequence.append(struct.unpack("<4f", self.read(a[4], 16)))

    @property
    def size(self):
        return self.read(OUTPUT + 0x90), self.read(OUTPUT + 0x94)

    def part(self, start, end, regs=None, args=()):
        stopped, *_ = self.call(start, (end,), args=args, regs=regs)
        assert stopped == end, (hex(start), stopped)

    def create(self):
        self.part(display.INITIALIZE, display.CREATED, {EAX: OUTPUT})
        self.targets()

    def targets(self):
        self.part(0x3CFF0C, 0x3CFF12, {EDI: OUTPUT})

    def frame(self):
        self.sequence.clear()
        self.part(0x13CED0, 0x13CED6, args=(0, display.OUTPUT_WINDOW))
        self.part(0x3CF8FF, 0x3CF905, {ESI: OUTPUT, EAX: 0})
        return list(self.sequence)

    def present_frame(self, vsync):
        self.sequence.clear()
        for _ in range(2):  # even if the UI entry is visited again
            self.part(0x13CED0, 0x13CED6, args=(0, display.OUTPUT_WINDOW))
        self.emu.mem_write(display.BACKEND + 0x71, b"\0")
        end, regs, sp, calls, _ = self.call(display.PRESENT, (), (vsync,), {EAX: OUTPUT})
        assert (end, regs[EAX], sp) == (display.hide.SENTINEL, display.OCCLUDED, 8)
        assert calls == [("NewPresent", vsync, 0)]
        assert self.read(display.BACKEND + 0x71, 1) == b"\1"
        return list(self.sequence)

    def resize_buffers(self):
        self.sequence.clear()
        self.part(0x3CFC3C, 0x3CFC42, {ESI: OUTPUT})
        self.word(OUTPUT + 0x90, 1279)
        self.word(OUTPUT + 0x94, 719)
        self.part(display.RESIZE_CALL, display.RESIZE_PAST, {ESI: OUTPUT, display.UC_X86_REG_EBX: 0})
        self.targets()

    def option(self, pick=None):
        calls, count = self.callback(HDR, pick)
        assert len(calls) == 1 and calls[0][:2] == (language.MOVIE, "root.srp_check_option")
        return calls[0][2], count


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    built = bytes(built)
    stock = (28, 1, 0, 0)
    flip = (10, 2, 4, 0)
    hidden = (HDR, "", "0", "0")
    choices = ("Off", "100 cd/m²", "200 cd/m²", "300 cd/m²")
    for choice, space in [(0, 0), (0, 12), (200, 0)]:
        r = Run(built, choice)
        r.space = space
        r.create()
        assert r.creations == [stock] and r.frame() == []
        if space == 0:
            assert r.option("2") == (hidden, 0)
        else:
            assert r.option("2") == ((HDR, "HDR output", "2", "0", *choices), 1)
    for reason in ("output6", "chain", "space", "set", "scratch", "compiler", "second"):
        r = Run(built, fail=reason)
        r.create()
        assert r.creations == ([stock] if reason == "output6" else [flip, stock])
        assert r.read(OUTPUT + 0xA0) == 28 and r.read(OUTPUT + 0xB8) == 1
        assert +r.held == Counter({CHAIN: 1}) and r.frame() == []
    print("ok  SDR, missing output, unsupported space, compiler, swap chain, scratch and second list failures")

    for index, choice in enumerate((100, 200, 300), 1):
        r = Run(built, choice, windowed=index == 1, dxvk=index == 3)
        r.create()
        assert r.creations == [flip] and r.read(OUTPUT + 0xA0) == 10
        assert +r.held == Counter({CHAIN: 1, CONSTANTS: 1, FIRST: 1, LAST: 1})
        assert r.option("0") == ((HDR, "HDR output", "0", str(index), *choices), 1)
        assert r.callback("srp_borderless")[0][0][2][-2:] == ("0", "0")
        for vsync in [0, 1]:
            assert r.present_frame(vsync) == [(choice / 80, 12.5, 1., 1.), FIRST, LAST]
        r.resize_buffers()
        assert r.sequence == [("resize", 2, 1279, 719, 10, 0), ("space", 1)]
        assert r.frame() == [(choice / 80, 12.5, 1., 1.), FIRST, LAST]
        r.part(0x3CF650, 0x3CF657, {ESI: OUTPUT})
        assert +r.held == Counter({CHAIN: 1}) and r.option() == (hidden, 0)
    print("ok  startup, menu, three paper whites, draw order, odd resize and destruction")

    r = Run(built)
    r.word(OUTPUT + 0x90, 2)
    r.word(OUTPUT + 0x94, 1)
    r.create()
    r.shot(False)
    r.shot(True)
    print("ok  F12 and F11 through the real keyboard, map and PNG encoder")

    for choice, peak, steps in [(300, 240, 0), (300, 300, 0), (300, 300.01, 1),
                                (100, 101, 10), (200, 300, 512), (200, 400, 1024),
                                (300, 450, 512), (300, 10000, 1024)]:
        r = Run(built, choice)
        # MaxLuminance arrives from DXGI as a single-precision value.
        r.peak, = struct.unpack("<f", struct.pack("<f", peak))
        r.create()
        gain = steps / 1024
        raw = min(choice, r.peak) / 80, r.peak / 80, gain, 1 / gain if steps else 0
        levels = struct.unpack("<4f", struct.pack("<4f", *raw))
        expected = [levels, FIRST, LAST] if steps else [levels, LAST]
        assert r.present_frame(1) == expected, (choice, peak, r.sequence)
        assert r.frame() == expected
    print("ok  scene headroom from zero to one unit, including a one-step FP16 shoulder")

    # The first refresh happens at Present. A frame uses the same
    # transfer throughout even if the display changes under the window.
    for old, new in [(300., 450.), (450., 300.)]:
        r = Run(built, 300)
        r.peak = old
        r.word(OUTPUT + 0x90, 2)
        r.word(OUTPUT + 0x94, 1)
        r.create()
        r.peak = new
        flat = (3.75, 3.75, 0., 0.)
        half = (3.75, 5.625, .5, 2.)
        assert r.frame() == ([flat, LAST] if old == 300 else [half, FIRST, LAST])
        # Solve x + 0.5 * (4*x - 3)^2 = 1 for the half-strength UI capture.
        for with_ui in (False, True):
            r.shot(with_ui, flat if new == 300 else half, 255 if new == 300 else 223)
    print("ok  monitor moves, F11 and F12 with no expansion or half expansion")

    r = Run(built)
    r.create()
    r.space = 0
    assert r.frame() == [(2.5, 12.5, 1., 1.), FIRST, LAST]
    assert r.frame() == [(1., 1., 0., 0.), LAST]
    assert r.option() == (hidden, 0)
    r.space = 12
    r.fail = "second"
    r.resize_buffers()
    assert r.sequence == [("resize", 2, 1279, 719, 10, 0), ("space", 1),
                          ("resize", 0, 1279, 719, 28, 0), ("space", 0)]
    assert r.read(OUTPUT + 0xA0) == 28 and r.frame() == []
    assert +r.held == Counter({CHAIN: 1})
    print("ok  moved to SDR, resize fallback and reference cleanup")


if __name__ == "__main__":
    main()
