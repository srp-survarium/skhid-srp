#!/usr/bin/env python3
"""Check the built pack against native equipment, the catalog and items.tsv's copies."""
import argparse
import json
import math
from pathlib import Path
import struct
import sys

from make_pack import (bcw, cell, atlas, catalog, e029, shipped_switches, shipped_textures, specs,
                       sound_file, farthest_hits, surface_mesh, NATIVE_HEAD, SCRIPTS,
                       text_keys, HIT_TYPES, LANGUAGES, LATER_STAGE_KEYS, PHYSICAL, SURFACE_CHUNKS)
sys.path.insert(0, str(SCRIPTS / 'content-edit'))
from item_copies import copies as item_copies  # noqa: E402


def head_shows_through(surface, head_raw):
    """How many native skull vertices lie more than 1 mm beyond a mask's outermost surface (seen through it)."""
    import numpy as np
    positions, triangles, _ = surface_mesh(surface)
    head, _, _ = surface_mesh(head_raw)
    lo, hi = head.min(0), head.max(0)
    centre = np.array([(lo[0] + hi[0]) / 2, lo[1] + 0.62 * (hi[1] - lo[1]), (lo[2] + hi[2]) / 2])
    skull = head[head[:, 1] > lo[1] + 0.09]
    d = skull - centre
    r = np.linalg.norm(d, axis=1)
    far, _, _ = farthest_hits(centre, d / r[:, None], positions, triangles)
    return int((np.isfinite(far) & (r > far + 0.001)).sum())  # 1 mm: rims resting on the skin

MODIFICATIONS = 'gameplay/items/modifications/modifications.options'
WEAR = ('parameters/degrade_per_death', 'parameters/degrade_per_match', 'parameters/degrade_per_use')


def promoted_floor(mods):
    """For each rolling kind, its second-strongest row (built-in-bonuses-1 raises defaults to it)."""
    rows, kinds = {}, {}
    for row in mods['modifications']:
        kind = row['type_mask'].index('1')
        kinds[row['id']] = kind
        paths = ['/'.join(m['path']) for m in row['modifiers']]
        if row['drop_weight'] > 0 and not (paths and all(p in WEAR for p in paths)):
            rows.setdefault(kind, []).append((-row['drop_weight'], row['id']))
    ranked = {kind: [i for _, i in sorted(r)] for kind, r in rows.items()}
    return kinds, ranked


def check_assets(pack, base):
    """Surfaces as 0.26g draws them; no 16-byte config; every shader the released characters
    draw, every map shipped; every surface's material in the pack or a complete released one."""
    files = pack / 'files'
    shipped = shipped_switches()
    textures = shipped_textures(str(p.relative_to(files)) for p in files.glob('textures/**/*.dds'))
    surfaces, materials, used = {}, 0, set()
    for path in sorted(p for p in files.rglob('*') if p.is_file()):
        raw = path.read_bytes()
        rel = str(path.relative_to(files))
        if path.name == 'converted_model':
            at, kinds = 0, []
            while at < len(raw):
                kind, size = struct.unpack_from('<II', raw, at)
                kinds.append(kind)
                at += 8 + size
            assert at == len(raw) and kinds == list(SURFACE_CHUNKS), (rel, kinds)
            continue
        if path.suffix == '.dds' or path.name == 'bind_pose':
            continue
        assert not bcw.is_compact(raw), (rel, '16-byte config')
        value = bcw.loads(raw)
        if path.name == 'settings':
            lods = value['lod_hierrarchy']
            assert not lods['LOD1'] and not lods['LOD2'], (rel, 'LOD1/LOD2 surfaces')
            assert set(value['material_settings']) == set(lods['LOD0']['surfaces']), rel
            surfaces[rel.removeprefix('models/').removesuffix('.skinned_model/settings')] = lods['LOD0']['surfaces']
            used |= {f"material_instances/{m['material_name']}.material" for m in value['material_settings'].values()}
        if path.suffix == '.material':
            materials += 1
            for stage in value['material'].values():
                assert not set(LATER_STAGE_KEYS) & set(stage), (rel, 'a later build stage key')
            for combination in e029.material_switches(value):
                assert combination in shipped, (rel, 'no 0.26g shader', combination)
            missing = list(e029.missing_maps(value, textures))
            assert not missing, (rel, 'map switched on without its texture', missing)
    for path in sorted(used):
        if (files / path).exists():
            continue
        released = base / path
        assert released.exists(), (path, 'a surface material neither in the pack nor compared with the released one')
        assert not list(e029.missing_maps(bcw.loads(released.read_bytes()), textures)), (path, 'released, without its maps')
    return surfaces, materials


def check(pack, base):
    rows = specs()
    manifest = json.loads((pack / 'pack.json').read_text())
    operations = manifest['operations']
    entries = next(op['entries'] for op in operations if op['op'] == 'dictionary_add')
    assert len(entries) == len(rows)
    assert sum(row['is_premium'] for row in entries) == sum(1 for r in rows if r['plain_id'])
    native = bcw.loads((base / 'gameplay/db_static_dictionaries').read_bytes())['items_dict']
    by_id = {row['dict_id']: row for row in native + entries}
    assert len(by_id) == len(native) + len(entries), 'dictionary id collision'
    for field in ('cfg_name', 'name'):
        new = [r[field] for r in entries]
        assert len(set(new)) == len(new) and not set(new) & {r[field] for r in native}, f'{field} collision'
    surfaces, materials = check_assets(pack, base)
    mods = bcw.loads((base / MODIFICATIONS).read_bytes())
    kinds, ranked = promoted_floor(mods)
    base_atlas = atlas((base / 'flash_movies/lobby_menu.swf').read_bytes())

    def config(ident):
        path = by_id[ident]['cfg_name']
        source = pack / 'files' / path
        return bcw.loads((source if source.exists() else base / path).read_bytes())

    spec_of = {int(r['id']): r for r in rows}
    native_parameters = {'base_rarity_level'}.union(*(config(int(r['template_id']))['parameters'] for r in rows))
    occupied, expected_ui = set(), []
    for row in entries:
        ident = row['dict_id']
        spec = spec_of[ident]
        item = config(ident)
        params = item['parameters']
        assert set(params) <= native_parameters, (ident, 'non-native parameter')
        assert params['item_level'] == params['match_making_level'] == int(spec['level'])
        assert params['faction'] == int(spec['faction']) and row['base_cost'] == int(spec['price'])
        assert item['data']['type'] == 4
        assert row['item_category'] == by_id[int(spec['template_id'])]['item_category']
        icon = tuple(item['ui_desc']['icon'])
        assert icon not in occupied, (ident, 'duplicate icon')
        assert not (icon[1] <= base_atlas[0] // 171 and any(cell(base_atlas, *icon)[3::4])), (ident, 'icon cell taken')
        assert (pack / f'icons/{ident}.png').exists()
        occupied.add(icon)
        props = [(p['prop_id'], p['prop_value']) for p in item['ui_desc']['props_list']]
        assert [p for p, _ in props] == ([15] if params['type'] == 'arm_back' else [6, 8, 15]), (ident, props)
        for prop, value in props:
            key, scale = {6: ('armor', 100), 8: ('ano_armor', 100), 15: ('weight', 1)}[prop]
            assert math.isclose(float(value), params[key] * scale, abs_tol=0.05), (ident, key)
        for region in item.get('hit_params', {}).values():
            assert tuple(region['hit_types']) == HIT_TYPES or set(region['hit_types']) == set(HIT_TYPES), ident
            for kind, hit in region['hit_types'].items():
                assert math.isclose(hit['armor'], params['armor' if kind in PHYSICAL else 'ano_armor']), (ident, kind)
        for key in ('data',) + tuple(k for k in item if k.startswith('data_')):
            for part in [item[key]] + item[key].get('additional_models', []):
                assert part['part_name'] in surfaces[part['base_model']], (ident, part)
            assert 'damage_protection' not in item[key], ident
        assert item['data'].get('remove_head_model', False) == bool(spec['covers_head']), (ident, 'head')
        # Over the native head, no stand-in head of the donor's (the Veles mask's).
        assert spec['covers_head'] or not any(part['base_model'].endswith('_head')
                                              for part in item['data'].get('additional_models', [])), (ident, 'head')
        # A mask over the native head: the head shows through none of its surfaces.
        if params['type'] == 'arm_mask' and not spec['covers_head']:
            data = item['data']
            surface = pack / 'files' / f"models/{data['base_model']}.skinned_model/render/{data['part_name']}/converted_model"
            if surface.exists():
                assert not head_shows_through(surface.read_bytes(), (base / NATIVE_HEAD).read_bytes()), (ident, 'head')
        assert not any('remove_head_model' in item[k] for k in item if k.startswith('data_')), ident
        assert item['ui_desc']['text_descriptions'] == text_keys(spec)
        for sound in item.get('sounds', []):
            assert (base / sound_file(*sound)).exists(), (ident, 'sound not in the released game', sound)
        for mid in item.get('default_modifications', []):
            floor = ranked.get(kinds[mid])
            # built-in-bonuses-1 would raise a weaker default: the pack's are already at its strength.
            assert not floor or (mid in floor and floor.index(mid) >= len(floor) - 2), (ident, mid, 'below promotion')
        if row['is_premium']:
            meta = item['srp_premium']
            plain = config(meta['plain_item'])
            expected = dict(plain['parameters'], drop_weight=0)
            expected.setdefault('base_rarity_level', 0)
            assert params == expected, (ident, 'premium combat parameters differ from plain')
            assert item.get('hit_params') == plain.get('hit_params'), (ident, 'premium protection differs')
            assert item['default_modifications'] == plain.get('default_modifications', [])
            assert not set(meta['bonuses']) & set(item['default_modifications'])
            assert meta['bonuses'] == [1240, 1240 + 10 * params['faction']]
            expected_ui.append([ident, meta['plain_item'], meta['bonuses']])
        else:
            assert 'srp_premium' not in item
            assert math.isclose(params['weight'], float(spec['weight']), abs_tol=1e-5)
    copies = {ident: (of, start) for kind, ident, of, start in item_copies() if kind == 'copy'}
    assert all(copies.get(ident) == (plain, bonuses) for ident, plain, bonuses in expected_ui), \
        'premium metadata differs from items.tsv (like, start), which the lobby and srp read'
    localizations = [op for op in operations if op['op'] == 'localization_add']
    assert sorted(op['languages'][0] for op in localizations) == sorted(LANGUAGES)
    keys = {k for spec in rows for k in text_keys(spec).values()}
    for op in localizations:
        table = catalog(LANGUAGES[op['languages'][0]])
        assert set(op['strings']) == keys
        assert all(op['strings'][k] == e029.porter_text(table[k]) and table[k] for k in keys), op['languages']
    print(f'{len(entries)} equipment configs, {len(expected_ui)} exact premium counterpart, icons, '
          f'six localizations (the catalog\'s), {len(surfaces)} models and {materials} materials\' shaders checked')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('pack', type=Path)
    parser.add_argument('base', type=Path, help="prepare_inputs.py's base group")
    args = parser.parse_args()
    check(args.pack, args.base)
