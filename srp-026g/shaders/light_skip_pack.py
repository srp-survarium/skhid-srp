#!/usr/bin/env python3
"""Build light-skip: the local lights without their SSDO and shadow reads where they add nothing.

    tools/dev python3 srp-026g/shaders/light_skip_pack.py <stock resources.db> <lighting pack folder> \\
        <point-light-faces pack folder> <new pack folder>

A pixel whose diffuse and specular terms are both exactly 0 before the SSDO factor and the shadow
(the surface faces away from the light, or lies outside a spot's cone) keeps them through both, so
the reads are taken only where one of the terms is not 0 (`SRP_SKIP_UNLIT` in the sources). The
32 programs that take such reads:

  point, spot       12 each (shadowed, or SSDO): the installed program is three-maps-021-lighting's
                    (point-light-faces' for a shadowed point): a 0.21 body for each weather marker,
                    then the 0.26g body. The 0.26g body, which must be the stock one, is replaced
                    by the source's with the skip; a shadowed 0.21 body (0.21d's bytecode, pinned
                    below) gets the same test around its shadow lookup.
  obb, plane spot   4 each (shadowed): the stock blob's include records with the new program.

Everything else of the installed programs (reflection, declarations, the receiver test, the marker
tests) stays as it is. No program is written that light_skip_proof.py cannot show to draw what the
installed one draws.
"""
import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402
from light_skip_proof import same  # noqa: E402
from point_light_pack import DCL_TEMPS, ENDIF, LIGHTING, instructions, listed_pack, program, windows  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[2] / 'release'))
import pack_manifest  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'
IF, IF_NZ, SAMPLE_C_LZ = 0x1f, 0x0304001f, 0x47
# The shadow lookup of each shadowed 0.21 body, by the SHA-256 of the body's words: its first and its
# last instruction. Before the first, r0.y is the diffuse term and r0.x the specular one; the last
# multiplies both by the shadow; nothing else the lookup writes is read after it.
DONOR_SHADOW = {
    # point: 4 taps without and with the SSDO bindings, 16 taps
    'e96b3173b2364f907abbb4da0a97e65a98dc58b423d24994e4b32573341a87ae': (85, 119),
    'a7ad90a0fb283655710b4ff81a66ef424f1de31ed11719246d977887f4ea8f27': (85, 119),
    '3cf1034d6ee19a1340224b603896de02c793ab8e44ff791ec7fc7b5ee38a5db2': (85, 154),
    'a6bf9dd62759871974397edddb5af697d86a501db803a4c98146c25b0e7fa5d0': (85, 154),
    # spot
    '06057ec4705b67a196259f36f7cae266437f772ca3a04104f7ae5d865e0a1b5c': (99, 135),
    '95267e5b3aaad1f112f3c76bdbaeaecc96dea39709d004127f5387d072b1734f': (99, 135),
    '7be9472113338b7548240271b47c4103f3d8cebe94acad803045d21c629615d3': (99, 170),
    'ffd17c90d8cdf981274e1a24336118a6244e7e67f8ff44b00102a38a696ff008': (99, 170),
}
POSITIONAL = ('point', 'spot')


def permutation(quality, ssdo, shadowed):
    return f'____{quality}_{ssdo}' + '_' * 19 + f'{shadowed}' + '_' * 40


def compiled(work, source, defines):
    out = work / 'out.dxbc'
    subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                    *itertools.chain.from_iterable(('/D', d) for d in defines),
                    '/Fo', windows(out), windows(source)], check=True, stdout=subprocess.DEVNULL)
    return out.read_bytes()


def records(blob):
    """Length of a stored program's include records, before its DXBC."""
    return 4 + 264 * struct.unpack_from('<I', blob)[0]


def body(dxbc):
    """A compiled program as (chunk bytes before SHDR, declarations up to dcl_temps, its count, the rest)."""
    start, words = program(dxbc)
    temps = next(i for i, op in instructions(words) if op == DCL_TEMPS)
    return dxbc[32 + 5 * 4:start], words[2:temps], words[temps + 1], words[temps + 2:]


def skip_test(scratch):
    """`if ( r0.y != 0 || r0.x != 0 )` on a free register."""
    return [0x07000039, 0x00100012, scratch, 0x0010001a, 0, 0x00004001, 0,     # ne scratch.x, r0.y, 0
            0x07000039, 0x00100022, scratch, 0x0010000a, 0, 0x00004001, 0,     # ne scratch.y, r0.x, 0
            0x0700003c, 0x00100012, scratch, 0x0010000a, scratch, 0x0010001a, scratch,  # or .x, .x, .y
            IF_NZ, 0x0010000a, scratch]


def marked(words):
    """The words up to the 0.26g body, each 0.21 body with the skip around its shadow lookup."""
    out, at, bodies = [], 2, 0
    ops = [i for i, _ in instructions(words)] + [len(words)]
    while at < len(words):
        # eq scratch.x, atmosphere_parameters3.w, marker; if_nz scratch.x
        if words[at:at + 2] == (0x08000018, 0x00100012) and words[at + 3:at + 7] == (0x0020803a, 1, 18, 0x00004001) \
                and words[at + 8:at + 10] == (IF_NZ, 0x0010000a) and words[at + 2] == words[at + 10]:
            scratch, start, depth = words[at + 2], at + 11, 1
            inside = [i for i in ops if i >= start]
            for n, i in enumerate(inside):
                depth += (words[i] & 0x7ff == IF) - (words[i] == ENDIF)
                if not depth:
                    break
            first, last = DONOR_SHADOW[hashlib.sha256(struct.pack(f'<{i - start}I', *words[start:i])).hexdigest()]
            out += words[at:inside[first]] + tuple(skip_test(scratch)) + words[inside[first]:inside[last + 1]]
            out += (ENDIF,) + words[inside[last + 1]:inside[n + 1]]
            at, bodies = inside[n + 1], bodies + 1
        else:
            end = ops[ops.index(at) + 1]
            out += words[at:end]
            at = end
    if not bodies:
        raise ValueError('no 0.21 body')
    return out


def layered(installed, stock, off, on, shadowed):
    """The installed program with its 0.26g body, the stock one, replaced by the source's with the skip."""
    if off != stock[records(stock):]:
        raise ValueError('the source without the skip is not the stock program')
    return replace_native(installed, off, on, guard_profiles=shadowed)


def replace_native(installed, off, on, *, guard_profiles=False):
    """Replace the exact native tail. Only light-skip also guards the earlier profiles."""
    start = records(installed)
    dxbc = installed[start:]
    chunk, words = program(dxbc)
    (reflection, declarations, _, old), (new_reflection, new_declarations, new_temps, new) = body(off), body(on)
    if (reflection, declarations) != (new_reflection, new_declarations):
        raise ValueError('the edit changes more than the code')
    if words[-len(old):] != old:
        raise ValueError('the installed program does not end with the expected native code')
    head = words[:-len(old)]
    updated = list(words[:2]) + (marked(head) if guard_profiles else list(head[2:]))
    temps = next(i for i, op in instructions(updated) if op == DCL_TEMPS)
    updated[temps + 1] = max(updated[temps + 1], new_temps)
    updated += new
    updated[1] = len(updated)
    # Replace SHDR; only the trailing STAT chunk moves.
    end = chunk + 8 + len(words) * 4
    result = bytearray(dxbc[:chunk + 8] + struct.pack(f'<{len(updated)}I', *updated) + dxbc[end:])
    struct.pack_into('<I', result, 24, len(result))
    struct.pack_into('<I', result, 32 + 4 * 4, chunk + 8 + len(updated) * 4)
    struct.pack_into('<I', result, chunk + 4, len(updated) * 4)
    result[4:20] = checksum(result)
    program(result)
    return installed[:start] + result


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('faces', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    requires = [listed_pack(args.lighting, LIGHTING)['id'], listed_pack(args.faces, 'point-light-faces')['id']]
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations = []
    blobs = hashlib.sha256()
    taken = skipped = 0
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', 'light_accumulator.ps/', work / 'stock'],
                       check=True, stdout=subprocess.DEVNULL)
        for family in ('point', 'spot', 'obb', 'plane_spot'):
            source = HERE / f'sm_4_0/{family}_light_accumulator.ps'
            folder = f'shaders/sm_4_0/{family}_light_accumulator.ps/'
            positional = family in POSITIONAL
            for quality, ssdo, shadowed in itertools.product(range(4), range(2) if positional else '_', range(2)):
                if not shadowed and ssdo != 1:
                    continue
                path = folder + permutation(quality, ssdo, shadowed)
                stock = (work / 'stock' / path.replace('/', '__')).read_bytes()
                defines = [f'SHADOW_QUALITY={quality}', f'SHADOWED={shadowed}'] + [f'USE_SSDO={ssdo}'] * positional
                off, on = (compiled(work, source, defines + [f'SRP_SKIP_UNLIT={skip}']) for skip in (0, 1))
                try:
                    if positional:
                        installed = ((args.faces if family == 'point' and shadowed else args.lighting) / 'files' / path).read_bytes()
                        blob = layered(installed, stock, off, on, shadowed)
                    else:
                        installed = stock
                        if off != stock[records(stock):]:
                            raise ValueError('the source without the skip is not the stock program')
                        blob = stock[:records(stock)] + on
                    paths = same(installed, blob)
                except ValueError as error:
                    parser.error(f'{path}: {error}')
                taken, skipped = taken + paths[0], skipped + paths[1]
                target = args.out / 'files' / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(blob)
                blobs.update(blob)
                operations.append({'op': 'replace_file', 'path': path,
                                   'base_sha256': hashlib.sha256(installed).hexdigest()})
    pack = {
        'format_version': 1, 'id': 'light-skip', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The local lights without their SSDO and shadow reads where they add nothing. Built by '
                       f'srp-026g/shaders/light_skip_pack.py. SHA-256 of the {len(operations)} blobs in order '
                       + blobs.hexdigest(),
        'requires': requires,
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{len(operations)} programs: {taken} paths the same with the reads taken, {skipped} the same where both terms are 0')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
