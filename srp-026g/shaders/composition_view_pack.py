#!/usr/bin/env python3
"""Share the view direction between sun lighting and the final specular tint.

    composition_view_pack.py <stock resources.db> <three-maps-021-lighting folder> <out>

Apply the same SM4 edit on the 60 native and four adapted composition
programs. Preserve all weather selectors and constants.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, LIGHTING, STOCK_DB, listed_pack

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, dest, float_bits, ins, scalar, value  # noqa: E402

PREFIX = 'shaders/sm_4_0/composition.ps/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def change(base, key):
    """Use one view direction for the sun BRDF and the final specular tint.
    r0.xyz holds the position. r8 is the tint's direction temporary, free
    from the sun mask sample to the final use. The earlier weather bodies
    use the reciprocal length again in a fused half-vector calculation.
    """
    if key[3] != '3' or key[5] != '1':
        return base
    program = Program(base)
    code = program.ops

    def xyz(reg):
        return [0x100246, reg]

    def neg(reg):
        return [0x80100246, 0x41, reg]

    def wwww(reg):
        return [0x100ff6, reg]

    def length_sq(reg):
        return ins(16, dest(reg, 8), xyz(0), xyz(0))

    def normalize(reg):
        return [length_sq(0), ins(68, dest(0, 8), scalar(0, 3)),
                ins(56, dest(reg, 7), wwww(0), xyz(0))]

    # The mask sample dominates the sun branch and all profile decisions.
    mask, = [i for i, op in enumerate(code) if op[:3] == [0x0b000048, *dest(4, 15)] and op[6] == 6]
    *profiles, sun, tint = [i for i, op in enumerate(code) if op == length_sq(0)]
    if (len(profiles) not in (0, 18) or mask >= (profiles or [sun])[0]
            or any(8 in op for op in code[mask:tint])):
        raise ValueError('unexpected lifetime of the tint temporary')
    if (code[tint:tint + 3] != normalize(8)
            or code[tint + 3] != ins(0x2010, dest(0, 8), xyz(1), neg(8))):
        raise ValueError('unexpected specular tint')
    del code[tint:tint + 3]

    # The native arm uses -position / max(length(position), 1e-5).
    native = [length_sq(0), ins(75, dest(0, 8), scalar(0, 3)),
              ins(52, dest(0, 8), scalar(0, 3), value(float_bits(1.e-5))),
              ins(14, dest(5, 7), neg(0), wwww(0))]
    if code[sun:sun + 4] != native or code[sun + 4][:3] != [0x08002038, *dest(0, 8)]:
        raise ValueError('unexpected native sun direction')
    code[sun:sun + 4] = [ins(54, dest(5, 7), neg(8))]
    for i in reversed(profiles):
        half = ins(50, dest(6, 7), neg(0), wwww(0), [0x80208246, 0x41, 0, 0])
        if (code[i:i + 3] != normalize(5) or code[i + 10] != half
                or code[i + 11][:3] != [0x07000010, *dest(0, 8)]):
            raise ValueError('unexpected earlier sun direction')
        code[i + 10][7] = 8  # use r8.wwww instead of r0.wwww
        code[i:i + 3] = [ins(54, dest(5, 7), xyz(8))]

    # Clamp the squared length at the square of the existing guard.
    code[mask + 1:mask + 1] = [
        length_sq(8),
        ins(52, dest(8, 8), scalar(8, 3), value(float_bits(1.e-10))),
        ins(68, dest(8, 8), scalar(8, 3)),
        ins(56, dest(8, 7), wwww(8), xyz(0)),
    ]
    return program.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    pack = listed_pack(args.lighting, LIGHTING)
    installed = {op['path']: op['base_sha256'] for op in pack['operations']
                 if op['op'] == 'replace_file' and op['path'].startswith(PREFIX)}
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)
        files = sorted(Path(tmp).iterdir())
        if len(files) != 64 or len(installed) != 4:
            parser.error('unexpected composition coverage')
        for file in files:
            key = file.name.split('__', 3)[-1]
            path = PREFIX + key
            base = file.read_bytes()
            if path in installed:
                if sha(base) != installed.pop(path):
                    parser.error(f'{path}: wrong lighting base')
                base = (args.lighting / 'files' / path).read_bytes()
            try:
                blob = change(base, key)
            except ValueError as exc:
                parser.error(f'{path}: {exc}')
            if blob != base:
                outputs[path] = blob
                operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if installed or len(outputs) != 16:
        parser.error(f'unexpected composition coverage, {len(outputs)} changed')
    pack = {
        'format_version': 1, 'id': 'composition-view', 'version': '1', 'target_build': '0.26g',
        'description': 'Share the view direction between sun lighting and the final specular tint. Built by srp-026g/shaders/composition_view_pack.py. '
                       'SHA-256 of all 16 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [LIGHTING], 'operations': operations,
    }
    for path, data in outputs.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
