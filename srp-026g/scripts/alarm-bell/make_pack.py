#!/usr/bin/env python3
"""make_pack.py: the content pack of the alarm bell that is struck in a mission (exe patch 614; docs/notes/client_patch.md 3.168).

usage: python3 -I make_pack.py --takes <folder> --stock <folder> --out <packs folder>/alarm-bell-<version>

--takes  Metro Exodus' takes of a struck alarm bell (content/sounds/objects/bell/<its name>.vba), pinned below by sha256
--stock  the stock 0.26g resources.db's OPTIONS and CURVE at their game paths
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv)

The patch plays a stroke as a single sound at the bell's place: four short strikes in turn, and a long one that rings
out as the last. The takes are Vorbis, 44.1 kHz mono, as 0.26g's own single sounds, so they are taken as they are. Each
has its .high.rms made as the engine's sound_rms does (scripts/music/make_pack.py's rms_cache) and the options of the
stock metal hit, as loud as a shot and with a distance curve of its own: the stock far_range, stretched from 150 m to
200 m, about as far as a loud shot is heard.
Needs ffmpeg (with libvorbis) on PATH.
"""
import argparse
import hashlib
import importlib.util
import json
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

SCRIPTS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('music_pack', SCRIPTS / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)
T_INT, T_NAMED, T_STR = 1, 3, 5

PACK_ID, VERSION = 'alarm-bell', '1'
OPTIONS = ('sounds/single/material/bullet_hit/metal_baloon_hit/metal_baloon_hit_01.raw_options',
           '013d13221eb5c2edc7dd8a271227e80a07b59d2fa6bcb055f37ff2c6fc869083')
CURVE = ('sounds/spl/far_range.spl', '06c9bdb05c147c99ac31bf89097c76600b0461c5948e5b8b23c1468e4f780c27')
PRESET, LOUD = 'alarm_bell_srp', 120
STRETCH = 200 / 150
FOLDER = 'sounds/single/props/alarm_bell_srp/'
# The takes that the patch names (mission_sounds.rs TAKES): the donor's name and its sha256.
TAKES = {
    'strike_0': ('new_alarm_bell_3_1', 'ae5027d054c3a38bc5acdb207efca31b62bc06e3ef97b02d8701236d563e3dd8'),
    'strike_1': ('new_alarm_bell_3_2', '0e2e28b6fbf85adb0a390774bb6a3bd4cde7341991945ca29f7666bc13634b9d'),
    'strike_2': ('new_alarm_bell_3_3', '6a78b07f1f2ee4b80141e64e1fd202566a3ae13d5d1be0d344b97e9b6d50a10d'),
    'strike_3': ('new_alarm_bell_3_4', 'cf57a9c398122bec703ad94cb4a0367437c43f7c431df5c95feed907cd6db05e'),
    'ring_out': ('new_alarm_bell_2_1', '942b53b5864ed607423d76d84b518b3954dba9b7d2646e9b59627a52c89ca4cf'),
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def read(path, want):
    data = path.read_bytes()
    if sha256(data) != want:
        sys.exit(f'{path}: sha256 {sha256(data)}, not the pinned {want}')
    return data


def changed(tree, key, change):
    """`tree` with the value of every `key` in it changed; at least one has to be there."""
    found = 0

    def walk(node):
        nonlocal found
        kind, value = node
        if kind != T_NAMED:
            return node
        children = []
        for name, child in value:
            if name == key:
                found += 1
                children.append((name, change(child)))
            else:
                children.append((name, walk(child)))
        return kind, children
    new = walk(tree)
    assert found, key
    return new


def options(stock):
    """The stock metal hit's, as loud as a shot, with the bell's curve."""
    tree = music.parse(bytearray(stock))
    tree = changed(tree, 'spl_preset', lambda _: (T_STR, PRESET))
    return music.serialize(changed(tree, 'spl_value', lambda _: (T_INT, LOUD)))


def curve(stock):
    """The stock curve with each distance stretched: a key's place and its tangents are (distance, value)."""
    def stretch(node):
        kind, value = node
        metres, gain = value
        return kind, type(value)((metres * STRETCH, gain))
    tree = music.parse(bytearray(stock))
    volume = dict(tree[1])['volume']
    for key in ('position', 'left_tangent', 'right_tangent'):
        volume = changed(volume, key, stretch)
    return music.serialize(changed(tree, 'volume', lambda _: volume))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    for name in ('takes', 'stock', 'out'):
        ap.add_argument(f'--{name}', required=True, type=Path)
    a = ap.parse_args()
    if a.out.exists():
        sys.exit(f'{a.out}: a new folder')
    of_all = options(read(a.stock / OPTIONS[0], OPTIONS[1]))
    files = {f'sounds/spl/{PRESET}.spl': curve(read(a.stock / CURVE[0], CURVE[1]))}
    for take, (donor, sha) in TAKES.items():
        ogg = read(a.takes / f'{donor}.vba', sha)
        files[f'{FOLDER}{take}.high.ogg'] = ogg
        files[f'{FOLDER}{take}.high.rms'] = music.rms_cache(ogg)
        files[f'{FOLDER}{take}.raw_options'] = of_all
    for path, data in files.items():
        (a.out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (a.out / 'files' / path).write_bytes(data)
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': 'A struck alarm bell: four short strikes and one that rings out, heard to 200 m, for exe patch 614',
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ["made by srp-026g/scripts/alarm-bell/make_pack.py from Metro Exodus' alarm bell, whose files are taken as they are"],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (a.out / 'pack.json').write_bytes(text)
    text = pack_manifest.seal(a.out)
    print(f'{a.out}: {len(files)} files, {sum(map(len, files.values()))} bytes; pack.json sha256 {sha256(text)}')


if __name__ == '__main__':
    main()
