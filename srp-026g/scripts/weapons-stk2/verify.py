#!/usr/bin/env python3
"""Check both forms against the AK-74M in the final mounted archives.

Read the effective dictionary and the full animation and sound trees via
srp-game-data. Optionally decode the audio and keep the inputs for contacts.py.
"""
import argparse
from collections import Counter
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / folder) for folder in ('research-mode', 'battery-hit')]
import bcw
import clips


def walk(obj):
    yield obj
    if isinstance(obj, dict):
        obj = list(obj.values())
    if isinstance(obj, list):
        for value in obj:
            yield from walk(value)


def check_forms(get):
    dictionary = bcw.loads(get(['gameplay/db_static_dictionaries'])['gameplay/db_static_dictionaries'])
    guns = {r['dict_id']: r for r in dictionary['items_dict'] if r['dict_id'] in (3, 2296, 2297)}
    assert guns[2297]['srp_form'] == guns[2296]['name'] == 'ak74_tactical'
    assert guns[2297]['name'] == 'ak74_tactical_carbine'
    paths = {i: row['cfg_name'] for i, row in guns.items()}
    files = get(paths.values())
    base = bcw.loads(files[paths[3]])
    views = dictionary['srp_weapon_views']

    def compatible(item):
        pairs = dictionary['items_compatibility'].values()
        return {v for row in pairs if item in row.values() for v in row.values() if v != item}

    for i, icon in [(2296, 100), (2297, 101)]:
        other = bcw.loads(files[paths[i]])
        name = guns[i]['name']
        assert other['object']['model'] == f'weapons/remodel_069/{name}/{name}'
        assert other['data'] == dict(base['data'], srp_gun=i)
        assert other['ui_desc']['combat_log_icon'] == icon
        assert views['wpn_' + name] == dict(views['wpn_ak_74m'], gun=i)
        assert compatible(i) == compatible(3) - {3269}  # The AK-74M's own appearance.
        assert other['parameters'] == (dict(base['parameters'], drop_weight=0) if i == 2297
                                       else base['parameters'])
        assert other.keys() == base.keys()
        for key in base.keys() - {'ui_desc', 'object', 'data', 'parameters'}:
            assert other[key] == base[key], (name, key)
        print(name, len(compatible(i)), 'compatible items, same states and handling')
    return base, {paths[3]: files[paths[3]]}


def animations(get, base, keep, output):
    path = base['user_animations']
    keep.update(get([path]))
    roots = [base, bcw.loads(keep[path])]
    stems = {v.removeprefix('resources/') for v in walk(roots)
             if isinstance(v, str) and v.startswith('resources/animations/')}
    keep.update(get(stem + ext for stem in stems for ext in ('.bones_names', '.b-spline')))
    for stem in stems:
        tracks, _ = clips.parse_clip(keep[stem + '.b-spline'])
        assert tracks and len(tracks) == len(clips.parse_names(keep[stem + '.bones_names'])), stem
    print(len(stems), 'animation pairs, including', sum('srp_reload' in s for s in stems), 'reloads')
    if output:
        hud = 'models/character/human/black_market/black_market_01_hand_hud.skinned_model/'
        keep.update(get(['animations/skeletons/weapons/ak_74.skeleton',
                         'animations/skeletons/scavengers_01.skeleton', hud + 'settings',
                         hud + 'render/bind_pose', hud + 'render/black_market_01_hand_s/converted_model']))
        for path, data in keep.items():
            dest = output / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)


def sounds(get, states, ffmpeg):
    paths = {256: 'sounds/single/{}.high.ogg', 257: 'sounds/composite/{}.composite_sound',
             258: 'sounds/collections/{}.sound_collection'}
    todo = {(v[0], v[1]) for v in walk(states) if isinstance(v, list) and len(v) == 2
            and isinstance(v[0], int) and isinstance(v[1], str)}
    assert todo
    print(len(todo), 'audio roots')
    seen = set()
    while todo:
        batch = [paths[kind].format(name) for kind, name in todo]
        seen.update(todo)
        todo.clear()
        for path, data in get(batch).items():
            if path.endswith('.ogg'):
                assert data.startswith(b'OggS'), path
                if ffmpeg:
                    result = subprocess.run([ffmpeg, '-v', 'error', '-xerror', '-threads', '1',
                                             '-i', 'pipe:0', '-f', 's16le', 'pipe:1'],
                                            input=data, stdout=subprocess.PIPE)
                    assert result.returncode == 0 and result.stdout, path
            else:
                config, = bcw.loads(data).values()
                for child in config['sound_items']:
                    if child.get('enabled', True):
                        todo.add((child.get('resource_type', 256), child['filename']))
        todo -= seen
    counts = Counter(k for k, _ in seen)
    print(counts[257], 'composites,', counts[258], 'collections,', counts[256],
          'decoded sounds' if ffmpeg else 'Ogg headers')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tool', default='srp-game-data')
    parser.add_argument('--db', required=True)
    parser.add_argument('--patch', action='append', required=True)
    parser.add_argument('--contacts', type=Path)
    parser.add_argument('--ffmpeg', help='decode each sound with this ffmpeg')
    args = parser.parse_args()
    command = [args.tool, 'get', '--db', args.db]
    for patch in args.patch:
        command.extend(['--patch', patch])

    def get(paths):
        paths = sorted(paths)
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work) / 'files'
            subprocess.run([*command, '--out', folder, *paths], check=True, stdout=subprocess.DEVNULL)
            return {p: (folder / p).read_bytes() for p in paths}

    base, refs = check_forms(get)
    animations(get, base, refs, args.contacts)
    sounds(get, base['states'], args.ffmpeg)


if __name__ == '__main__':
    main()
