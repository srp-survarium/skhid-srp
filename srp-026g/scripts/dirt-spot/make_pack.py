"""make_pack.py STOCK_DB OUT builds the pack dirt-spot-factor, for dirt-spot-albedo-1.json.

The Fort's dirt spot was made to multiply the lit frame: what it lets through
is its texture's linear value f. dirt-spot-albedo-1.json has it multiply the
wall's stored colour E, which leaves D(E f) / D(E) of the light (D the
curve's decode), about f squared. Read as UNORM the factor is the texture's
stored value t, f = D(t), and D(E t) / D(E) is f again to within a few
hundredths, as for Vostok 0.11e's sheets (scripts/v011-weather/make_decal_pack.py). The DDS
trailer controls the runtime view; every block and mip stays. No other
material draws this texture.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / 'v011-weather'), str(HERE.parent / 'research-mode')]
import bcw
from make_fog_pack import REPO, STOCK_DB_SHA

TEXTURE = 'textures/decal/decal_spot_multiply'


def build(stock_db, out):
    dbgrab = os.environ.get('DBGRAB', REPO / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations = []
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, stock_db, 'get', TEXTURE, tmp], check=True, stdout=subprocess.DEVNULL)
        for suffix in ('.dds', '.options'):
            path = TEXTURE + suffix
            data = (Path(tmp) / path.replace('/', '__')).read_bytes()
            if suffix == '.dds':
                changed = data[:-1] + b'\x00'
            else:
                options = bcw.loads(data)
                options['options']['srgb'] = 0
                changed = bcw.dump(options)
            if changed == data:
                sys.exit(f'{path} is read as UNORM already')
            target = out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(changed)
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(data).hexdigest()})
    pack = {
        'format_version': 1, 'id': 'dirt-spot-factor', 'version': '1', 'target_build': '0.26g',
        'description': "The factor of the Fort's dirt spot for the albedo pass.",
        'requires': [], 'base_db_sha256': STOCK_DB_SHA, 'operations': operations,
    }
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(hashlib.sha256(manifest.read_bytes()).hexdigest(), out)


if __name__ == '__main__':
    build(Path(sys.argv[1]), Path(sys.argv[2]))
