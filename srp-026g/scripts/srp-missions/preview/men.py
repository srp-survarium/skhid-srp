"""The people of a shot, in the game's own models, standing, sitting or walking by the game's own clips."""
import math
import struct
import sys
from pathlib import Path

import numpy as np

from pictures import Surface, lit

SCRIPTS = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(SCRIPTS / 'gen-data-026g'), str(SCRIPTS / 'battery-hit')]
import bincfg  # noqa: E402
import clips  # noqa: E402

HUMAN = 'models/character/human/'
# What a man of each side wears, and whose faces they have.
OUTFITS = {
    'bandits': ('black_market/black_market_01_torso_s1', 'black_market/black_market_01_legs_s1',
                'black_market/black_market_01_boot', 'black_market/black_market_01_hand'),
    'army': ('renesanse/renesanse_rookie_01_torso_s1', 'renesanse/renesanse_rookie_01_legs_s1',
             'renesanse/renesanse_rookie_01_boot', 'black_market/black_market_01_hand'),
    'loners': ('scavengers/scavengers_01_torso_s1', 'scavengers/scavengers_01_legs_s1',
               'scavengers/scavengers_01_boot', 'black_market/black_market_01_hand'),
}
FACES = ('069d_head_04', '069d_head_01', '069d_head_06', '069d_head_02', '069d_head_07', '069d_head_05')
CLIPS = 'animations/single/weapons/ak/player/'
STANCES = {
    'stand': CLIPS + 'stand/3rd_view/on_site/on_site_idle',
    'walk': CLIPS + 'stand/3rd_view/on_site/on_site_idle',
    'sit': CLIPS + 'crouch/3rd_view/on_site_idle',
    'squat': CLIPS + 'crouch/3rd_view/on_site_idle',
}


class People:
    def __init__(self, archive, materials):
        self.archive, self.materials, self.models, self.poses, self.faces = archive, materials, {}, {}, {}
        skeleton = archive.read('animations/skeletons/scavengers_01.skeleton')
        self.parents = clips.skeleton_parents(skeleton)

    def model(self, name):
        """[(vertices, bone indices, weights, uv, triangles, texture, cut)] with the bind pose's inverse of each bone."""
        if name not in self.models:
            base = f'{name}.skinned_model/'
            data = self.archive.read(base + 'render/bind_pose')
            count, at, bind = struct.unpack_from('<H', data)[0], 2, {}
            for _ in range(count):
                end = data.index(0, at)
                values = struct.unpack_from('<9f', data, end + 1)
                matrix = np.eye(4)
                matrix[:3, :3] = np.diag(values[6:]) @ clips.rotation(values[3:6])
                matrix[3, :3] = values[:3]
                bind[data[at:end].decode()] = matrix
                at = end + 37
            settings = bincfg.parse(self.archive.read(base + 'settings'))
            parts = []
            for surface in settings['lod_hierrarchy']['LOD0']['surfaces']:
                found = self.materials.get(settings['material_settings'][surface]['material_name'])
                if found:
                    parts.append(self.part(f'{base}render/{surface}/converted_model') + found)
            self.models[name] = (list(bind), np.array([np.linalg.inv(m) for m in bind.values()]), parts)
        return self.models[name]

    def part(self, path):
        data = self.archive.read(path)
        _, size, count = struct.unpack_from('<III', data)
        stride = (size - 4) // count
        extra = (stride - 36) // 4
        raw = np.frombuffer(data, np.uint8, count * stride, 12).reshape(count, stride)
        floats = lambda at, n: raw[:, at:at + 4 * n].copy().view('<f4').astype(np.float64)
        bones = raw[:, 12:16].astype(int)
        weights = np.zeros((count, 4))
        if extra:
            weights[:, :extra] = floats(16, extra)
        weights[:, extra] = 1 - weights.sum(1)
        bones[:, extra + 1:] = 0
        indices = struct.unpack_from('<III', data, 8 + size)[2]
        triangles = np.frombuffer(data, '<u2', indices, 20 + size).reshape(-1, 3).astype(int)
        return (floats(0, 3), bones, weights, floats(stride - 8, 2), triangles)

    def pose(self, stance):
        """{bone: (basis, place)} of the model's frame at the start of the stance's clip."""
        if stance not in self.poses:
            name = STANCES[stance]
            data = self.archive.read(name + '.b-spline')
            bones = clips.parse_names(self.archive.read(name + '.bones_names'))
            head, _, tracks = clips.content.clip_parse(data, event_header=16)[:3]
            count = clips.content.CLIP_HEAD.unpack_from(head)[0]
            at, channels = 0, []
            for _ in range(count):
                nine = []
                for _ in range(9):
                    n = struct.unpack_from('<I', tracks, at)[0]
                    pairs = np.frombuffer(tracks, '<f4', 2 * n, at + 4).reshape(-1, 2)
                    at += 4 + 8 * n
                    nine.append(clips.Channel(pairs[:, 0].tolist(), pairs[:, 1].tolist()))
                channels.append(nine)
            local = clips.local_pose(channels, bones, 0.0)
            order = []

            def put(bone):
                if bone not in order and bone in local:
                    if self.parents.get(bone):
                        put(self.parents[bone])
                    order.append(bone)

            for bone in local:
                put(bone)
            self.poses[stance] = clips.world_pose(local, self.parents, order)
        return self.poses[stance]

    def face(self, who):
        return self.faces.setdefault(who, FACES[len(self.faces) % len(FACES)])

    def surfaces(self, man):
        """The surfaces of one man: `man` says who he is, of which side, where his feet are, which way he faces in
        degrees of the compass, and his stance."""
        world = self.pose(man['stance'])
        turn = math.radians(man['yaw'])
        around = np.array([[math.cos(turn), 0, -math.sin(turn)], [0, 1, 0], [math.sin(turn), 0, math.cos(turn)]])
        outfit = [HUMAN + part for part in OUTFITS.get(man['side'], OUTFITS['loners'])]
        out = []
        for name in [*outfit, 'models/ported/faces/' + self.face(man['id'])]:
            bones, inverse, parts = self.model(name)
            matrices = np.array([np.block([[world[b][0], np.zeros((3, 1))], [world[b][1][None], np.ones((1, 1))]])
                                 if b in world else np.eye(4) for b in bones])
            skin = inverse @ matrices
            # A bone that the clip does not have goes with the hips, or with the head.
            anchor = next((bones.index(b) for b in ('Hip', 'Head') if b in world and b in bones), None)
            if anchor is not None:
                skin[[i for i, b in enumerate(bones) if b not in world]] = skin[anchor]
            for vertices, indices, weights, uv, triangles, texture, cut in parts:
                whole = np.c_[vertices, np.ones(len(vertices))]
                posed = np.einsum('ni,nijk,nj->nk', weights, skin[indices], whole)[:, :3]
                posed = posed @ around + man['feet']
                corners = posed[triangles]
                normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
                _, same = np.unique(np.round(vertices, 5), axis=0, return_inverse=True)
                summed = np.zeros((same.max() + 1, 3))
                for k in range(3):
                    np.add.at(summed, same.reshape(-1)[triangles[:, k]], normals)
                light = lit(summed[same.reshape(-1)])[triangles]
                out.append(Surface(corners, uv[triangles], light, texture, cut))
        return out
