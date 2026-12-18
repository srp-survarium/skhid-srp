"""One broken service run over the eastern drift and a crushed drum below it.

All dimensions are metres. The fallen drum lies across an older water line.
The bottom of its end plate is under the sand and its high edge is buckled.
"""
from math import cos, dist, hypot, sin, sumprod, tau
from random import Random
import struct

import bcw
import lift
from blackout import PORTS
from lift_collision import METAL, Mesh
import membrane
import patina


IRON = 'level/09/srp/downpipe'
STEEL = ('works_pipe', 'works_drum')
PARKING = 'models/ported/{}/level/09/the_gherkin/parking.model/'
AXLE = (18.045, .747, -5.119)
DIRECTION = (.868, .0, -.497)
ORIGIN = (18.49, 4.26, -3.94)
DROP = (2.410, -1.477, -.538)


def texture():
    """Broken red lead over black pits. Use the same scars on the pipe and drum."""
    rng = Random('stopped by the ribs')
    base, islands, grain, pits, stains = (membrane.Noise(rng, w, h)
                                        for w, h in ((7, 9), (33, 24), (94, 103), (196, 197), (51, 4)))
    albedo, relief = [], []
    for y in range(512):
        row, heights = [], []
        v = (y+.5)/512
        for x in range(512):
            u = (x+.5)/512
            a, b = grain(u, v), pits(u, v)
            seam = base(u, v) + .43*islands(u, v) + .25*a + .14*b
            lip = max(0., 1-abs(seam+.28)*7.4)
            intact = min(1., max(0., .5+(seam+.22)*8.))
            pitting = max(0., .31*a-b-.45)
            s = stains(u, v)
            colour = (.411+.249*intact+.066*lip+.079*a+.049*b+.077*s
                      -.14*pitting+.121*seam+rng.uniform(-.034, .034))
            row.append(min(1., max(.04, colour)))
            heights.append(.105*intact + .092*lip + .022*a + .041*b - .19*pitting + .049*s)
        albedo.append(row)
        relief.append(heights)

    def red(t):
        # Manganese staining in the pits, flecks of old red lead at the crest.
        return round(2+16*t**1.24) << 11 | round(4+26*t**1.04) << 5 | round(2+10*t)

    # Also sample the 64px mip to match the colour at split bar ends.
    tones = list(membrane.mips(albedo))
    return (membrane.dds(512, tones, lambda ts: membrane.block(ts, red)),
            membrane.dds(512, membrane.normals(relief), membrane.normal_block, membrane.Format.NORMAL),
            tones[3])


# The concrete lips have a separate, near-only surface for the torn
# reinforcing bars. These two surfaces are identical across the ports
# apart from the face order.
def _mouths(port):
    for number, bars in ((1, 80), (2, 109)):
        path = f'models/ported/{port}/level/09/the_gherkin/parking_hole_{number:02}.model/'
        yield path+'settings', path+'render/armature/converted_model', bars


def _bars(vertices, faces):
    # The side halves and both sawn ends of a bar share positions but
    # not indices. Follow the joints across those original UV splits.
    points = {}
    for i, v in enumerate(vertices):
        points.setdefault(v[:12], set()).add(i)
    for face in faces:
        parts = [points[vertices[i][:12]] for i in face]
        if parts[0] is parts[1] is parts[2]:
            continue
        merged = set.union(*parts)
        for i in merged:
            points[vertices[i][:12]] = merged
    while points:
        _, rod = points.popitem()
        for i in rod:
            points.pop(vertices[i][:12], None)
        yield sorted(rod)


def _rust(vertices, rod, tones):
    # Keep the native cylindrical unwrap and hard ends. Move each rod
    # as a unit to a different patch of oxide. At the split vertices
    # favour a similar tone on either side of the cut.
    uv = {}
    samples = {}
    for i in rod:
        u, v = struct.unpack_from('<2e', vertices[i], 24)
        uv[i] = (u*2.25, (v-.7)*2.25)
        samples.setdefault(vertices[i][:12], []).append(uv[i])
    seams = [split for split in samples.values() if len(split) > 1]
    n = len(tones)

    def contrast(offset):
        x, y = offset
        total = 0.
        for split in seams:
            values = [tones[int((v+y)%1*n)][int((u+x)%1*n)] for u, v in split]
            total += (max(values)-min(values))**2
        return total

    rng = Random(vertices[rod[0]][:12])
    du, dv = min(((rng.random()-.5, rng.random()-.5) for _ in range(16)), key=contrast)
    for i, (u, v) in uv.items():
        vertices[i] = vertices[i][:24]+struct.pack('<2e', u+du, v+dv)


def _armature(packs, tones):
    for port, pack in PORTS.items():
        root = packs / pack / 'files'
        for config, mesh, _ in _mouths(port):
            settings = bcw.load(root / config)
            settings['material_settings']['armature']['material_name'] = IRON
            vertices, faces = lift.decode((root / mesh).read_bytes(), 28)
            for rod in _bars(vertices, faces):
                _rust(vertices, rod, tones)
            yield config, bcw.dump(settings)
            yield mesh, lift.encode(vertices, faces)


def _check_armature(packs, files):
    for port, pack in PORTS.items():
        root = packs / pack / 'files'
        for config, mesh, count in _mouths(port):
            folder = config.removesuffix('settings')
            assert {p for p in files if p.startswith(folder)} == {config, mesh}
            expected = bcw.load(root / config)
            expected['material_settings']['armature']['material_name'] = IRON
            assert bcw.loads(files[config]) == expected
            old, indices = lift.decode((root / mesh).read_bytes(), 28)
            new, faces = lift.decode(files[mesh], 28)
            assert indices == faces and [v[:24] for v in old] == [v[:24] for v in new]
            rods = list(_bars(old, indices))
            assert len(rods) == count
            for rod in rods:
                # A single translation per bar, including its end caps.
                offsets = []
                for i in rod:
                    u, v = struct.unpack_from('<2e', old[i], 24)
                    x, y = struct.unpack_from('<2e', new[i], 24)
                    offsets.append((x-2.25*u, y-2.25*v))
                assert all(max(a)-min(a) < .001 for a in zip(*offsets, strict=True))


def material_files(stock, packs):
    # Same opaque steel shader, independent of exterior cars and their paint.
    port = 'v044a'
    template = bcw.loads(patina.corrosion(packs / PORTS[port] / 'files', port))
    effect = template['material']['g_stage']['effect']
    for channel in ('texture_diffuse', 'texture_fresnel', 'texture_roughness'):
        effect[channel]['value'] = IRON
    effect['texture_normal']['value'] = IRON+'_nmap'
    effect['constant_roughness_min']['value'] = .31
    effect['constant_fresnel_max']['value'] = .043
    albedo, relief, tones = texture()
    return {
        **dict(_armature(packs, tones)),
        f'material_instances/{IRON}.material': bcw.dump(template),
        f'textures/{IRON}.dds': albedo,
        f'textures/{IRON}.options': (stock / patina.IRON_OPTIONS).read_bytes(),
        f'textures/{IRON}_nmap.dds': relief,
        f'textures/{IRON}_nmap.options': (stock / patina.OPTIONS).read_bytes(),
    }


def unit(p):
    return tuple(a/hypot(*p) for a in p)


def offset(p, axis, distance):
    return tuple(a + distance*b for a, b in zip(p, axis, strict=True))


def between(p, q):
    return tuple(b-a for a, b in zip(p, q, strict=True))


def axes(direction):
    # Positive rotation around the axis, so increasing angle then
    # increasing length always winds the outer skin outwards.
    along = unit(direction)
    u = unit(patina.cross((0., 1., 0.) if abs(along[1]) < .91 else (1., 0., 0.), along))
    return along, u, patina.cross(along, u)


def buckle(profile, angle):
    # The largest dent interrupts both pressed ribs on the upper side.
    press = max(0., sin(angle+.41))**5 * max(0., 1-abs(profile-.51)*2.8)
    return 1+.039*cos(3*angle+.3)+.024*sin(7*angle+11*profile)-.308*press


def round_pipe(profile, angle):
    return 1.


def turned(mesh, base, direction, profile, segments, deform=round_pipe, *, flatten=1., plates=None):
    """Turn a folded profile. Texture follows the steel over each return."""
    forward, across, up = axes(direction)
    rings = []
    arc = 0.
    circumference = max(1, round(tau*max(r for _, r in profile)/.85))
    for j, (s, r) in enumerate(profile):
        if j:
            arc += dist(profile[j-1], (s, r))
        centre = offset(base, forward, s)
        vertices = []
        for i in range(segments):
            theta = tau*i/segments
            radius = r*deform(s, theta)
            p = offset(centre, across, radius*cos(theta))
            vertices.append(offset(p, up, radius*sin(theta)*flatten))
        rings.append((arc, vertices))
    # Separate islands meet at the pressed seams. Oxide on a flat head
    # crosses its centre without the pinch of a cylinder unwrapped to a point.
    last = len(rings)-1
    patches = ((0, last, None),) if plates is None else (
        (0, plates[0], -1), (*plates, None), (plates[1], last, 1))
    for lo, hi, face in patches:
        for j in range(lo, hi+1):
            travel, rim = rings[j]
            start = len(mesh.points)
            prev, following = rings[max(lo, j-1)][1], rings[min(j+1, hi)][1]
            for i in range(segments+1):
                k = i%segments
                tangent = unit(between(rim[k-1], rim[(k+1)%segments]))
                normal = unit(patina.cross(tangent, between(prev[k], following[k])))
                if face is None:
                    uv = (.13+circumference*i/segments, .33+travel/.85)
                else:
                    v = between(base, rim[k])
                    tangent = unit(offset(across, normal, -sumprod(across, normal)))
                    uv = (.46+sumprod(v, across)/.85, .62+face*sumprod(v, up)/.85)
                mesh.vertex(rim[k], normal, tangent, patina.cross(normal, tangent), uv)
                if i < segments and j < hi:
                    a = start+i
                    b = a+segments+1
                    mesh.indices.extend((a, a+1, b, b, a+1, b+1))
            # Close only flat bosses. A broken tube returns on the inside.
            if j in (0, last) and profile[j][1] <= .01:
                for k in range(1, segments-1):
                    tri = (start, start+k, start+k+1)
                    mesh.indices.extend(tri if j else reversed(tri))


def drum(mesh, lod, base):
    n = (56, 32, 16)[lod]
    # Roll-over seam at each end. Two rolled hoops stiffen the old shell.
    side = [(0., .006), (.0, .282), (-.014, .291), (-.014, .304), (.006, .305), (.015, .294)]
    for s in (.293, .62):
        if lod < 2:
            side.extend(((s-.028, .291), (s-.014, .296), (s, .309), (s+.009, .309),
                         (s+.021, .296), (s+.037, .292)))
        else:
            side.extend(((s-.024, .292), (s, .304), (s+.024, .292)))
    side.extend(((.887, .294), (.892, .302), (.913, .306), (.923, .297)))
    end = len(side)-1
    side.extend(((.914, .287), (.901, .281), (.895, .265)))
    if lod < 2:
        side.extend(((.895, .249), (.885, .24), (.885, .229), (.895, .223)))
    side.extend(((.895, .14), (.891, .006)))
    turned(mesh, base, DIRECTION, side, n, buckle, flatten=.84, plates=(1, end))
    front, across, up = axes(DIRECTION)
    for x, y, radius in ((-.143, .024, .041), (.166, .078, .025)):
        origin = offset(offset(offset(base, front, .889), across, x), up, y)
        if lod < 2:
            turned(mesh, origin, front, ((0., radius), (.012, radius*1.1),
                   (.018, radius), (.018, radius*.73), (.006, radius*.72)), n//2)
        turned(mesh, origin, front, ((0., radius*.82), (.023, radius*.82),
               (.027, radius*.69), (.027, .004)), 6)


def pipe(mesh, lod, base):
    n = (38, 22, 12)[lod]
    length = hypot(*DROP)
    axis, across, _ = axes(DROP)

    def buckle_end(s, theta):
        folded = max(0., 1-abs(s-length)*2.35)
        return 1. + folded*(.163*cos(2*theta+.2)+.087*sin(3*theta-.2)+.041*sin(7*theta))

    turned(mesh, base, DROP,
           ((-.22, .174), (0., .174), (.86, .174), (1.36, .174), (2.31, .173),
            (length-.18, .173), (length-.05, .171), (length, .172), (length, .158),
            (length-.05, .157), (length-.18, .159), (2.31, .159), (.0, .159)),
           n, buckle_end)
    # The lower joint has slipped. A pale mineral wash will start here.
    for s, w in ((.71, .083), (1.72, .118), (2.14, .036)):
        ring = ((s-w, .17), (s-w, .193), (s-w+.012, .201), (s+w-.012, .201),
                (s+w, .193), (s+w, .17))
        turned(mesh, base, DROP, ring, n)
    if lod < 2:
        for s in (1.615, 1.818):
            turned(mesh, base, DROP, ((s-.021, .19), (s-.018, .211), (s+.005, .209),
                   (s+.009, .18)), n)
    # One surviving strap holds the incline. The other rod tore loose
    # at the lower end, leaving its nut and anchor in the slab.
    for s, offset_side, bottom in ((.71, 1., None), (.71, -1., None), (2.14, 1., 3.765)):
        mount = offset(offset(base, axis, s), across, .19*offset_side)
        x, y, z = mount
        b = y-.025 if bottom is None else bottom
        h = 4.742-b
        vertical = (0., 1., 0.)
        turned(mesh, (x, b, z), vertical, ((0., .005), (0., .016), (h, .016)), n//2)
        if lod < 2:
            turned(mesh, (x, b, z), vertical, ((.012, .013), (.013, .028), (.037, .028),
                   (.038, .013)), 6)
        turned(mesh, (x, b, z), vertical, ((h-.087, .013), (h-.074, .059),
               (h-.05, .067), (h, .067)), n//2)


def collar(mesh, lod, base):
    # A broken comb of pale mineral follows the rust seam on the failing
    # union. All roots sit in the outer 12 mm of metal, clear of the bore.
    from garage import Growth
    rng = Random('over the empty drum')
    axis, across, up = axes(DROP)
    for i in range(52):
        angle = -2.72+i*.052+rng.uniform(-.027, .027)
        wet = .4+.6*sin(3*angle+.6)**2
        radius = rng.uniform(.013, .031)*wet
        centre = offset(base, axis, 1.747+.031*sin(angle*5)+rng.uniform(-.019, .025))
        p = offset(offset(centre, across, .19*cos(angle)), up, .19*sin(angle))
        length = (.045+.141*rng.random()**3)*wet
        if i in (12, 14, 33):
            length += .158
            radius += .012
        mesh.grow(Growth(p, length, radius, .78, angle, rng.random()*tau),
                  lod, minimum=(0., .013, .019))


def spill(mesh, lod, base):
    # The rear hoop sits in the tide line. Little shelves of salt creep
    # up its back. The two bungs and the pressed face are left exposed.
    from garage import Growth
    rng = Random('rust scale')
    axis, across, up = axes(DIRECTION)
    for i in range(40):
        s = .025+i*.011
        angle = -.31+s*3.1+.19*sin(16*s)+rng.uniform(-.13, .13)
        r = .257*buckle(s, angle)
        p = offset(offset(offset(base, axis, s), across, r*cos(angle)), up, .84*r*sin(angle))
        height = rng.uniform(.072, .125) + .091*max(0., 1-abs(s-.279)*20)
        radius = rng.uniform(.022, .051)
        mesh.grow(Growth(p, -height, radius, .59, -.32, rng.random()*tau,
                         reach=(-.027, -.015)), lod, minimum=(0., .028, .038))


def groups():
    # Keep the origins inside the corresponding models. The loader
    # stores the translations as float3 in each render instance.
    for name, origin, x, z, turn in (('works_drum', AXLE, 18.5, -5.35, drum),
                                     ('works_pipe', ORIGIN, 19.5, -4.25, pipe),
                                     ('works_collar', ORIGIN, 19.5, -4.25, collar),
                                     ('works_spill', AXLE, 18.5, -5.35, spill)):
        yield name, x, z, [(turn, between((x, 0., z), origin))]


def grow(surface, piece, lod):
    turn, origin = piece
    turn(surface, lod, origin)


def check_position(group, x, y, z):
    if group.name in ('works_pipe', 'works_collar'):
        assert -1.38 < x < 1.65 and 2.51 < y < 4.77 and abs(z) < .75
    else:
        assert abs(x) < .81 and .41 < y < 1.24 and abs(z) < .69


def collision(packs, files, rocks):
    # The shot mesh follows the rolled steel, including the open end of
    # the pipe. Use one low walkable hull on the half-buried drum only.
    result = {}
    metal = []
    for name, x, z, _ in groups():
        if name not in STEEL:
            continue
        path = f'models/level/09/srp/calcite_{name}.model/render/calcite/converted_model'
        vertices, faces = lift.decode(files[path], 28)
        translation = struct.unpack('<3f', struct.pack('<3f', x, 0., z))
        points = [tuple(a+b for a, b in zip(struct.unpack_from('<3f', v), translation, strict=True))
                  for v in vertices]
        metal.append((points, faces))
    for port, pack in PORTS.items():
        root = packs / pack / 'files'
        path = PARKING.format(port)
        shots = Mesh.read(root, path+'collision/')
        rocks.shots(shots)
        for points, triangles in metal:
            start = len(shots.vertices)
            shots.vertices.extend(points)
            shots.extend([tuple(start+i for i in tri) for tri in triangles], METAL)
        result.update(shots.write(path+'collision/'))

        floor = Mesh.read(root, path+'walker_collision/')
        rocks.walkers(floor)
        start = len(floor.vertices)
        along, across, _ = axes(DIRECTION)
        # Bevel the two ends under the sand. The walking shape avoids a
        # row of step edges from the reinforcing hoops in the shot mesh.
        heights = ((-.336, .546), (-.235, .843), (-.082, .954),
                   (.095, .945), (.244, .843), (.332, .546))
        for s, scale in ((-.139, 0.), (.004, 1.), (.911, 1.), (1.037, 0.)):
            c = offset(AXLE, along, s)
            for dx, h in heights:
                x, _, z = offset(c, across, dx)
                floor.vertices.append((x, .546+scale*(h-.546), z))
        count = len(heights)
        faces = []
        for j in range(3):
            for i in range(count-1):
                a = start+j*count+i
                b = a+count
                faces.extend(((a, b, a+1), (a+1, b, b+1)))
        floor.extend(faces, 'wcoll_wall')
        result.update(floor.write(path+'walker_collision/'))
    return result


def check_project(project, port):
    for hull, group, mask in (('collision', 8, 16), ('walker_collision', 2, 4)):
        name = 'resources/'+PARKING.format(port)+hull
        body, = (o for o in project['collision_objects'] if o['lib_name'] == name)
        assert (body['cgroup'], body['cmask']) == (group, mask)
        assert body['scale'] == (1., 1., 1.) and body['rotation'] == body['position'] == (0., 0., 0.)


def check_files(packs, files):
    from colonies import COLONIES
    from lift_collision import STONE, trace

    def highest(shape, x, z):
        tris = [(face, shape.names[k]) for face, k in zip(shape.faces, shape.materials, strict=True)]
        height, material, _ = trace([([(x, z, -y) for x, y, z in shape.vertices], tris)],
                                    (x, z, -5.), (0., 0.))
        return -height, material

    _check_armature(packs, files)
    for port, pack in PORTS.items():
        path = PARKING.format(port)
        for part in ('collision/', 'walker_collision/'):
            old = Mesh.read(packs / pack / 'files', path+part)
            new = Mesh.read(files, path+part)
            assert old.names == new.names
            assert old.vertices == new.vertices[:len(old.vertices)]
            assert old.faces == new.faces[:len(old.faces)]
            assert old.materials == new.materials[:len(old.materials)]
            assert min(min(f) for f in new.faces[len(old.faces):]) == len(old.vertices)
            # Only newly added faces count. A hit on the old concrete
            # inside a coated post would hide a missing calcite hull.
            tag = STONE if part == 'collision/' else 'wcoll_wall'
            fresh = [(face, tag) for face, k in zip(new.faces[len(old.faces):],
                                                    new.materials[len(old.faces):], strict=True)
                     if new.names[k] == tag]
            for cluster in COLONIES.values():
                for post in cluster:
                    mid = (post.x, (post.bottom+4.726)*.5, post.z)
                    hit, _, _ = trace([(new.vertices, fresh)], mid, (0., 0.))
                    assert .17 < hit-post.z < 1.21, (port, part, post, hit)
        shots = Mesh.read(files, path+'collision/')
        hull = Mesh.read(files, path+'walker_collision/')
        # Confirm both sides of the crushed crown and the sag of the pipe.
        for x, z, level in ((18.40, -5.32, .969), (18.83, -5.57, 1.011),
                            (19.45, -4.15, 3.874), (20.78, -4.45, 3.030)):
            h, material = highest(shots, x, z)
            assert abs(h-level) < .003 and material == METAL
            if level < 2:
                floor, material = highest(hull, x, z)
                assert abs(floor-h) < .07 and material == 'wcoll_wall'
        assert all(y < 1. for _, y, _ in hull.vertices[-24:])
