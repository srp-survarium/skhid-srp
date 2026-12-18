"""One continuous slot through the underground deck of both Londons."""
from math import cos, dist, sin
import struct

import bcw
from blackout import PORTS
import chiaroscuro
import lift
from lift_collision import CARPET, METAL, STONE, Mesh, intersections, trace
from soakage import MESH, ROOT, ceiling

LEAVES = 'render/the_door/' + MESH
PANEL = 304
LOWER = '|parking|col|box_prim_col_042|box_prim_col_0Shape42'
DECK = '|parking|col|box_prim_col_018|box_prim_col_0Shape18'

# U along the doors, D into the shaft. The last edge runs beside a
# diagonal wall. The other three clear the jambs and the lintel.
SLOT = ((-.08, .12), (.52, .12), (.52, .96), (-.08, .60))
# Front and back of the deck have different tessellations. These bridges
# join each of the four new corners (3..6) to the original triangle (0..2).
# No new point lands on the boundary of another triangle.
NEAR = ((0, 5, 4), (0, 1, 5), (1, 6, 5), (1, 2, 6), (2, 3, 6), (2, 4, 3), (2, 0, 4))
FAR = ((0, 6, 5), (0, 1, 6), (1, 3, 6), (1, 2, 3), (2, 4, 3), (2, 5, 4), (2, 0, 5))


def area(a, b, c):
    return ((b[0]-a[0])*(c[1]-a[1]) - (b[1]-a[1])*(c[0]-a[0]))*.5


def bridge(vertices, face, links):
    points = [lift.point(vertices[k]) for k in face]
    flat = [(x, z) for x, _, z in points]
    signed = area(*flat)
    # Anchor both patterns at the short diagonal in the original slab.
    order = (0, 1, 2) if signed > 0 else (0, 2, 1) if links == NEAR else (1, 0, 2)
    a, b, c = (flat[k] for k in order)
    donor = [vertices[face[k]] for k in order]
    uv = [struct.unpack_from('<2e', v, 24) for v in donor]
    indices = [face[k] for k in order]
    for corner in SLOT:
        w = (area(corner, b, c), area(a, corner, c), area(a, b, corner))
        assert min(w) > 0 and abs(sum(w)-abs(signed)) < 1e-5
        weights = [x/abs(signed) for x in w]

        def blend(values):
            return sum(q*t for q, t in zip(weights, values, strict=True))

        x, z = corner
        y = blend(points[k][1] for k in order)
        data = bytearray(struct.pack('<3f', *lift.world(x, y, z)))
        data.extend(round(blend(v[i] for v in donor)) for i in range(12, 32))
        struct.pack_into('<2e', data, 24, *(blend(v[i] for v in uv) for i in (0, 1)))
        indices.append(len(vertices))
        vertices.append(bytes(data))
    triangles = []
    sizes = []
    for edge in links:
        tri = tuple(indices[k] for k in edge)
        sizes.append(area(*(lift.point(vertices[k])[::2] for k in tri)))
        triangles.append(tri if signed > 0 else tri[::-1])
    opening = area(*SLOT[:3])+area(SLOT[2], SLOT[3], SLOT[0])
    assert min(sizes) > 0 and abs(sum(sizes)+opening-abs(signed)) < .00004
    return triangles


def cut(packs):
    result = {}
    for path, data in ceiling(packs).items():
        vertices, faces = lift.decode(data, 32)
        far = '/lod1_' in path
        top, bottom = (59, 100) if far else (46, 89)
        for k in (bottom, top):
            faces[k:k+1] = bridge(vertices, faces[k], FAR if far else NEAR)
        result[path] = lift.encode(vertices, faces)
    return result


def doors(data):
    vertices, faces = lift.decode(data, 28)
    for side, leaf in zip((-1, 1), lift.panels(faces, PANEL), strict=True):
        for k in leaf:
            x, y, z = lift.point(vertices[k])
            assert -.006 < side*(x+.05) < .68 and .56 < y < 2.93 and -.07 < z < .07
            # The right leaf has been forced further back by the deposit.
            h = (y-.57)/2.348
            travel = -.231+.055*h if side < 0 else .359-.048*h
            vertices[k] = struct.pack('<3f', *lift.world(x+travel, y, z)) + vertices[k][12:]
    return lift.encode(vertices, faces)


def collar(mesh, box):
    """Preserve the native slab over the rest of the garage.

    Leave a small rectangle in its rotated frame. Bridge from there to
    the slot with a 48 mm concrete return. Shots and grenades can meet
    the exposed edge or either side of the deck.
    """
    x, y, z = box['position']
    pitch, yaw, roll = box['rotation']
    a, b, height = box['scale']
    assert dist((pitch, yaw, roll), (-1.570796, 1.195196, 0.)) < .0001
    assert dist((a, b, height), (32.83867, 20.59229, 0.)) < .001
    assert dist((x, y, z), (1.76473, 4.72569, -.00108)) < .001
    c, s = cos(yaw), sin(yaw)

    def at(u, v):
        return x+c*u-s*v, y, z+s*u+c*v

    lo, hi, left, right = -1.88, -.22, 5.25, 6.91
    frames = ((-a, lo, -b, b), (hi, a, -b, b), (lo, hi, -b, left), (lo, hi, right, b))
    outside = [at(u, v) for u, v in ((lo, left), (hi, left), (hi, right), (lo, right))]
    inside = [lift.world(u, y, d) for u, d in SLOT]
    base = len(mesh.vertices)
    mesh.vertices.extend(outside+inside)
    mesh.vertices.extend((px, h+.048, pz) for px, h, pz in outside+inside)
    # Positive x,z area faces down. The aperture walls face inwards.
    faces = []
    for i in range(4):
        a0, a1 = base+i, base+(i+1)%4
        b0, b1 = a0+4, a1+4
        faces.extend(((a0, a1, b1), (a0, b1, b0),
                      (b1+8, a1+8, a0+8), (b0+8, b1+8, a0+8),
                      (b0, b1, b1+8), (b0, b1+8, b0+8)))
    mesh.extend(faces, STONE)
    return [dict(box, node_name=DECK+'_'+str(i), position=at((l+r)*.5, (m+n)*.5),
                 scale=((r-l)*.5, (n-m)*.5, height))
            for i, (l, r, m, n) in enumerate(frames)]


def build_files(packs, files):
    result = {}
    for port, pack in PORTS.items():
        root = ROOT.format(port)
        source = packs / pack / 'files'
        shifted = doors((source / root / LEAVES).read_bytes())
        result[root+LEAVES] = shifted
        folder = root+'collision/'
        mesh = Mesh.read(files, folder)
        mesh.add_doors(shifted, PANEL)
        primitives = folder+'exported_primitives'
        body = bcw.load(source / primitives)
        boxes = body['primitives']
        door, = [b for b in boxes if b['node_name'] == LOWER]
        slab, = [b for b in boxes if b['node_name'] == DECK]
        assert door['type'] == slab['type'] == 1
        assert body['mtl_list'][door['mtl']] == METAL and body['mtl_list'][slab['mtl']] == STONE
        assert dist(lift.local(*door['position']), (-.05, 1.74736, .0013)) < .003
        boxes.remove(door)
        k = boxes.index(slab)
        boxes[k:k+1] = collar(mesh, slab)
        result[primitives] = bcw.dump(body)
        result.update(mesh.write(folder))
    return result


def check_light(down):
    """Keep the lift reflections on the exposed side of the new stone."""
    shafts = {s.name: s for s in chiaroscuro.shafts()}

    def first(name, offset=0.):
        beam = shafts[name]
        u, y, d = lift.local(*beam.source)
        x, h, z = lift.local(*beam.target)
        slope = ((x+offset-u)/(y-h), (z-d)/(y-h))
        # The garage floor is a separate primitive. Stop at the receiving
        # plane when nothing in the shaft intercepted the reflected ray.
        return max(((-hit, material) for hit, material, _ in
                    intersections(down, (u, d, -y), slope) if -hit >= h-.001),
                   default=None)

    # One side of the carpet light is cut off by a branching tooth.
    # If its source is buried in the tooth, the central ray fails too.
    height, material = first('keyhole')
    assert material == CARPET and abs(height-lift.SILL) < .001
    height, material = first('keyhole', -.17)
    assert material == STONE and lift.SILL+.1 < height < lift.SILL+.5
    height, material = first('drain')
    assert material == STONE and 1.4 < height < 2.26
    assert first('apron') is None
    height, material = first('apron', -.185)
    assert material == METAL and 1.4 < height < 1.45


def check_files(packs, files):
    for port, pack in PORTS.items():
        root = ROOT.format(port)
        source = packs / pack / 'files'
        leaves, faces = lift.decode(files[root+LEAVES], 28)
        before, original = lift.decode((source / root / LEAVES).read_bytes(), 28)
        left, right = lift.panels(faces, PANEL)
        moved = left | right
        assert original == faces and len(leaves) == len(before)
        for i, vertex in enumerate(before):
            if i not in moved:
                assert leaves[i] == vertex
                continue
            u, y, d = lift.point(leaves[i])
            x, h, z = lift.point(vertex)
            assert vertex[12:] == leaves[i][12:] and dist((y, d), (h, z)) < .00001
            lo, hi = (-.24, -.17) if i in left else (.30, .37)
            assert lo < u-x < hi
        gap = min(lift.point(leaves[i])[0] for i in right)-max(lift.point(leaves[i])[0] for i in left)
        assert .46 < gap < .49

        folder = root+'collision/'
        path = folder+'exported_primitives'
        old = bcw.load(source / path)
        garage = bcw.loads(files[path])
        assert old['mtl_list'] == garage['mtl_list']
        rows = [o for o in old['primitives'] if o['node_name'] not in (DECK, LOWER)]
        frames = [o for o in garage['primitives'] if o['node_name'].startswith(DECK+'_')]
        assert len(frames) == 4 and [o for o in garage['primitives'] if o not in frames] == rows
        slab, = (o for o in old['primitives'] if o['node_name'] == DECK)
        a, b, _ = slab['scale']
        missing = 4*a*b
        for frame in frames:
            assert frame['rotation'] == slab['rotation'] and frame['mtl'] == slab['mtl']
            dx, dz, dh = frame['scale']
            assert dh == 0 and min(dx, dz) > 0
            missing -= 4*dx*dz

        shots = Mesh.read(files, folder)
        assert shots.materials[-118:-24] == [shots.names.index(METAL)]*94
        assert shots.materials[-24:] == [shots.names.index(STONE)]*24
        upper = lower = 0.
        for face in shots.faces[-24:]:
            points = [lift.local(*shots.vertices[k]) for k in face]
            size = area(*(p[::2] for p in points))
            upper -= min(size, 0.)
            lower += max(size, 0.)
        # Match the two sides of the physical collar to the visible cut.
        opening = area(*SLOT[:3])+area(SLOT[2], SLOT[3], SLOT[0])
        assert abs(upper-lower) < .00001 and abs(missing-lower-opening) < .0004

        along, down = [], []
        decks = lift.BASE.format(port)
        for mesh in (shots, Mesh.read(files, decks+'01.model/collision/'),
                     Mesh.read(files, decks+'02.model/collision/')):
            verts = [lift.local(*p) for p in mesh.vertices]
            tris = [(face, mesh.names[i]) for face, i in zip(mesh.faces, mesh.materials, strict=True)]
            along.append((verts, tris))
            down.append(([(x, z, -h) for x, h, z in verts], tris))
        check_light(down)
        # Shoot both steel skins and through the lower gap to the apron.
        for x, name, depth in ((-.43, METAL, -.054), (.02, STONE, .438), (.44, METAL, -.037)):
            hit, material, det = trace(along, (x, 1.968, -1.23), (0., 0.))
            assert det < 0 and material == name and abs(hit-depth) < .003, (x, hit)
        # Probe a full projectile diameter through every floor, all the
        # way from the space above the sill to the stone in the garage.
        for x, z in ((.15, .38), (.055, .38), (.22, .38), (.15, .285), (.15, .475)):
            hit, material, det = trace(down, (x, z, -15.7), (0., 0.))
            assert det < 0 and material == STONE and 1.40 < -hit < 2.26, (x, z, hit)
