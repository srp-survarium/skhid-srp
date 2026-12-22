#!/usr/bin/env python3
"""Build the optional 0.26g filmic blend and meter.

    filmic_meter_pack.py <three-maps-021-lighting pack directory> <out>

Reuse the installed exposure profiles. The lighting pack supplies the per-map
coefficients, even at qualities that only support some profiles. The stock
DOF shader at quality 3 has no per-map exposure. The older filmic weather
draws with its own constants and separate programs.
"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from point_light_pack import HERE, LIGHTING, listed_pack, windows

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program  # noqa: E402

ROOT = 'shaders/sm_4_0/'
MASK = ['GLOBAL_POST_PROCESS_QUALITY', 'CONFIG_USE_BOKEH_DOF', 'CONFIG_USE_BOKEH_IMAGE']
PLAIN = '_' * 67
# These two lighting programs hold the 6- and 27-marker tables, respectively.
# Review the layout again if the lighting pack changes either program.
PROFILES = {
    0: ('0f3ecec071eb9ed63be56d6912c6f26d32792479fd3ee6fdd9d69a881af0dd2a', 6),
    3: ('9cfa285daedee0fd893b512f217de35a7d57d95b1591a25d271bbf81f8686fa9', 27),
}


def key(quality, mode):
    return '__' + str(quality) + '_' * 20 + mode + '_' * 42


def number(token):
    return struct.unpack('<f', struct.pack('<I', token))[0]


def rows(folder, quality):
    digest, count = PROFILES[quality]
    path = folder / 'files' / ROOT / 'complex_post_process_blend.ps' / key(quality, '00')
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f'{path} exposure profiles changed')
    ops = Program(data).ops
    groups = defaultdict(list)
    for i, op in enumerate(ops):
        # eq r2.x, cb1[18].w, marker followed by if_nz. Four reciprocal
        # profiles apply a radial lens term before the luminance read.
        if op[:-1] != [0x08000018, 0x100012, 2, 0x20803A, 1, 18, 0x4001]:
            continue
        marker = number(op[-1])
        start = i + 2
        vignette = 0.0
        if ops[start][0] & 2047 == 0:
            vignette = number(ops[start + 1][-1])
            start += 7
        if ops[start][0] & 2047 != 69 or ops[start + 11][0] & 2047 != 14:
            raise ValueError(f'{path} unexpected exposure at {marker}')
        # The reciprocal curves cap before the exposure divide. The
        # other ones cap after it. The negative markers' 0.21 curves
        # used exp, the others exp2. Express both in natural units.
        reciprocal = ops[start + 8][0] & 2047 == 51
        high = ops[start + (8 if reciprocal else 9)]
        low = number(ops[start + 1][7])
        coefficient = number(ops[start + 11][4])
        if marker >= 0:
            coefficient *= 0.6931471805599453
        groups[low, number(high[-1]), coefficient, vignette, reciprocal].append(marker)
    if sum(map(len, groups.values())) != count:
        raise ValueError(f'{path} unexpected marker count')
    for (low, high, coeff, falloff, reciprocal), markers in groups.items():
        test = ' || '.join(f'm == {marker:g}' for marker in markers)
        yield (f'    if ({test}) return curve({low:.10g}, {high:.10g}, {coeff:.10g}, '
               f'{falloff:.10g}, {str(reciprocal).lower()});')


def profiles(folder):
    listed_pack(folder, LIGHTING)
    return '\n'.join([
        'Curve selected_curve(float m)', '{',
        '#if GLOBAL_POST_PROCESS_QUALITY < 2',
        *rows(folder, 0),
        '#elif GLOBAL_POST_PROCESS_QUALITY == 2 || !CONFIG_USE_BOKEH_DOF',
        *rows(folder, 3),
        '#endif',
        '    return curve(0.05, 2, 4.5 * 0.69314718056, 0, false);',
        '}', '',
    ])


def compile_ps(tmp, source, defines):
    out = tmp / 'film.dxbc'
    cmd = [HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
           '/I', windows(HERE / 'sm_4_0'), '/I', windows(tmp), '/D', 'SRP_FILMIC=1',
           *(arg for d in defines for arg in ('/D', d)), '/Fo', windows(out), windows(HERE / source)]
    # The recovered common headers emit legacy half-conversion warnings.
    # Treat warnings in this option's new source as build failures.
    result = subprocess.run(cmd, capture_output=True, text=True)
    log = result.stdout + result.stderr
    if result.returncode or any('filmic_' in line and 'warning X' in line for line in log.splitlines()):
        sys.exit(log)
    return bytes(4) + out.read_bytes()


def build(tmp, lighting):
    (tmp / 'filmic_profiles.h').write_text(profiles(lighting))
    yield 'filmic_histogram', PLAIN, compile_ps(tmp, 'sm_4_0/filmic_histogram.ps', [])
    for mode, name in [('00', 'filmic_weather'), ('10', 'filmic_weather_dof'), ('11', 'filmic_weather_bokeh')]:
        flags = [f'{m}={x}' for m, x in zip(MASK[1:], mode, strict=True)]
        for q in range(4):
            args = [f'{MASK[0]}={q}', 'SRP_VIGNETTE_BRANCH=1', *flags]
            yield 'filmic_blend', key(q, mode), compile_ps(tmp, 'stock/sm_4_0/complex_post_process_blend.ps', args)
        yield name, PLAIN, compile_ps(tmp, 'v011w/complex_post_process_blend_v011w_026g.ps', ['TARGET_026G=1', *flags])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    with tempfile.TemporaryDirectory() as work:
        files = {f'{ROOT}{family}.ps/{suffix}': blob for family, suffix, blob in build(Path(work), args.lighting)}
    ops = [{'op': 'config_set', 'path': 'shaders/masks', 'values': {'filmic_blend': {'table': {'ps': MASK}}}}]
    for name, blob in files.items():
        path = args.out / 'files' / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(blob)
        ops.append({'op': 'add_file', 'path': name})
    manifest = {
        'format_version': 1, 'id': 'filmic-meter', 'version': '1', 'target_build': '0.26g',
        'description': 'Optional luminance tone curves and a trimmed 30-bin meter.',
        'operations': ops,
    }
    data = (json.dumps(manifest, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(data)
    print(hashlib.sha256(data).hexdigest(), args.out)


if __name__ == '__main__':
    main()
