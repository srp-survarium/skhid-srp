"""Put out both Londons' garage lights without renumbering the project tables."""
import bcw

PORTS = {'v032a': 'london-v032-4', 'v044a': 'london-v042-7'}
SPORES = 'fx/level_09_seep/spores'
CHARGER = 'mode_chargers_props/4/spot_light/spot_light'
TRANSMITTER = 'mode_cp_props/point_light(1)/point_light'
DEVICE_COLOR = [.16, .32, .3]
# Reuse one of the central fills in each weather for the same dim indirect light.
BOUNCE = {'day': 'ambient_light(132)', 'evening': 'ambient_light(273)', 'rain': 'ambient_light(162)'}
CONCRETE = 0xff8e867a - 2**32  # packed ABGR
# World bounds of the west ramp in all v032a projects and v044a daylight.
WEST = dict(position=[-21.268, 2.648, 10.779], rotation=[0., -.356, 0.],
            scale=[6.816, 2.49, 15.131], probe_side_width=.4)


def west_probes():
    # Rain and evening in the later port omit garage(11). In this gap the
    # outdoor cubemap reaches the car and ceiling. Copy the neighbouring
    # probe after set_entry blacks it out, retaining each mode's own texture.
    folder = 'environment_and_lights/probes/processed/garage/'
    return [dict(files=f'projects/v044a_level_09/{weather}_*/client_project',
                 expected_files=5, list='client_objects', at_end=True,
                 like=dict(full_name=folder + 'garage(12)'),
                 values=dict(name='garage(11)', full_name=folder + 'garage(11)', **WEST))
            for weather in ('evening', 'rain')]


def in_parking(obj):
    x, y, z = obj['position']
    return 0 < y < 4.7 and abs(x) < 35 and abs(z) < 22


def replacement(obj, bounce):
    if not in_parking(obj):
        return
    x = obj['position'][0]
    kind = obj['game_object_type']
    if kind == 'environment_probe' and obj['name'].startswith('garage'):
        # Keep each probe's coverage over the outdoor cubemap. These are the two
        # multipliers 0.26 actually reads, including for the baked lamp reflections.
        return dict(diffuse_multiplier=0, specular_multiplier=0)
    if kind == 'ambient_light':
        # The renderer adds color * (intensity - 1) only above 1. See renderer-026g §5.
        # Take the low bounce past the half-buried columns at the north sand
        # bank and the ends of the ducts (Z ±30.5), stopping below the slab.
        if obj['name'] == bounce:
            # The underside of the deck is at 4.726. The old box ended
            # below it at 4.65, leaving a black rectangle behind the ducts.
            return dict(geometry=1, position=[0., 2.53, 0.], scale=[33., 2.41, 32.],
                        side_width=.19, color=CONCRETE, intensity=1.065)
        return dict(color=CONCRETE, intensity=1.061 if abs(x) > 24 else 1.019)
    if kind == 'light' and obj['lib_name'] == 'spot_light':
        return dict(intensity=0)
    if kind == 'particle':
        if obj['lib_name'] == 'fx/lights/bonfire':
            return dict(lib_name=SPORES, scale=[.65] * 3)
        if obj['lib_name'] in ('fx/environment/level_09/roof_sand_scroll_small', 'fx/environment/fly'):
            return dict(lib_name=SPORES)
    if kind == 'damage_zone' and obj['damage_type'] == 'fire':
        # Keep both barrel collision shapes and their names. Cold metal no longer burns.
        return dict(max_hit=0)


def original(value):
    """Match the editor's metre precision for set_entry, including native float3s."""
    if isinstance(value, tuple):
        return [round(component, 4) for component in value]
    return round(value, 4) if isinstance(value, float) else value


def dark_fixture(port):
    return f'level/09/srp/{port}_spent_tubes'


def build_files(packs):
    """Keep the original fittings, dark even under the brightest living pendant."""
    files = {}
    for port, pack in PORTS.items():
        source = f'material_instances/ported/{port}/props/light/lamp_lights.material'
        material = bcw.load(packs / pack / 'files' / source)
        effect = material['material']['g_stage']['effect']
        if effect['use_emissive']['value']:
            raise ValueError(f'{source}: expected the unlit fixture material')
        # Even the switched-off glass is painted white in the map's atlas.
        # Attenuate its diffuse return and wet highlights only in this garage.
        effect['constant_diffuse']['value'] = (.32, .30, .27, 1.)
        effect['constant_specular_color_multiplier']['value'] = (.22, .21, .19)
        files[f'material_instances/{dark_fixture(port)}.material'] = bcw.dump(material)
    return files


def fixtures(port):
    material = f'ported/{port}/props/light/lamp_lights'
    yield 'lamp_lights_on', material + '_light', dark_fixture(port)
    yield 'lamp_lights', material, dark_fixture(port)


def build(packs, paths):
    entries = []
    for port, pack in PORTS.items():
        for weather, bounce in BOUNCE.items():
            prefix = f'projects/{port}_level_09/{weather}_'
            source = packs / pack / 'files' / (prefix + '4/client_project')
            shared = []
            for obj in bcw.load(source)['client_objects']:
                changes = replacement(obj, bounce)
                if changes:
                    shared.append({'where': {'full_name': obj['full_name']},
                                   'from': {k: original(obj[k]) for k in changes}, 'to': changes})
            for path in paths:
                if not path.startswith(prefix):
                    continue
                entries.extend(dict(file=path, list='client_objects', **edit) for edit in shared)
                # The objective devices have their own lights. Leave their active
                # sparks, hum and status indicators, shrinking the amber spill to
                # a cold glint right at the equipment.
                if path == prefix + '3/client_project':
                    entries.append({'file': path, 'list': 'client_objects',
                                    'where': {'full_name': CHARGER},
                                    'from': {'color': [.91, .882, .722], 'range': 10.3},
                                    'to': {'color': DEVICE_COLOR, 'range': 4.6}})
                if path == prefix + '5/client_project':
                    entries.append({'file': path, 'list': 'client_objects',
                                    'where': {'full_name': TRANSMITTER},
                                    'from': {'color': [.875, .722, .573]},
                                    'to': {'color': DEVICE_COLOR}})
    return dict(set_entry=entries)


def check_project(by_name):
    """Audit the final scene, including mode props absent from the source weather template."""
    garage = [obj for name, obj in by_name.items() if in_parking(obj)
              and not name.startswith('anomaly/stalactite/')]

    def objects(kind):
        return [o for o in garage if o['game_object_type'] == kind]

    probes = objects('environment_probe')
    assert len(probes) == 14
    west, = (o for o in probes if o['name'] == 'garage(11)')
    assert west['enabled'] and west['geometry'] == 1 and west['affect_diffuse']
    assert west['smart_attenuation'] and west['radius'] == 5
    assert west['texture'] in west['textures'].values()
    assert all(original(west[k]) == value for k, value in WEST.items())
    assert all(o['diffuse_multiplier'] == o['specular_multiplier'] == 0 for o in probes)
    fills = objects('ambient_light')
    assert len(fills) in (10, 11) and sum(o['geometry'] == 1 for o in fills) == 1
    sky, = (o for o in fills if o['geometry'] == 1)
    assert 4.726 <= sky['position'][1] + sky['scale'][1] - sky['side_width'] < 4.8
    assert all(o['color'] == CONCRETE and 1 < o['intensity'] < 1.12 for o in fills)
    lights = objects('light')
    assert sum(o['lib_name'] == 'spot_light' and o['intensity'] == 0 for o in lights) == 6
    for light in lights:
        if light['intensity']:
            assert light['full_name'] in (CHARGER, TRANSMITTER) and light['range'] < 4.7
            assert [round(c, 3) for c in light['color']] == DEVICE_COLOR

    cold = [o for o in objects('damage_zone') if o['damage_type'] == 'fire']
    assert len(cold) == 2 and all(o['max_hit'] == 0 for o in cold)
    particles = objects('particle')
    assert sum(o['lib_name'] == SPORES for o in particles) in (3, 10)
    for effect in particles:
        if effect['lib_name'] != SPORES:
            assert effect['full_name'].startswith(('mode_chargers_props/', 'mode_cp_props/'))
            assert effect['lib_name'] in ('fx/environment/magnetic_field',
                                          'fx/environment/light_sparks2_plane', 'fx/environment/light_sparks1')
