#!/usr/bin/env python3
"""Build god-rays: no way to the sun walked where the rays have already faded to nothing.

    tools/dev python3 srp-026g/shaders/god_rays_pack.py <lighting pack folder> <new pack folder>

The programs are three-maps-021-lighting's god_rays.ps, one for each post-process quality. Each works out
its falloff from the sun first, a factor of everything it writes, then takes 33 to 100 reads of the mask on
the way to the sun. The reads are taken only where

    falloff * max(|near colour|, |far colour|) * intensity > 2^-26.

Below it the colour is under 2^-22 with any pattern texture up to 8, and target 6 (R11G11B10F, whose least
value is 2^-20) holds 0 as it does without the reads. The mask has one level, so a read there needs no
derivatives: inside the test each `sample` is a `sample_l` of level 0. The rest of the bytecode stays.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct

from point_light_pack import ENDIF, LIGHTING, checksum, instructions, listed_pack, program

FAMILY = 'shaders/sm_4_0/god_rays.ps/'
VERSION = '1'
LOOP, ENDLOOP, SAMPLE, SAMPLE_L, IF_NZ = 0x30, 0x16, 0x45, 0x48, 0x0304001f
R0, R2 = 0, 2
LEAST = struct.unpack('<I', struct.pack('<f', 2**-26))[0]

# r0.x is the falloff; r2.yzw is written by the loop before it is read. cb0[0] the near colour and the
# blend power, cb0[1] the far colour and the intensity.
TEST = (
    0x0b000034, 0x001000e2, R2, 0x80208906, 0x00000081, 0, 0, 0x80208906, 0x00000081, 0, 1,  # max r2.yzw, |cb0[0].xxyz|, |cb0[1].xxyz|
    0x09000038, 0x001000e2, R2, 0x00100e56, R2, 0x80208ff6, 0x00000081, 0, 1,                # mul r2.yzw, r2.yyzw, |cb0[1].wwww|
    0x07000038, 0x001000e2, R2, 0x00100e56, R2, 0x00100006, R0,                              # mul r2.yzw, r2.yyzw, r0.xxxx
    0x0a000031, 0x001000e2, R2, 0x00004002, 0, LEAST, LEAST, LEAST, 0x00100e56, R2,          # lt r2.yzw, l(0, least, least, least), r2.yyzw
    0x0700003c, 0x00100022, R2, 0x0010001a, R2, 0x0010002a, R2,                              # or r2.y, r2.y, r2.z
    0x0700003c, 0x00100022, R2, 0x0010001a, R2, 0x0010003a, R2,                              # or r2.y, r2.y, r2.w
    IF_NZ, 0x0010001a, R2,
)


def tested(blob):
    """The stored program with the test around its only loop."""
    start = 4 + 264 * struct.unpack_from('<I', blob)[0]
    dxbc = blob[start:]
    chunk, words = program(dxbc)
    code = [words[i:i + (op >> 24 & 127)] for i, op in instructions(words)]
    kinds = [op[0] & 0x7ff for op in code]
    if kinds.count(LOOP) != 1 or kinds.count(ENDLOOP) != 1:
        raise ValueError('expected one loop')
    first, last = kinds.index(LOOP), kinds.index(ENDLOOP)
    inside = [(SAMPLE_L | len(op) + 2 << 24, *op[1:], 0x00004001, 0) if op[0] & 0x7ff == SAMPLE else op
              for op in code[first:last + 1]]
    if sum(op[0] & 0x7ff == SAMPLE_L for op in inside) != 1:
        raise ValueError('expected one read of the mask')
    updated = [w for op in (words[:2], *code[:first], TEST, *inside, (ENDIF,), *code[last + 1:]) for w in op]
    updated[1] = len(updated)
    # Replace SHDR; only the trailing STAT chunk moves.
    end = chunk + 8 + len(words) * 4
    result = bytearray(dxbc[:chunk + 8] + struct.pack(f'<{len(updated)}I', *updated) + dxbc[end:])
    struct.pack_into('<I', result, 24, len(result))
    struct.pack_into('<I', result, 32 + 4 * 4, chunk + 8 + len(updated) * 4)
    struct.pack_into('<I', result, chunk + 4, len(updated) * 4)
    result[4:20] = checksum(result)
    program(result)
    return blob[:start] + result


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    base = listed_pack(args.lighting, LIGHTING)
    operations, blobs = [], hashlib.sha256()
    for quality in range(4):
        path = f'{FAMILY}__{quality}' + '_' * 64
        installed = (args.lighting / 'files' / path).read_bytes()
        blob = tested(installed)
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
        blobs.update(blob)
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(installed).hexdigest()})
    pack = {
        'format_version': 1, 'id': 'god-rays', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The god rays walk the way to the sun only where they have not faded to nothing. Built by '
                       f'srp-026g/shaders/god_rays_pack.py. SHA-256 of the four blobs in order {blobs.hexdigest()}',
        'requires': [base['id']],
        'base_db_sha256': base['base_db_sha256'],
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
