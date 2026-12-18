"""Use the existing leaf cards, stems and LODs in still indoor air."""

from mesh import field, get, parse, put, serialize
from materials import path

# These are the six stock visuals used as undergrowth and hanging roots.
# Only the leaves bend. The bark and the distant fern are already static.
ROOTS = ('aref_vc', 'aref_lod')
FERN = ('aa_vc', 'bb_lod1_')
STOCK = {
    'flora/bush_s_003': ('bush_small_1_sg', 'bush_small_lod_sg'),
    'flora/roots/roots_ceil_mass_02_': ROOTS,
    'flora/roots/roots_ceil_mass_03_': ROOTS,
    'flora/roots/roots_ontop_04_': (*ROOTS, 'tile_vc', 'tile_lod'),
    'level/08/moss/papor1_': FERN,
    'level/08/moss/papor1c_': FERN,
}
# The bare twigs, including the kindling beside the fire, come from
# London's shared flora. Never change wind on the map's own instances.
TWIGS = {f'flora/bush_s_dead_{i:03d}': ('bush_small_1_vc',) for i in (4, 6, 7)}
LEAVES = ('flora/bush_small', 'flora/roots_tree_leaves_05', 'flora/lvl8_bigtree_vc')
DRY = 'ported/v044a/flora/bush_small'
LOCAL = {name: 'level/chapel/flora/' + name.split('/')[-1] for name in (*STOCK, *TWIGS)}


def parts(surfaces):
    yield 'settings'
    yield 'render/export_properties'
    for surface in surfaces:
        yield f'render/{surface}/export_properties'
        yield f'render/{surface}/converted_model'


def models(sources):
    for name, surfaces in sources.items():
        for part in parts(surfaces):
            yield f'models/{name}.model/{part}'


INPUTS = [*models(STOCK), *map(path, LEAVES)]
LONDON_INPUTS = [*models(TWIGS), path(DRY)]


def sheltered(inputs):
    files = {}
    materials = {name: 'level/chapel/' + name for name in LEAVES}
    materials[DRY] = 'level/chapel/flora/twigs'
    for name, local in materials.items():
        material = parse(inputs[path(name)])
        put(material, 'material/g_stage/effect/wind_motion/value', field(0))
        files[path(local)] = serialize(material)

    for name, surfaces in (STOCK | TWIGS).items():
        for part in parts(surfaces):
            data = inputs[f'models/{name}.model/{part}']
            if part == 'settings':
                settings = parse(data)
                for label in surfaces:
                    slot = f'material_settings/{label}/material_name'
                    source = get(settings, slot)[1]
                    if source in materials:
                        put(settings, slot, field(materials[source]))
                data = serialize(settings)
            files[f'models/{LOCAL[name]}.model/{part}'] = data
    return files
