#!/usr/bin/env python3
"""Build the 103 weapons' 0.69d firing sounds for the 0.26g client.

Inputs are the donor sound resources, 0.26 weapon configs before the firing-sound edits,
and guns.tsv (the complete first- and third-person event lists from 0.69d's game.options).
Each donor list has a normal and a suppressed half. A replaceable factory muzzle selects
the latter by default and stores the former for the native attachment hook. Other
weapons use the donor's normal half, including weapons permanently silenced in the donor.
"""
import argparse
import collections
import csv
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import port  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = 'gun-sounds-069d'
VERSION = '3'
ROOM_INPUT_SHA256 = '21e576603f6715348664ec61fbb7b61a455b87e2873a6f096df09d0d5f769648'
DONOR_SHA256 = 'f185f732a5603845da1dfdb087c07f563ae1dfefb6db007ba7f1dd4af81c717a'
PREVIOUS_FILES_SHA256 = '240c6fdda9dbad5994ff0d7b2ce234d24ffc2477f6dd71d3f1b991914a471720'
HERE = Path(__file__).resolve().parent
EDITS = HERE.parent / 'content-edit' / f'{PACK_ID}-1.json'
VIEWS = ('first_view', 'third_view')
KEEPS_ITS_TAIL = {'wpn_toz_122'}
SOUNDS = 'states/fire/sounds'


def guns():
    spec = json.loads((HERE.parent / 'remodel-069/remodel-069d.json').read_text())['guns']
    replaceable = set()
    for line in (HERE.parent / 'remodel-069/items.tsv').read_text().splitlines():
        if line and not line.startswith('#'):
            _, path, _, donor, _ = line.split('\t')
            if 'replaceable_suppressor' in spec[donor]:
                replaceable.add(Path(path).stem)
    with (HERE / 'guns.tsv').open() as source:
        for row in csv.DictReader(source, delimiter='\t'):
            lists, replacement = {}, {}
            for view in VIEWS:
                events = [(int(kind), name) for kind, name in (e.split(':') for e in row[view].split())]
                half, rem = divmod(len(events), 2)
                if rem or not half:
                    raise ValueError(f"{row['item']} {view}: expected two fire modes")
                lists[view] = events[:half]
                if row['item'] in replaceable:
                    if half != 1 or events[0][0] != port.RES_COMPOSITE or events[1][0] != port.RES_COMPOSITE:
                        raise ValueError(f"{row['item']} {view}: attachment hook expects one composite per mode")
                    replacement[view] = events[0]
                    lists[view] = events[half:]
            yield row['item'], int(row['queue']), {'true': True, 'false': False}[row['stop']], lists, replacement


def gun_edits(live, item, queue, stop, lists):
    """The edits of one gun's fire state: (set, set_bool, edit_text) lists."""
    file = f'gameplay/items/weapons/{item}.options'
    sounds = port.plain(live.config(file))['states']['fire']['sounds']
    numbers, bools, texts = [], [], []
    for view in VIEWS:
        own, new = sounds[view], lists[view]
        if len(new) > len(own) or (len(new) < len(own) and item not in KEEPS_ITS_TAIL):
            raise SystemExit(f'{item} {view}: {len(own)} sounds, 0.69d\'s half has {len(new)}')
        for k, ((kind, name), (own_kind, own_name)) in enumerate(zip(new, own)):
            if kind != own_kind:
                numbers.append({'file': file, 'path': f'{SOUNDS}/{view}[{k}][0]', 'from': own_kind, 'to': kind})
            texts.append({'file': file, 'path': f'{SOUNDS}/{view}[{k}][1]', 'from': own_name, 'to': port.moved(name)})
    if sounds['simultaneous_sounds_queue_size'] != queue:
        numbers.append({'file': file, 'path': f'{SOUNDS}/simultaneous_sounds_queue_size',
                        'from': sounds['simultaneous_sounds_queue_size'], 'to': queue})
    if sounds['stop_sounds_on_state_finalize'] != stop:
        bools.append({'file': file, 'path': f'{SOUNDS}/stop_sounds_on_state_finalize',
                      'from': sounds['stop_sounds_on_state_finalize'], 'to': stop})
    return numbers, bools, texts


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--donor', required=True, type=Path)
    ap.add_argument('--previous', type=Path, required=True, help='immutable gun-sounds-069d-1 input pack')
    ap.add_argument('--live', required=True, type=Path)
    ap.add_argument('--out', required=True, type=Path)
    ap.add_argument('--edits', type=Path, default=EDITS)
    ap.add_argument('--room-zones', action='store_true',
                    help='preserve every tagged environment for a client with runtime room selection')
    ap.add_argument('--version', default=VERSION, help='content pack version')
    a = ap.parse_args()
    if a.room_zones and a.version == '2':
        ap.error('a room-aware build needs a new pack version')
    room_zones = a.room_zones or a.version == VERSION
    if a.out.exists():
        sys.exit(f'{a.out}: a new folder')
    donor, live = port.Files(a.donor), port.Files(a.live)
    if not pack_manifest.known_as((a.previous / 'pack.json').read_bytes(), 'e48402f8f51d84b284536d0b0e92ea52842299c9ff9cd28f4cb69fa9dd90a683'):
        sys.exit('unexpected input pack for the original converted 0.69d gun sounds')
    previous = port.Files(a.previous / 'files')
    pack = port.Port(donor, previous, None if room_zones else 'rudnya_outdoor')
    edits = {'_about': 'Firing sounds from 0.69d. Generated by sounds-069/make_guns.py.',
             'set': [], 'set_bool': [], 'set_string': [], 'add_value': []}
    for item, queue, stop, lists, replacement in guns():
        for view in VIEWS:
            for kind, name in lists[view]:
                pack.sound(kind, name)
        if replacement:
            for kind, name in replacement.values():
                pack.sound(kind, name)
            edits['add_value'].append({'files': [f'gameplay/items/weapons/{item}.options'],
                                       'table': 'data', 'key': 'srp_muzzle_shot',
                                       'value': {v: port.moved(name) for v, (_, name) in replacement.items()}})
        numbers, bools, texts = gun_edits(live, item, queue, stop, lists)
        edits['set'] += numbers
        edits['set_bool'] += bools
        edits['set_string'] += texts
    pack.finish()

    digest = donor.digest()
    if previous.digest() != (ROOM_INPUT_SHA256 if room_zones else PREVIOUS_FILES_SHA256):
        sys.exit('the input files of gun-sounds-069d@1 differ from the recorded conversion')
    if digest != DONOR_SHA256:
        sys.exit(f'the donor files read: sha256 {digest}, not the pinned {DONOR_SHA256}')
    pack.write(a.out)
    version = port.tools()
    manifest = {
        'format_version': 1, 'id': PACK_ID, 'version': a.version, 'target_build': '0.26g',
        'description': "the guns' fire sounds as retail 0.69d's: the fire composites of the 103 live guns' 0.69d "
                       f"items with their nested room roots (items tagged sound_environment, exe patch {266 if room_zones else 155}), "
                       "their collections, samples and distance presets, at v069d paths",
        'operations': [{'op': 'add_file', 'path': p} for p in sorted(pack.files)],
        'notes': [f'made by srp-026g/scripts/sounds-069/make_guns.py from gun-sounds-069d@1 (input files sha256 {previous.digest()}) and 0.69d (additional donor files sha256 {digest}); its '
                  f'files: sha256 {pack.digest()} (the list of <path>\\t<sha256>, sorted), '
                  f'{sum(pack.baked.values())} samples with their pitch baked in by {version}'],
    }
    (a.out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    pack_manifest.seal(a.out)
    a.edits.write_text(json.dumps(edits, indent=1, ensure_ascii=False) + '\n')

    kinds = collections.Counter(p.rsplit('.', 1)[-1] for p in pack.files)
    size = sum(len(d) for d in pack.files.values())
    print(f'pitch baked: {dict(sorted(pack.baked.items()))} ({version})')
    print(f'samples without .raw_options in 0.69d: {len(pack.bare)}; presets: {sorted(pack.presets)}')
    print(f'{a.edits}: {len(edits["set_string"])} names, {len(edits["set"])} numbers, {len(edits["set_bool"])} flags')
    print(f'{a.out}: {len(pack.files)} files ({dict(sorted(kinds.items()))}), {size} bytes; '
          f'donor sha256 {digest}; pack.json sha256 {port.sha256((a.out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
