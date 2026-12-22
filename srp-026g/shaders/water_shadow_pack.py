#!/usr/bin/env python3
"""Water's sun shadow and rain reads, one pack a define.

    water_shadow_pack.py --pack <water-skip|water-rain> <stock resources.db> <three-maps-021-lighting folder>
                         [--under <water-skip folder>] <out>

water-skip skips the shadow taps of cascades outside the receiver; water-rain skips
rain shadow reads outside their map and puddle rings under shelter. water-rain is
layered over water-skip (--under): its programs are compiled with both defines.

Build the 60 quality-3 water programs. Keep the 18 weather profiles on
the eight static-mesh programs and check the fog boundary on every join.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from post_blend_pack import HERE, LIGHTING, STOCK_DB, dxbc_at, listed_pack
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program  # noqa: E402

FAMILY = 'forward_water.ps'
PREFIX = f'shaders/sm_4_0/{FAMILY}/'
SOURCE = HERE / 'stock/sm_4_0' / FAMILY
SKIP = 'SRP_SKIP_OUTSIDE_WATER_SHADOWS'
# id: (defines, the pack it is layered over, version, description)
PACKS = {
    'water-skip': ([SKIP], None, '1', 'Water skips the shadow taps of cascades outside the receiver.'),
    'water-rain': ([SKIP, 'SRP_WATER_SKIP_SHELTER'], 'water-skip', '2',
                   'Skip rain shadow reads outside their map and puddle rings under shelter.'),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def interface(program):
    return [program.chunks[key] for key in ('ISGN', 'OSGN', 'RDEF')]


def with_weather(stock, installed, compiled):
    """The lighting adapter branches at the last 56 instructions before ret.
    The compiler must keep that whole native suffix, including its inputs.
    """
    base = Program(stock)
    live = Program(installed)
    trial = Program(stock[:dxbc_at(stock)] + compiled.data)
    if base.ops[-57:] != trial.ops[-57:] or base.ops[-1] != [0x0100003e]:
        raise ValueError('the native fog block changed')
    if base.ops[-57][:3] != [0x09000000, 0x00100072, 1]:
        raise ValueError('unexpected water fog boundary')
    if any(base.chunks[k] != live.chunks[k] for k in (b'ISGN', b'OSGN', b'RDEF')):
        raise ValueError('lighting adapter changed the program interface')
    temps = next(i for i, op in enumerate(base.ops) if op[0] == 0x02000068)
    live_temps = live.ops[temps]
    if live_temps != [0x02000068, base.ops[temps][1] + 4]:
        raise ValueError('expected three fog scratch registers and one profile')
    if (base.ops[:temps] != live.ops[:temps] or
            base.ops[temps + 1:-57] != live.ops[temps + 1:len(base.ops) - 57]):
        raise ValueError('the lighting adapter changed more than fog')
    tail = live.ops[len(base.ops) - 57:]
    if tail[0][0] != 0x08000018 or sum(op[0] == 0x08000018 for op in tail) != 18:
        raise ValueError('expected the installed weather selection')
    if trial.ops[temps][0] != 0x02000068 or trial.ops[temps][1] > base.ops[temps][1]:
        raise ValueError('the new water program would use a fog scratch register')
    trial.header = live.header
    trial.ops[temps] = live_temps
    trial.ops[-57:] = tail
    return trial.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pack', choices=PACKS, required=True)
    parser.add_argument('stock', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('--under', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    defines_on, under_id, version, description = PACKS[args.pack]
    if (args.under is None) != (under_id is None):
        parser.error(f'{args.pack}: --under <{under_id} folder>' if under_id else f'{args.pack} has no --under')
    under = {}
    if under_id:
        for op in listed_pack(args.under, under_id)['operations']:
            under[op['path']] = op, args.under / 'files' / op['path']
    lighting = listed_pack(args.lighting, LIGHTING)
    installed = {op['path']: op for op in lighting['operations']
                 if op['op'] == 'replace_file' and op['path'].startswith(PREFIX)}
    db, compiler = Db(args.stock), Fxc(4)
    keys = [k for k in db.families[FAMILY] if k[1] == '3']
    if len(keys) != 60 or len(installed) != 8:
        parser.error('unexpected high shading quality water coverage')
    operations, outputs = [], {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([db.dbgrab, args.stock, 'get', PREFIX, tmp], check=True, stdout=subprocess.DEVNULL)
        jobs = []
        for key in keys:
            defines = db.registry.defines(FAMILY, key)
            jobs.extend([(SOURCE, 'ps_4_0', defines),
                         (SOURCE, 'ps_4_0', defines + [(define, '1') for define in defines_on])])
        programs = iter(compiler.map(jobs))
        for key in keys:
            path = PREFIX + key
            resource = (Path(tmp) / path.replace('/', '__')).read_bytes()
            shipped = Dxbc(resource[dxbc_at(resource):])
            stock, error = next(programs)
            if error or stock.data != shipped.data:
                parser.error(f'{key}: {error or "stock mismatch"}')
            trial, error = next(programs)
            if error or interface(trial) != interface(shipped):
                parser.error(f'{key}: {error or "signature or reflection change"}')
            if path in installed:
                if installed.pop(path)['base_sha256'] != sha(resource):
                    parser.error(f'{key}: unexpected lighting base')
                base = (args.lighting / 'files' / path).read_bytes()
                blob = with_weather(resource, base, trial)
            else:
                base = resource
                blob = resource[:dxbc_at(resource)] + trial.data
            if under_id:
                op, file = under.pop(path, (None, None))
                if op is None or op['op'] != 'replace_file' or op['base_sha256'] != sha(base):
                    parser.error(f'{key}: {under_id} is not over the program this one starts from')
                base = file.read_bytes()
            if blob == base:
                parser.error(f'{key}: unchanged')
            outputs[path] = blob
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    if installed or under:
        parser.error(f'unhandled water program in the lighting or {under_id} pack')
    pack = {
        'format_version': 1, 'id': args.pack, 'version': version, 'target_build': '0.26g',
        'description': description + ' Built by srp-026g/shaders/water_shadow_pack.py. '
                       'SHA-256 of all 60 resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': [LIGHTING] + ([under_id] if under_id else []), 'operations': operations,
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
