"""Close-range weathering on the parked Fords, over their original panels and markings."""
from collections import Counter
from dataclasses import dataclass
from math import cos, hypot, pi, sin, tau
import struct
from random import Random

import bcw
from blackout import PORTS
import membrane
from lift import decode
from wrecks import CARS, TEARS, axis, cross, plus, times


METAL = 'level/09/srp/oxide_nmap'
OPTIONS = 'textures/tiled/concrete/concrete_03_nmap.options'
BASE = 'ported/{}/vehicle/civil/ford'
PRIVATE = 'level/09/srp/{}_patina'
SHELLS = dict(open='wrecked_01', broken='wrecked_02', saloon='normal',
              upturned='upsidedown', stripped='carcase')
PARTS = {'doorback': (18.091, .953, -1.512),
         'doorfront': (12.464, .988, -16.442),
         'suspension': (13.345, -.078, 5.036)}
# The shipped Ford shader has independent detail normals and per-pixel
# roughness and Fresnel. Keep all three and the paint atlases. Give dried
# enamel a small roughness floor and retain wet glints at the worn edges.
TREATMENT = dict(texture_detail_normal=METAL, tile_detail_normal=13, scale_detail_normal=.92,
                 constant_roughness_min=.05, constant_fresnel_min=.005)


def oxide():
    """Overlapping paint scales, perforations and scoring across 78 cm of sheet metal."""
    n = 512
    rng = Random('parked in the rain')
    cloud, lift, grit, pores = (membrane.Noise(rng, w, h)
                               for w, h in ((9, 8), (56, 49), (121, 119), (229, 234)))
    heights = []
    for y in range(n):
        v = (y+.5)/n
        row = []
        for x in range(n):
            u = (x+.5)/n
            fine, grain = pores(u, v), grit(u, v)
            flake = lift(u, v) + .42*grain + .24*fine
            # A raised burr on one side of the paint loss, then recessed pitted steel.
            wear = max(0., min(1., .48+.9*cloud(u, v)))
            lip = max(0., 1-abs(flake-.32)*5)
            chip = min(1., max(0., (flake-.38)*7))
            pit = max(0., .62*grain-fine-.45)
            row.append(.039*grain + .038*fine + rng.uniform(-.027, .027)
                       + wear*(.13*lip - .198*chip - .13*pit))
        heights.append(row)

    # Interrupted scratches with a fine displaced lip. Carry both ends over
    # the wrap like the underlying noise. UV islands turn with each panel.
    for _ in range(63):
        x, y = rng.random()*n, rng.random()*n
        angle, length = rng.random()*tau, rng.randrange(8, 41)
        dx, dy = cos(angle), sin(angle)
        depth = rng.uniform(.063, .154)
        for i in range(length):
            t = depth*sin((i+.5)*pi/length)*rng.uniform(.32, 1.)
            heights[round(y) % n][round(x) % n] -= t
            heights[round(y+dx) % n][round(x-dy) % n] += t*.54
            x, y = x+dx, y+dy
    return membrane.dds(n, membrane.normals(heights), membrane.normal_block, membrane.Format.NORMAL)


# The same lamination is visible in the dark backs of the folded lips,
# the iron exposed at each break and the old pressed steel fittings.
IRON = 'level/09/srp/iron_oxide'
IRON_OPTIONS = 'textures/anomaly/anomaly_stalactite.options'
SCALE = 1.12
VERTEX = struct.Struct('<3f12B2e')


def lamination():
    # The V axis runs from wet iron under the plate to scoured edges.
    # Use one monotone palette for all BC1 blocks, including the mips.
    def palette(t):
        return round(22*t) << 11 | round(41*t**1.11) << 5 | round(19*t**1.2)

    rng = Random('rust bloom')
    scale, pits, stains = (membrane.Noise(rng, w, h) for w, h in ((31, 23), (93, 79), (38, 6)))
    rows = []
    for y in range(256):
        v = (y+.5)/256
        row = []
        for x in range(256):
            u = (x+.5)/256
            a, b = scale(u, v), pits(u, v)
            oxide = .106 + .77*v + .14*a + .139*b + .083*stains(u, v)
            edge = max(0., 1-abs(a-.13*b-.14)*7)
            row.append(min(1., max(.065, oxide+.129*edge+rng.uniform(-.054, .054))))
        rows.append(row)
    return membrane.dds(256, membrane.mips(rows), lambda ts: membrane.block(ts, palette))


def corrosion(base, port):
    # Keep the existing Ford shader. The metal in the cut has lost its
    # enamel, and the deep, wet faces catch only a little grazing light.
    mat = bcw.load(base / f'material_instances/{BASE.format(port)}.material')
    effect = mat['material']['g_stage']['effect']
    for k, v in dict(texture_diffuse=IRON, texture_normal=METAL, texture_detail_normal=METAL,
                     texture_roughness=IRON, texture_fresnel=IRON,
                     constant_roughness_min=.26, constant_roughness_max=.78,
                     constant_fresnel_min=.011, constant_fresnel_max=.052,
                     tile_detail_normal=3, scale_detail_normal=.45).items():
        effect[k]['value'] = v
    return bcw.dump(mat)


def det(u, v):
    return u.real*v.imag-u.imag*v.real


def xyz(q, height):
    return q.real/SCALE, height/SCALE, q.imag/SCALE


def planar(p):
    return complex(p[0], p[2])*SCALE


def face(mesh, corners):
    # The split is visible at grazing angles. Give the return faces and
    # the exposed 2–4 mm sheet edge their own tangent frames.
    a, b, c = (p for p, uv in corners)
    edge = plus(b, times(a, -1.))
    normal = cross(edge, plus(c, times(a, -1.)))
    if hypot(*normal) < 1e-9:
        return
    up, along = axis(normal), axis(edge)
    side = cross(up, along)
    first = len(mesh.points)
    for p, uv in corners:
        mesh.vertex(p, up, along, side, uv)
    mesh.indices.extend((first, first+1, first+2))


@dataclass(frozen=True)
class Split:
    start: complex
    end: complex
    width: float
    height: float

    @property
    def across(self):
        return 1j*(self.end-self.start)/abs(self.end-self.start)

    def at(self, t, offset):
        return self.start + (self.end-self.start)*t + self.across*offset

    def opening(self):
        # A tapered cut beneath the lifted sheet, before either bank
        # wrinkles or splits. Its outline lies inside the raised edges.
        return [self.at(t, w*self.width) for t, w in (
            (0., 0.), (.37, -1), (.68, -.94), (1., 0.), (.61, 1.), (.34, .94))]


class Panel:
    """Clip the original triangles. Preserve the paint UVs and vertex basis at each new edge."""
    def __init__(self, data):
        self.vertices, self.faces = decode(data, 28)
        self.samples = [VERTEX.unpack(v) for v in self.vertices]
        self.top = {}
        for i, j, k in self.faces:
            a, b, c = (self.samples[n] for n in (i, j, k))
            p, q, r = map(planar, (a, b, c))
            den = det(q-p, r-p)
            if den < -1e-7:
                lo, hi = min(p.real, q.real, r.real), max(p.real, q.real, r.real)
                # Bucket by local X so lip samples only
                # inspect faces touching the same decimetre of bodywork.
                tri = lo, hi, p, q-p, r-p, den, a, b, c
                for bucket in range(int(lo*10), int(hi*10)+1):
                    self.top.setdefault(bucket, []).append(tri)

    def sheet(self, pos):
        # Height comes from the actual mesh at this LOD. Retain the
        # triangle so the lifted enamel continues its UVs.
        hits = []
        for lo, hi, p, ab, ac, den, a, b, c in self.top.get(int(pos.real*10), ()):
            if not lo <= pos.real <= hi:
                continue
            u, v = det(pos-p, ac)/den, det(ab, pos-p)/den
            if min(u, v, 1-u-v) >= -1e-6:
                y = SCALE*((1-u-v)*a[1]+u*b[1]+v*c[1])
                hits.append((y, (p, ab, ac, den, a, b, c)))
        return max(hits, key=lambda hit: hit[0], default=None)

    def divide(self, index, line, edge):
        inside, outside = [], []
        a = index[-1]
        da = det(edge, planar(self.samples[a])-line)
        for b in index:
            db = det(edge, planar(self.samples[b])-line)
            if da*db < 0:
                t = da/(da-db)
                sample = tuple(x+t*(y-x) for x, y in zip(self.samples[a], self.samples[b], strict=True))
                i = len(self.vertices)
                self.samples.append(sample)
                self.vertices.append(VERTEX.pack(*sample[:3], *map(round, sample[3:15]), *sample[15:]))
                inside.append(i)
                outside.append(i)
            if db >= 0:
                inside.append(b)
            if db <= 0:
                outside.append(b)
            a, da = b, db
        return inside, outside

    def incision(self, split, iron):
        # Partition only upward-facing painted triangles directly below
        # this crack. Preserve lower cabin, bulkhead and engine surfaces.
        rim = split.opening()
        edges = [(rim[i-1], p-rim[i-1]) for i, p in enumerate(rim)]
        projected = [p.real for p in rim]
        lo, hi = min(projected), max(projected)
        faces = []
        for tri in self.faces:
            p, q, r = (planar(self.samples[i]) for i in tri)
            if (max(p.real, q.real, r.real) < lo or min(p.real, q.real, r.real) > hi
                    or det(q-p, r-p) >= -1e-7
                    or any(max(det(d, x-a) for x in (p, q, r)) < 0 for a, d in edges)):
                faces.append(tri)
                continue
            # A coarse triangle may also reach beyond the edge of the
            # bonnet. Test its clipped centroid against the outer skin.
            old = len(self.vertices)
            inside, keep = tri, []
            for a, d in edges:
                inside, outside = self.divide(inside, a, d)
                keep.extend((outside[0], j, k) for j, k in zip(outside[1:], outside[2:]))
                if len(inside) < 3:
                    break
            if len(inside) >= 3:
                poly = [self.samples[i] for i in inside]
                centre = sum(map(planar, poly))/len(poly)
                sheet = self.sheet(centre)
                depth = sum(p[1] for p in poly)*SCALE/len(poly)
                if sheet and abs(sheet[0]-depth) < .002:
                    faces.extend(keep)
                    # Below the folded lips the steel gives way to a dark
                    # recessed seam, with walls only on actual cut edges.
                    bottom = [((p[0], p[1]-.024/SCALE, p[2]), (p[0]*2.7, .085+p[2]*.031))
                              for p in poly]
                    for i in range(1, len(poly)-1):
                        face(iron, (bottom[0], bottom[i], bottom[i+1]))
                    for i, b in enumerate(poly):
                        a = poly[i-1]
                        if any(max(abs(det(d, planar(p)-start)) for p in (a, b)) < 1e-8
                               for start, d in edges):
                            left, right = (a[:3], (a[0]*2.7, .39)), (b[:3], (b[0]*2.7, .39))
                            face(iron, (left, right, bottom[i]))
                            face(iron, (left, bottom[i], bottom[i-1]))
                    continue
            del self.vertices[old:]
            del self.samples[old:]
            faces.append(tri)
        self.faces = faces


def fold(panel, split, iron, paint, rng, lod):
    # Outermost row disappears just inside the original paint. A short
    # roll around the high edge reveals oxide and an undercut shadow.
    run = abs(split.end-split.start)
    n = max(5, round(run/(.035 if lod == 0 else .085)))
    for sign in (-1, 1):
        previous = None
        phase = rng.random()*tau
        for i in range(n+1):
            t = (i+(rng.uniform(-.24, .24) if 0 < i < n else 0))/n
            strength = .12+.88*sin(t*pi)**.66
            curl = .65+.19*sin(15*t+phase)+.17*cos(32*t-phase)
            width = split.width*strength*sign
            height = split.height*strength*curl*rng.uniform(.74, 1.08)
            # A furled edge can chip back, but must never reverse the
            # winding of the enamel by turning through its own crown.
            shoulder = 1.39+.22*cos(14*t+phase)
            edge = min(shoulder-.19, rng.uniform(.76, 1.12)+.165*sin(23*t+phase))
            q = split.at(t, width*(2.18+.28*sin(17*t+phase)))
            sample = panel.sheet(q)
            if sample is None:
                previous = None
                continue
            y, (p, ab, ac, den, a, b, c) = sample

            def enamel(pos, rise):
                u, v = det(pos-p, ac)/den, det(ab, pos-p)/den
                uv = tuple((1-u-v)*a[j]+u*b[j]+v*c[j] for j in (15, 16))
                return xyz(pos, y+rise), uv

            along = phase+run*t*2.7
            cut = split.at(t, width*edge)
            crown = split.at(t, width*shoulder)
            # A dark, fretted edge turns back towards the breach.
            # The iron strip at the tear is only a few millimetres thick.
            row = (enamel(q, -.004), enamel(crown, height*.41), enamel(cut, height),
                   (xyz(cut, y+height-.003), (along, .48)),
                   (xyz(split.at(t, width*(edge+.24)), y+height*.48-.006), (along, .245)),
                   (xyz(split.at(t, width*.54), y-.014), (along, .087)))
            if previous and abs(previous[0][0][1]-row[0][0][1]) < .043:
                for j in range(len(row)-1):
                    x, w = previous[j], row[j]
                    z, v = previous[j+1], row[j+1]
                    mesh = paint if j < 2 else iron
                    if j == 2:
                        x, w = (x[0], (z[1][0], .86)), (w[0], (v[1][0], .86))
                    # Disconnected UV islands at a panel line can never
                    # share a paint sample. Leave a rusted edge instead.
                    if mesh is paint and any(abs(r-s) > .047 for a, b in ((x, w), (z, v), (x, z), (w, v))
                                             for r, s in zip(a[1], b[1])):
                        mesh = iron
                        x, z = (x[0], (along-.083, .21)), (z[0], (along-.083, .46))
                        w, v = (w[0], (along, .21)), (v[0], (along, .46))
                    for tri in ((x, w, z), (z, w, v)):
                        face(mesh, tri if sign > 0 else tri[::-1])
            previous = row


def bridge(iron, sections):
    # Closed cross-sections include a duplicate seam vertex so the grain
    # runs round the rolled edge. The first and last rims bed into metal.
    previous = None
    for ring in sections:
        if previous:
            for i in range(len(ring)-1):
                a, b = previous[i:i+2]
                c, d = ring[i:i+2]
                face(iron, (a, b, c))
                face(iron, (c, b, d))
        previous = ring


def pressed(iron, centre, side, count, profile, *, slope=0.):
    """Turn a short flange, specifying radius, offset and amount of exposed metal."""
    x, y, z = centre

    def turn(r, depth, shade):
        for i in range(count+1):
            t = i/count
            a = side*t*tau
            dy = r*sin(a)
            p = x+r*cos(a), y+dy, z+side*depth+dy*slope
            yield times(p, 1/SCALE), (x+.5*t, shade+.031*sin(4*a+y*23))

    bridge(iron, (list(turn(*section)) for section in profile))


def cable(iron, points, radius, value):
    def sweep():
        offset = 0.
        ref = (1., 0., 0.)
        for i, p in enumerate(points):
            prev = points[max(0, i-1)]
            tip = points[min(i+1, len(points)-1)]
            along = axis(plus(tip, times(prev, -1.)))
            normal = axis(cross(along, ref))
            ref = cross(normal, along)
            offset += hypot(*plus(p, times(prev, -1.)))
            ring = []
            for j in range(7):
                a = tau*j/6
                r = plus(times(ref, radius*cos(a)), times(normal, radius*sin(a)))
                ring.append((times(plus(p, r), 1/SCALE), (offset*3, value+.078*sin(a))))
            yield ring
        # The free end of the winding handle is visible from the ramp.
        for j in range(1, len(ring)-2):
            face(iron, (ring[0], ring[j], ring[j+1]))

    bridge(iron, sweep())


def hub(iron, x, y, side):
    # Match the rim of the existing steel wheel. Its dish has collapsed
    # slightly into the drift on the west car. Leave the enamel band bare.
    centre = x, y, side*.8972
    pressed(iron, centre, side, 32, (
        (.208, .004, .22), (.204, .022, .37), (.198, .027, .65),
        (.193, .025, .57), (.188, .019, .19), (.177, .004, .11)))
    pressed(iron, centre, side, 24, (
        (.113, .002, .14), (.105, .017, .51), (.097, .019, .68),
        (.083, .013, .51), (.051, .012, .35), (.039, .01, .16),
        (.036, .031, .45), (.03, .038, .62), (0., .039, .45)))
    for i in range(5):
        a = i*tau/5 + (.63 if side > 0 else .44)
        stud = x+.069*cos(a), y+.069*sin(a), centre[2]
        pressed(iron, stud, side, 6, (
            (.023, .009, .12), (.018, .016, .19), (.015, .019, .46),
            (.015, .032, .37), (.012, .035, .66), (0., .035, .53)))


def stripped_lamp(iron):
    # Both sockets are still set into the inclined web behind the missing
    # lens. The damaged loom droops into the space the lens once occupied.
    for y in (.491, .593):
        pressed(iron, (2.483, y, .473+.335*(y-.403)), 1, 16, (
            (.047, -.006, .16), (.044, .014, .31), (.038, .021, .57),
            (.029, .02, .38), (.026, .041, .26), (.024, .044, .68),
            (.019, .044, .54), (.017, .012, .17), (0., .01, .08)), slope=.335)
    cable(iron, ((2.482, .593, .543), (2.479, .586, .604), (2.47, .539, .662),
                 (2.464, .474, .687), (2.447, .44, .692), (2.431, .429, .688),
                 (2.417, .435, .671), (2.403, .477, .64), (2.388, .526, .616)),
          .0055, .235)
    cable(iron, ((2.483, .493, .501), (2.487, .484, .56),
                 (2.483, .446, .579), (2.463, .386, .591)), .004, .45)


def hardware(iron, tag):
    if tag == 'west':
        hub(iron, 1.5948, .2134, 1)
        stripped_lamp(iron)
        # Grab rail and a shorter lever inside the open door.
        cable(iron, ((-.722, .629, 1.286), (-.664, .627, 1.23),
                     (-.638, .613, 1.231), (-.614, .567, 1.252),
                     (-.55, .536, 1.313), (-.461, .533, 1.399),
                     (-.458, .53, 1.416), (-.511, .527, 1.476)), .018, .525)
        cable(iron, ((-.9, .544, 1.119), (-.852, .539, 1.062),
                     (-.88, .465, 1.041), (-.868, .443, 1.017),
                     (-.846, .444, .996)), .012, .426)
        # The loudhailer still has a lead through the missing side glass,
        # tucked behind the dash and away from the open doorway.
        cable(iron, ((-.205, 1.353, .218), (-.228, 1.375, .251),
                     (-.268, 1.358, .432), (-.28, 1.334, .591),
                     (-.289, 1.318, .656), (-.294, 1.289, .686),
                     (-.297, 1.234, .703), (-.302, 1.095, .701),
                     (-.337, .926, .674), (-.395, .821, .617),
                     (-.442, .733, .564)), .007, .184)
    elif tag == 'wheel':
        # A thin raised mould seam holds grit around the shoulder on
        # the surviving tyre. The west car has lost its rubber entirely.
        hub(iron, -1.79127, .25463, -1)
        pressed(iron, (-1.79127, .25463, -.912), -1, 36, (
            (.284, -.001, .125), (.278, .004, .218),
            (.274, .006, .327), (.27, .003, .13), (.268, -.002, .092)))


def edits(port):
    """Select by survey position. Dozens of outdoor cars have identical names."""
    instances = [(SHELLS[c.shell], c.name, (c.x, c.y, c.z)) for c in CARS]
    instances.extend((part, part, p) for part, p in PARTS.items())
    entries = []
    for model, tag, p in instances:
        source = BASE.format(port)+'/ford_'+model
        alias = PRIVATE.format(port)+'_'+tag
        entries.append({'list': 'render_visuals', 'where': {'position': list(p), 'lib_name': source},
                        'from': {'lib_name': source, 'visual_name': source},
                        'to': {'lib_name': alias, 'visual_name': alias}})
    return entries


def sources(packs):
    for port, pack in PORTS.items():
        base = packs / pack / 'files'
        for edit in edits(port):
            source = base / ('models/'+edit['from']['lib_name']+'.model')
            alias = edit['to']['lib_name']
            tag = alias.removeprefix(PRIVATE.format(port)+'_')
            yield port, base, source, alias, tag


def paints(settings):
    for key, surfaces in settings.items():
        if key == 'material_settings' or key.startswith('material_settings_'):
            yield surfaces


def raise_steel(raw, tag, lod):
    from make_pack import Surface
    panel = Panel(raw)
    count = len(panel.vertices)
    body, skin, iron = Surface(), Surface(), Surface()
    rng = Random('sheet/'+tag)
    for params in TEARS[tag]:
        split = Split(*params)
        if lod == 0:
            panel.incision(split, iron)
        fold(panel, split, iron, skin, rng, lod)
    if lod == 0:
        hardware(iron, tag)
    # geometry_share can reuse a shell across cars and liveries only
    # when the entire vertex buffer matches, including unused vertices.
    # Leave the cuts in its index buffer. Any triangle with a new corner
    # belongs with the folded paint and needs its own local indices.
    body.vertices.extend(raw[12:12+count*VERTEX.size])
    body.points.extend(v[:3] for v in panel.samples[:count])
    clipped = []
    remap = {}
    for tri in panel.faces:
        if max(tri) < count:
            body.indices.extend(tri)
            continue
        for i in tri:
            packed = panel.vertices[i]
            if packed not in remap:
                remap[packed] = len(skin.points)
                skin.vertices.extend(packed)
                skin.points.append(panel.samples[i][:3])
            clipped.append(remap[packed])
    skin.indices[:0] = clipped
    return body, skin, iron


def build_files(stock, packs):
    files = {f'textures/{METAL}.dds': oxide(), f'textures/{METAL}.options': (stock / OPTIONS).read_bytes(),
             f'textures/{IRON}.dds': lamination(),
             f'textures/{IRON}.options': (stock / IRON_OPTIONS).read_bytes()}
    for port, base, source, alias, tag in sources(packs):
        prefix = f'models/{alias}.model/'
        iron = PRIVATE.format(port)+'_iron'
        metal = f'material_instances/{iron}.material'
        if metal not in files:
            files[metal] = corrosion(base, port)
        # Collision objects still point to the source cars. Only the near
        # and middle render LODs have exposed flanges. Keep all liveries.
        settings = bcw.load(source / 'settings')
        settings.update(collision_enabled=False, walker_collision_enabled=False, game_material_settings={})
        for surfaces in paints(settings):
            for surface in surfaces.values():
                original = surface['material_name']
                assert original.startswith(BASE.format(port))
                name = PRIVATE.format(port)+original.removeprefix(BASE.format(port))
                surface['material_name'] = name
                path = f'material_instances/{name}.material'
                if path not in files:
                    material = bcw.load(base / f'material_instances/{original}.material')
                    effect = material['material']['g_stage']['effect']
                    for key, value in TREATMENT.items():
                        effect[key]['value'] = value
                    files[path] = bcw.dump(material)
        props = bcw.load(source / 'render/export_properties')
        props['src_filename'] = alias
        bounds = props['bounding_box']
        for lod, stem in enumerate(('', 'lod1_', 'lod2_')):
            name = stem+'ford'
            folder = 'render/'+name+'/'
            if tag in PARTS or lod == 2:
                for kind in ('converted_model', 'export_properties'):
                    files[prefix+folder+kind] = (source / folder / kind).read_bytes()
                continue
            body, skin, seam = raise_steel((source / folder / 'converted_model').read_bytes(), tag, lod)
            enamel, rust = stem+'enamel', stem+'oxide'
            settings['lod_hierrarchy'][f'LOD{lod}']['surfaces'].extend((enamel, rust))
            for surfaces in paints(settings):
                surfaces[enamel] = surfaces[name].copy()
                surfaces[rust] = dict(material_name=iron)
            for part, mesh in ((name, body), (enamel, skin), (rust, seam)):
                data, metadata = mesh.files(part, settings['material_settings'][part]['material_name'])
                root = prefix+'render/'+part+'/'
                files[root+'converted_model'] = data
                files[root+'export_properties'] = metadata
                add = bcw.loads(metadata)['bounding_box']
                for key, op in (('min', min), ('max', max)):
                    bounds[key] = tuple(map(op, bounds[key], add[key]))
        files[prefix+'render/export_properties'] = bcw.dump(props)
        files[prefix+'settings'] = bcw.dump(settings)
    return files


def check_files(stock, packs, files):
    for name, size, fmt, options, block_size in (
            (METAL, 512, b'DXT5', OPTIONS, 16), (IRON, 256, b'DXT1', IRON_OPTIONS, 8)):
        data = files[f'textures/{name}.dds']
        assert data[:4] == b'DDS ' and data[84:88] == fmt and data[-1] == (name == IRON)
        blocks = sum((size >> (i+2))**2 for i in range(size.bit_length()-2))
        assert len(data) == 129 + block_size*blocks
        assert files[f'textures/{name}.options'] == (stock / options).read_bytes()
    checked = set()
    for port, base, source, alias, tag in sources(packs):
        prefix = f'models/{alias}.model/'
        settings = bcw.loads(files[prefix+'settings'])
        original = bcw.load(source / 'settings')
        iron = PRIVATE.format(port)+'_iron'
        if iron not in checked:
            assert files[f'material_instances/{iron}.material'] == corrosion(base, port)
            checked.add(iron)
        assert not settings['collision_enabled'] and not settings['walker_collision_enabled']
        assert settings['lod_switching'] == original['lod_switching']
        for lod, stem in enumerate(('', 'lod1_', 'lod2_')):
            name = stem+'ford'
            mesh = f'render/{name}/converted_model'
            before = (source / mesh).read_bytes()
            if tag in PARTS or lod == 2:
                assert files[prefix+mesh] == before
                continue
            enamel, rust = stem+'enamel', stem+'oxide'
            assert settings['lod_hierrarchy'][f'LOD{lod}']['surfaces'] == [name, enamel, rust]
            for surfaces in paints(settings):
                assert surfaces[enamel] == surfaces[name]
                assert surfaces[rust]['material_name'] == iron
            original_vertices, original_faces = decode(before, 28)
            for part in (name, enamel, rust):
                root = prefix+'render/'+part+'/'
                vertices, faces = decode(files[root+'converted_model'], 28)
                props = bcw.loads(files[root+'export_properties'])
                assert 0 < len(vertices) < 65536 and max(max(t) for t in faces) < len(vertices)
                binding = settings['material_settings'][part]['material_name']
                assert props['type'] == props['version'] == 0
                assert props['source'] == dict(vertices=len(vertices), indices=3*len(faces),
                                               primitives=len(faces), mesh_name=part, texture_name=binding)
                if part == name:
                    assert vertices == original_vertices and len(vertices)*28 >= 8192
                    assert not (Counter(faces) - Counter(original_faces))
                    if lod == 1:
                        assert faces == original_faces
                    body_faces = len(faces)
                elif part == enamel:
                    assert {i for tri in faces for i in tri} == set(range(len(vertices)))
                    assert body_faces + len(faces) > len(original_faces)
        for old, new in zip(paints(original), paints(settings), strict=True):
            for part, surface in old.items():
                name = new[part]['material_name']
                assert name == surface['material_name'].replace(BASE.format(port), PRIVATE.format(port))
                if name in checked:
                    continue
                checked.add(name)
                native = bcw.load(base / ('material_instances/'+surface['material_name']+'.material'))
                local = bcw.loads(files[f'material_instances/{name}.material'])
                effect = local['material']['g_stage']['effect']
                assert effect['use_detail_nmap']['value']
                for key, value in TREATMENT.items():
                    actual = effect[key]['value']
                    if isinstance(value, str):
                        assert actual == value
                    else:
                        assert abs(actual-value) < 1e-6
                    effect[key] = native['material']['g_stage']['effect'][key]
                assert local == native


def check_project(project, port):
    cars = [v for v in project['render_visuals'] if v['lib_name'].startswith(PRIVATE.format(port)+'_')]
    assert len(cars) == len(CARS)+len(PARTS)
    collisions = project['collision_objects']
    assert all('_patina_' not in o['lib_name'] for o in collisions)
    for entry in edits(port):
        p = entry['where']['position']
        car, = [v for v in cars if all(abs(x-y)<.0005 for x, y in zip(v['position'], p, strict=True))]
        assert car['lib_name'] == car['visual_name'] == entry['to']['lib_name']
        origin = 'resources/models/'+entry['from']['lib_name']+'.model/'
        links = [o for o in collisions if o['position'] == car['position'] and o['lib_name'].startswith(origin)]
        assert {o['lib_name'].split('#')[0] for o in links} == {origin+'collision', origin+'walker_collision'}
        assert all(o['rotation'] == car['rotation'] and o['scale'] == car['scale'] for o in links)
