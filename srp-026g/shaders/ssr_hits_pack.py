#!/usr/bin/env python3
"""Build the 0.26g ssr-hits shaders as the resource-porter pack ssr-hits.

    tools/dev python3 srp-026g/shaders/ssr_hits_pack.py <stock resources.db> <new pack folder>

Every program keeps the stock blob's include records.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

from recover import Dxbc, closure

HERE = Path(__file__).resolve().parent
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '1'
# File, permutation, original blob SHA-256, preprocessor arguments.
PROGRAMS = [
    ('ssr_mirror_reflection.ps', '_' * 67, 'c5d7f610fea6349fd6b70f84fac9229125344a3ebb00d172c30d590357324622', []),
    ('ssr_apply.ps', '_' * 67, '6885df322672da6527c78e7a01bc9a1e7d5deb6a6fc4a775d4445b83b17334ce', []),
]


def hits(source):
    """The two sides of one filter. Keep the recovered shaders as the reference."""
    if source.name == 'ssr_mirror_reflection.ps':
        edits = [
            # The first step on a distant grazing plane can be less than
            # the one metre thickness test and project into the same pixel.
            ('trace( float3 start, float3 ray )',
             'trace( float3 start, float3 ray, float2 origin )'),
            ('trace_result\tresult;',
             'trace_result\tresult;\n\tuint2 size;\n\tt_position.GetDimensions( size.x, size.y );'),
            ('reflected*ray_length );', 'reflected*ray_length, input.uv );'),
            ('depth < p.z &&', 'any( uint2( uv*size ) != uint2( origin*size ) ) && depth < p.z &&'),
            ('project( start + ray );\n\tresult.valid\t= true;', '0;\n\tresult.valid\t= false;'),
            # Premultiply by the same weight written to the R8 target. A
            # bilinear tap can mix four neighbours, some of them invalid.
            ('output.weight\t= facing*fade;',
             'output.weight\t= round( facing*fade*smoothstep( 0, 0.15f, 1 - tc.y )*255 )/255;\n'
             '\t\toutput.color *= output.weight;'),
        ]
    else:
        edits = [
            # After the normal's ddx/ddy. A zero blend factor preserves
            # generic1 even when some neighbours saw a valid reflection.
            ('float2\tbrdf\t', '[branch] if ( validation == 0 || mask == 0 ) return 0;\n\tfloat2\tbrdf\t'),
            ('weights\t\t\t+= weight;',
             'weights\t\t\t+= weight*t_validation_mask.SampleLevel( s_material1, uv, 0 ).x;'),
        ]
    text = source.read_text()
    for before, after in edits:
        if text.count(before) != 1:
            raise ValueError(f'{source}: expected one {before!r}')
        text = text.replace(before, after)
    return text


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    blobs = {}
    operations = []
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for name, permutation, digest, defines in PROGRAMS:
            resource = f'shaders/sm_4_0/{name}/{permutation}'
            subprocess.run([dbgrab, args.stock_db, 'get', resource, tmp], check=True, stdout=subprocess.DEVNULL)
            stock = (tmp / resource.replace('/', '__')).read_bytes()
            if hashlib.sha256(stock).hexdigest() != digest:
                parser.error(f'unexpected 0.26g {name}')
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]
            assert stock[header:header + 4] == b'DXBC'
            source = HERE / 'stock/sm_4_0' / name
            for path, data in closure(source).items():
                (tmp / path.name).write_bytes(data)
            shader = tmp / name
            shader.write_text(hits(source))
            dxbc = tmp / f'{name}.dxbc'
            subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main', *defines,
                            '/Fo', windows(dxbc), windows(shader)], check=True, stdout=subprocess.DEVNULL)
            original = Dxbc(stock[header:])
            built = Dxbc(dxbc.read_bytes())
            if any(original.chunks[k] != built.chunks[k] for k in ('RDEF', 'ISGN', 'OSGN')):
                parser.error(f'{name}: changed resource or signature')
            blobs[resource] = stock[:header] + built.data
            operations.append({'op': 'replace_file', 'path': resource, 'base_sha256': digest})
    pack = {
        'format_version': 1, 'id': 'ssr-hits', 'version': VERSION, 'target_build': '0.26g',
        'description': 'Reject missed reflection rays and normalize the blur by valid weight. '
                       'Built by srp-026g/shaders/ssr_hits_pack.py. SHA-256 '
                       + ', '.join(hashlib.sha256(blob).hexdigest() for blob in blobs.values()),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    for resource, blob in blobs.items():
        target = args.out / 'files' / resource
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
