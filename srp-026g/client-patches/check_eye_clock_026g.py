#!/usr/bin/env python3
"""Exercise both eye-clock hooks and the native scalar constant uploads in Unicorn."""
import math
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP, UC_X86_REG_XMM0)

import patch_026g as base
from check_sun_shadow_cut_026g import CONTEXT, DATA, SP, STAGE, Run

RENDERER, ENV, FRAME = DATA + 0x7000, DATA + 0x7400, DATA + 0x7800
BACKEND, SLOTS, BUFFER, SHADOW = DATA + 0x8000, DATA + 0xB000, DATA + 0xB400, DATA + 0xB500
SCENE = 0x40000000
CLOCK, CLOCK_END = 0x13D1CD, 0x13D223
UPLOAD, UPLOAD_END = 0x1B142A, 0x1B149B


class Eye(Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(SCENE + 0x9B7000, 0x1000)
        self.word(RENDERER + 0x1D4, CONTEXT)
        self.word(0x2260490, BACKEND)
        self.word(BACKEND + 0x16E4, SLOTS)
        self.word(SLOTS + 0x310, BUFFER)
        self.word(BUFFER, BUFFER)
        self.word(BUFFER + 0x58, SHADOW)
        self.word(BUFFER + 0x5C, 16)
        # Hosts installed by the post-process constructor. Both are in b0.
        for i, offset in enumerate((4, 0)):
            host = FRAME + i * 0x40
            self.word(STAGE + 0x128 + 4 * i, host)
            self.word(host + 0x10, 4)
            self.word(host + 0x14, offset << 16)

    def put(self, at, value):
        self.emu.mem_write(at, struct.pack('<f', value))

    def step(self, start, end):
        self.emu.reg_write(UC_X86_REG_ESP, SP)
        self.emu.emu_start(start, end, count=200_000)
        assert not self.forbidden
        assert self.emu.reg_read(UC_X86_REG_EIP) == end

    def frame_seconds(self, seconds, speed):
        self.word(SP + 0x1C, SCENE)
        self.put(SCENE + 0x9B7698, speed)
        self.put(RENDERER + 0x2E4, 0.0)
        self.put(RENDERER + 0x2E8, seconds)
        self.emu.reg_write(UC_X86_REG_EBX, RENDERER)
        self.step(CLOCK, CLOCK_END)
        assert self.emu.reg_read(UC_X86_REG_ESP) == SP - 4
        value = bytes(self.emu.mem_read(SP + 0x38, 4))
        assert struct.unpack('<I', value)[0] == self.emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF
        self.emu.mem_write(CONTEXT + 0x413C, value)
        return value

    def upload(self, time_constant):
        self.put(ENV + 0x1F0, time_constant)
        self.emu.reg_write(UC_X86_REG_ESI, STAGE)
        self.emu.reg_write(UC_X86_REG_EBP, ENV)
        self.emu.mem_write(SHADOW, bytes([0xCC]) * 16)
        self.step(UPLOAD, UPLOAD_END)
        assert self.emu.reg_read(UC_X86_REG_ESP) == SP
        assert self.emu.reg_read(UC_X86_REG_ESI) == STAGE
        assert self.emu.reg_read(UC_X86_REG_EBP) == ENV
        assert bytes(self.emu.mem_read(SHADOW + 8, 8)) == bytes([0xCC]) * 8
        return struct.unpack('<ff', self.emu.mem_read(SHADOW, 8))


def main():
    original = open(sys.argv[1], 'rb').read()
    code = open(base.default_bin('section'), 'rb').read()
    built, _ = base.build(original, 'section', code, None, open(base.late_join_bin(), 'rb').read())
    before, after = Eye(original), Eye(bytes(built))
    count = 0
    for dt in (0.25, 1/144, 1/15, 1/20, 1/30, 1/60, 1/240, 2.0, 0.0, -0.5):
        for speed in (0.0, 0.3, 0.5, 1.0, 2.0):
            assert before.frame_seconds(dt, speed) == after.frame_seconds(dt, speed)
            # Multiple draws and a stopped clock must never reuse the previous ratio.
            for duration in (0.05, 0.2, 1.0, 8.0):
                factor, elapsed = before.upload(duration)
                actual, scale = after.upload(duration)
                kept = min(1/30, min(max(0.0, dt), 1/15) * speed)
                assert math.isclose(elapsed, kept, rel_tol=2e-6)
                assert math.isclose(factor, kept / duration, rel_tol=2e-6)
                assert actual == factor and 1 <= scale < math.inf
                assert math.isclose(actual * scale, max(dt, 0.0) * speed / duration, rel_tol=2e-6)
                count += 1
    print(f'{count} clock and upload pairs. The scene delta and adaptation_factor match the game. '
          'The auxiliary multiplier recovers the full scaled frame interval.')


if __name__ == '__main__':
    main()
