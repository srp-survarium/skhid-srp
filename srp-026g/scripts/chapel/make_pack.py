#!/usr/bin/env python3
"""Build the ruined chapel lobby from installed 0.26g resources and authored geometry."""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from mesh import LAMP, SURFACE, field, get, parse, put, serialize, set_fields
from nave import build
from structure import at
import foliage
import materials
from hearth import BONFIRE, TORCH_FLAME, FIRE_LIGHT, TORCH_LIGHT
from west import LANTERN_FLAME
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

TEMPLATE = 'projects/lobby_scene/stk2_bunker/client_project'
PROJECT = 'projects/lobby_scene/chapel/client_project'
FIRE = 'projects/lobby_scene/day/client_project'
# Use a local particle so only the hearth lamp lights nearby walls.
FIRE_FX = 'particles/fx/lights/bonfire.particle'
VOLUME = 'models/props/light/cone_light_volume.model/'
VOLUME_FILES = (
    'settings',
    'render/export_properties',
    'render/cone2sg1/export_properties',
    'render/cone2sg1/converted_model',
)
INPUTS = [
    FIRE,
    FIRE_FX,
    *materials.INPUTS,
    *foliage.INPUTS,
    LAMP + 'settings',
    LAMP + 'render/export_properties',
    SURFACE,
    *(VOLUME + name for name in VOLUME_FILES),
]


def object_of(project, kind, **filters):
    for obj in get(project, 'client_objects')[1]:
        if get(obj, 'game_object_type')[1] == kind and all(get(obj, k)[1] == v for k, v in filters.items()):
            return copy.deepcopy(obj)
    raise ValueError((kind, filters))


def project(inputs, visuals):
    # Keep the working character, weapon and squad coordinate frame, the
    # startup camera track, and the same two ambient sounds as the Bunker.
    scene = parse(inputs[TEMPLATE])
    objects = [
        o
        for o in get(scene, 'client_objects')[1]
        if get(o, 'game_object_type')[1] in ('track', 'object_sound')
    ]
    sky = object_of(scene, 'environment')
    set_fields(
        get(sky, 'properties'),
        sun_angle=30.6,
        sun_position_azimut=138.5,
        sun_color=(1.0, 0.86, 0.73, 1.0),
        sun_intensity=3.20,
        sky_clouds_color=(0.49, 0.39, 0.48, 1.0),
        bloom_intensity=0.64,
        bloom_ratio=0.15,
        sun_shadow_filter_radius=1.25,
        god_rays_intensity=0.76,
        god_rays_attenuation=2.3,
        mie_fog_bias=0.285,
        vignette_effect_power=3.85,
        image_grain_intensity=0.022,
        mie_fog_near_distance=8.2,
        mie_fog_far_distance=63.0,
        rayleigh_fog_near_distance=4.1,
        rayleigh_fog_far_distance=54.0,
        mie_fog_color=(0.225, 0.167, 0.335, 1.0),
        ao_saturation=1.29,
        ao_radius=0.47,
        use_sharpen=True,
        sharpen_amount=1.24,
    )
    objects.append(sky)
    sun = object_of(scene, 'light', light_type=4)
    objects.append(
        set_fields(
            sun,
            color=(1.0, 0.85, 0.72),
            intensity=3.20,
            is_cast_shadow=True,
            diffuse_influence_factor=1.0,
            specular_influence_factor=1.0,
            sun_shadow_map_size=2048,
        )
    )
    church = 'environment_probes/level_01/probe_day_4_4146639995885574160'
    probe = object_of(scene, 'environment_probe')
    objects.append(
        set_fields(
            probe,
            texture=church,
            textures=dict.fromkeys(('default', 'day', 'icon_renderer'), church),
            cubemap_resolution_index=3,
            position=(1, 2, 2),
            scale=(12, 8, 15),
            diffuse_multiplier=0.13,
            ambient_multiplier=0.136,
            specular_multiplier=0.34,
        )
    )

    def lamp(name, position, color, strength, radius, shadow=False):
        light = object_of(scene, 'light', name='lamp_1')
        objects.append(
            set_fields(
                light,
                name=name,
                full_name='chapel/' + name,
                position=position,
                color=color,
                intensity=strength,
                range=radius,
                is_cast_shadow=shadow,
                static_shadows=False,
            )
        )

    def fire(kind, position, size):
        obj = object_of(parse(inputs[FIRE]), 'particle')
        fx = 'fx/lights/' + kind
        objects.append(
            set_fields(
                obj,
                name=kind,
                full_name='chapel/' + kind,
                path=fx,
                lib_name=fx,
                position=position,
                scale=(size,) * 3,
            )
        )

    # This broad light also reaches the player and foreground gravel.
    # Only the small accent on the old fern crown is gone.
    lamp('fern', (-0.02, 1.35, 1.08), (1, 0.89, 0.75), 1.23, 2.39)
    lamp('shallows', (0.805, 0.39, 2.34), (1, 0.94, 0.88), 1.48, 0.75)
    lamp('brook', (1.15, 1.13, 5.3), (0.83, 0.84, 0.89), 0.68, 2.08)
    lamp('votives', at(-2.097, 1.054, -3.157), (1, 0.63, 0.37), 0.93, 1.46)
    lamp('wicks', at(-1.70, 1.019, -3.205), (1, 0.66, 0.41), 0.51, 0.69)
    lamp('pew', at(1.92, 2.54, -3.52), (0.62, 0.74, 0.97), 1.43, 2.34, True)
    lamp('oil_lamp', LANTERN_FLAME, (1, 0.58, 0.25), 1.22, 1.48, True)
    lamp('case_bounce', at(1.81, 0.61, -1.32), (1, 0.74, 0.54), 0.51, 1.10)
    lamp('pillar', (-1.6, 2.4, 4.1), (1, 0.84, 0.75), 0.57, 2.96)
    lamp('engraving', (-2.85, 1.12, 0.95), (1, 0.52, 0.31), 1.18, 1.73)
    lamp('aisle', (-1.35, 1.74, 1.52), (1, 0.88, 0.79), 0.63, 1.05)
    lamp('revetment', (3.24, 1.28, 4.77), (0.84, 0.76, 0.68), 0.53, 2.27)
    lamp('bank', (2.18, 1.18, 1.7), (0.91, 0.72, 0.45), 0.45, 1.98)
    lamp('mask', (-1.68, 2.94, 0.67), (1, 0.77, 0.61), 0.74, 2.37)
    lamp('carving', (4.44, 3.6, 6.13), (1, 0.96, 0.86), 3.6, 1.35)
    lamp('west', at(1.12, 3.91, -2.1), (0.68, 0.76, 0.96), 0.47, 4.7, True)
    lamp('key', (-1.35, 2.7, -1.6), (1, 0.84, 0.70), 0.96, 3.8, True)
    lamp('roof', (1.7, 3.9, 3), (0.73, 0.78, 1), 0.075, 6)
    lamp('windows', (3, 3.4, 8.6), (0.73, 0.79, 1), 0.089, 6)
    lamp('sconce', at(3.07, 1.24, 0.27), (1, 0.65, 0.38), 0.81, 1.44)
    # End the wreath's shadow volume above the hinge tips. A second,
    # softer light picks out the ironwork down to the two pulls.
    lamp('wreath', at(0.36, 2.755, -3.21), (1, 0.88, 0.72), 0.72, 1.105, True)
    lamp('ironwork', at(0.65, 2.39, -3.08), (1, 0.88, 0.72), 0.27, 1.95)
    lamp('steps', at(-0.39, 0.43, -2.77), (1, 0.87, 0.69), 0.62, 1.31)
    lamp('stones', (-2.0, 0.88, 0.72), (0.94, 0.83, 0.74), 0.42, 1.86)
    lamp('stall', at(2.94, 1.65, 2.71), (0.53, 0.63, 0.88), 0.44, 2.25)
    lamp('return', at(-4.3, 1.32, -0.14), (0.59, 0.66, 0.91), 0.31, 2.6)
    lamp('gallery', (-3.09, 2.95, 1.53), (1, 0.87, 0.77), 1.15, 1.64)
    lamp('stair', (-2.5, 1.31, 2.04), (1, 0.77, 0.65), 0.58, 1.25)
    lamp('landing', at(-4.87, 1.48, 2.24), (0.73, 0.80, 0.95), 0.23, 1.36)
    lamp('bounce', (4.38, 1.11, 3.78), (0.96, 0.59, 0.33), 0.14, 1.67)
    lamp('threshold', at(-0.57, 1.24, 11.70), (0.90, 0.82, 0.87), 0.41, 2.58)
    lamp('warm', FIRE_LIGHT, (1, 0.43, 0.12), 1.36, 1.88, True)
    lamp('torch_light', TORCH_LIGHT, (1, 0.48, 0.18), 0.39, 1.45)
    fire('chapel_bonfire', BONFIRE, 0.345)
    fire('torch', TORCH_FLAME, 0.137)
    put(scene, 'client_objects', (4, objects))
    put(scene, 'render_visuals', (4, visuals))

    def box(p, s):
        name = 'resources/models/editor/walker_collision.model/collision#' + ''.join(f'[{v:.2f}]' for v in s)
        return field(dict(rotation=(0, 0, 0), position=p, scale=s, lib_name=name, cgroup=8, cmask=16))

    # The orbit tests a ray through the centre of the view. Leave
    # clearance at the edges of the camera's near plane as well.
    boxes = [
        box((0, 0.16, 0), (6, 0.16, 6)),
        box((0, 3.46, 0), (6, 0.18, 6)),
        box((-2.23, 2, 0), (0.22, 2, 5)),
        box((2.95, 2, 0), (0.22, 2, 5)),
        box((0, 2, -4.04), (6, 2, 0.24)),
        # The carved figure, arcade, and the post by the choir stalls.
        box((-1.76, 2, 2.0), (0.65, 2, 0.83)),
        box((-1.42, 2, 3.54), (1.02, 2, 1.15)),
        box((2.65, 2, -3.4), (1.05, 2, 1.49)),
        # Low foliage on the right bank and at the west entrance.
        box((2.75, 0.34, 1.58), (0.64, 0.34, 0.86)),
        box((-1.95, 0.36, -3.6), (0.6, 0.36, 0.78)),
    ]
    put(scene, 'collision_objects', (4, boxes))
    return serialize(scene)


def make(inputs, out):
    files, visuals = foliage.sheltered(inputs), []

    def visual(name, pos=(0, 0, 0), size=1.0, yaw=0.0, roll=0.0, pitch=0.0):
        name = foliage.LOCAL.get(name, name)
        scale = size if isinstance(size, tuple) else (size,) * 3
        visuals.append(
            field(
                dict(rotation=(pitch, yaw, roll), position=pos, lib_name=name, visual_name=name, scale=scale)
            )
        )

    for name, model in build(visual).items():
        model.write(inputs, files, name)
        visual(name)
    # Give the stock shaft a local material without changing the dust in
    # existing maps. These are render-only, like the other lobby visuals.
    for path in VOLUME_FILES:
        data = inputs[VOLUME + path]
        if path == 'settings':
            settings = parse(data)
            put(settings, 'material_settings/cone2sg1/material_name', field('level/chapel/sunshaft'))
            data = serialize(settings)
        files['models/level/chapel/sunshaft.model/' + path] = data
    files.update(materials.materials(inputs))
    bonfire = parse(inputs[FIRE_FX])
    for _, node in get(bonfire, 'LOD 0/children')[1]:
        properties = get(node, 'properties')
        if get(properties, 'Name')[1] == 'light':
            set_fields(properties, Enabled=False)
    files['particles/fx/lights/chapel_bonfire.particle'] = serialize(bonfire)
    files[PROJECT] = project(inputs, visuals)
    for path, data in files.items():
        if not path.endswith('converted_model'):
            assert serialize(parse(data)) == data, path
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    # Include the bytes in the manifest digest too. The list of add_file
    # paths alone stays the same when, for example, a light is retuned.
    digest = hashlib.sha256()
    for path in sorted(files):
        digest.update(path.encode() + b'\0' + hashlib.sha256(files[path]).digest())
    pack = dict(
        format_version=1,
        id='lobby-chapel',
        version='3',
        target_build='0.26g',
        description='Ruined chapel lobby, projects/lobby_scene/chapel',
        requires=['lobby-stk2-bunker', 'london-v042'],
        operations=[dict(op='add_file', path=p) for p in sorted(files)],
        notes=[
            'Built by srp-026g/scripts/chapel/make_pack.py from lobby-stk2-bunker@8 and london-v042@7.',
            'Content SHA-256: ' + digest.hexdigest(),
        ],
    )
    manifest = json.dumps(pack, indent=2) + '\n'
    (out / 'pack.json').write_text(manifest)
    manifest = pack_manifest.seal(out)
    print(
        len(visuals),
        'visuals,',
        len(files),
        'files, pack.json',
        hashlib.sha256(manifest).hexdigest(),
    )


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--db', type=Path, required=True)
    parser.add_argument('--bunker', type=Path, required=True, help='lobby-stk2-bunker-8 pack directory')
    parser.add_argument('--game-data', default='srp-game-data')
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        parser.error('use a new output directory')
    bunker = json.loads((args.bunker / 'pack.json').read_text())
    if (bunker['id'], bunker['version']) != ('lobby-stk2-bunker', '8'):
        parser.error('expected the lobby-stk2-bunker@8 template')
    london = args.bunker.with_name('london-v042-7')
    source = json.loads((london / 'pack.json').read_text())
    if (source['id'], source['version']) != ('london-v042', '7'):
        parser.error('expected london-v042@7 beside the bunker pack')
    with tempfile.TemporaryDirectory() as d:
        raw = Path(d) / 'raw'
        subprocess.run([args.game_data, 'get', '--db', args.db, '--out', raw, *INPUTS], check=True)
        inputs = {p: (raw / p).read_bytes() for p in INPUTS}
        inputs[TEMPLATE] = (args.bunker / 'files' / TEMPLATE).read_bytes()
        inputs.update({p: (london / 'files' / p).read_bytes() for p in foliage.LONDON_INPUTS})
        make(inputs, args.out)
