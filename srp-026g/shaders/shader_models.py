"""One shader file for both feature levels (#4287, patch 424).

Pass the two unwrapped fxc binaries to pair(). Keep the game's include prefix
in the pack builder. D3D11 can read the entire result as the SM4 program.
"""
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum


def uint(b, at):
    return struct.unpack_from('<I', b, at)[0]


def chunks(dx):
    """The contiguous chunk layout written by the June 2010 fxc."""
    if (dx[:4] != b'DXBC' or len(dx) < 32 or uint(dx, 20) != 1 or uint(dx, 24) != len(dx)
            or dx[4:20] != checksum(dx)):
        raise ValueError('bad DXBC')
    count = uint(dx, 28)
    end = 32 + 4 * count
    out = {}
    for i in range(count):
        off = uint(dx, 32 + 4*i)
        if off != end or off + 8 > len(dx):
            raise ValueError('bad chunk offset')
        tag, size = struct.unpack_from('<4sI', dx, off)
        end = off + 8 + size
        if tag in out or size % 4 or end > len(dx):
            raise ValueError('bad chunk')
        out[tag] = dx[off+8:end]
    if end != len(dx):
        raise ValueError('unaccounted bytes')
    return out


def bindings(rdef, stride):
    """The same resource names, types and registers, buffer sizes and flat
    constant layouts. The v5 variable record has four extra words."""
    def string(at):
        start = uint(rdef, at)
        return rdef[start:rdef.index(0, start)]

    resources = {}
    for i in range(uint(rdef, 8)):
        p = uint(rdef, 12) + 32*i
        resources[string(p)] = struct.unpack_from('<7I', rdef, p+4)
    buffers = {}
    for i in range(uint(rdef, 0)):
        p = uint(rdef, 4) + 24*i
        variables = {}
        for j in range(uint(rdef, p+4)):
            v = uint(rdef, p+8) + stride*j
            kind = struct.unpack_from('<6H', rdef, uint(rdef, v+16))
            if kind[-1] or uint(rdef, v+20):
                raise ValueError('pairing structs or default initializers is not supported')
            variables[string(v)] = struct.unpack_from('<3I', rdef, v+4), kind
        buffers[string(p)] = struct.unpack_from('<3I', rdef, p+12), variables
    return resources, buffers


def pair(four, five):
    """An SM4 container with its last chunk carrying the matching SM5 choice."""
    a, b = chunks(four), chunks(five)
    if b'PRIV' in a or b'PRIV' in b or b'SHEX' in a or b'SHDR' in b:
        raise ValueError('expected two plain fxc programs')
    for program, tag, model in ((a, b'SHDR', 0x40), (b, b'SHEX', 0x50)):
        code = program[tag]
        if uint(code, 0) not in (model, model + 0x10000) or uint(code, 4) * 4 != len(code):
            raise ValueError('expected pixel or vertex shader of the requested model')
    if uint(a[b'SHDR'], 0) + 0x10 != uint(b[b'SHEX'], 0):
        raise ValueError('different shader stages')
    if a[b'ISGN'] != b[b'ISGN'] or a[b'OSGN'] != b[b'OSGN']:
        raise ValueError('different signatures')
    if bindings(a[b'RDEF'], 24) != bindings(b[b'RDEF'], 40):
        raise ValueError('different shader bindings')
    # One more offset in the directory. All of the original chunks stay
    # byte-identical, including the code, reflection and instruction counts.
    end = 32 + 4*len(a)
    out = bytearray(four[:24])
    out.extend(struct.pack('<II', len(four) + 16 + len(five), len(a) + 1))
    for off in range(32, end, 4):
        out.extend(struct.pack('<I', uint(four, off) + 4))
    out.extend(struct.pack('<I', len(four) + 4))
    out.extend(four[end:])
    out.extend(b'PRIV' + struct.pack('<I', len(five) + 4) + b'SRP5' + five)
    out[4:20] = checksum(out)
    result = bytes(out)
    if chunks(result) != {**a, b'PRIV': b'SRP5' + five}:
        raise ValueError('pair did not round-trip')
    return result
