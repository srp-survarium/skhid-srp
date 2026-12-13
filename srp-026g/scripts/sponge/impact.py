#!/usr/bin/env python3
"""Build sponge@6 from sponge@5 (make_pack.py) and stock 0.26g sound assets.

python3 -I impact.py --base <packs>/sponge-5 --stock <extracted stock> --out <packs>/sponge-6
Uses ffmpeg 8.1.2 with libvorbis. The sound is a mono positional effect at the cloud.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

spec = importlib.util.spec_from_file_location('music_pack', HERE.parent / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)

BASE = 'e77056c4fa728d2519291dc201304370e558dd155b966e060509daec4f4f23be'
CONFIG = 'gameplay/items/artefacts/artefact_sponge.options'
BURST = 'artefacts/sponge_burst'
ATTACK = 'sounds/single/weapons/f1/f1_base_01.high.ogg'
GAS = 'sounds/single/anomalies/gas_anomaly/gas_anomaly_hit'
STOCK = {
    ATTACK: '529ff9476e639f60b463ce19f62e6251e136555d233fdd1368f9a6b250651080',
    GAS + '.high.ogg': '56c1fd807cafde7c4a202e832c5257048b517d780f6c68054657b21fda27018e',
    GAS + '.raw_options': '92381da09c355b96c1243e1498ceb749ff4ff976249a6e47d412f98780cffa4e',
}


def sound(stock):
    for path, digest in STOCK.items():
        music.read(stock, path, digest)
    # A short, pitched-down pop without the deep boom or distant layers. A flutter
    # on the gas anomaly hisses over it, with an unmodulated high end fading last.
    mix = (
        '[0:a]atrim=end=0.32,asetrate=32500,aresample=44100,highpass=f=180,lowpass=f=1250,'
        'volume=2,asoftclip=type=tanh:threshold=0.55,afade=t=out:st=0.09:d=0.32[pop];'
        '[1:a]asplit[wet][air];'
        '[wet]asetrate=36600,aresample=44100,highpass=f=350,tremolo=f=17:d=0.65,volume=1.5[gas];'
        '[air]highpass=f=2650,adelay=55:all=1[hiss];'
        '[pop][gas][hiss]amix=inputs=3:normalize=0,alimiter=limit=0.66:level=false:latency=true,'
        'afade=t=out:st=1.65:d=0.8,atrim=end=2.45'
    )
    ogg = music.ffmpeg(['-v', 'error', '-i', str(stock / ATTACK), '-i', str(stock / (GAS + '.high.ogg')),
                        '-filter_complex', mix, '-ac', '1', '-ar', '44100', '-c:a', 'libvorbis', '-q:a', '4',
                        '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                        '-f', 'ogg', 'pipe:1'], b'').stdout
    single = 'sounds/single/' + BURST
    return {
        single + '.high.ogg': ogg,
        single + '.high.rms': music.rms_cache(ogg),
        single + '.raw_options': (stock / (GAS + '.raw_options')).read_bytes(),
        'sounds/collections/' + BURST + '.sound_collection': bcw.dump({'collection': {
            'cyclic_repeat_from_sound': 0, 'type': 'random', 'dont_repeat_sound_successively': False,
            'sound_items': [{'filename': BURST}],
        }}),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('base', 'stock', 'out'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    pack = json.loads(music.read(args.base, 'pack.json', BASE))
    config = bcw.load(args.base / 'files' / CONFIG)
    data = config['data']
    for key in ('safe_time', 'ttl_ms', 'explode_on_contact'):
        del data[key]
    zone = data['active']['damage_zone']
    zone.update(activated_sound=BURST, activated_sound_resource_id=258)  # sound collection
    assets = sound(args.stock)
    pack['version'] = '6'
    pack['description'] = 'Keeper Sponge, contact only, with a positional gas burst'
    pack['notes'] = ['scripts/sponge/impact.py from sponge@5', BASE] + [
        f'{path} {music.sha256(blob)}' for path, blob in sorted(assets.items())
    ]
    # The client localization tables are the source for every language.
    pack['operations'] = [op for op in pack['operations'] if op['op'] != 'localization_add']
    pack['operations'].extend({'op': 'add_file', 'path': path} for path in sorted(assets))
    args.out.mkdir()
    shutil.copytree(args.base / 'files', args.out / 'files')
    for path, blob in {CONFIG: bcw.dump(config), **assets}.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(manifest)
    print(f'pack\tsponge@6\t{music.sha256(manifest)}\t{pack["description"]} (scripts/sponge/impact.py)')


if __name__ == '__main__':
    main()
