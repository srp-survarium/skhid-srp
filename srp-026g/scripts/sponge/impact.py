#!/usr/bin/env python3
"""Build sponge@7 from an existing sponge@6 and stock 0.26g sound assets.

python3 -I impact.py --base <packs>/sponge-6 --stock <extracted stock> --out <packs>/sponge-7
make_pack.py calls write_pack directly for a fresh build from donor assets.
Uses ffmpeg 8.1.2 with libvorbis. The sound is a mono positional effect at the cloud.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402
sys.path.insert(0, str(HERE.parent / 'artefact-hunt'))
import dxt  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

spec = importlib.util.spec_from_file_location('music_pack', HERE.parent / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)

BASE = '0e6348945038f6d104e1b0359fafbbc9bd3104fe0c18b42ac4e6f87aa98ffd65'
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
    # The two hiss layers together are as loud as the gas anomaly's own hit, the
    # recording they are made of and whose spatial settings the sound has: above
    # 2.65 kHz -21.5 dB RMS against its -20.8 (sponge@6, at 1.5 and 1: -17.1).
    mix = (
        '[0:a]atrim=end=0.32,asetrate=32500,aresample=44100,highpass=f=180,lowpass=f=1250,'
        'volume=2,asoftclip=type=tanh:threshold=0.55,afade=t=out:st=0.09:d=0.32[pop];'
        '[1:a]asplit[wet][air];'
        '[wet]asetrate=36600,aresample=44100,highpass=f=350,tremolo=f=17:d=0.65,volume=0.75[gas];'
        '[air]highpass=f=2650,adelay=55:all=1,volume=0.5[hiss];'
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


def alpha_from_colour(files):
    """0.28d0's use_ttransparency_dxt1 (0.69d0's use_t_transparency_g): a particle material's
    transparency is the colour of a DXT1 texture. 0.26g's forward material reads a texture's alpha,
    and a DXT1 texture has none: each particle is a solid square. Every such texture of the pack
    becomes DXT5, its alpha its colour (artefact-hunt's dxt.py)."""
    made = []
    for path in sorted(files):
        if not path.endswith('.material'):
            continue
        for stage in bcw.loads(files[path])['material'].values():
            effect = stage.get('effect') if isinstance(stage, dict) else None
            if effect is None or effect.get('use_ttransparency', {}).get('value') is not True:
                continue
            texture = 'textures/' + effect['texture_transparency']['value']
            if files.get(texture + '.dds', b'')[84:88] != b'DXT1':
                continue
            options = bcw.loads(files[texture + '.options'])
            if options['options']['srgb'] != 1:
                sys.exit(f'{texture}: not an sRGB texture (dxt.py makes the alpha the linear colour)')
            options['options']['format'] = 'DXT5'
            files[texture + '.dds'] = dxt.dxt1_to_dxt5(files[texture + '.dds'])
            files[texture + '.options'] = bcw.dump(options)
            made.append(f'{texture}.dds: DXT1 -> DXT5, its alpha its colour ({path[len("material_instances/"):]})')
    return made


def write_pack(out, files, stock):
    """The same pack from the original donor assets or a cached v6."""
    textures = alpha_from_colour(files)
    config = bcw.loads(files[CONFIG])
    zone = config['data']['active']['damage_zone']
    zone.update(activated_sound=BURST, activated_sound_resource_id=258)  # sound collection
    files[CONFIG] = bcw.dump(config)
    assets = sound(stock)
    operations = [{'op': 'add_file', 'path': path} for path in sorted(files)]
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [{
        'base_cost': 0, 'cfg_name': CONFIG, 'dict_id': 758, 'is_premium': False, 'is_stack': True,
        'item_category': 12, 'name': 'artefact_sponge'}]})
    operations.extend({'op': 'add_file', 'path': path} for path in sorted(assets))
    pack = {
        'format_version': 1,
        'id': 'sponge',
        'version': '7',
        'target_build': '0.26g',
        'description': 'Keeper Sponge, contact only, with a positional gas burst',
        'operations': operations,
        'notes': ['scripts/sponge/impact.py from sponge@6', BASE] + textures + [
            f'{path} {music.sha256(blob)}' for path, blob in sorted(assets.items())
        ],
    }
    out.mkdir()
    for path, blob in {**files, **assets}.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    manifest = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (out / 'pack.json').write_bytes(manifest)
    manifest = pack_manifest.seal(out)
    print(f'pack\tsponge@7\t{music.sha256(manifest)}\t{pack["description"]} (scripts/sponge/impact.py)')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('base', 'stock', 'out'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    base = pack_manifest.read_spec(args.base)
    if not pack_manifest.known_as((args.base / 'pack.json').read_bytes(), BASE):
        sys.exit(f'{args.base}: not the pack.json pinned, sha256 {BASE}')
    files = {op['path']: (args.base / 'files' / op['path']).read_bytes()
             for op in base['operations'] if op['op'] == 'add_file' and not op['path'].startswith('sounds/')}
    write_pack(args.out, files, args.stock)


if __name__ == '__main__':
    main()
