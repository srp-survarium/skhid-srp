#!/usr/bin/env python3
"""Patch 446's use of the exe's Lzma2Decode (0x3EE810, vostok/unpacking.rs) on the pieces of a baked bundle's file, in
Unicorn: called as engine_026g.tsv has it, with the whole exe read-only, the input ending at an unmapped page and the
output between two. A good stream comes out whole (all of it read but its end mark's byte); one that is cut, has bits or
runs changed or is noise never makes it read or write outside what it was given."""
import lzma
import random
import struct
import sys

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, UC_PROT_EXEC, UC_PROT_READ, Uc
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP

DECODE = 0x3EE810
DICTIONARY = 14                 # ao_grid::packed's: 512 KiB
INPUT, OUTPUT, STACK, POOL, GLUE = 0x20000000, 0x21000000, 0x22000000, 0x23000000, 0x24000000
ROOM = 1 << 20
POOL_SIZE = 1 << 16
ALLOCATE, FREE, ALLOCATOR, WORDS, BACK = GLUE, GLUE + 16, GLUE + 32, GLUE + 48, GLUE + 64
LEN = 40_000


def load(data):
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    pe, = struct.unpack_from("<I", data, 60)
    count, = struct.unpack_from("<H", data, pe + 6)
    optional, = struct.unpack_from("<H", data, pe + 20)
    base, = struct.unpack_from("<I", data, pe + 52)
    for i in range(count):
        size, rva, disk, raw = struct.unpack_from("<IIII", data, pe + 24 + optional + i * 40 + 8)
        length = (max(size, disk) + 4095) & ~4095
        emu.mem_map(base + rva, length)
        emu.mem_write(base + rva, data[raw:raw + disk])
        emu.mem_protect(base + rva, length, UC_PROT_READ | UC_PROT_EXEC)      # a global it writes stops the check
    for at, size in ((INPUT, ROOM), (OUTPUT, ROOM), (STACK, 1 << 16), (POOL, POOL_SIZE), (GLUE, 4096)):
        emu.mem_map(at, size)
    # The allocator's two calls, cdecl: one block, large enough for all it asks (checked), and nothing to free.
    emu.mem_write(ALLOCATE, b"\xb8" + struct.pack("<I", POOL) + b"\xc3")
    emu.mem_write(FREE, b"\xc3")
    emu.mem_write(ALLOCATOR, struct.pack("<II", ALLOCATE, FREE))
    asked = []

    def allocation(emu, address, size, _):
        asked.append(struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 8, 4))[0])

    emu.hook_add(UC_HOOK_CODE, allocation, None, ALLOCATE, ALLOCATE)
    return emu, asked


def decode(emu, stream, length, after):
    """(the result, how much was written, how much was read, the output) with the output's end (`after`) or its start at an
    unmapped page."""
    source = INPUT + ROOM - len(stream)
    target = OUTPUT + ROOM - length if after else OUTPUT
    emu.mem_write(source, stream)
    emu.mem_write(WORDS, struct.pack("<III", len(stream), length, 0))
    sp = STACK + 0xF000
    emu.mem_write(sp, struct.pack("<6I", BACK, target, WORDS + 4, source, WORDS + 8, ALLOCATOR))
    emu.reg_write(UC_X86_REG_ESP, sp)
    emu.reg_write(UC_X86_REG_ECX, WORDS)
    emu.reg_write(UC_X86_REG_EAX, DICTIONARY)
    emu.emu_start(DECODE, BACK)
    assert emu.reg_read(UC_X86_REG_ESP) == sp + 4, "the caller pops the arguments"
    read, wrote = struct.unpack("<II", emu.mem_read(WORDS, 8))
    return emu.reg_read(UC_X86_REG_EAX), wrote, read, bytes(emu.mem_read(target, length))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    emu, asked = load(open(sys.argv[1], "rb").read())
    chance = random.Random(446)
    # As an image's blocks: a few values that repeat, and bytes that do not.
    plain = b"".join(bytes([chance.randrange(200, 208), chance.randrange(8)]) + chance.randbytes(chance.choice((0, 0, 6)))
                     .ljust(6, b"\x49") for _ in range(LEN // 8))
    stream = lzma.compress(plain, lzma.FORMAT_RAW, filters=[
        {"id": lzma.FILTER_LZMA2, "preset": 9, "dict_size": 512 << 10, "lc": 0, "lp": 2, "pb": 3}])
    for after in (False, True):
        assert decode(emu, stream, LEN, after) == (0, LEN, len(stream) - 1, plain), "a good stream"
    assert max(asked) <= POOL_SIZE, asked
    refused = 0
    for number in range(240):
        broken = bytearray(stream)
        if number % 4 == 0:
            for _ in range(chance.randrange(1, 9)):
                broken[chance.randrange(len(broken))] ^= 1 << chance.randrange(8)
        elif number % 4 == 1:
            del broken[chance.randrange(len(broken)):]
        elif number % 4 == 2:
            at = chance.randrange(len(broken))
            broken[at:at + 200] = chance.randbytes(len(broken[at:at + 200]))
        else:
            broken[:chance.choice((8, 64, len(broken)))] = b""
            broken = bytearray(chance.randbytes(chance.choice((8, 64))) + broken)
        result, wrote, _, out = decode(emu, bytes(broken), LEN, bool(number & 1))
        assert wrote <= LEN
        refused += (result, wrote, out) != (0, LEN, plain)
    assert max(asked) <= POOL_SIZE, asked
    print(f"Lzma2Decode: a good stream whole, {refused} of 240 broken ones refused, short or other bytes, none outside its "
          f"buffers, at most {max(asked)} bytes of memory asked")


if __name__ == "__main__":
    main()
