"""Two victims of the seep. Articulate stock bone islands, retaining their UVs and relief."""
from dataclasses import dataclass
from math import cos, dist, hypot, radians, sin
import struct

SOURCE = 'models/character/human/static/remains/skeleton_lying2.model/render/'
MATERIAL = 'characters/human/remains/skeleton'
PREFIX = 'level/09/srp/remains_'

# The native render meshes have no rig. Weld UV splits just for finding
# connected pieces. Identify each piece by the centre of its bounding box in
# the unposed model, in centimetres. These landmarks agree across the LODs.
LANDMARKS = {
    'pelvis': (-6, 14, -2), 'skull': (8, 12, 79), 'jaw': (3, 9, 69),
    'ribs': (7, 16, 26), 'spine': (5, 19, 25), 'crest': (3, 21, 27),
    'blade_l': (-9, 10, 53), 'blade_r': (16, 8, 50),
    'clavicle_l': (-10, 5, 60), 'clavicle_r': (12, 6, 60),
    'upper_l': (-24, 7, 36), 'upper_r': (35, 6, 35),
    'ulna_l': (-48, 6, 20), 'ulna_r': (38, 5, 9),
    'radius_l': (-51, 5, 20), 'radius_r': (34, 4, 6),
    'hand_l': (-70, 5, 9), 'hand_r': (34, 6, -19),
    'femur_l': (-21, 14, -16), 'femur_r': (-1, 8, -21),
    'patella': (-32, 4, -39),
    'tibia_l': (-49, 7, -51), 'tibia_r': (-5, 7, -66),
    'fibula_l': (-52, 8, -50), 'fibula_r': (-2, 5, -66),
    'foot_l': (-76, 11, -60), 'foot_r': (-19, 11, -97),
}


def pieces(data):
    _, size, count = struct.unpack_from('<III', data)
    assert size == 4 + 28*count
    vertices = [data[i:i+28] for i in range(12, size+8, 28)]
    faces = list(struct.iter_unpack('<3H', data[size+20:]))
    points = [tuple(x*100 for x in struct.unpack_from('<3f', raw)) for raw in vertices]
    keys = [tuple(round(x, 2) for x in p) for p in points]
    adjacent = {}
    for tri in faces:
        for i in tri:
            adjacent.setdefault(keys[i], set()).update(tri)
    parts = {}
    while adjacent:
        todo = [next(iter(adjacent))]
        used = set()
        while todo:
            for i in adjacent.pop(todo.pop(), ()):
                if i not in used:
                    used.add(i)
                    todo.append(keys[i])
        order = sorted(used)
        centre = tuple((min(a)+max(a))/2 for a in zip(*(points[i] for i in order)))
        bone = min(LANDMARKS, key=lambda k: dist(centre, LANDMARKS[k]))
        assert dist(centre, LANDMARKS[bone]) < 2 and bone not in parts, (bone, centre)
        index = {v: i for i, v in enumerate(order)}
        parts[bone] = ([(points[i], vertices[i]) for i in order],
                       [index[i] for face in faces if face[0] in used for i in face])
    return parts


def add(a, b):
    return tuple(x+y for x, y in zip(a, b, strict=True))


def sub(a, b):
    return tuple(x-y for x, y in zip(a, b, strict=True))


def scale(a, k):
    return tuple(x*k for x in a)


def unit(a):
    return scale(a, 1/hypot(*a))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def dot(a, b):
    return sum(x*y for x, y in zip(a, b, strict=True))


def frame(direction, roll):
    # The long axis of a limb and its two transverse axes.
    u = unit(direction)
    v = unit(cross((0, 1, 0), u))
    w = cross(u, v)
    v = add(scale(v, cos(radians(roll))), scale(w, sin(radians(roll))))
    return u, v, cross(u, v)


ZERO = (0, 0, 0)
FORWARD = (0, 0, 1)


@dataclass(frozen=True)
class Hinge:
    pivot: tuple
    origin: tuple
    axes: tuple

    def turn(self, v):
        return tuple(dot(axis, v) for axis in self.axes)

    def move(self, p):
        return add(self.origin, self.turn(sub(p, self.pivot)))

    def attach(self, pivot, origin, axis=FORWARD, direction=FORWARD, roll=0):
        local = hinge(pivot, origin, axis, direction, roll)
        axes = tuple(tuple(dot(row, col) for col in zip(*local.axes)) for row in self.axes)
        return Hinge(pivot, self.move(origin), axes)


def hinge(pivot, origin, axis=FORWARD, direction=FORWARD, roll=0):
    basis = tuple(zip(*frame(axis, 0)))
    target = tuple(zip(*frame(direction, roll)))
    return Hinge(pivot, origin, tuple(tuple(dot(a, b) for b in basis) for a in target))


# Joint centres in the original isolated meshes. Radius and ulna, tibia and
# fibula move together. Each segment starts at the end of the last, so a
# changing shoulder or knee angle preserves the length of every bone.
JOINTS = (
    (('upper_l',), (-13, 8, 47), (-35, 5, 24)),
    (('ulna_l', 'radius_l'), (-35, 5, 24), (-62, 6, 16)),
    (('hand_l',), (-64, 6, 14.5), (-79, 4, 3)),
    (('upper_r',), (31, 7, 51), (37, 5, 20)),
    (('ulna_r', 'radius_r'), (39, 5, 20), (31, 5, -5)),
    (('hand_r',), (31, 5, -11), (37, 6, -27)),
    (('femur_l',), (-10, 17, 3), (-31, 9, -35)),
    (('tibia_l', 'fibula_l', 'patella'), (-33, 9, -40), (-68, 5, -61)),
    (('foot_l',), (-68, 8, -63), (-86, 5, -53)),
    (('femur_r',), (11, 6, -2), (-13, 9, -39)),
    (('tibia_r', 'fibula_r'), (-9, 7, -46), (3, 5, -86)),
    (('foot_r',), (-11, 11, -89), (-26, 5, -104)),
)


def pose(curled):
    # The first figure lies face down with one arm beside the temple.
    # The second lies on its side, wrists folded below the chin.
    if curled:
        chest = hinge((3, 16, 27), (4, 22, 27), roll=-84)
        hip = hinge((-6, 14, -2), (1, 12, -2), roll=-72)
        head = hinge((8, 12, 79), (1, 11, 62), roll=-79)
        # Body weight has pulled the upper shoulder forward. The elbow
        # rests on the lower humerus, the wrist across the lower palm.
        # Let the heel fall on the other shin and the toes onto the bed.
        limbs = (
            ((-4, 33, 45), (-18, 4.5, 36), (-14, 6.5, 62), (-8, 1.8, 80)),
            ((-1, 4.7, 45), (-30, 2.1, 34), (-22, 2.8, 59), (-8, 2.4, 70)),
            ((3, 23, -5), (-40, 11, 5), (-25, 6, -38), (-41, 1, -55)),
            ((-2, 6, -6), (-42, 5, -19), (-17, 3, -52), (-30, 3, -70)),
        )
    else:
        chest = hinge(ZERO, (0, -1, 0))
        hip = hinge((-6, 14, -2), (1, 11, -2))
        head = hinge((8, 12, 79), (5, 10, 64.5), roll=-24)
        limbs = (
            ((-14, 8, 44), (-36, 3.5, 21), (-29, 4, 48), (-20, 3.2, 66)),
            ((23, 7.5, 45), (42, 4, 69), (16, 4, 77), (-3, 3, 78)),
            ((-7, 14, -3), (-42, 7, -29), (-36, 3, -68), (-56, 2, -76)),
            ((10, 8, -3), (15, 5, -46), (20, 3, -87), (14, 3, -107)),
        )
    ribs = chest.attach((7, 16, 27), (5 if curled else 2, 15, 27), roll=-15)
    # Flex at the base of the rib cage, leaving the thoracic vertebrae
    # against the ribs while the lower spine reaches the sacrum.
    waist = (5, 22, 20)
    lumbar = chest.attach(waist, waist, direction=(.28, .71, 1))
    # The sand cradles the prone jaw. On the bed the mandible has slipped
    # down the cheek towards the cloth, coming to rest against the collar.
    pin = (6, 14.5, 72)
    axis = (-.4, 1, .1)
    jaw = head.attach(pin, add(pin, (3, -.3, -.5)) if curled else pin, axis, axis, 7 if curled else 11)
    parts = dict(skull=head, jaw=jaw, pelvis=hip, spine=chest, crest=chest, lumbar=lumbar, ribs=ribs)
    for side, dx in (('l', 2), ('r', -2)):
        for bone, dy, dz in (('blade', 1, -6), ('clavicle', 0, -11)):
            parts[bone+'_'+side] = chest.attach(ZERO, (dx, dy, dz))
    segments = iter(JOINTS)
    for start, *targets in limbs:
        for target in targets:
            names, a, b = next(segments)
            # The palm tucked behind the head faces the sand.
            roll = 163 if names == ('hand_r',) and not curled else 0
            joint = hinge(a, start, sub(b, a), sub(target, start), roll)
            parts.update(dict.fromkeys(names, joint))
            start = joint.move(b)
    return parts


@dataclass(frozen=True)
class Figure:
    model: str
    joints: dict
    levels: list

    def surfaces(self, lod):
        from make_pack import Surface, packed

        bones = Surface()
        for name, (vertices, indices) in self.levels[lod].items():
            start = len(bones.points)
            for point, raw in vertices:
                lower = name in ('spine', 'crest') and point[2] < 20
                joint = self.joints['lumbar' if lower else name]
                p = scale(joint.move(point), .01)
                bones.points.append(p)
                bones.vertices += struct.pack('<3f', *p)
                # The stock shader uses the same normal map and alpha cutouts
                # at the new angles. Carry its entire tangent frame with it.
                for i in (12, 16, 20):
                    axis = tuple(raw[k]/127.5 - 1 for k in (i+2, i+1, i))
                    bones.vertices += packed(unit(joint.turn(axis)), raw[i+3])
                bones.vertices += raw[24:]
            bones.indices.extend(start + i for i in indices)
        yield 'skeleton_s', MATERIAL, bones


def build_files(stock, packs):
    from make_pack import model

    levels = [pieces((stock / f'{SOURCE}{prefix}skeleton_s/converted_model').read_bytes())
              for prefix in ('', 'lod1_', 'lod2_')]
    # The donor wears rags. Its last LOD drops the bones hidden under them.
    levels[2] = levels[1] | levels[2]
    assert all(level.keys() == LANDMARKS.keys() for level in levels)
    figures = (Figure(PREFIX+'resting', pose(False), levels), Figure(PREFIX+'curled', pose(True), levels))
    return {f'models/{figure.model}.model/{part}': data for figure in figures for part, data in model(figure)}


def check_files(files):
    import bcw

    for pose_name in ('resting', 'curled'):
        root = f'models/{PREFIX}{pose_name}.model/'
        settings = bcw.loads(files[root + 'settings'])
        assert not settings['collision_enabled'] and not settings['walker_collision_enabled']
        bounds = bcw.loads(files[root + 'render/export_properties'])['bounding_box']
        assert -.02 < bounds['min'][1] < .01 and bounds['max'][1] < .45
        counts = []
        for lod in range(3):
            name, = settings['lod_hierrarchy'][f'LOD{lod}']['surfaces']
            assert settings['material_settings'][name]['material_name'] == MATERIAL
            folder = root + 'render/' + name + '/'
            props = bcw.loads(files[folder + 'export_properties'])
            data = files[folder + 'converted_model']
            tag, size, n = struct.unpack_from('<III', data)
            assert tag == 3 and size == 4 + 28*n == 4 + 28*props['source']['vertices']
            tag, length, m = struct.unpack_from('<III', data, size+8)
            assert tag == 4 and length == 4 + 2*m and len(data) == 16 + size + length
            assert m == 3*props['source']['primitives'] and max(struct.unpack_from(f'<{m}H', data, size+20)) < n
            counts.append(m)
            points = list(struct.iter_unpack('<3f16x', data[12:size+8]))
            for box in (bounds, props['bounding_box']):
                for low, values, high in zip(box['min'], zip(*points), box['max'], strict=True):
                    assert low <= min(values) <= max(values) <= high
            # The heel and the hand beside the head must still land on the
            # floor when a coarser mesh replaces the near view.
            tip = .75 if pose_name == 'resting' else .58
            assert min(y for x, y, z in points if z > tip and x < .20) < .045
            assert min(y for x, y, z in points if z < -.63) < .045
        assert counts[0] > counts[1] > counts[2]
