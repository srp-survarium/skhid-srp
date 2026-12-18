#!/usr/bin/env python3
"""Check all sixteen builds against the AK-74M in the final mounted archives.

Read the effective dictionary and the full animation and sound trees via
srp-game-data. Optionally decode the audio and keep the inputs for contacts.py.
"""
import argparse
import csv
from collections import Counter
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / folder) for folder in ('research-mode', 'battery-hit', 'weapon-modules')]
import bcw
import clips
from edits import tactical_models

MODIFICATIONS = 'gameplay/items/modifications/modifications.options'


def paired_reload(records, original):
    """Apply the paired magazine's clip replacements to the stock reload slots."""
    row, = (r for r in records if r.get('srp_base') == 2296 and r.get('srp_part') == 2682)
    effects = row['modifiers']
    assert {'path': ['data'], 'type': 3, 'value': ['srp_paired_mag', 1]} in effects
    bank = {tuple(effect['path']): effect['value'] for effect in effects
            if effect['type'] == 0 and effect['path'][0] == 'states'}
    reload = {}
    for field in ('animations', 'user_animations'):
        reload[field] = [bank.pop(('states', 'reload', field, i)) for i in range(len(original[field]))]
    assert not bank and reload['user_animations'][:4] == reload['user_animations'][4:]
    return reload


def walk(obj):
    yield obj
    if isinstance(obj, dict):
        obj = list(obj.values())
    if isinstance(obj, list):
        for value in obj:
            yield from walk(value)


def check_parts(get):
    dictionary = bcw.loads(get(['gameplay/db_static_dictionaries'])['gameplay/db_static_dictionaries'])
    ids = [row['dict_id'] for row in dictionary['items_dict']]
    assert [i for i in ids if 2296 <= i <= 2312] == [2296], 'retired item in dictionary'
    guns = {r['dict_id']: r for r in dictionary['items_dict'] if r['dict_id'] in (3, 77, 2296)}
    sets = dictionary['srp_module_sets']
    ak74, rpd = sets['ak74'], sets['rpd']
    names = tactical_models(ak74)
    assert rpd['base'] == 77 and rpd['bodies'] == [{'gun': 2300, 'parts': [2684]}]
    assert rpd['legacy'] == [{'id': 2300, 'parts': [2684]}]
    assert all('srp_form' not in row for row in guns.values())
    parts = {r['dict_id']: r for r in dictionary['items_dict'] if r['dict_id'] in (2682, 2683, 2684, 2685, 2686)}
    assert len(parts) == 5 and all(row['base_cost'] == 6000 for row in parts.values())
    def hosts_for(part):
        return {p['first_item'] for p in dictionary['items_compatibility'].values() if p['second_item'] == part}

    # The premium Vepr and Saiga models are now paints. Compatibility
    # belongs to the two base guns after the premium copies are retired.
    assert hosts_for(2121) == (hosts_for(2119) - {216}) | {2227}
    assert 2296 in hosts_for(2121)
    for i in parts:
        assert hosts_for(i) == {77 if i == 2684 else 2296}
    check_optic(get, dictionary, names)
    check_stocks(get, names, parts[2686])
    paths = {i: row['cfg_name'] for i, row in guns.items()}
    files = get(paths.values())
    base = bcw.loads(files[paths[3]])
    # Inherit the current balance of the AK-74M, then check our curve
    # on every combination without changing the donor or the side ranges.
    expected = dict(first_shot_recoil_scale=.24, top_recoil_growth=.30, top_recoil_growth_limit=1.44,
                    first_shot_reset_time=.15)
    assert not base['recoil'].keys() & expected.keys()
    assert abs(base['parameters']['bullet_damage'] - .51) < 1e-6
    assert abs(base['parameters']['aim_time'] - .225) < 1e-6
    views = dictionary['srp_weapon_views']

    def compatible(item):
        pairs = dictionary['items_compatibility'].values()
        return {v for row in pairs if item in row.values() for v in row.values() if v != item}

    other = bcw.loads(files[paths[2296]])
    name = guns[2296]['name']
    assert other['object']['model'] == f'weapons/remodel_069/{name}/{name}'
    curve = other['recoil']
    assert curve.keys() == base['recoil'].keys() | expected.keys()
    assert all(abs(curve[key] - v) < 1e-6 for key, v in expected.items())
    assert all(curve[key] == v for key, v in base['recoil'].items())
    assert other['data'] == dict(base['data'], srp_gun=2296)
    assert other['ui_desc']['combat_log_icon'] == 101
    assert views['wpn_' + name] == dict(views['wpn_ak_74m'], gun=2296)
    assert not any(2297 <= row['gun'] <= 2312 for row in views.values())
    # The AK-74M's own paint and its 0.69d0 parts do not fit the AK-74.
    donor, = (spec for spec in sets.values() if spec['base'] == 3)
    donor_parts = {part for slot in donor['slots'] for part in slot['parts']}
    assert compatible(2296) == (compatible(3) - donor_parts - {3269}) | {2682, 2683, 2685, 2686}
    assert other.keys() == base.keys()
    for key in base.keys() - {'ui_desc', 'object', 'data', 'recoil'}:
        assert other[key] == base[key], (name, key)
    print(name, len(compatible(2296)), 'compatible items, rising vertical recoil, matching base stats and sounds')

    files.update(get([MODIFICATIONS]))
    records = bcw.loads(files[MODIFICATIONS])['modifications']
    mods = {row['id']: row for row in records if 'srp_part' in row}
    for spec in (ak74, rpd):
        slots = {part: s['slot'] for s in spec['slots'] for part in s['parts']}
        assert set(slots) == {entry['part'] for entry in spec['modifications']}
        for fit in spec['modifications']:
            row = mods[fit['id']]
            assert row['srp_base'] == spec['base'] and row['srp_part'] == fit['part']
            assert row['drop_weight'] == 0
            slot = slots[fit['part']]
            assert row['modifiers'][0] == {'path': ['data'], 'type': 3, 'value': [f'srp_part_{slot}', fit['part']]}
            if slot != 7:
                assert len(row['modifiers']) == 1
    pair, = (f for f in ak74['modifications'] if f['part'] == 2682)
    assert pair['capacity'] == base['parameters']['magazine_capacity']
    assert abs(pair['reload_time'] - 2.) < 1e-5 and abs(pair['reload_empty_time'] - 3.2) < 1e-5
    factor, = (m for m in mods[pair['id']]['modifiers'] if m['path'] == ['parameters'])
    assert factor['type'] == 3 and factor['value'][0] == 'srp_reload_factor'
    assert abs(base['parameters']['reload_time'] * factor['value'][1] - pair['reload_time']) < 1e-5
    paired = {'states': {'reload': paired_reload(records, other['states']['reload'])}}
    return dict(base, paired=paired), files


def check_stocks(get, names, part):
    path = part['cfg_name']
    assert bcw.loads(get([path])[path])['ui_desc']['icon'] == [16, 8]
    # The stock changes one surface. It must not move any other part,
    # including the coupled magazine, for either the whole or bare model.
    for suffix in ('', '_bare'):
        def surface(name, n):
            return f'models/weapons/remodel_069/{name}/{name}{suffix}.skinned_model/render/ak74_{n:02}_s/converted_model'
        leaves = [surface(name, n) for name in names for n in (1, 2, 3, 6)]
        models = get(leaves)
        for before, after in zip(names[:8], names[8:], strict=True):
            for n in (1, 2, 3, 6):
                assert (models[surface(before, n)] != models[surface(after, n)]) == (n == 6), (before, after, suffix, n)
    print('both stocks checked on all eight combinations, whole and bare')


def check_optic(get, dictionary, names):
    """Check the final mounted models, including unmodified and partially equipped kits."""
    scope, = [item for item in dictionary['items_dict'] if item['dict_id'] == 2121]
    assert scope['base_cost'] == 17000 and scope['item_category'] == 22
    path = scope['cfg_name']
    cfg = bcw.loads(get([path])[path])
    assert cfg['ui_desc']['icon'] == [15, 8]
    mod, = cfg['modifications']
    assert mod['id'] == cfg['parameters']['modification']
    assert any(m['value'] == ['srp_scope', 2121] for m in mod['modifiers'])
    idle, aimed = ['models/' + cfg['data'][key] + '.model/' for key in ('idle_model', 'aimed_model')]
    assert idle != aimed and cfg['data']['hide_weapon_on_aim']
    assert abs(cfg['data']['fov_factor'] - .1667) < 1e-6
    shell = 'ak74_05_s'
    glass = 'scope_lense_3p_s'
    lens = 'scope_lense_1p_s'
    dot = 'scope_reddot_s'
    grid = 'scope_aimgrid_s'
    models = {idle: [glass, shell], aimed: [lens, grid, dot, shell]}
    leaves = [root + 'settings' for root in models]
    leaves.extend(root + 'render/' + surface + '/converted_model'
                  for root, surfaces in models.items() for surface in surfaces)
    for name in names:
        for suffix in ('', '_bare'):
            leaves.append(f'models/weapons/remodel_069/{name}/{name}{suffix}.skinned_model/render/ak74_04_s/converted_model')
        for part in ('rail', 'sights'):
            leaves.append(f'models/weapons/modules_069/stk2/{name}_{part}.model/settings')
    files = get(leaves)
    for leaf, data in files.items():
        if leaf.endswith('ak74_04_s/converted_model'):
            # Both the whole and bare model must have only the front
            # island of this surface. The carrier is separate.
            count, = struct.unpack_from('<I', data, 8)
            assert all(struct.unpack_from('<f', data, 20 + i * 36)[0] > .2 for i in range(count)), leaf
        if leaf.endswith(('_sights.model/settings', '_rail.model/settings')):
            assert ('ak74_04_s' in bcw.loads(data)['material_settings']) == leaf.endswith('_rail.model/settings')
    for root, surfaces in models.items():
        settings = bcw.loads(files[root + 'settings'])
        assert set(settings['lod_hierrarchy']['LOD0']['surfaces']) == set(surfaces)
        materials = settings['material_settings']
        assert materials[shell]['material_name'] == 'weapons/ak74_tactical_05'
        if root == idle:
            assert materials[glass]['material_name'] == 'weapons/modules_069/scope_lense_3p_glass'
        else:
            assert materials[lens]['material_name'] == 'weapons/loc2/scope_lense_1p'
            assert materials[grid]['material_name'].endswith('/scope_aimgrid')
            assert materials[dot]['material_name'].endswith('/scope_reddot')
        for surface in surfaces:
            data = files[root + 'render/' + surface + '/converted_model']
            kind, size, n = struct.unpack_from('<III', data)
            assert kind == 3 and size == 4 + 28 * n
            xy = [(x, y - .03713975) for x, y in (struct.unpack_from('<ff', data, 12 + i*28) for i in range(n))]
            count, = struct.unpack_from('<I', data, 16 + size)
            faces = struct.iter_unpack('<3H', data[20 + size:])
            assert count > 0 and count % 3 == 0
            if surface == glass:
                # Each of the two disconnected discs spans the circular
                # clear region, including its centre, in texture space.
                assert n == 34
                vertices = [struct.unpack_from('<fff12x2e', data, 12 + i*28) for i in range(n)]
                for front in (False, True):
                    uv = [(u, v) for _, _, z, u, v in vertices if (z > 0) == front]
                    assert len(uv) == 17 and (.5, .5) in uv
                    assert all(min(axis) < .1 and max(axis) > .9 for axis in zip(*uv))
            if surface == shell:
                # A triangle covering the centre has the same winding
                # around the origin at all three edges. Neither view
                # may have even one such triangle in its opaque mesh.
                for a, b, c in faces:
                    signs = [xy[i][0]*xy[j][1] - xy[i][1]*xy[j][0] for i, j in ((a, b), (b, c), (c, a))]
                    assert min(signs) < 0 < max(signs), (root, a, b, c)
            else:
                assert all(abs(min(axis) + max(axis)) < .00005 for axis in zip(*xy)), surface
    print(len(names), 'unscoped bodies and stock sights clear, Leupold V2 x6 glass and centred reticle verified')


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
    reload = base['paired']['states']['reload']
    def read(stem):
        return keep[stem.removeprefix('resources/') + '.b-spline']
    takes = [read(stem) for stem in reload['user_animations'][:4]]
    assert len(set(takes)) == 4
    table = HERE.parents[1] / 'flash/lobby_menu/tables/survarium/data/PairedReload.tsv'
    lines = (row for row in table.read_text().splitlines() if not row.startswith('#'))
    stats = csv.DictReader(lines, delimiter='\t')
    for i, (take, stat) in enumerate(zip(takes, stats, strict=True)):
        duration = int(stat['frames:int'])
        key = ('reload_time', 'reload_empty_time')[i % 2]
        assert int(stat['baseFrames:int']) == round(30 * base['parameters'][key])
        assert stat['label:String'] == 'st_srp_paired_' + ('swap_' if i < 2 else 'new_') + ('empty' if i % 2 else 'tactical')
        assert clips.clip_end(clips.parse_clip(take)[0]) == duration
        item = read(reload['animations'][i//2])
        cues = {c['name']: c['knots'] for c in clips.content.clip_parse(item)[3]}
        sounds = cues['sound_events']
        assert cues['reload_commit'] == sounds[1:2]
        assert len([t for t in sounds if t < duration]) == (4 if i%2 else 2)
        assert 0 < sounds[0] < sounds[1] < duration
        print(f'take {i}: {duration}/30 s, seat {sounds[1]:.2f}, cues {len([t for t in sounds if t < duration])}')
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

    base, refs = check_parts(get)
    paths = [f'textures/weapons/ak74_tactical/ak74_tactical_{part:02}{suffix}.dds'
             for part in range(1, 7) for suffix in ('', '_nmap', '_smap', '_fmap')]
    for path, data in get(paths).items():
        assert data[:4] == b'DDS ' and struct.unpack_from('<2I', data, 12) == (2048, 2048), path
        assert struct.unpack_from('<I', data, 20)[0] == len(data)-128, path
        assert struct.unpack_from('<I', data, 28)[0] == 10, path
        assert data[84:88] == (b'DXT5' if '_nmap' in path else b'DXT1'), path
        assert data[-1] == int('map.' not in path), path
    print(len(paths), '2048 px material maps, ten mip levels')
    animations(get, base, refs, args.contacts)
    sounds(get, base['states'], args.ffmpeg)


if __name__ == '__main__':
    main()
