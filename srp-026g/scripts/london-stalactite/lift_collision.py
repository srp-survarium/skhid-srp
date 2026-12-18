"""Match the west lift's shot surfaces to its open doors and calcite.

Both floor models are placed at the world origin. Their separate walking
shapes stay closed. See collision_shape_cook in tools/re-kit/v026g/abi.tsv
for the primitive, triangle and material layouts consumed by Bullet.
"""
from dataclasses import dataclass
from math import dist
import struct

import bcw
from blackout import PORTS
import lift

BREACH = 'level/09/srp/calcite_lift_breach'
DOOR_BOX = '|gherkin_floor_02|col|box_prim_col_0973h2|box_prim_col_0973hShape2'
METAL = 'coll_metall_thick'
STONE = 'coll_concrete_s'
CARPET = 'coll_cloth'
# The three shot faces spanning the opening are identical in both ports.
PATCH = {14268: (8028, 8026, 8027), 14279: (8016, 8014, 8027), 14280: (8014, 8028, 8027)}


def chunk(tag, data):
    return struct.pack('<II', tag, len(data)) + data


def payload(data, tag):
    assert struct.unpack_from('<II', data) == (tag, len(data)-8)
    return data[8:]


@dataclass
class Mesh:
    vertices: list
    faces: list
    names: list
    materials: list

    @classmethod
    def read(cls, files, folder):
        def read(name):
            return files[folder+name] if isinstance(files, dict) else (files / folder / name).read_bytes()

        vertices = list(struct.iter_unpack('<3f', payload(read('vertices'), 0x19)))
        faces = list(struct.iter_unpack('<3I', payload(read('indices'), 0x1a)))
        data = read('face_data')
        tag, size, count = struct.unpack_from('<IIH', data)
        names = data[10:7+size].decode('ascii').split('\0')
        assert tag == 0x1b and data[7+size] == 0 and len(names) == count
        materials = list(struct.unpack(f'<{len(faces)}H', payload(data[8+size:], 0x1c)))
        assert max(materials) < count and max(map(max, faces)) < len(vertices)
        return cls(vertices, faces, names, materials)

    def write(self, folder):
        table = struct.pack('<H', len(self.names)) + ''.join(n+'\0' for n in self.names).encode('ascii')
        return {
            folder+'vertices': chunk(0x19, b''.join(struct.pack('<3f', *v) for v in self.vertices)),
            folder+'indices': chunk(0x1a, b''.join(struct.pack('<3I', *f) for f in self.faces)),
            folder+'face_data': chunk(0x1b, table)
                                + chunk(0x1c, struct.pack(f'<{len(self.faces)}H', *self.materials)),
        }

    def extend(self, faces, material):
        self.faces.extend(faces)
        self.materials.extend([self.names.index(material)] * len(faces))

    def open_floor(self, carpet):
        # The render carpet uses a different triangulation. Follow the
        # exact corners of its hole and keep all five outside edges intact.
        vertices, _ = lift.decode(carpet, 32)
        i, j, m, n = range(len(self.vertices), len(self.vertices)+4)
        self.vertices.extend(struct.unpack_from('<3f', v) for v in vertices[-4:])
        a, b, c, d, e = 8014, 8028, 8026, 8027, 8016
        for k, face in zip(PATCH, ((a, b, j), (b, m, j), (b, c, m)), strict=True):
            assert self.faces[k] == PATCH[k] and self.names[self.materials[k]] == CARPET
            self.faces[k] = face
        self.extend([(c, n, m), (c, d, n), (d, i, n), (d, e, i), (e, a, i), (a, j, i)], CARPET)

    def add_doors(self, doors, start=1244):
        # Reuse the two metal skins, including their folded inner edges.
        vertices, faces = lift.decode(doors, 28)
        chosen = set.union(*lift.panels(faces, start))
        index = {k: len(self.vertices)+i for i, k in enumerate(sorted(chosen))}
        self.vertices.extend(struct.unpack_from('<3f', vertices[k]) for k in index)
        self.extend([tuple(index[k] for k in face) for face in faces if face[0] in index], METAL)

    def add_stone(self, files):
        # The static visual has its own origin, stored in the project as float3.
        offset = struct.unpack('<3f', struct.pack('<3f', lift.X, 0., lift.Z))
        settings = bcw.loads(files[f'models/{BREACH}.model/settings'])
        for name in settings['lod_hierrarchy']['LOD0']['surfaces']:
            vertices, faces = lift.decode(files[f'models/{BREACH}.model/render/{name}/converted_model'], 28)
            start = len(self.vertices)
            for vertex in vertices:
                p = struct.unpack_from('<3f', vertex)
                self.vertices.append(tuple(x+y for x, y in zip(p, offset)))
            self.extend([(a+start, b+start, c+start) for a, b, c in faces], STONE)


def remove_box(primitives):
    rows = primitives['primitives']
    box, = [o for o in rows if o['node_name'] == DOOR_BOX]
    assert box['type'] == 1 and primitives['mtl_list'][box['mtl']] == METAL
    assert dist(lift.local(*box['position']), (0., 15.166, .038)) < .003
    assert dist(box['scale'], (.5544, 1.1092, .0518)) < .001
    rows.remove(box)


def build_files(packs, files):
    result = {}
    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        base = lift.BASE.format(port)
        floor = base+'01.model/collision/'
        shaft = base+'02.model/collision/'
        primitives = shaft+'exported_primitives'
        boxes = bcw.load(source / primitives)
        remove_box(boxes)
        result[primitives] = bcw.dump(boxes)

        deck = Mesh.read(source, floor)
        deck.open_floor(files[base+lift.CARPET+lift.MESH])
        result.update(deck.write(floor))

        walls = Mesh.read(source, shaft)
        walls.add_doors(files[base+lift.DOOR+lift.MESH])
        walls.add_stone(files)
        result.update(walls.write(shaft))
    return result


def check_project(project, port):
    # The shot and movement shapes are independent even on the same model.
    for number in ('01', '02'):
        name = 'resources/'+lift.BASE.format(port)+number+'.model/'
        for part, group, mask in (('collision', 8, 16), ('walker_collision', 2, 4)):
            o, = [o for o in project['collision_objects'] if o['lib_name'] == name+part]
            assert (o['cgroup'], o['cmask']) == (group, mask)
            assert o['scale'] == (1., 1., 1.) and o['rotation'] == o['position'] == (0., 0., 0.)
    lift_visual, = [o for o in project['render_visuals'] if o['lib_name'] == BREACH]
    assert dist(lift_visual['position'], (lift.X, 0., lift.Z)) < 1e-6
    assert lift_visual['rotation'] == (0., 0., 0.) and lift_visual['scale'] == (1., 1., 1.)


def intersections(meshes, start, slope):
    # Project onto the plane normal to the depth axis, shearing parallel
    # to the ray. Its first hit is the nearest triangle covering (0, 0).
    u, y, d = start
    du, dy = slope
    for vertices, triangles in meshes:
        points = [(x-u-du*(z-d), h-y-dy*(z-d), z) for x, h, z in vertices]
        for (i, j, k), material in triangles:
            ax, ay, a = points[i]
            bx, by, b = points[j]
            cx, cy, c = points[k]
            wa, wb, wc = bx*cy-by*cx, cx*ay-cy*ax, ax*by-ay*bx
            if min(wa, wb, wc) < 0 < max(wa, wb, wc):
                continue
            det = wa+wb+wc
            if abs(det) < 1e-12:
                continue
            hit = (wa*a+wb*b+wc*c)/det
            if hit > d:
                yield hit, material, det


def trace(meshes, start, slope):
    return min(intersections(meshes, start, slope))


def check_rays(deck, shaft):
    # Include the entire original mesh of both floors. A second uncut
    # layer under the open carpet would intercept all three downward shots.
    meshes = []
    for mesh in (deck, shaft):
        triangles = [(f, mesh.names[i]) for f, i in zip(mesh.faces, mesh.materials, strict=True)]
        meshes.append(([lift.local(*p) for p in mesh.vertices], triangles))
    # Eye, slope per metre of shaft depth, first surface, depth in metres.
    for start, slope, material, depth in (
            ((-.36, 15.48, -1.7), (0., 0.), METAL, -.0074),
            ((.45, 15.61, -1.7), (0., 0.), METAL, .0045),
            ((.018, 15.48, -1.7), (0., 0.), STONE, 1.9727),      # lining
            ((.06, 15.51, -.47), (0., -2.44), STONE, 1.9525),   # wall curving into the chute
            ((.06, 15.51, -.48), (.19, -1.75), STONE, .6064),   # right shelf, inner channel
            ((.06, 15.51, -.48), (-.16, -1.17), STONE, 1.6867), # left shelf, high lip
            ((-.33, 15.51, -1.), (0., -2.24), STONE, -.3806),   # sill
            ((.12, 15.5, -1.4), (0., -2.), CARPET, -.6795)):   # hall
        hit, name, det = trace(meshes, start, slope)
        assert det < 0 and name == material and abs(hit-depth) < .003, (start, name, hit)


def check_files(packs, files):
    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        base = lift.BASE.format(port)
        floor = base+'01.model/collision/'
        shaft = base+'02.model/collision/'
        primitives = shaft+'exported_primitives'
        # No changes to the adjacent lifts, any walker resource, the floor
        # primitives or the model settings that bind both material lists.
        assert not any(key.startswith(base) and '/walker_collision/' in key for key in files)
        assert floor+'exported_primitives' not in files
        before = bcw.load(source / primitives)
        remove_box(before)
        assert bcw.loads(files[primitives]) == before
        for folder in (floor, shaft):
            settings = folder.removesuffix('collision/')+'settings'
            assert settings not in files
            names = bcw.load(source / settings)['game_material_settings']
            assert names[METAL]['game_material_id'] == 18 and names[STONE]['game_material_id'] == 19

        old = Mesh.read(source, floor)
        deck = Mesh.read(files, floor)
        assert old.names == deck.names and old.vertices == deck.vertices[:-4]
        assert len(deck.faces) == len(old.faces)+6
        assert deck.materials == old.materials+[old.names.index(CARPET)]*6
        assert all(t == deck.faces[i] for i, t in enumerate(old.faces) if i not in PATCH)

        def area(face):
            (a, _, b), (c, _, d), (e, _, f) = (deck.vertices[k] for k in face)
            return ((d-b)*(e-a)-(c-a)*(f-b))*.5

        patch = [area(deck.faces[i]) for i in PATCH] + [area(f) for f in deck.faces[-6:]]
        assert min(patch) > 0 and abs(sum(map(area, PATCH.values()))-sum(patch)-1.16*1.93) < 1e-5

        old = Mesh.read(source, shaft)
        walls = Mesh.read(files, shaft)
        n = len(old.faces)
        assert walls.vertices[:len(old.vertices)] == old.vertices and old.faces == walls.faces[:n]
        assert old.names == walls.names and old.materials == walls.materials[:n]
        assert walls.materials[n:n+94] == [walls.names.index(METAL)]*94
        assert set(walls.materials[n+94:]) == {walls.names.index(STONE)}
        check_rays(deck, walls)
