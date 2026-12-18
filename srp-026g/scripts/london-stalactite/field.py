"""One radiation field in the London cellar and at the cracked lift above."""
from math import cos, dist, hypot, sin

import bcw
import lift

from burials import sites
from garage import BAYS, ROOT
from reliquary import SITES, SPONGE_SITES, HALF_HEIGHT, RADIUS

ZERO = (0., 0., 0.)
EFFECT = 'gherkin_radiation'
EFFECT_FILE = f'gameplay/effects/effect_{EFFECT}.options'
SOURCE = 'gameplay/effects/effect_zone_radiation.options'


def warning(stock):
    """Keep the original detector. Limit the filter on prolonged exposure.

    The garage includes spawns and both ramps. A continuous School dose
    brings the grading weight to 8, enough to obliterate shadow detail.
    Preserve the curve and the type of each key, including integer zero.
    """
    cfg = bcw.load(stock / SOURCE)
    screen, sound = cfg['effect']['effects']
    if (screen['type'], sound['type']) != (112, 115):
        raise ValueError('expected radiation colour grading followed by the Geiger counter')
    for frame in screen['key_frames']:
        p = frame['properties']
        if p['color_grading_weight']:
            p['color_grading_weight'] = min(p['color_grading_weight']*.095, .23)
        if p['image_grain_intensity']:
            p['image_grain_intensity'] *= .115
        if p['sharpen_amount']:
            p['sharpen_amount'] *= .065
    return bcw.dump(cfg)


def check_warning(stock, files):
    screen, sound = bcw.loads(files[EFFECT_FILE])['effect']['effects']
    source, original = bcw.load(stock / SOURCE)['effect']['effects']
    assert sound == original
    assert screen['color_grading_texture'] == source['color_grading_texture']
    for frame, before in zip(screen['key_frames'], source['key_frames'], strict=True):
        assert frame['time'] == before['time']
        p = frame['properties']
        assert 0 <= p['color_grading_weight'] <= .231
        assert 0 <= p['image_grain_intensity'] <= .064
        assert -.053 <= p['sharpen_amount'] <= 0


YAW = -.356  # parking stripes and lift walls, in the engine's Y-up convention

# Edges in metres along and across the garage, traced against both parking floors.
# The sand banks, both low ramp mouths and the pockets behind the lifts all
# receive background radiation. Stop at the broken ends of the overhead slab.
FOOTPRINT = (
    (-31.4, -19., -8., 14.),
    (-23., 22.5, -24., 19.),
    (19., 34.5, -4.5, 4.),
)

# Stronger across the open aisles. Only the background dose reaches the Free
# for All starts, the ramps and the charger / research station between the lifts.
LANES = (
    # West entrance, elbow, then the narrow lane around the west lift.
    (-23., -20., -6., 11.),
    (-20., -14.2, -7.5, 5.75),
    (-14.2, -8.6, -4.55, -2.3),
    (-14.2, -8.6, 2.25, 5.75),
    (-9.65, -7.25, -9.2, -4.55),
    (-8.6, -4.1, -4.55, 2.25),
    # North wall beyond the parked cars and the spur behind the station.
    (-20., -7.3, 11.5, 14.4),
    (-7.3, .2, 9.95, 12.4),
    (.2, 4.75, 10.6, 12.4),
    (-8.6, 3.55, 2.65, 5.4),
    # South wall follows the sand line around the other lift.
    (-11.5, -7.25, -16.5, -9.2),
    (-7.25, -3.65, -16.5, -12.9),
    (-3.65, 1.45, -18.5, -15.25),
    (1.45, 2.65, -18.5, -12.35),
    (2.65, 7.2, -17., -13.3),
    (7.2, 17., -16.5, -8.75),
    # Crossing, east entrance and the return around the pillar.
    (3.55, 15.2, -8.75, -3.25),
    (15.2, 19.75, -8.75, -3.95),  # weaker in the lee of the wreck
    (19.75, 21.5, -8.75, -3.25),
    (3.55, 4.75, -3.25, 5.4),
    (4.75, 9.3, -3.25, -2.1),
    (9.3, 15.2, -3.25, 2.45),
    (15.2, 19.75, 1.35, 2.45),
    (19.75, 23.65, -3.25, 2.1),
    (4.75, 13.5, 2.45, 11.5),
    (13.5, 19.75, 2.45, 9.),
)


def lane(a, b, c, d):
    u, v = (a+b)/2, (c+d)/2
    x = round(u*cos(YAW) - v*sin(YAW), 4)
    z = round(u*sin(YAW) + v*cos(YAW), 4)
    return dict(position=(x, 0., z), rotation=(0., YAW, 0.), type=1,
                scale=(round((b-a)/2, 4), 1.65, round((d-c)/2, 4)))


def relative(point, origin):
    return tuple(round(p - c, 4) for p, c in zip(point, origin, strict=True))


def field(school):
    """Keep both School hit curves, the detector and six distinct search volumes."""
    source = {o['full_name']: o for o in school if o['full_name'].startswith(ROOT)}
    # The 0.26 effect mixer has a fixed number of blend weights. Entering
    # multiple damage zones together can overrun it, particularly on respawn.
    # Only the encompassing field owns the screen effect. The inner sensors
    # apply their damage exactly as before, without extra copies of the effect.
    def damage_only(zone):
        return {key: value for key, value in zone.items() if key != 'game_effect_on_inside'}

    first = BAYS[0]
    origin = (first.x, 2., first.z)
    centers = [relative((b.x, 2., b.z), origin) for b in BAYS]
    for suffix in ('', '_hard'):
        volume = source[ROOT + 'stalactite_radiation_collision' + suffix]
        zone = source[ROOT + 'stalactite_radiation' + suffix]
        # Three disjoint cylinders, with a much smaller high dose beneath each longest pendant.
        # Start just below the garage floor. Stop well short of the slab at Y=4.72.
        radii = [b.radius if not suffix else 1.05 for b in BAYS]
        meshes = [dict(position=p, rotation=ZERO, type=2, scale=(r, 1.65, r))
                  for p, r in zip(centers, radii, strict=True)]
        yield dict(volume, position=origin, meshes=meshes)
        if 'idle_sound' in zone:
            zone = dict(zone, sound_zones=[dict(position=p) for p in centers])
        yield dict(damage_only(zone), position=origin)

    core = source[ROOT + 'stalactite_anomaly']
    state, = core['states']
    group, = state['groups']
    lanes = []
    # One compound sensor per dose. The client uses the least distance over its
    # meshes (0x307870), so joins within a sensor never multiply the hit. School's
    # four parts all feed infection. Without armour the background costs 0.8%/s
    # and the aisles add 2.2%/s, before the concentrated deposits above.
    center = (0., 2., 0.)
    for name, spans, hit in (('cellar_radiation', LANES, .0055),
                             ('cellar_background_radiation', FOOTPRINT, .002)):
        shape = name + '_collision'
        volume = source[ROOT + 'stalactite_radiation_collision']
        links = [dict(name=ROOT + shape)]
        yield dict(volume, name=shape, full_name=ROOT + shape,
                   position=center, meshes=[lane(*edges) for edges in spans])
        zone = source[ROOT + 'stalactite_radiation_hard']
        if spans is LANES:
            zone = damage_only(zone)
        else:
            # A second Bullet ghost on the same low-dose sensor keeps
            # the garage's broadphase box below the street. Feet at the
            # carpet and a head at the slit both pick up this small leak.
            landing = 'lift_radiation_collision'
            yield dict(volume, name=landing, full_name=ROOT + landing,
                       position=lift.world(0., lift.SILL+1., -.60),
                       meshes=[dict(position=ZERO, rotation=ZERO, type=2, scale=(.82, 1.10, .82))])
            links.append(dict(name=ROOT + landing))
            zone = dict(zone, game_effect_on_inside=EFFECT)
        yield dict(zone, name=name, full_name=ROOT + name, position=center,
                   collision_geometries=links, max_hit=hit)
        lanes.append(ROOT + name)
    sponge, onyx = [], []
    for name, site in zip(core['artefact_containers'], SITES, strict=True):
        containers = sponge if site.name in SPONGE_SITES else onyx
        containers.append(name)
        container = source[name]
        link, = container['collision_geometries']
        volume = source[link['name']]
        # The game uses the geometry, not the editor origin of the container.
        yield dict(volume, position=site.centre, meshes=[
            dict(position=ZERO, rotation=ZERO, type=2, scale=(RADIUS, HALF_HEIGHT, RADIUS))])
        yield dict(container, position=site.centre, artefacts_search_time_sec=6, artefacts_cooldown_time_sec=80)
    if [a['dict_id'] for a in core['artefacts']] != [74, 76]:
        raise ValueError('expected School Spring and Onyx')
    # One free choice among the three wet pockets, one among the three
    # mineralised wrecks and remains. Independent cores stop a second Onyx
    # beating the Sponge to its place. Own each dose exactly once. Offset
    # the two clocks by half a period to keep the original overall cadence.
    yield dict(core, position=origin, max_artefacts_count=1, states=[dict(state, groups=[group])],
               artefact_containers=sponge, artefacts=[dict(dict_id=758, count=5)],
               artefacts_respawn_time_sec=160)
    name = 'sinter_anomaly'
    yield dict(core, name=name, full_name=ROOT + name, position=center, max_artefacts_count=1,
               states=[dict(state, groups=[dict(group, zones=lanes)])], artefact_containers=onyx,
               artefacts=[dict(dict_id=76, count=5)], artefacts_first_spawn_time_sec=150,
               artefacts_respawn_time_sec=160)


def check_landing(volume, spawns):
    assert volume['game_object_type'] == 'collision_geometry'
    assert tuple(volume['rotation']) == ZERO and tuple(volume['scale']) == (1., 1., 1.)
    mesh, = volume['meshes']
    assert tuple(mesh['position']) == ZERO
    u, y, d = lift.local(*volume['position'])
    radius, height, other = mesh['scale']
    assert mesh['type'] == 2 and tuple(mesh['rotation']) == ZERO
    assert abs(u) < .001 and abs(d+.60) < .001
    assert radius == other and abs(radius-.82) < .001
    assert lift.SILL-.11 < y-height < lift.SILL and lift.HEAD-.13 < y+height < lift.HEAD
    # At the opening and the standing throw. Stay clear of the main
    # corridor and the first closed pair, allowing for the player capsule.
    for x, depth in ((0., 0.), (-.137, -.473)):
        assert hypot(x-u, depth-d) < radius
    for x, depth in ((0., -2.), (-2.29, 0.)):
        assert hypot(x-u, depth-d) > radius+.38
    for spawn in spawns:
        x, floor, depth = lift.local(*spawn)
        if floor < y+height and floor+1.8 > y-height:
            assert hypot(x-u, depth-d) > radius+.38, spawn


def checked_boxes(by_name, name, rate, spawns):
    """Read each sensor back in parking coordinates, including its world transform."""
    zone = by_name[name]
    assert zone['damage_type'] == 'radiation'
    assert zone['continuous_hit'] and zone['interval_in_msec'] == 1000
    assert zone['hit_parts_filter'] == ['front', 'face', 'right_hip', 'left_hip']
    assert abs(zone['max_hit'] * len(zone['hit_parts_filter']) - rate) < 1e-6
    key, = zone['hit_curve'].values()
    assert tuple(key['position']) == (0., 1.)
    if name == ROOT + 'cellar_background_radiation':
        link, landing = zone['collision_geometries']
        assert landing['name'] == ROOT + 'lift_radiation_collision'
        check_landing(by_name[landing['name']], spawns)
    else:
        link, = zone['collision_geometries']
    volume = by_name[link['name']]
    assert volume['game_object_type'] == 'collision_geometry'
    assert tuple(volume['rotation']) == ZERO and tuple(volume['scale']) == (1., 1., 1.)
    boxes = []
    for mesh in volume['meshes']:
        x, y, z = (p+q for p, q in zip(volume['position'], mesh['position'], strict=True))
        w, h, r = mesh['scale']
        assert mesh['type'] == 1 and dist(mesh['rotation'], (0., YAW, 0.)) < 1e-6
        assert min(w, h, r) > 0 and .3 <= y-h < .57 and 3.5 < y+h < 4.
        u, v = x*cos(YAW) + z*sin(YAW), z*cos(YAW) - x*sin(YAW)
        boxes.append((u-w, u+w, v-r, v+r))
    return boxes


def check_field(by_name, deposits, aisles_group, spawns):
    """Verify whole-floor coverage and the weaker pockets at both ramps, the hub and starts."""
    lanes, background = aisles_group['zones']
    assert by_name[background]['game_effect_on_inside'] == EFFECT
    assert all('game_effect_on_inside' not in by_name[k] for k in (*deposits['zones'], lanes))
    aisles = checked_boxes(by_name, lanes, .022, spawns)
    floor = checked_boxes(by_name, background, .008, spawns)
    # Bounds of the connected walkable floor under the slab on both ports,
    # including a margin at the ramp edges. Each span must fit a single box.
    for a, b, c, d in ((-30., -22., -5., 12.), (-22., 22.2, -22., 17.), (22., 33.2, -4., 3.)):
        assert any(left <= a and b <= right and lo <= c and d <= hi for left, right, lo, hi in floor)
    assert all(-32. < a < b < 35. and -25. < c < d < 20. for a, b, c, d in floor + aisles)

    def clearance(x, z):
        u, v = x*cos(YAW) + z*sin(YAW), z*cos(YAW) - x*sin(YAW)
        assert any(a < u < b and c < v < d for a, b, c, d in floor), (x, z)
        return min(hypot(max(a-u, 0., u-b), max(c-v, 0., v-d)) for a, b, c, d in aisles)

    for x, z in ((-24.02, 10.), (25.31, -9.41), (-.206, -1.772), (0., .43)):
        assert clearance(x, z) >= 2., (x, z)
    # Leave room to stand by each skeleton without touching either a stronger
    # aisle or a deposit, including the player's 38 cm capsule.
    for site in sites():
        x, _, z = site.position
        edge = min(hypot(x - b.x, z - b.z) - b.radius for b in BAYS)
        assert min(edge, clearance(x, z)) - .38 >= .5, site.name
    # Samples on each route, away from the three stronger sites.
    for x, z in ((-19.23, 11.42), (-13.6, 9.33), (-10.53, -2.49), (-12.03, -9.4),
                 (-.19, -14.86), (11.62, -11.79), (20.62, -7.67), (14.86, -.19),
                 (8.41, 5.41), (-7.07, 15.43)):
        assert clearance(x, z) == 0., (x, z)
    margin = min((clearance(x, z) for x, y, z in spawns if y < 4.), default=float('inf'))
    assert margin >= 2., margin
    return margin
