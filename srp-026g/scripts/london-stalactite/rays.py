"""Suspended dust along selected light paths, using Vostok's narrow shaft pass."""
from dataclasses import dataclass, replace
from math import cos, dist, hypot, radians, sin
import struct

import bcw
import chiaroscuro
import lift


MODEL = 'models/props/light/cone_light_volume.model/'
MATERIAL = 'material_instances/fx/cone_volume_material.material'
SURFACE = 'render/cone2sg1/'
PREFIX = 'level/09/srp/shaft_'

# The tip is transparent. The beam first shows at the next ring, 13 cm
# below the pivot in the local -Y direction (breakable_lamps.md).
START, END, RADIUS = .1327432245, 2.92132926, 1.855023


@dataclass(frozen=True)
class Dust:
    tint: tuple[float, float, float]
    opacity: float
    spread: float  # radial growth per metre
    travel: float  # fraction of the path to the illuminated surface
    angle: int  # strongest scattering, degrees away from the beam axis


# The two openings see daylight through different widths of broken slab.
# The cooler interior beams die out before the pools and debris below.
FILTERS = {
    'west': Dust((1., .86, .68), .26, .19, .93, 30),
    'east': Dust((1., .91, .74), .26, .154, .87, 28),
    # Seen from post 35, the outside edges blend into the middle haze.
    # Keep one longer green-blue fringe visible from behind the shelf.
    'rift35': Dust((.21, .78, .96), .184, .192, .842, 57),
    'rift35_lower': Dust((.24, .71, .97), .079, .129, .59, 62),
    'rift35_upper': Dust((.31, .83, .91), .054, .112, .83, 56),
    # A wider mint veil under the pendant, crossed by the cool reflection
    # from its far side. Leave the changing light visible in the bowl.
    'cistern': Dust((.39, .87, .68), .107, .394, .89, 59),
    'return': Dust((.28, .76, .79), .079, .241, .825, 64),
    'lift': Dust((.15, .65, 1.), .62, .096, .793, 14),
    'lift_sill': Dust((.19, .61, .93), .127, .158, 1., 59),
    'drain': Dust((.14, .59, .87), .32, .081, .91, 28),
}


def paths():
    for shaft in chiaroscuro.shafts():
        if shaft.name not in FILTERS:
            continue
        yield shaft
        if shaft.name == 'rift35':
            # Two narrow slivers of different lengths catch on the edges
            # of the split collar. They share the original spot on the sand.
            x, y, z = shaft.source
            u, v, w = shaft.target
            yield replace(shaft, name='rift35_lower', source=(x-.09, y-.03, z+.04),
                          target=(u-.55, v-.56, w+.14))
            yield replace(shaft, name='rift35_upper', source=(x+.075, y+.02, z-.05),
                          target=(u+.29, v+.43, w-.16))
        elif shaft.name == 'lift':
            # In depth the player sees the dust almost straight on.
            # Just behind the doors a wisp crosses the line of sight.
            yield replace(shaft, name='lift_sill', source=lift.world(0., 13.07, .97),
                          target=lift.world(.026, 16.33, .68))


def material(stock, dust):
    # Patch 350 selects the v011w program for this material alone. The
    # angular mask needs both faces. Its depth fade keeps the far side
    # from drawing through the columns and the dust off the walls.
    instance = bcw.load(stock / MATERIAL)
    effect = instance['material']['forward']['effect']
    effect['srp_cone_v011w'] = dict(value=True, is_model_parameter=False)
    effect['cull_mode'] = dict(value=1, is_model_parameter=False)
    effect['constant_volume_color']['value'] = (*dust.tint, .68)
    effect['constant_transparency']['value'] = dust.opacity
    effect['attenuation_scale']['value'] = 1  # soft within a metre of the eye
    effect['uv_tile']['value'] = 4
    effect['move_direction']['value'] = (.002, -.012, 0.)
    return bcw.dump(instance)


def narrow(mesh, dust):
    # Nonuniform instance scale skews the view-dependent sphere falloff
    # on slanted beams (v011-weather.md, The lamp cones). Narrow the mesh
    # instead. Keep its dust UVs and rebuild an orthonormal tangent frame.
    radial = dust.spread * (END - START) / RADIUS
    tag, size, count = struct.unpack_from('<III', mesh)
    assert tag == 3 and size == 4 + 28*count
    points = []
    for i in range(count):
        off = 12 + 28*i
        x, y, z = struct.unpack_from('<3f', mesh, off)
        p = x*radial, y, z*radial
        points.append(p)
        struct.pack_into('<3f', mesh, off, *p)
        r = hypot(x, z)
        if r < .001:
            continue  # the axial tip keeps its original frame
        c, s = x/r, z/r
        # The shader reads fx/sphere_falloff using the eye direction
        # in this frame. Let the ramps catch light looking along the ray
        # and the interior clefts catch it from the side. The outer dust
        # scatters farther forward as the cone fades.
        t = (-y-START)/(END-START)
        angle = radians(dust.angle + 16*(.22-t))
        side, up = sin(angle), cos(angle)
        frame = ((side*c, up, side*s), (-s, 0., c), (up*c, -side, up*s))
        for at, axis in zip((12, 16, 20), frame):
            mesh[off+at:off+at+3] = bytes(round(127.5*(1+v)) for v in reversed(axis))
    return points


def build_files(stock, packs):
    files = {}
    for name, dust in FILTERS.items():
        path = PREFIX + name
        folder = 'models/' + path + '.model/'
        settings = bcw.load(stock / MODEL / 'settings')
        settings['material_settings']['cone2sg1']['material_name'] = path
        mesh = bytearray((stock / MODEL / SURFACE / 'converted_model').read_bytes())
        points = narrow(mesh, dust)
        bounds = dict(min=tuple(min(c)-.001 for c in zip(*points)),
                      max=tuple(max(c)+.001 for c in zip(*points)))
        centre = tuple((a+b)/2 for a, b in zip(bounds['min'], bounds['max']))
        model = bcw.load(stock / MODEL / 'render/export_properties')
        surface = bcw.load(stock / MODEL / SURFACE / 'export_properties')
        model['src_filename'] = path
        model['bounding_box'] = surface['bounding_box'] = bounds
        surface['bounding_sphere'] = dict(center=centre, radius=max(dist(centre, p) for p in points)+.001)
        files[folder + 'settings'] = bcw.dump(settings)
        files[folder + 'render/export_properties'] = bcw.dump(model)
        files[folder + SURFACE + 'converted_model'] = bytes(mesh)
        files[folder + SURFACE + 'export_properties'] = bcw.dump(surface)
        files['material_instances/' + path + '.material'] = material(stock, dust)
    return files


def visuals():
    for shaft in paths():
        path = PREFIX + shaft.name
        scale = FILTERS[shaft.name].travel * dist(shaft.source, shaft.target) / (END-START)
        lead = START * FILTERS[shaft.name].travel / (END-START)
        pos = tuple(s - (t-s)*lead for s, t in zip(shaft.source, shaft.target))
        yield dict(lib_name=path, visual_name=path, position=pos,
                   rotation=shaft.light({})['rotation'], scale=(scale,)*3)


def check_files(stock, files):
    original = (stock / MODEL / SURFACE / 'converted_model').read_bytes()
    _, size, count = struct.unpack_from('<III', original)
    for name, dust in FILTERS.items():
        path = PREFIX + name
        folder = 'models/' + path + '.model/'
        settings = bcw.loads(files[folder+'settings'])
        assert not settings['collision_enabled'] and not settings['walker_collision_enabled']
        assert settings['material_settings']['cone2sg1']['material_name'] == path
        fx = bcw.loads(files['material_instances/'+path+'.material'])['material']['forward']['effect']
        assert fx['effect_id'] == 'forward_volume_cone_base' and fx['srp_cone_v011w']['value']
        assert fx['cull_mode']['value'] == 1 and fx['texture_diffuse']['value'] == 'fx/pfx/dust_scroll_add'
        mesh = files[folder+SURFACE+'converted_model']
        assert mesh[:12] == original[:12] and mesh[size+8:] == original[size+8:]
        props = bcw.loads(files[folder+SURFACE+'export_properties'])
        assert props['source']['vertices'] == count
        sphere = props['bounding_sphere']
        points = list(struct.iter_unpack('<3f16x', mesh[12:size+8]))
        assert all(dist(sphere['center'], p) <= sphere['radius'] for p in points)
        assert abs(max(hypot(x, z) for x, _, z in points) - dust.spread*(END-START)) < .001


def check_project(render_visuals):
    found = [v for v in render_visuals if v['lib_name'].startswith(PREFIX)]
    assert sorted(v['lib_name'] for v in found) == sorted(PREFIX + name for name in FILTERS)
    shafts = {s.name: s for s in paths()}
    for v in found:
        assert v['lib_name'] == v['visual_name']
        name = v['lib_name'].removeprefix(PREFIX)
        shaft = shafts[name]
        pitch, yaw, roll = v['rotation']
        sx, sy, sz = v['scale']
        assert yaw == 0 and 0 < sx == sy == sz
        axis = (-cos(pitch)*sin(roll), -cos(pitch)*cos(roll), sin(pitch))
        for y, t in ((START, 0.), (END, FILTERS[name].travel)):
            ring = tuple(p + a*y*sy for p, a in zip(v['position'], axis))
            goal = tuple(p + (q-p)*t for p, q in zip(shaft.source, shaft.target))
            assert dist(ring, goal) < .001, name
            if name in ('lift', 'lift_sill'):
                u, _, d = lift.local(*ring)
                radius = FILTERS[name].spread*(y-START)*sy
                assert d-radius > .10 and abs(u)+radius < .85, name
