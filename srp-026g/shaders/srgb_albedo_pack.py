#!/usr/bin/env python3
"""Build the shader side of patch 427. Install the two together.

    srgb_albedo_pack.py <stock resources.db> <content packs folder> <new pack folder>

Apply the same local SM4 substitution to the stock and adapted material
writers, the three composition families and skin, as the packs of LAYERS
leave them (skin-scattering's table, parallax-near's and static-detail's
G-buffer writers among them). The decals (decal_base.ps, deferred_decal.ps)
keep the game's programs: they blend into the texels as they are stored. Terrain, the editor view
and the no-material fallback need their own conversions. Compile those from
recovered source, terrain with terrain-detail's single detail lookup.
"""
import argparse
import functools
import json
from pathlib import Path
import sys

from gbuffer_inputs import installed, sha
from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import OUTPUT, Program, dest, float_bits, ins, resources, reswizzled, store, uint, vector  # noqa: E402

WRITERS = {'gbuffer_pass.ps': 9058}
READERS = {'composition.ps': 64, 'composition_v011w.ps': 64, 'composition_v044a.ps': 64,
           'subsurface_scattering.ps': 34}
SOURCES = {'terrain_gbuffer_pass.ps': 60, 'gbuffer_nomaterial_pass.ps': 30, 'view_mode.ps': 1}
EXPECTED = WRITERS | READERS | SOURCES
LAYERS = (
    'three-maps-021-lighting', 'v021d-material-visibility', 'v021d-vertex-blend',
    'v021d-vertex-blend-normal-off', 'v021d-vertex-blend-normal-on', 'v021d-vertex-alpha',
    'v021d-vertex-alpha-parallax', 'v021d-vertex-blend-consider-off', 'v021d-vertex-blend-parallax',
    'london-v042', 'composition-v044a', 'v011e-radar-composition', 'weapon-decal-uv', 'skin-scattering',
    'terrain-detail', 'parallax-near', 'static-detail', 'olta-coverage',
)
# Includes register allocation, weather joins and baked weapon channels.
# Check the entire input set before relying on the lifetimes of the SM4 temporaries.
INPUTS = '3a4111e7935ca7ef7a190ab41ce91a33aec2be7f6793e267d24fd7c74a7564a7'
# The defines a compiled family takes besides the conversions': terrain-detail's (installed under it).
LAYERED = {'terrain_gbuffer_pass.ps': [('SRP_TERRAIN_SINGLE_DETAIL', '1')]}


def adjust(p, field, delta):
    stats = p.chunks[b'STAT']
    store(stats, 4 * field, uint(stats, 4 * field) + delta)


def lanes(operand):
    return [(operand[0] >> (4 + 2 * i)) & 3 for i in range(4)]


def writer(p):
    # log2, mul, exp2, mad -> mov o1.xyz, original linear source.
    # The second exponent in some weapon programs is for atlas coordinates.
    # Require the whole conversion, including the target and its write mask.
    end, = [i for i, op in enumerate(p.ops) if float_bits(-0.055) in op]
    log, mul, exp, mad = p.ops[end-3:end+1]
    result = log[1:3]
    src = log[3:]
    mask = (result[0] >> 4) & 15
    components = [i for i in range(4) if mask & (1 << i)]
    if (log != ins(47, result, src) or (src[0] & 15) != 6 or
            result != dest(result[1], mask) or len(components) != 3):
        raise ValueError('unexpected linear colour')
    # The exp2 result can occupy e.g. xzw. The MAD extracts those
    # channels. Carry the original abs modifier and source swizzle through it.
    read = mul[3:5]
    factors = vector(*(1 / 2.4 if i in components else 0 for i in range(4)))
    select = mad[3:5]
    if (mul != ins(56, result, read, factors) or exp != ins(25, result, read) or
            read[1] != result[1] or select[1] != result[1] or
            any(lanes(read)[i] != i for i in components) or lanes(select)[:3] != components or
            mad != ins(50, dest(1, 7, OUTPUT), select, vector(1.055, 1.055, 1.055, 0),
                       vector(-0.055, -0.055, -0.055, 0))):
        raise ValueError('unexpected albedo encode')
    swizzle = ''.join('xyzw'[lanes(src)[i]] for i in components)
    p.ops[end-3:end+1] = [ins(54, dest(1, 7, OUTPUT), reswizzled(src, swizzle))]
    adjust(p, 4, -4)   # FloatInstructionCount
    adjust(p, 19, 1)   # MovInstructionCount

    # Put the sRGB view first. WineD3D's GL path decides whether to encode
    # from RTV 0. Both declarations are float4. Only the destinations change,
    # including alpha, with no moves or extra shader work. All output operands
    # here are first operands (checked across the pinned corpus).
    if [op for op in p.ops if op[0] & 2047 == 101] != [
            ins(101, dest(i, 15, OUTPUT)) for i in range(3)]:
        raise ValueError('unexpected render target declarations')
    masks = [0, 0, 0]
    for op in p.ops:
        if len(op) < 3 or (op[1] & 0xFFFFFF0F) != 0x102002 or op[0] & 2047 == 101:
            continue
        slot, mask = op[2], (op[1] >> 4) & 15
        if slot >= len(masks) or masks[slot] & mask:
            raise ValueError('unexpected output write')
        masks[slot] |= mask
        if slot < 2:
            op[2] = 1 - slot
    if masks != [15, 15, 15]:
        raise ValueError('incomplete target writes')


def reader(p):
    # The sRGB SRV gives the sample in linear space. Keep the profile
    # joins and any register move the old conversion also performed.
    slot, = [s for name, _, kind, s, count in resources(p.chunks[b'RDEF'])
             if name == 't_diffuse' and kind == 2 and count == 1]
    at, = [i - 4 for i, op in enumerate(p.ops) if float_bits(2.4) in op]
    sample = p.ops[at]
    r = sample[2]
    if (sample[0] != 0x0b000048 or sample[1:3] != dest(r, 15) or sample[5:7] != [0x107e46, slot]):
        raise ValueError('expected a diffuse sample')
    # Eight 0.11e programs put the decoded value into another
    # register's yzw, with x still live. The others use xyz in place.
    shifted = p.ops[at + 1][1] == dest(0, 14)[0]
    target = p.ops[at + 1][2]
    rgb = dest(target, 14 if shifted else 7)
    read = [0x100e56 if shifted else 0x100246, target]
    source = [0x80100906 if shifted else 0x80100246, 0x81, r]

    def constant(x):
        return vector(0, x, x, x) if shifted else vector(x, x, x, 0)

    if p.ops[at+1:at+6] != [
        ins(0, rgb, source, constant(0.055)),
        ins(56, rgb, read, constant(1 / 1.055)), ins(47, rgb, read),
        ins(56, rgb, read, constant(2.4)), ins(25, rgb, read),
    ]:
        raise ValueError('unexpected albedo decode')
    if shifted or target != r:
        p.ops[at+1:at+6] = [ins(54, rgb, [0x100906 if shifted else 0x100246, r])]
        adjust(p, 19, 1)
    else:
        del p.ops[at+1:at+6]
    adjust(p, 4, -5)


@functools.cache
def substitute(dx, change):
    p = Program(bytes(4) + dx)
    change(p)
    return p.finish()[4:]


def compiled(db, files):
    paths = [path for path in files if path.split('/')[2] in SOURCES]
    jobs = []
    for path in paths:
        _, _, family, key = path.split('/')
        defines = (db.registry.defines(family, key) + LAYERED.get(family, [])
                   + [('SRP_SRGB_ALBEDO', '1'), ('SRP_OLTA_COVERAGE', '1')])
        jobs.append((HERE / 'stock/sm_4_0' / family, 'ps_4_0', defines))
    out = {}
    for path, (program, error) in zip(paths, Fxc(4).map(jobs), strict=True):
        if error:
            raise ValueError(f'{path}: {error}')
        previous = Dxbc(files[path][dxbc_at(files[path]):])
        if any(previous.chunks[tag] != program.chunks[tag] for tag in ('ISGN', 'OSGN', 'RDEF')):
            raise ValueError(f'{path}: changed shader interface')
        out[path] = program.data
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    files = installed(db, args.packs, EXPECTED, LAYERS, INPUTS)
    programs = compiled(db, files)
    outputs, operations = {}, []
    for path, base in files.items():
        at = dxbc_at(base)
        family = path.split('/')[2]
        try:
            if family in SOURCES:
                dx = programs[path]
            else:
                dx = substitute(base[at:], writer if family in WRITERS else reader)
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        if dx == base[at:]:
            parser.error(f'{path}: unchanged program')
        outputs[path] = base[:at] + dx
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    pack = {
        'format_version': 1, 'id': 'srgb-albedo', 'version': '3', 'target_build': '0.26g',
        'description': 'Linear RGB at the hardware sRGB albedo views for patch 427. '
                       'Built by srp-026g/shaders/srgb_albedo_pack.py. '
                       f'SHA-256 of all {len(outputs)} resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    for path, data in outputs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
