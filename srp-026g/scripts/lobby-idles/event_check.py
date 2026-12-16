"""Play the generated hand cues through 0.26g's own interval iterator."""
import struct

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP, UC_X86_REG_ESP, UC_X86_REG_XMM0

NODE, INTERVAL, OUT = 0x20000000, 0x20000100, 0x20000200
CLIP, STACK, STOP = 0x20001000, 0x2000e000, 0x2000f000


def engine(exe):
    data = exe.read_bytes()
    pe = struct.unpack_from('<I', data, 60)[0]
    base = struct.unpack_from('<I', data, pe + 52)[0]
    count, size = struct.unpack_from('<H12xH', data, pe + 6)
    u = Uc(UC_ARCH_X86, UC_MODE_32)
    for i in range(count):
        off = pe + 24 + size + 40 * i
        rva, length, start = struct.unpack_from('<III', data, off + 12)
        if length and data[off:off+8].rstrip(b'\0') in (b'.text', b'.rdata'):
            u.mem_map(base + rva, (length + 4095) & -4096)
            u.mem_write(base + rva, data[start:start + length])
    u.mem_map(NODE, 0x10000)
    # Only the resource lookup is stubbed. Return the prepared clip
    # without an owning reference. The iterator and its float comparisons run.
    u.mem_write(0x3dd990, b'\xc7\x00' + bytes(4) + b'\xc7\x40\x04' + struct.pack('<I', CLIP)
                + b'\xc2\x04\x00')
    return u


def check_events(u, path, events, end):
    def put(at, fmt, *values):
        u.mem_write(at, struct.pack('<' + fmt, *values))

    # A full preview interval, starting at zero. Two boundary knots and
    # the runtime event channels (domains followed by their frame times).
    put(CLIP + 8, 'II4xI', len(events), 0xf8, 0x40)
    put(CLIP + 0x40, 'II', 2, 8)
    put(CLIP + 0x40 + 8 + 32, 'ff', 0, end)
    expected = {}
    for i, event in enumerate(events):
        header = CLIP + 0x100 + i * 44 + 32
        dest = CLIP + 0x400 + i * 0x100
        count = len(event['knots'])
        put(header, 'III', count, dest - header, event['type'])
        put(dest, 'B' * count + 'f' * count, *event['domains'], *event['knots'])
        for frame in event['knots']:
            expected[frame] = expected.get(frame, 0) | (1 << i)
    rate = struct.unpack('<f', u.mem_read(0xa2dc64, 4))[0]
    time, mask = 0, 0
    played = []
    for _ in range(len(expected) + 1):
        put(STACK, 'IIffIIII', STOP, NODE, time, end * rate, OUT, OUT + 4, OUT + 8, mask)
        u.reg_write(UC_X86_REG_EAX, INTERVAL)
        u.reg_write(UC_X86_REG_ESP, STACK)
        u.emu_start(0x3b4400, STOP, count=10000)
        assert u.reg_read(UC_X86_REG_EIP) == STOP
        time = struct.unpack('<f', struct.pack('<I', u.reg_read(UC_X86_REG_XMM0) & 0xffffffff))[0]
        mask = u.mem_read(OUT + 4, 1)[0]
        if abs(time / rate - end) < .001:
            break
        played.append((round(time / rate, 3), mask))
    assert played == sorted(expected.items()), (path, played, expected)
