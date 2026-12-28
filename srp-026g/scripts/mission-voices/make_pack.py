#!/usr/bin/env python3
"""make_pack.py: the content pack of the recorded lines that a mission's men speak (exe patch 625; docs/notes).

usage: python3 -I make_pack.py --takes <folder> --stock <folder> --out <packs folder>/mission-voices-<version>

--takes  a folder that holds 0.69d's takes, however laid out: each is found by its sha256 (takes.tsv)
--stock  the stock 0.26g resources.db's OPTIONS and CURVE at their game paths
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv)

takes.tsv names the 240 takes that were listened to and approved, five of each of eight kinds for each voice:
three Russian bandits and a Russian soldier, one English bandit and an English soldier. The patch plays one as a
single sound from its speaker's head (mission_voices.rs). The takes are Vorbis, 44.1 kHz mono, as 0.26g's own
single sounds, so they are taken as they are. Each has its .high.rms made as the engine's sound_rms does
(scripts/music/make_pack.py's rms_cache) and the options of the stock metal hit, with a distance curve of its own:
the stock far_range, squeezed from 150 m to 50 m, as far as a man's shout is heard. Each must last no longer than
the rule counts for it (mission-rule voices.rs), or the game would cut its end.
Needs ffmpeg (with libvorbis) on PATH.
"""
import argparse
import hashlib
import importlib.util
import json
import re
import struct
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

SCRIPTS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('music_pack', SCRIPTS / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)
T_INT, T_NAMED, T_STR = 1, 3, 5

PACK_ID, VERSION = 'mission-voices', '1'
OPTIONS = ('sounds/single/material/bullet_hit/metal_baloon_hit/metal_baloon_hit_01.raw_options',
           '013d13221eb5c2edc7dd8a271227e80a07b59d2fa6bcb055f37ff2c6fc869083')
CURVE = ('sounds/spl/far_range.spl', '06c9bdb05c147c99ac31bf89097c76600b0461c5948e5b8b23c1468e4f780c27')
PRESET, LOUD = 'mission_voice_srp', 100
SQUEEZE = 50 / 150
FOLDER = 'sounds/single/vo/srp_mission/'
TAKES = Path(__file__).with_name('takes.tsv')
RULE = SCRIPTS.parent / 'crates/mission-rule/src/voices.rs'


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
    """The stock metal hit's, as loud as a voice, with the voices' curve."""
    tree = music.parse(bytearray(stock))
    tree = changed(tree, 'spl_preset', lambda _: (T_STR, PRESET))
    return music.serialize(changed(tree, 'spl_value', lambda _: (T_INT, LOUD)))


def curve(stock):
    """The stock curve with each distance squeezed: a key's place and its tangents are (distance, value)."""
    def squeeze(node):
        kind, value = node
        metres, gain = value
        return kind, type(value)((metres * SQUEEZE, gain))
    tree = music.parse(bytearray(stock))
    volume = dict(tree[1])['volume']
    for key in ('position', 'left_tangent', 'right_tangent'):
        volume = changed(volume, key, squeeze)
    return music.serialize(changed(tree, 'volume', lambda _: volume))


def counted_lengths():
    """The rule's lengths in ms, by the kind's name, five each."""
    text = RULE.read_text(encoding='utf-8')
    name_of = dict(re.findall(r'VoiceKind::(\w+) => "(\w+)",', text))
    lengths = re.findall(r'VoiceKind::(\w+) => \[([\d, ]+)\],', text)
    return {name_of[kind]: [int(ms) for ms in takes.split(',')] for kind, takes in lengths}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    for name in ('takes', 'stock', 'out'):
        ap.add_argument(f'--{name}', required=True, type=Path)
    a = ap.parse_args()
    if a.out.exists():
        sys.exit(f'{a.out}: a new folder')
    found = {sha256(path.read_bytes()): path for path in sorted(a.takes.rglob('*.ogg'))}
    lengths = counted_lengths()
    of_all = options(read(a.stock / OPTIONS[0], OPTIONS[1]))
    files = {f'sounds/spl/{PRESET}.spl': curve(read(a.stock / CURVE[0], CURVE[1]))}
    for row in TAKES.read_text(encoding='utf-8').splitlines()[1:]:
        take, donor, sha = row.split('\t')
        if sha not in found:
            sys.exit(f'{a.takes}: no file is {donor} of 0.69d (sha256 {sha})')
        ogg = found[sha].read_bytes()
        rms = music.rms_cache(ogg)
        kind, number = take.rsplit('/', 1)[1].rsplit('_', 1)
        ms = struct.unpack_from('<I', rms, 4)[0]
        if ms > lengths[kind][int(number) - 1]:
            sys.exit(f'{take}: it lasts {ms} ms, the rule counts {lengths[kind][int(number) - 1]}')
        files[f'{FOLDER}{take}.high.ogg'] = ogg
        files[f'{FOLDER}{take}.high.rms'] = rms
        files[f'{FOLDER}{take}.raw_options'] = of_all
    for path, data in files.items():
        (a.out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (a.out / 'files' / path).write_bytes(data)
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "The recorded lines of a mission's bandits and soldiers, heard to 50 m, for exe patch 625",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ["made by srp-026g/scripts/mission-voices/make_pack.py from 0.69d's takes, which are taken as they are"],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (a.out / 'pack.json').write_bytes(text)
    text = pack_manifest.seal(a.out)
    print(f'{a.out}: {len(files)} files, {sum(map(len, files.values()))} bytes; pack.json sha256 {sha256(text)}')


if __name__ == '__main__':
    main()
