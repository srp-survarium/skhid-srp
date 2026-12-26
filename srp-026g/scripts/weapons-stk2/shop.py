"""Make the shop attachments from the same surfaces the game draws.
Use the game's RPD material and its four textures under --stock.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'weapon-icons'), str(HERE.parent / 'rifle-scopes')]
import build
import renderer
import render_icon

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PARTS = [
    (2682, 'paired_mag', 'ak74_tactical_pair', 'ak74_01_s'),
    (2683, 'long_barrel', 'ak74_tactical_long', 'ak74_03_s'),
    (2684, 'rpd_legs', 'rpd_bipod', 'bipod_s'),
    (2685, 'ak74_legs', 'ak74_tactical_bipod', 'ak74_02_s'),
    (2686, 'ak74_stock', 'ak74_tactical_stock', 'ak74_06_s'),
]


def shop_part(mods, art, key, gun, surface, files):
    body = mods / f'models/weapons/remodel_069/{gun}/{gun}.skinned_model'
    part = body / f'render/{surface}/converted_model'
    material = build.bcw.load(body / 'settings')['material_settings'][surface]
    rows, stride, tris = build.mesh.mesh(part.read_bytes())
    assert stride == 36
    if key == 'paired_mag':
        keep = np.isin(rows[tris, 12], [0, 3, 8]).all(1)
    elif key == 'ak74_legs':
        keep = (build.mesh.positions(rows)[tris, 2] > .32).all(1)
        assert len(np.unique(tris[keep])) == 346
    elif key == 'long_barrel':
        keep = (build.mesh.positions(rows)[tris, 2] > .41).all(1)
    else:
        keep = np.ones(len(tris), dtype=bool)
    rows, faces = build.subset(rows, tris, keep)
    rows[:, 12:16] = [1, 0, 0, 0]
    positions = build.mesh.positions(rows)
    origin = (positions.min(0) + positions.max(0)) / 2
    model = f'weapons/modules_069/stk2/shop_{key}'
    template = mods / 'models/weapons/modules_069/muzzlebrakes/ak74_m24x15_muzzlebrake.model'
    build.static_part(files, model, template, {surface: (rows, faces)}, {surface: material}, origin)

    # Draw the isolated model with the lobby's existing icon rasterizer.
    maps = material_maps(art, material)
    pos, n, t, b, uv, _ = renderer.mesh(part)
    # Only the selected geometry defines the projected bounds.
    used = np.unique(tris[keep])
    render = renderer.Surface(surface, pos[used], n[used], t[used], b[used], uv[used], faces, *maps)
    view = {'ak74_legs': [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
            'rpd_legs': [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
            'paired_mag': [[.8, 0, .6], [0, 1, 0], [-.6, 0, .8]]}.get(key, renderer.RIGHT)
    icon = renderer.render([render], view, (171, 73), exposure=1.65)
    canvas = Image.new('RGBA', (171, 83))
    canvas.alpha_composite(icon, (0, 5))
    return model, renderer.with_shadow(canvas)


def material_maps(art, material):
    path = art / ('material_instances/' + material['material_name'] + '.material')
    effect = build.bcw.load(path)['material']['g_stage']['effect']
    return [np.asarray(Image.open(art / ('textures/' + effect['texture_' + k]['value'] + '.dds')).convert('RGBA'))
            for k in ('diffuse', 'normal', 'fresnel', 'roughness')]


def scope_icon(mods, art):
    model = mods / ('models/' + build.SCOPE_MODEL + '.model')
    # Use the optics renderer, including the glass. Match the long scope
    # in column 4, row 19, whose donor picture has a shallower angle than
    # the standard view for the short optics.
    parts = render_icon.parts(model, [art, mods])
    picture = render_icon.render(parts, tuple(2 * n for n in render_icon.CELL), -46, 19, 10)
    return render_icon.framed(picture)


def build_pack(args):
    ops, files, items, icons = [], {}, [], []
    for row, (item, key, gun, surface) in enumerate(PARTS, 11):
        if row >= 15:  # Row 15 is the optic.
            row += 1
        model, icon = shop_part(args.modules, args.stock if key == 'rpd_legs' else args.art, key, gun, surface, files)
        path = f'gameplay/items/attachments/parts/srp_{key}.options'
        # The item supplies a shop preview. The part set supplies the
        # global modification for this weapon and part when equipped.
        config = {
            'parameters': {'weight': 0.0, 'modification': 995000 + item},
            'modifications': [{'id': 995000 + item, 'modifiers': []}],
            'ui_desc': {'text_descriptions': {'name': 'st_srp_' + key, 'description': 'st_srp_' + key + '_desc'},
                        'icon': [row, 8], 'props_list': {}},
            'data': {'idle_model': model, 'aimed_model': model, 'type': 5, 'fov_factor': 1.0,
                     'near_plane_factor': 0.5, 'change_scope_factor': 1.0, 'hide_weapon_on_aim': False},
        }
        # Keep the empty modifier list indexed, as in the game's attachment schema.
        files[path] = build.bcw.dump(config)
        assert build.bcw.loads(files[path]) == config
        items.append(dict(base_cost=6000, cfg_name=path, dict_id=item, is_premium=False,
                          is_stack=False, item_category=22, name='srp_' + key))
        source = f'icons/LobbyMenu_AmmoIcons/r{row:02}c08.png'
        (args.out / source).parent.mkdir(parents=True, exist_ok=True)
        icon.save(args.out / source)
        icons.append(dict(row=row, col=8, source=source))
    # Match the existing 6x item's projection, zoom transition and cost.
    # This one has its own icon, modification and idle and aimed models.
    scope = build.SCOPE_ID
    path = 'gameplay/items/scopes/shop_scope_stk2_ak74.options'
    mod = 994000 + scope
    config = {
        'parameters': {'weight': .264, 'modification': mod},
        'modifications': [{'id': mod, 'modifiers': [
            {'path': ['data'], 'value': ['srp_scope', scope], 'type': 3},
            {'path': ['parameters', 'aim_offset'], 'value': 0.0, 'type': 0}]}],
        'ui_desc': {'text_descriptions': {'name': 'st_shop_scope_stk2_ak74_name',
                                          'description': 'st_shop_scope_stk2_ak74_description'},
                    'icon': [15, 8], 'props_list': {}},
        'data': {'idle_model': build.SCOPE_MODEL, 'aimed_model': build.SCOPE_MODEL + '_aim',
                 'fov_factor': .1667, 'near_plane_factor': .5, 'change_scope_factor': .82,
                 'hide_weapon_on_aim': True, 'type': 5},
    }
    files[path] = build.bcw.dump(config)
    items.append(dict(base_cost=17000, cfg_name=path, dict_id=scope, is_premium=False,
                      is_stack=False, item_category=22, name='shop_scope_stk2_ak74'))
    source = 'icons/LobbyMenu_AmmoIcons/r15c08.png'
    scope_icon(args.modules, args.art).save(args.out / source)
    icons.append(dict(row=15, col=8, source=source))
    for leaf, data in files.items():
        dest = args.out / 'files' / leaf
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        ops.append(dict(op='add_file', path=leaf))
    ops.append(dict(op='dictionary_add', table='items_dict', entries=items))
    ops.append(dict(op='atlas_icons_add', swf='flash_movies/lobby_menu.swf', symbol='LobbyMenu_AmmoIcons', icons=icons))
    pack = dict(format_version=1, id='weapon-parts', version=args.out.name.split('-')[-1],
                target_build='0.26g', description='AK-74 and RPD shop attachments', operations=ops,
                server={'items': [{'dict_id': i['dict_id']} for i in items]})
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f"weapon-parts@{pack['version']}\t{sha256(manifest.read_bytes()).hexdigest()}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('modules', 'stock', 'art', 'out'):
        parser.add_argument('--' + key, type=Path, required=True)
    args = parser.parse_args()
    # The release builder checks every prior numbered directory for pack.json.
    # An interrupted cook must never appear as an earlier published version.
    dest = args.out
    if dest.exists():
        parser.error(f'{dest} already exists')
    with tempfile.TemporaryDirectory(dir=dest.parent) as work:
        args.out = Path(work) / dest.name
        args.out.mkdir()
        build_pack(args)
        args.out.rename(dest)
