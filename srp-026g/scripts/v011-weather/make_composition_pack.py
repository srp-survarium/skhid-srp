"""Compile the 0.11e composition for the stock renderer's full set of shader keys."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

SHADERS = Path(__file__).resolve().parents[2] / 'shaders'
FAMILY = 'composition_v011w'
STOCK = 'shaders/sm_4_0/composition.ps/'
MASK = ['CONFIG_TDIFFUSE', 'CONFIG_TFRESNEL', 'CONFIG_TNORMAL', 'GLOBAL_LIGHTING_QUALITY',
        'GLOBAL_SHADOWMAP_QUALITY']


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def build(db, tmp):
    """Use the upstream shadow texture. The alpha sun has no SSDO term."""
    grab = os.environ.get('DBGRAB', SHADERS.parents[1] / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    subprocess.run([grab, db, 'get', STOCK, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
    prefix = STOCK.replace('/', '__')
    source = SHADERS / 'v011w' / (FAMILY + '.ps')
    variants = {}
    files = {}
    for stock in sorted((tmp / 'stock').glob(prefix + '*')):
        key = stock.name[len(prefix):]
        switches = (key[3], key[5], key[6])
        if switches not in variants:
            defines = []
            for name, value in zip(('LIGHTING_QUALITY', 'SUN', 'SSR'), switches):
                defines.extend(['/D', f'{name}={int(value)}'])
            dxbc = tmp / 'out.dxbc'
            subprocess.run([SHADERS / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0',
                            '/E', 'main', *defines, '/Fo', windows(dxbc), windows(source)], check=True)
            variants[switches] = dxbc.read_bytes()
        blob = stock.read_bytes()
        header = 4 + 264 * struct.unpack_from('<I', blob)[0]
        assert blob[header:header + 4] == b'DXBC'
        files[f'shaders/sm_4_0/{FAMILY}.ps/{key}'] = blob[:header] + variants[switches]
    assert len(variants) == 8 and len(files) == 64
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        files = build(args.stock_db, Path(work))
    args.out.mkdir()
    for name, blob in files.items():
        path = args.out / 'files' / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(blob)
    operations = [{'op': 'config_set', 'path': 'shaders/masks', 'values': {FAMILY: {'table': {'ps': MASK}}}}]
    operations.extend({'op': 'add_file', 'path': path} for path in files)
    manifest = {
        'format_version': 1, 'id': 'v011e-radar-composition', 'version': '4', 'target_build': '0.26g',
        'description': 'Vostok 0.11e sunlight, translucency and light resolve for 0.26g composition.',
        'operations': operations,
    }
    data = (json.dumps(manifest, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(data)
    data = pack_manifest.seal(args.out)
    print(hashlib.sha256(data).hexdigest(), args.out)


if __name__ == '__main__':
    main()
