"""Apply the HLSL receiver test to the 0.26g lighting pack.

The installed programs have a 0.21 body for each weather marker and the 0.26
fallback. Insert the same early return before their dispatch in all eight
shadowed permutations. Retain the reflection, declarations and bodies verbatim.
"""
import hashlib
import itertools
import json
from pathlib import Path
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402

SOURCE = HERE / 'sm_4_0/point_light_accumulator.ps'
FAMILY = 'shaders/sm_4_0/point_light_accumulator.ps/'
LIGHTING = 'three-maps-021-lighting'
DCL_TEMPS = 0x02000068
ENDIF = 0x01000015
RET = 0x0100003e


def listed_pack(folder, ident):
    """Read the exact input build-content will layer. A draft can have the same id and version."""
    content = HERE.parents[1] / 'release/content.tsv'
    rows = [line.split('\t', 3) for line in content.read_text().splitlines()
            if line.startswith(f'pack\t{ident}@')]
    if len(rows) != 1:
        sys.exit(f'{content}: expected one pack row for {ident}, found {len(rows)}')
    _, name, expected, _ = rows[0]
    path = folder / 'pack.json'
    data = path.read_bytes()
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        sys.exit(f'{path}: sha256 {actual}, release/content.tsv expects {expected} for {name}')
    pack = json.loads(data)
    if f'{pack["id"]}@{pack["version"]}' != name:
        sys.exit(f'{path}: expected {name}')
    return pack


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def program(dxbc):
    """Offset of SHDR, and the pixel program's words, for the June 2010 compiler."""
    if dxbc[:4] != b'DXBC' or dxbc[4:20] != checksum(dxbc):
        raise ValueError('bad DXBC checksum')
    size, count = struct.unpack_from('<II', dxbc, 24)
    if size != len(dxbc) or count != 5:
        raise ValueError('unexpected DXBC layout')
    offsets = struct.unpack_from('<5I', dxbc, 32)
    if [dxbc[i:i+4] for i in offsets] != [b'RDEF', b'ISGN', b'OSGN', b'SHDR', b'STAT']:
        raise ValueError('unexpected shader chunks')
    start = offsets[3]
    length, model, words = struct.unpack_from('<III', dxbc, start + 4)
    if model != 0x40 or words * 4 != length or start + 8 + length != offsets[4]:
        raise ValueError('expected ps_4_0')
    return start, struct.unpack_from(f'<{words}I', dxbc, start + 8)


def instructions(words):
    i = 2
    while i < len(words):
        length = (words[i] >> 24) & 127
        if not length or i + length > len(words):
            raise ValueError('bad shader instruction length')
        yield i, words[i]
        i += length


def compile_guard(ssdo, out):
    # Quality changes the shadow taps only, after the early return.
    subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                    '/D', f'USE_SSDO={ssdo}', '/D', 'SHADOWED=1', '/D', 'SRP_POINT_FACE=1',
                    '/Fo', windows(out), windows(SOURCE)], check=True, stdout=subprocess.DEVNULL)
    _, words = program(out.read_bytes())
    ops = instructions(words)
    temps = next(i for i, op in ops if op == DCL_TEMPS)
    end = next(i for i, op in ops if op == ENDIF)
    # The only exit in the prefix must write zero to both additive targets.
    black = tuple(w for target in (0, 1) for w in (0x08000036, 0x001020f2, target, 0x4002, 0, 0, 0, 0))
    if words[end-17:end] != (*black, RET):
        raise ValueError('expected a return of black before the first endif')
    return words[2:temps+2], words[temps+2:end+1]


def guarded(blob, declarations, guard):
    start = 4 + 264 * struct.unpack_from('<I', blob)[0]
    dxbc = bytearray(blob[start:])
    chunk, words = program(dxbc)
    # The map dispatch also reads cb1[18] (weather) and uses one extra
    # temporary. Everything else, including all binding slots, must match.
    expected = list(declarations)
    if expected[4:8] != [0x04000059, 0x00208e46, 1, 15]:
        raise ValueError('expected static_globals in cb1')
    expected[7] = 19
    expected[-1] += 1
    first = 2 + len(expected)
    if words[2:first] != tuple(expected):
        raise ValueError('lighting pack declarations differ from the receiver test')

    insert = chunk + 8 + first * 4
    dxbc[insert:insert] = struct.pack(f'<{len(guard)}I', *guard)
    # Grow the container and SHDR, moving only the trailing STAT chunk.
    struct.pack_into('<I', dxbc, 24, len(dxbc))
    size = len(words) + len(guard)
    struct.pack_into('<I', dxbc, 32 + 4 * 4, chunk + 8 + size * 4)
    struct.pack_into('<I', dxbc, chunk + 4, size * 4)
    struct.pack_into('<I', dxbc, chunk + 12, size)
    dxbc[4:20] = checksum(dxbc)
    return blob[:start] + dxbc


def update(work, programs):
    """Guard the joined program before adding the per-body read skips."""
    guards = [compile_guard(ssdo, work / 'face.dxbc') for ssdo in (0, 1)]
    for quality, ssdo in itertools.product(range(4), range(2)):
        path = FAMILY + f'____{quality}_{ssdo}' + '_' * 19 + '1' + '_' * 40
        programs[path] = guarded(programs[path], *guards[ssdo])
