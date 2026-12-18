"""Chapel-only material instances, using textures from the 0.26g client."""

from mesh import field, get, parse, put, serialize
from structure import GLASS, OAK, SOIL, STONE, WEST_GLASS

LIGHT = 'props/light/light_emitters_emissive'
LEAF = 'flora/lvl8_bigtree'
WATER = 'water/water_l05_geyser'
PLANK = 'tiled/wood/wood_cut_02'
EARTH = 'tiled/earth/ground_01'
IRON = 'tiled/metal/metal_rust_02'
ROCK = 'level/level_09/rock_09'
FEATHER = 'character/human/edge_keeper_07/edge_keeper_07_feather'
CONE = 'fx/cone_volume_material'


def path(name):
    return f'material_instances/{name}.material'


INPUTS = [path(n) for n in (LIGHT, LEAF, WATER, SOIL, OAK, PLANK, IRON, CONE)]


def materials(inputs):
    files = {}

    def instance(name, template, *, stage='g_stage', properties=None, **settings):
        if path(name) in files:
            raise ValueError(f'Duplicate Chapel material {name}')
        material = parse(inputs[path(template)])
        tree = get(material, 'material/' + stage)
        for k, v in (properties or {}).items():
            put(tree, k + '/value', field(v))
        effect = get(tree, 'effect')
        for k, v in settings.items():
            put(effect, k + '/value', field(v))
        files[path(name)] = serialize(material)

    def luminous(name, base, roughness, emission, strength, shadow=False, *, specular=1.0, transmission=None):
        # Disable the fixture textures so the glass and wax do not
        # inherit the lamp's metalwork.
        instance(
            name,
            LIGHT,
            properties={'is_cast_shadow': shadow},
            use_tdiffuse=False,
            use_nmap=False,
            use_troughness=False,
            constant_roughness=roughness,
            constant_specular_intensity_max=specular,
            constant_diffuse=(*base, 1.0),
            use_emissive_map=transmission is not None,
            **({'texture_emissive': transmission} if transmission is not None else {}),
            constant_emissive=(*emission, 1.0),
            constant_emissive_multiplier=strength,
        )

    for name, tint in (GLASS | WEST_GLASS).items():
        # A small amount of scattered light in weathered glass.
        if not name.startswith('level/chapel/opal'):
            gray = 0.21 * tint[0] + 0.72 * tint[1] + 0.07 * tint[2]
            tint = tuple(0.94 * c + 0.06 * gray for c in tint)
        luminous(name, tuple(c * 0.15 for c in tint), 0.21, tint, 1.02)

    # Mottled light through the last pale panes above the pew. The fine
    # grain of the plaster varies transmission across the cuts.
    luminous(
        'level/chapel/clouded',
        (0.062, 0.08, 0.11),
        0.48,
        (0.51, 0.64, 0.88),
        2.35,
        specular=0.15,
        transmission='tiled/stucco/stucco_01',
    )

    wax = (0.43, 0.39, 0.32)
    luminous('level/chapel/wax', wax, 0.68, (1, 0.81, 0.65), 0.009, True)
    luminous('level/chapel/wax_lit', wax, 0.38, (1, 0.56, 0.22), 0.13, True)
    luminous('level/chapel/flame', (0.21, 0.14, 0.05), 0.44, (1, 0.78, 0.42), 8.5)
    luminous('level/chapel/flame_tip', (0.22, 0.09, 0.02), 0.44, (1, 0.35, 0.065), 3.1)
    # Dry stalks and cloth catch little of the hard reflection from the window.
    luminous(
        'level/chapel/madder', (0.38, 0.028, 0.017), 0.84, (0.24, 0.013, 0.008), 0.026, True, specular=0.02
    )
    luminous('level/chapel/straw', (0.43, 0.24, 0.073), 0.86, (0.32, 0.15, 0.046), 0.018, True, specular=0.07)

    def weathered(name, stock, tint, specular):
        instance(
            'level/chapel/' + name,
            stock,
            use_diffuse_attenuation=True,
            constant_diffuse_attenuation_color=(*tint, 1.0),
            constant_specular_intensity_max=specular,
        )

    weathered('silt', SOIL, (0.83, 0.81, 0.76), 0.82)
    weathered('truss', OAK, (0.36, 0.35, 0.36), 0.34)
    weathered('deck', PLANK, (0.54, 0.53, 0.52), 0.29)
    weathered('came', IRON, (0.068, 0.079, 0.099), 0.12)
    weathered('fruitwood', OAK, (0.18, 0.095, 0.068), 0.11)
    # The Keeper's feather atlas supplies both greys. The specular map
    # carries the same barb detail in charcoal for the head and wings.
    for name, diffuse in [('plumage', FEATHER + '_smap'), ('mantle', FEATHER)]:
        instance(
            'level/chapel/' + name,
            OAK,
            texture_diffuse=diffuse,
            texture_normal=FEATHER + '_nmap',
            texture_roughness=FEATHER + '_smap',
            scale_detail_normal=0.14,
            constant_specular_intensity_max=0.22,
        )
    instance(
        'level/chapel/sunshaft',
        CONE,
        stage='forward',
        constant_transparency=0.53,
        constant_volume_color=(1.0, 0.87, 0.69, 0.87),
    )
    # Use the same shipped shader variant as the beams, with the stone
    # maps from Level 09 and a fine granular detail normal on the mortar.
    instance(
        STONE,
        OAK,
        texture_diffuse=ROCK,
        texture_normal=ROCK + '_nmap',
        texture_roughness=ROCK + '_smap',
        texture_detail_normal='det/con_01_nmap',
        tile_detail_normal=8.0,
        scale_detail_normal=1.0,
        constant_specular_intensity_max=0.68,
    )
    # The loose stones use an opaque stock shader. The earth's own
    # specular texture is absent, so use the adjoining bank's texture.
    instance(
        'level/chapel/earth',
        OAK,
        texture_diffuse=EARTH,
        texture_normal=EARTH + '_nmap',
        texture_roughness='tiled/trash/trash_dirt_spec',
        use_diffuse_attenuation=True,
        constant_diffuse_attenuation_color=(1.44, 1.16, 0.88, 1.0),
        constant_diffuse_attenuation_color_multiplier=1.35,
        scale_detail_normal=0.24,
        constant_specular_intensity_max=0.36,
    )
    instance(
        'level/chapel/frond',
        LEAF,
        constant_diffuse_attenuation_color=(1.86, 1.32, 1.35, 1.0),
        constant_diffuse_attenuation_color_multiplier=3.92,
        use_emissive=True,
        use_emissive_map=True,
        # The leaf specular map is linear grayscale and carries both
        # rib and blade detail, including the darker undersides.
        texture_emissive=LEAF + '_spec',
        constant_emissive=(0.49, 0.476, 0.335, 1.0),
        constant_emissive_multiplier=5.1,
    )
    # A softer green on the fronds in the shadow of the far bank.
    instance(
        'level/chapel/bracken',
        LEAF,
        alpha_ref=0.42,
        use_emissive=True,
        use_emissive_map=True,
        texture_emissive=LEAF,
        constant_emissive=(0.48, 0.98, 0.75, 1.0),
        constant_emissive_multiplier=0.23,
    )
    # Shallow water blends with the actual stream bed by the depth behind
    # each pixel. This shader also samples a cubemap outside the screen.
    instance(
        'level/chapel/brook',
        WATER,
        stage='forward',
        texture_reflection='environment_probes/level_01/probe_day_4_2215712110925156141',
        water_fog_color=(0.184, 0.209, 0.149, 1.0),
        wave_fog_density=0.705,
        soft_intersection_factor=0.32,
        wave_power=0.037,
        foam_intensity=0.014,
    )
    return files
