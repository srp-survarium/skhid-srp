"""Water, cold air and mineral dust in the limestone chamber."""
from collections import Counter
from dataclasses import dataclass
from math import dist
from pathlib import Path
import struct

import bcw
import bloom
import canopy
import lift
from garage import BAYS, SCHOOL

FX = 'fx/level_09_seep/'
ROOT = 'anomaly/stalactite/fx/'
DROPS = 'scapes/level_04/rain/3d_water_drops'
KNOCK = 'scapes/level_09_seep/door'
RADIO = 'scapes/level_09_seep/radio'
WATER = 'material_instances/fx/environment/rain.material'
RIPPLE = 'fx/level_1_anomaly/mega_ripple'
POINTS = 'material_instances/fx/level_2_anomaly_2/points_small.material'
LIGHT = 'fx/anomaly/light_idle'
ZERO = (0., 0., 0.)


def particle(stock, path, material):
    """Keep one native emitter and its own curves, in the engine's evaluation order."""
    tree = bcw.load(stock / f'particles/fx/{path}.particle')
    root = tree['LOD 0']
    key, = [k for k in root['children_order'] if root['children'][k]['properties']['Material'] == material]
    emitter = root['children'][key]
    root['children_order'] = [key]
    root['children'] = {key: emitter}
    nodes = {n['node_config_field']: n['properties'] for n in emitter['children'].values()}
    # A curve appears twice, inline and in the editor's library of data sources.
    # Share the curve during editing so both copies agree when written.
    for node in (emitter['properties'], *nodes.values()):
        for value in node.values():
            if isinstance(value, dict) and 'selected_source' in value:
                name = value['selected_source']
                source = next(table[name] for table in tree['data_sources'].values() if name in table)
                source.update({k: v for k, v in value.items() if k in source})
    return tree, emitter['properties'], nodes


def rescale(curve, *factors):
    """Scale values and Bezier handles together. Keep the artist's random distributions."""
    sources = [curve['source']] if len(factors) == 1 else [curve[f'source{i}'] for i in range(3)]
    for source, factor in zip(sources, factors, strict=True):
        for key in source['data']['curve0'].values():
            for field in ('position', 'left_tangent', 'right_tangent'):
                t, y = key[field]
                key[field] = (t, y*factor)


def spores(stock):
    # Keep the slow tumble and 8x8 layout of the School atlas, leaving
    # out the second, large smoke emitter.
    tree, emitter, nodes = particle(stock, 'level_4_anomaly/spori_mini', 'fx/level_4_anomaly/spori')
    emitter['Material'] = FX + 'spores'
    emitter['MaxParticles'] = emitter['BurstList']['Burst[0]']['Count'] = 1
    domain = nodes['InitDomain']['DomainType']
    domain['selected_value'] = 'Sphere'
    domain['Sphere']['RadiusOuter'] = 1
    nodes['Billboard']['MovieFrameRate'] = 7
    rescale(nodes['InitSize']['InitSize'], .26, .26, .26)
    rescale(nodes['InitRotRate']['InitRotRate'], .13, .13, .13)
    for row in nodes['ColorLife']['ColorLifeMatrix']['source']['data'].values():
        for key in row.values():
            key['color'] = (1., 1., 1., 1.)
    return bcw.dump(tree)


def vapour(stock, name, maximum, rate):
    """Keep the native smoke's soft birth and death at every scale."""
    tree, emitter, nodes = particle(stock, 'level_4_anomaly/radial_smoke', 'fx/level_4_anomaly/smoke_sample')
    emitter.update(Material=FX + name, MaxParticles=maximum)
    rescale(emitter['Rate'], rate/100.)
    nodes['InitDomain']['DomainType']['selected_value'] = 'Sphere'
    return tree, nodes


def mist(stock):
    # The low air pools in short eddies along the hollows. Leave black
    # water visible between them, even when looking across several bays.
    tree, nodes = vapour(stock, 'mist', 5, 1.60)
    nodes['Billboard']['ScreenAlignment'] = 'Rectangle'
    nodes['InitDomain']['Scale'] = (1.84, .121, 1.57)
    rescale(nodes['InitRotation']['InitRotation'], .095, .095, .095)
    rescale(nodes['InitRotRate']['InitRotRate'], .065, .065, .065)
    rescale(nodes['InitSize']['InitSize'], 2.18, .83, .74)
    nodes['RandomTargetVeloc'].update(Translate=(.93, -.08, -.34), VelocityMultiplier=.159)
    for row in nodes['ColorLife']['ColorLifeMatrix']['source']['data'].values():
        peak = row['element1']
        peak['position'] = (.31, peak['position'][1])
    return bcw.dump(tree)


def draught(stock, side, inward):
    # The warm air from each ramp meets the cold floor. Broken, translucent
    # layers descend in opposing directions against the bright openings.
    tree, nodes = vapour(stock, side, 6, 1.74)
    nodes['Billboard'].update(LockAxisFlags='None', ScreenAlignment='Rectangle')
    nodes['InitDomain']['Scale'] = (.68, .47, 1.52)
    rescale(nodes['InitRotation']['InitRotation'], .84, .84, .84)
    rescale(nodes['InitRotRate']['InitRotRate'], .26, .26, .26)
    rescale(nodes['InitSize']['InitSize'], 2.91, 1.93, 1.93)
    nodes['RandomTargetVeloc'].update(Translate=(2.76*inward, -.91, -1.08*inward), VelocityMultiplier=.34)
    return bcw.dump(tree)


def breath(stock):
    # Condensation rolls off the cold face and disperses under the
    # beam. Keep the central silhouette visible between short wisps.
    tree, nodes = vapour(stock, 'breath', 4, 1.17)
    nodes['Billboard'].update(LockAxisFlags='None', ScreenAlignment='Rectangle')
    # The smoke texture has two bright ridges. Vary their orientation
    # and keep the wisps nearly round so they don't line up in bars.
    nodes['InitDomain']['Scale'] = (1.12, .17, .58)
    rescale(nodes['InitRotation']['InitRotation'], .72, .72, .72)
    rescale(nodes['InitRotRate']['InitRotRate'], .32, .32, .32)
    rescale(nodes['InitSize']['InitSize'], 1.48, 1.13, 1.13)
    nodes['RandomTargetVeloc'].update(Translate=(1.22, -.57, -.46), VelocityMultiplier=.18)
    return bcw.dump(tree)


def powder(stock):
    # A few chalky crumbs shear off the ragged edges. The same soft
    # texture at centimetre scale catches light in individual grains.
    tree, nodes = vapour(stock, 'powder', 5, 1.45)
    nodes['Billboard']['LockAxisFlags'] = 'None'
    nodes['InitDomain']['Scale'] = (.76, .13, .33)
    rescale(nodes['InitSize']['InitSize'], .044, .044, .044)
    nodes['RandomTargetVeloc'].update(Translate=(-.18, -2.4, .21), VelocityMultiplier=.43)
    return bcw.dump(tree)


@dataclass(frozen=True)
class Fall:
    span: float      # m from the toe down to the wet surface
    speed: float     # m/s
    rate: float      # drops/s
    gauge: float     # fraction of a stock rain streak


@dataclass(frozen=True)
class Pool(Fall):
    diameter: float


# The wet centres throw rings. Elsewhere the streak sinks into the crust,
# planks or sand. Group similar fall distances so neighbouring tips can
# drip at different intervals without making a particle file per tip.
FALLS = {
    'drip': Pool(2.378, 6.46, 2.13, .52, .23),
    'spring': Pool(2.560, 6.92, 2.47, .46, .18),
    'bead': Pool(2.686, 7.09, 1.17, .35, .135),
    'runnel': Fall(1.789, 5.84, 1.37, .34),
    'shelf': Fall(1.059, 4.52, 1.46, .38),
    'cuff': Fall(1.206, 4.82, .72, .29),
    'fork': Fall(2.471, 6.04, .91, .31),
    'edge': Fall(2.659, 6.35, 1.38, .36),
    'comb': Fall(2.876, 6.92, .83, .33),
    'plank': Fall(2.198, 5.96, 1.51, .41),
    'sand': Fall(3.041, 7.36, 1.21, .46),
    'lip': Fall(3.161, 7.28, 1.65, .43),
    'film': Fall(3.266, 7.13, .77, .31),
    'filament': Fall(3.359, 7.51, 1.09, .39),
    'straw': Fall(3.448, 7.62, .68, .32),
}

# Lobe index, measured landing in world metres, and fall. Keep clear of
# the radio, the sleeping figure, and all six search openings.
LEAKS = {
    'crossing': ((0, .578, 'drip'), (5, .686, 'fork'), (8, .578, 'edge')),
    'pillar': ((0, .580, 'spring'), (10, .580, 'comb'), (4, .580, 'bead')),
    'elbow': ((0, .586, 'drip'), (2, .592, 'edge')),
    'wgate': ((0, .815, 'sand'),),
    'wcoil': ((0, .607, 'filament'),),
    'rib': ((0, .584, 'film'),),
    'north': ((0, .606, 'straw'),),
    'clasp': ((0, .585, 'straw'),),
    'center': ((0, .633, 'film'),),
    'pool': ((0, .646, 'lip'), (1, .621, 'film')),
    'road': ((0, .609, 'filament'), (1, .607, 'straw')),
    'roost': ((0, .577, 'film'),),
    'east': ((0, .657, 'lip'), (2, .661, 'straw')),
    'egate': ((0, 1.837, 'plank'),),
    'vault': ((0, .580, 'lip'),),
}


def springs():
    hearts = {bay.name: bloom.throat(bay) for bay in BAYS}
    hearts.update({k: bloom.satellite(k, x, z) for k, x, z, _ in canopy.groups()})
    for name, leaks in LEAKS.items():
        heart = hearts[name]
        for i, floor, effect in leaks:
            yield effect, f'{name}_{i}', heart.tip(i), floor
    # Second tooth at the lower lift. Its slanted tip survives every LOD.
    # A single streak disappears into the sloped bend, without a flat ring.
    yield 'runnel', 'outfall', lift.world(-.176082, 2.626, -.037031), .837
    # The north duct drips over two stepped pools. No flat impact
    # sprite on the sloped sand and the corrugated spill edge.
    yield 'shelf', 'bonnet', (-2.960, 3.862, 20.434), 2.808
    yield 'cuff', 'rail', (-5.066, 3.887, 20.477), 2.696


def level(source, value):
    # A random launch speed gives a different landing time on every
    # frame. Flatten both Bezier handles as well as the key itself.
    for key in source['data']['curve0'].values():
        for field in ('position', 'left_tangent', 'right_tangent'):
            key[field] = (key[field][0], value)


def impact(stock, tree, fall):
    # Start a second emitter on the very same rate clock. It waits at
    # zero size for the flight time, then expands and fades in 310 ms.
    copy, emitter, nodes = particle(stock, 'material_hits/walker_water', RIPPLE)
    flight = fall.span/fall.speed
    hold = flight/(flight+.31)
    emitter.update(Material=FX+'ring', MaxParticles=2, BurstList={}, EmitterLoops=0, Duration=0)
    level(emitter['Rate']['source'], fall.rate)
    level(emitter['LifeTime']['source'], flight+.31)
    domain = nodes['InitDomain']
    domain['DomainType']['selected_value'] = 'Point'
    domain['Translate'] = (0., .011-fall.span, 0.)
    for axis in ('source0', 'source1'):
        keys = nodes['SizeLife']['SizeLife'][axis]['data']['curve0']
        d = fall.diameter
        keys['key0'].update(position=(hold, 0.), left_tangent=(0., 0.),
                            right_tangent=(hold+(1.-hold)*.22, d*.53))
        keys['key1'].update(position=(1., d), left_tangent=(1.-(1.-hold)*.51, d*.94),
                            right_tangent=(1.01, d))
    for row in nodes['ColorLife']['ColorLifeMatrix']['source']['data'].values():
        y = row['element0']['position'][1]
        row['element0']['position'] = (hold, y)
        row['element1']['position'] = (hold+.056, y)

    # Merge the original emitter intact and only the curves it
    # references. The walker file also contains unrelated impact effects.
    root = tree['LOD 0']
    key, = copy['LOD 0']['children_order']
    root['children'][key] = copy['LOD 0']['children'][key]
    root['children_order'].append(key)
    for group in (emitter, *nodes.values()):
        for prop in group.values():
            if isinstance(prop, dict) and 'selected_source' in prop:
                name = prop['selected_source']
                kind, = [k for k, table in copy['data_sources'].items() if name in table]
                tree['data_sources'].setdefault(kind, {})[name] = copy['data_sources'][kind][name]


def water(stock, fall):
    tree, emitter, nodes = particle(stock, 'environment/rain_small', 'fx/environment/rain')
    emitter.update(Material=FX + 'water', MaxParticles=2)
    level(emitter['Rate']['source'], fall.rate)
    # Extend the centre by 35 mm so the tail disappears inside the
    # receiver even where a film lies over a fragment of bare asphalt.
    level(emitter['LifeTime']['source'], (fall.span+.035)/fall.speed)
    nodes['InitDomain'].update(Translate=ZERO, Rotate=ZERO)
    nodes['InitDomain']['DomainType']['selected_value'] = 'Point'
    rescale(nodes['InitSize']['InitSize'], fall.gauge, .42*fall.gauge, .42*fall.gauge)
    for i, speed in enumerate((0., -fall.speed, 0.)):
        level(nodes['InitVelocity']['InitVelocity'][f'source{i}'], speed)
    if isinstance(fall, Pool):
        impact(stock, tree, fall)
    return bcw.dump(tree)


def glimmer(stock):
    """A moving reflection travelling back up the wet stone.

    The Spring's emitter carries its own light on an invisible billboard.
    Remove its character joints and turbulence. The remaining particle
    climbs from the origin of the seep, fading to zero before it dies.
    """
    tree, emitter, nodes = particle(stock, 'artifacts/human_spring', LIGHT)
    instance, = tree['LOD 0']['children'].values()
    instance['children'] = {k: v for k, v in instance['children'].items()
                            if v['node_config_field'] in ('InitVelocity', 'Billboard', 'Light')}
    instance['children_order'] = [k for k in instance['children_order'] if k in instance['children']]
    emitter['MaxParticles'] = 1
    rescale(emitter['Rate'], .29/20.)
    rescale(nodes['InitVelocity']['InitVelocity'], 1., 7.6, 1.)
    point = nodes['Light']
    point['LightColor']['source']['data']['ramp']['key0']['value'] = (.19, .92, .84, 1.)
    rescale(point['Intensity'], .28)
    rescale(point['Radius'], .87)
    return bcw.dump(tree)


def build_files(stock, packs):
    # The unlit aisles have almost no indirect light. Give the droplets,
    # vapour and chalk a faint glimmer so they remain visible there.
    water_material = bcw.load(stock / WATER)
    wet = water_material['material']['forward']['effect']
    wet['constant_emissive']['value'] = (.81, .87, .93, 1.)
    wet['constant_emissive_multiplier']['value'] = .72
    wet['constant_transparency']['value'] = .66
    ripple = bcw.load(stock / f'material_instances/{RIPPLE}.material')
    ripple['material']['distortion']['effect']['distortion_scale']['value'] = (.041, .041, 0.)

    # A trace of suspended chalk in the light at each entrance.
    points = bcw.load(stock / POINTS)
    dust = points['material']['forward']['effect']
    dust['use_temissive']['value'] = False
    dust['constant_emissive']['value'] = (.39, .41, .42, 1.)
    dust['constant_transparency']['value'] = .16

    smoke = bcw.load(stock / 'material_instances/fx/level_4_anomaly/smoke_sample.material')
    source = smoke['material']['lighting']['effect']

    def suspended(color, intensity, alpha):
        material = bcw.load(stock / WATER)
        effect = material['material']['forward']['effect']
        effect['texture_emissive'] = source['texture_diffuse']
        effect['texture_transparency'] = source['texture_transparency']
        effect['constant_emissive']['value'] = (*color, 1.)
        effect['constant_emissive_multiplier']['value'] = intensity
        effect['constant_transparency']['value'] = alpha
        return bcw.dump(material)

    return {
        f'material_instances/{FX}mist.material': suspended((.58, .69, .74), .16, .073),
        f'material_instances/{FX}west.material': suspended((.86, .84, .79), .31, .092),
        f'material_instances/{FX}east.material': suspended((.83, .84, .86), .29, .094),
        f'material_instances/{FX}breath.material': suspended((.66, .73, .75), .23, .159),
        f'material_instances/{FX}powder.material': suspended((.95, .92, .85), .72, .59),
        f'material_instances/{FX}spores.material': bcw.dump(points),
        f'material_instances/{FX}water.material': bcw.dump(water_material),
        f'material_instances/{FX}ring.material': bcw.dump(ripple),
        f'particles/{FX}mist.particle': mist(stock),
        f'particles/{FX}west.particle': draught(stock, 'west', 1),
        f'particles/{FX}east.particle': draught(stock, 'east', -1),
        f'particles/{FX}breath.particle': breath(stock),
        f'particles/{FX}powder.particle': powder(stock),
        f'particles/{FX}spores.particle': spores(stock),
        **{f'particles/{FX}{key}.particle': water(stock, fall) for key, fall in FALLS.items()},
        f'particles/{FX}glimmer.particle': glimmer(stock),
        **echoes(packs),
    }


def echoes(packs):
    """Local versions of the two irregular sounds, with long rests in milliseconds."""
    school = packs / 'school-069d-13/files/sounds'
    knocks = bcw.load(school / 'collections/scapes/level_02/knock_knock.sound_collection')
    items = knocks['collection']['sound_items']
    if knocks['collection']['type'] != 'random' or len(items) != 3:
        raise ValueError('expected three occasional knocks from School')
    for item in items:
        item.update(start_offset=16000, start_offset_max=32000, end_delay=39000, end_delay_max=89000)

    # Same short-range mono emitter as the knocks. The voice sinks
    # into the hiss at the receiver before the first second is out.
    options = bcw.load(school / f"single/{items[0]['filename']}.raw_options")
    options['options']['volume_k'] = .16
    fragment = dict(items[0], filename=RADIO, start_offset=7300, start_offset_max=16000,
                    end_delay=19000, end_delay_max=39000)
    radio = dict(knocks['collection'], sound_items=[fragment])
    here = Path(__file__).parent
    return {
        f'sounds/collections/{KNOCK}.sound_collection': bcw.dump(knocks),
        f'sounds/collections/{RADIO}.sound_collection': bcw.dump({'collection': radio}),
        f'sounds/single/{RADIO}.raw_options': bcw.dump(options),
        f'sounds/single/{RADIO}.high.ogg': (here / 'radio.high.ogg').read_bytes(),
        f'sounds/single/{RADIO}.high.rms': (here / 'radio.high.rms').read_bytes(),
    }


# Low points on both floors. Skirt the columns and crates, leaving
# the six search ledges and the faces of the dead clear of fog.
HOLLOWS = (
    # West slope, through the wreck to the far side of the cargo.
    (-25., .92, 10.), (-22.2, 1.07, 8.2), (-20.9, .86, 6.1),
    (-17.7, .81, 9.3), (-18.1, .82, 12.4), (-14.6, .79, 10.1),
    (-10., .76, 8.5), (-8.1, .81, 10.6), (-6., .83, 13.),
    (-4.4, .77, 11.3), (-2.1, .84, 12.4), (1.2, .79, 10.6),
    # A lower channel bends past the sealed service door.
    (-17.8, .88, 1.5), (-14., .8, .3), (-10.7, .82, -2.),
    (-9., .78, -4.6), (-8.6, .76, -7.2), (-8.8, .81, -11.2),
    (-5.4, .74, -12.), (-1.8, .84, -14.1), (2., .77, -9.1),
    (5., .83, -12.), (2.1, .76, -6.),
    # Through the lift passage and behind the eastern pillars.
    (-9.2, .77, 5.3), (-4.9, .79, 3.), (-4.9, .76, .3),
    (-1., .83, 3.8), (0., .76, -2.), (3.7, .79, -2.),
    (4.3, .81, 4.), (4.2, .88, 7.1), (7., .77, 3.5),
    (10., .87, 4.7), (13.8, .79, 3.), (13., .81, -3.6),
    # East barricade, thinning as the ground rises.
    (11.1, .79, -7.9), (16.6, .82, -9.6), (19.3, .76, -8.5),
    (19.8, .8, -5.7), (21.7, .79, -8.8), (23.9, .84, -9.3),
)

RAMPS = {
    'west': ((-26., 2.78, 10.6), (-24., 1.48, 9.9), (-21.1, 2.89, 6.5)),
    'east': ((26.1, 2.66, -9.9), (23.9, 1.38, -9.3), (20.6, 3.29, -10.76)),
}

# Powder sheds from the heavier rifts above the exposed lanes. Leave
# the gentler pockets near the ramps and staircases free of falling grit.
SHEDS = {
    'west': (-21.0771, 3.54, 6.4398),
    'north': (-.885, 3.82, 11.105),
    'clasp': (-12.537, 3.76, 1.461),
    'road': (-2.966, 3.87, -13.14),
    'thread': (8.708, 3.55, 5.831),
    'roost': (9.624, 3.84, -12.221),
    'east': (19.265, 4.12, -8.444),
}

# The two upper drafts run across the garage. Small wafts through
# the gaps in the roof link the deeper pockets on each side.
WAFTS = {'clasp': .67, 'north': 1., 'thread': .73, 'road': .84, 'roost': 1.}


def objects(stock, packs):
    school = bcw.load(stock / SCHOOL)['client_objects']
    template = next(o for o in school if o['lib_name'] == 'fx/level_2_anomaly/stalactite_points_mini')

    def at(effect, tag, point):
        name = f'{effect}_{tag}'
        return dict(template, name=name, full_name=ROOT + name, lib_name=FX + effect,
                    position=point, scale=(1., 1., 1.))

    for i, point in enumerate(HOLLOWS):
        yield at('mist', i, point)
    for side, points in RAMPS.items():
        for i, point in enumerate(points):
            yield at(side, i, point)
    for tag, point in SHEDS.items():
        yield at('powder', tag, point)
        if tag in WAFTS:
            yield dict(at('breath', tag, point), scale=(WAFTS[tag],)*3)
    for bay in BAYS:
        heart = bloom.throat(bay)
        # Clear the limestone before dispersing into the air.
        neck = (bay.x + heart.radius, heart.height - heart.length*.68, bay.z)
        yield at('breath', bay.name, neck)
        yield at('powder', bay.name, neck)
        yield at('mist', bay.name, (bay.x, round(bay.floor + .13, 3), bay.z))
        if bay.name == 'pillar':
            x, _, z = heart.tip()
            yield at('glimmer', bay.name, (x, bay.floor+.06, z))

    for effect, tag, tip, _ in springs():
        yield at(effect, tag, tip)

    yield at('glimmer', 'well', lift.world(.092, 12.48, .71))
    yield at('glimmer', 'outfall', lift.world(.101, 1.528, .184))
    yield at('powder', 'outfall', lift.world(.12, 3.37, .334))
    # Two distant points of dripping water. Leave silence at the lift.
    sound = next(o for o in school if o['game_object_type'] == 'object_sound' and o['resource_id'] == 258)
    for tag in ('west', 'east'):
        x, _, z = SHEDS[tag]
        name = 'drops_' + tag
        yield dict(sound, name=name, full_name=ROOT + name, sound_name=DROPS, position=(x, .72, z))
    # A distant knock from behind the sealed service door. At the packing
    # cases the unpowered radio briefly catches a voice, then loses it.
    yield dict(sound, name='knock', full_name=ROOT + 'knock', sound_name=KNOCK,
               position=(-3.59, 1.73, -9.79))
    yield dict(sound, name='radio', full_name=ROOT + 'radio', sound_name=RADIO,
               position=(-10.542, .684, 13.035))


def check_files(stock, files):
    def native_types(base, value):
        # The BCW renderer distinguishes numeric record types and vector widths.
        assert type(value) is type(base)
        if isinstance(value, dict):
            for key, child in value.items():
                native_types(base[key], child)
        if isinstance(value, list):
            for i, child in enumerate(value):
                native_types(base[i], child)
        if isinstance(value, tuple):
            assert len(value) == len(base)

    # Check each emitter against its own native layout. Compare the
    # decoded lifetime, velocity and ripple onset, including BCW rounding.
    mothers = {}
    for material, template in (('water', 'environment/rain_small'), ('ring', 'material_hits/walker_water')):
        root = bcw.load(stock / f'particles/fx/{template}.particle')['LOD 0']
        mothers[material], = root['children'].values()
    for name, fall in FALLS.items():
        tree = bcw.loads(files[f'particles/{FX}{name}.particle'])
        root = tree['LOD 0']
        order = root['children_order']
        assert set(order) == set(root['children'])
        expected = ('water', 'ring') if isinstance(fall, Pool) else ('water',)
        for key, material in zip(order, expected, strict=True):
            instance = root['children'][key]
            native_types(mothers[material], instance)
            prop = instance['properties']
            assert prop['Material'] == FX+material and prop['MaxParticles'] == 2
            assert prop['Enabled'] and not prop['BurstList'] and prop['EmitterLoops'] == 0
            rate, life = [prop[k]['source']['data']['curve0']['key0']['position'][1] for k in ('Rate', 'LifeTime')]
            assert abs(rate-fall.rate) < .001 and rate*life < 2
            nodes = {n['node_config_field']: n['properties'] for n in instance['children'].values()}
            assert nodes['InitDomain']['DomainType']['selected_value'] == 'Point'
            y = nodes['InitDomain']['Translate'][1]
            if material == 'water':
                speed = nodes['InitVelocity']['InitVelocity']['source1']['data']['curve0']
                assert y == 0. and all(abs(v['position'][1]*life+fall.span+.035) < .001 for v in speed.values())
            else:
                start = nodes['SizeLife']['SizeLife']['source0']['data']['curve0']['key0']
                assert abs(y+fall.span-.011) < .001 and start['position'][1] == 0.
                assert abs(start['position'][0]*life*fall.speed-fall.span) < .001
    ring = bcw.loads(files[f'material_instances/{FX}ring.material'])
    native_types(bcw.load(stock / f'material_instances/{RIPPLE}.material'), ring)
    texture = ring['material']['distortion']['effect']['texture_distortion']['value']
    assert (stock / f'textures/{texture}.dds').read_bytes()[:4] == b'DDS '
    native_types(bcw.load(stock / WATER), bcw.loads(files[f'material_instances/{FX}water.material']))

    for name, template in (
            ('spores', 'level_4_anomaly/spori_mini'), ('mist', 'level_4_anomaly/radial_smoke'),
            ('breath', 'level_4_anomaly/radial_smoke'), ('powder', 'level_4_anomaly/radial_smoke'),
            ('west', 'level_4_anomaly/radial_smoke'), ('east', 'level_4_anomaly/radial_smoke'),
            ('glimmer', 'artifacts/human_spring')):
        tree = bcw.loads(files[f'particles/{FX}{name}.particle'])
        native_types(bcw.load(stock / f'particles/fx/{template}.particle'), tree)
        root = tree['LOD 0']
        key, = root['children_order']
        emitter = root['children'][key]
        assert set(root['children']) == {key}
        assert set(emitter['children']) == set(emitter['children_order'])
        prop = emitter['properties']
        assert prop['Enabled'] and 0 < prop['MaxParticles'] <= 9
        path = f"material_instances/{prop['Material']}.material"
        if name == 'glimmer':
            assert prop['Material'] == LIGHT and prop['MaxParticles'] == 1
            fx = bcw.load(stock / path)['material']['forward']['effect']
            assert fx['constant_transparency']['value'] == 0
            nodes = {n['node_config_field']: n['properties'] for n in emitter['children'].values()}
            assert set(nodes) == {'InitVelocity', 'Billboard', 'Light'}
            assert not nodes['Light']['EnableShadows']
            curve = nodes['Light']['Intensity']['source']['data']['curve0']
            assert curve['key0']['position'] == (0., 0.) and curve['key2']['position'] == (1., 0.)
            assert 0 < curve['key1']['position'][1] < .3
            continue
        material = bcw.loads(files[path])
        native_types(bcw.load(stock / (POINTS if name == 'spores' else WATER)), material)
        effect = material['material']['forward']['effect']
        for field, binding in effect.items():
            if 'texture' in field and binding['value']:
                texture = stock / f"textures/{binding['value']}.dds"
                assert texture.read_bytes()[:4] == b'DDS ', texture

    drops = bcw.load(stock / f'sounds/collections/{DROPS}.sound_collection')['collection']
    assert drops['type'] == 'random' and len(drops['sound_items']) == 4
    for name, count in ((KNOCK, 3), (RADIO, 1)):
        collection = bcw.loads(files[f'sounds/collections/{name}.sound_collection'])['collection']
        assert collection['type'] == 'random' and len(collection['sound_items']) == count
        for item in collection['sound_items']:
            assert 0 < item['start_offset'] < item['start_offset_max'] < item['end_delay'] < item['end_delay_max']
    radio = f'sounds/single/{RADIO}'
    settings = bcw.loads(files[radio + '.raw_options'])['options']
    assert settings['pan_3d'] and settings['spl_preset'] == 'low_range' and 0 < settings['volume_k'] < .2
    ogg = files[radio + '.high.ogg']
    assert struct.unpack_from('<BI', ogg, ogg.index(b'\x01vorbis') + 11) == (1, 44100)
    rms = files[radio + '.high.rms']
    _, length, windows = struct.unpack_from('<fII', rms)
    assert length == 1860 and len(rms) == 12 + windows*4


def check_project(by_name):
    placed = [obj for path, obj in by_name.items() if path.startswith(ROOT)]
    assert Counter(o['lib_name'] for o in placed) == {
        FX + 'mist': len(HOLLOWS) + len(BAYS),
        **{FX + side: len(points) for side, points in RAMPS.items()},
        FX + 'powder': len(SHEDS) + len(BAYS) + 1, FX + 'breath': len(WAFTS) + len(BAYS),
        **Counter(FX+effect for effect, *_ in springs()), FX + 'glimmer': 3, 'sound': 4}
    for tag, cue in (('drops_west', DROPS), ('drops_east', DROPS), ('knock', KNOCK), ('radio', RADIO)):
        sound = by_name[ROOT + tag]
        assert sound['sound_name'] == cue and sound['resource_id'] == 258 and sound['sound_type'] == 0
    for effect, tag, tip, floor in springs():
        obj = by_name[f'{ROOT}{effect}_{tag}']
        assert dist(obj['position'], tip) < .001 and obj['lib_name'] == FX+effect
        fall = FALLS[effect]
        depth = fall.span-(tip[1]-floor)
        if isinstance(fall, Pool):
            assert abs(depth) < .005
        else:
            assert -.02 < depth < .06
