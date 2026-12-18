"""Project the four Louis Wain prints on the weapons in their lobby idle poses."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

from collection import DESIGNS, HERE, PORTS, options, painted

sys.path.insert(0, str(HERE.parent / 'ravens'))
import bake  # noqa: E402


def project_atlas(weapon, stem, group, ref):
    """Where the bolt and cover share a chart, give the visible surface priority."""
    surfaces = list(group)
    if weapon == 'val' and stem == 'vss':
        mid, k = ref
        for p in group:
            centres = p.position[p.triangles].mean(1)
            height = 340 - (centres[:, 1] - mid[1]) * k
            # The inside bolt shares its chart with the sloping cover.
            use = ((centres[:, 0] * k < -20.65 - .132 * (height-218)) & (height < 237))
            outside = copy.copy(p)
            outside.triangles = p.triangles[use]
            surfaces.append(outside)
    if weapon == 'fn_fnc' and stem == 'fn_fnc_receiver':
        mid, k = ref
        for p in group:
            centres = p.position[p.triangles].mean(1)
            use = ((centres[:, 0] * k > 6) & (centres[:, 1] > mid[1] + 85 / k))
            outside = copy.copy(p)
            outside.triangles = p.triangles[use]
            surfaces.append(outside)
    return bake.atlas(surfaces, *ref)


def edges(weapon, stem, atlas):
    """The plate insets are for surfaces that would stretch the side drawing."""
    x, y, z = np.moveaxis(atlas, 2, 0)
    if weapon == 'mp7' and stem == 'hk_mp7_black':
        label = (z > 0) & (x > 883) & (x < 1085) & (y > 203) & (y < 296)
        x[label] = 1970 - x[label]
        atlas[(y < 193) & (x > 444)] = 0
        rail = (x > 500) & (x < 1055) & (y < 208) & (abs(z) < 27)
        y[rail] = 81 - z[rail]
        grip = (x > 642) & (x < 772) & (y > 346) & (abs(z) < 23)
        rear, front = grip & (x < 676), grip & (x > 746)
        x[rear], x[front] = 513 + z[rear], 590 + z[front]
    if weapon == 'val':
        if stem == 'vss':
            # Wrap the original postcard caption around the cylindrical body.
            tube = (x > 1000) & (y > 195) & (y < 268)
            y[tube] = 231 + 31.7 * np.arctan2(y[tube] - 231, abs(z[tube]))
            caption = tube & (z > 0) & (x > 1042) & (x < 1462)
            x[caption] = 2504 - x[caption]
            # Keep the paper clear of the raised sight.
            atlas[(x >= 999) & (x < 1125) & (y < 195)] = 0
            top = (x > 520) & (x < 1000) & (y < 196) & (abs(z) < np.where(x < 842, 19, 13))
            y[top] = 69 - z[top]
        if stem == 'sr3m_mag':
            near = (x > 725) & (x < 771 + .31*(y-400)) & (y > 303) & (abs(z) < 21)
            far = (x > 858 + .31*(y-400)) & (y > 303) & (abs(z) < 16)
            x[near] = 1031 + z[near]
            x[far] = 1095 + z[far]
    if weapon == 'famas':
        if stem == 'm4_30_round_mag':
            near = (x > 389) & (x < 434 + .22*(y-500)) & (y > 428) & (abs(z) < 17)
            far = (x > 505 + .22*(y-462)) & (y > 428) & (abs(z) < 14)
            x[near] = 892 + z[near]
            x[far] = 960 + z[far]
        else:
            carry = (x > 585) & (x < 1292) & (y < 119) & (abs(z) < 19)
            y[carry] = 617 - z[carry]
            pad = (x > 64) & (x < 255) & (y < 162) & (abs(z) < 28)
            cheek = (x >= 255) & (x < 574) & (y < 203) & (abs(z) < 26)
            y[pad | cheek] = 76 - z[pad | cheek]
            sight = (x > 888) & (x < 1047) & (y > 120) & (y < 197)
            atlas[sight] = 0
    if weapon == 'fn_fnc':
        if stem == 'fn_fnc_mag':
            near = (x > 692) & (x < 730 + .18*(y-460)) & (y > 340) & (abs(z) < 14.5)
            far = (x > 785 + .12*(y-389)) & (x < 835) & (y > 340) & (abs(z) < 14.5)
            x[near] = 954 + z[near]
            x[far] = 1004 + z[far]
        if stem == 'fn_fnc_handguard':
            caption = (x > 861) & (x < 1123) & (z > 0)
            x[caption] = 1984 - x[caption]
        if stem == 'fn_fnc_receiver':
            signature = (x > 441) & (x < 607) & (y > 218) & (z > 0)
            x[signature] = 1048 - x[signature]
            top = (x > 490) & (x < 826) & (y < 201) & (abs(z) < 15)
            y[top] = 78 - z[top]


def project(bodies, model, clip, weapon, end, names, work, maps):
    work.mkdir()
    plate = work / 'plate.png'
    subprocess.run(['resvg', '--zoom', '3', HERE / f'{weapon}.svg', plate], check=True)
    ink = np.asarray(Image.open(plate).convert('RGBA'))
    art = painted.art

    def game(path):
        return (bodies.raw / art.raw_name(path)).read_bytes()

    parts = painted.renderer.right_handed(art.body(bodies, game, model, clip))
    bounds = bake.bounds(parts)
    settings = painted.renderer.config_strings(bodies.file(f'models/{model}.skinned_model/settings').read_bytes())
    groups = {}
    for part in parts:
        name = settings[f'material_settings.{part.name}.material_name']
        if name in names:
            groups.setdefault(name, []).append(part)
    for name in names:
        material = painted.renderer.config_strings(bodies.file(f'material_instances/{name}.material').read_bytes())
        group = groups[name]
        surface = group[0]
        surface.maps = [material[f'material.g_stage.effect.texture_{channel}.value']
                        for channel in ('diffuse', 'roughness')]
        # The projector reads both maps below one root. The FAMAS has them in two packs.
        for texture in surface.maps:
            relative = f'textures/{texture}.dds'
            link = work / relative
            link.parent.mkdir(exist_ok=True, parents=True)
            link.symlink_to(bodies.file(relative).resolve())
        stem = Path(surface.maps[0]).name
        print(weapon, stem, flush=True)
        atlas = project_atlas(weapon, stem, group, bounds)
        edges(weapon, stem, atlas)
        bake.render(work, surface, atlas, ink, maps / weapon, end)


def main():
    parser = options()
    parser.description = __doc__
    parser.add_argument('--modules', type=int, default=85)
    args = parser.parse_args()
    mods = args.packs / f'weapon-modules-{args.modules}'
    record = json.loads(mods.with_suffix('.modules-069d.json').read_text())
    ports = [args.packs / name for name in PORTS]
    with tempfile.TemporaryDirectory() as tmp:
        bodies, idle = painted.inputs(args, Path(tmp), mods, ports, [args.base_19])
        for weapon, end, names in DESIGNS.values():
            model = record['guns'][record['items'][weapon][1]]['model']
            clip, _ = idle(weapon, model)
            project(bodies, model, clip, weapon, end, names, Path(tmp) / weapon, args.maps)


if __name__ == '__main__':
    main()
