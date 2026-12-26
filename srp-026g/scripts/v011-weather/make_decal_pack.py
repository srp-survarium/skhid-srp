"""make_decal_pack.py ORIGINAL_DB OUT builds the multiply maps for v011w-materials-1.

0.11e multiplies these decals into lit colour. In 0.26g the factor is applied
to encoded albedo before composition decodes it. Keep the donor BC1 blocks
and sample the factor as UNORM. The DDS trailer controls the runtime view.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'research-mode')]
import bcw
from make_fog_pack import REPO, STOCK_DB_SHA

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

DECALS = {
    'decal_fire_bullet_damage': '0cc6e1eff7bb4d740fad6817a72fb9c3bcad85670032f865ad4237feb2fd2ddd',
    'decals_multiply_01': 'e6e816b8c89f92168225d6297ac8240a676dc747ac047a93c5da560c51096589',
    'decals_multiply_02': '0c04d1b1ba393fc0fb31f1ae479387c05e057dd51396a32e8817019eace1a0ef',
    'decals_multiply_03': '240bca0e35d0d25a57b5ba27927c62c366f80574efbf02061be1ae6cacd68e71',
    'decals_multiply_04': '466c68fc09d7e1a7f329186a4af1367c41333236311fe51e4bc0282036d318b1',
}
OPTIONS_SHA = '7b2180b296626209c22535d5320dac7c503e85975437364d2482ef518e9a9e75'


def build(original_db, out):
    dbgrab = os.environ.get('DBGRAB', REPO / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    files = out / 'files'
    target = files / 'textures/ported/v011w/decal'
    target.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, original_db, 'get', 'textures/decal/decal', tmp],
                       check=True, stdout=subprocess.DEVNULL)
        for name, digest in DECALS.items():
            src = Path(tmp) / ('textures__decal__' + name)
            dds = src.with_suffix('.dds').read_bytes()
            data = src.with_suffix('.options').read_bytes()
            if hashlib.sha256(dds).hexdigest() != digest or hashlib.sha256(data).hexdigest() != OPTIONS_SHA:
                sys.exit(f'{name} does not match 0.11e')
            options = bcw.loads(data)
            options['options']['srgb'] = 0
            (target / (name + '.options')).write_bytes(bcw.dump(options))
            (target / (name + '.dds')).write_bytes(dds[:-1] + b'\x00')
    pack = {
        'format_version': 1, 'id': 'v011e-radar-decals', 'version': '1',
        'target_build': '0.26g',
        'description': 'Vostok 0.11e multiply decals for the 0.26g albedo pass.',
        'requires': [], 'base_db_sha256': STOCK_DB_SHA,
        'operations': [{'op': 'add_file', 'path': p.relative_to(files).as_posix()}
                       for p in sorted(target.iterdir())],
    }
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(out)
    print(hashlib.sha256(manifest.read_bytes()).hexdigest(), out)


if __name__ == '__main__':
    build(Path(sys.argv[1]), Path(sys.argv[2]))
