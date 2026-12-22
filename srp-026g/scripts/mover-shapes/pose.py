"""Two outfits in four poses, as triangles and bones' matrices, and samples of every outfit's surface in its bind pose:
what the capsules a person casts by (`ao_grid::movers::PERSON`) are fitted to and checked with
(docs/notes/baked-ao.md, 7). Needs numpy.

    python3 -I pose.py <files> <out>

<files> holds the game's `models/character/human` and `animations`, extracted. It writes <out>/<outfit>_<pose>.pose
(for `mover-check --poses <out>`), <out>/pool.npy and <out>/names.txt (for fit_person.py)."""
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'battery-hit'))
import clips  # noqa: E402
from rig import bind_pose, matrix  # noqa: E402

FILES, OUT = Path(sys.argv[1]), Path(sys.argv[2])
HUMAN = FILES / 'models/character/human'
PLAYER = FILES / 'animations/single/weapons/ak/player'
OUTFITS = {
    'scav04': ['scavengers/scavenger_04_torso_s1', 'scavengers/scavenger_04_legs_s1', 'scavengers/scavenger_04_hand',
               'scavengers/scavengers_03_boot', 'base/base_character_head'],
    'heavy': [f'renesanse/renesanse_heavy_com_tank_01_{part}' for part in ('torso_s1', 'legs_s1', 'hand', 'boot', 'helmet')]
             + ['base/base_character_head'],
}
# A clip and its frame; None its last.
POSES = {'stand': ('stand/3rd_view/on_site/on_site_idle', 0), 'crouch': ('crouch/3rd_view/on_site_idle', 0),
         'run': ('stand/3rd_view/run/forward', 5), 'dead': ('stand/3rd_view/death/on_site_back', None)}
KINDS = ['torso', 'legs', 'boot', 'hand', 'helmet', 'mask', 'back', 'head']


def mesh(path):
    """Positions, bone indices, weights, triangles of a skinned converted_model."""
    data = path.read_bytes()
    _, size, count = struct.unpack_from('<III', data)
    stride = (size - 4) // count
    stored = (stride - 36) // 4
    rows = np.frombuffer(data, np.uint8, count * stride, 12).reshape(count, stride)
    positions = rows[:, :12].copy().view('<f4').astype(float)
    bones = rows[:, 12:16].astype(int).copy()
    weights = np.zeros((count, 4))
    if stored:
        weights[:, :stored] = rows[:, 16:16 + 4 * stored].copy().view('<f4')
    weights[:, stored] = 1 - weights[:, :stored].sum(1)
    bones[:, stored + 1:] = 0
    kind, _, indices = struct.unpack_from('<III', data, 8 + size)
    assert kind == 4, path
    return positions, bones, weights, np.frombuffer(data, '<u2', indices, 20 + size).reshape(-1, 3).astype(int)


def detailed(render):
    """The surfaces of the most detailed level (the others' names say lod)."""
    return [mesh(path) for path in sorted(render.glob('*/converted_model')) if 'lod' not in path.parent.name.lower()]


def bind_of(folder):
    return bind_pose((folder / 'render/bind_pose').read_bytes())


BIND = bind_of(HUMAN / 'scavengers/scavenger_04_torso_s1.skinned_model')
PARENTS = clips.skeleton_parents((FILES / 'animations/skeletons/scavengers_01.skeleton').read_bytes())


def world(clip, frame):
    names = clips.parse_names(Path(f'{PLAYER / clip}.bones_names').read_bytes())
    parsed = clips.parse_clip(Path(f'{PLAYER / clip}.b-spline').read_bytes())[0]
    frame = clips.clip_end(parsed) if frame is None else frame
    return clips.world_pose(clips.local_pose(parsed, names, frame), PARENTS, names)


def poses():
    for outfit, parts in OUTFITS.items():
        folders = [HUMAN / f'{part}.skinned_model' for part in parts]
        models = [(bind_of(folder), detailed(folder / 'render')) for folder in folders if folder.exists()]
        for pose, (clip, frame) in POSES.items():
            at = world(clip, frame)
            triangles = []
            for bind, surfaces in models:
                skin = np.array([np.linalg.inv(bind[name]) @ matrix(*at[name]) for name in bind])
                for positions, bones, weights, corners in surfaces:
                    ones = np.c_[positions, np.ones(len(positions))]
                    triangles.append(np.einsum('ni,nijk,nj->nk', weights, skin[bones], ones)[:, :3][corners])
            triangles = np.concatenate(triangles)
            print(outfit, pose, len(triangles), 'triangles', triangles.min((0, 1)).round(3), triangles.max((0, 1)).round(3))
            with open(OUT / f'{outfit}_{pose}.pose', 'wb') as file:
                file.write(struct.pack('<I', len(triangles)) + triangles.astype('<f4').tobytes() + struct.pack('<I', len(BIND)))
                for name in BIND:
                    skin = np.linalg.inv(BIND[name]) @ matrix(*at[name])
                    file.write(name.encode().ljust(32, b'\0') + skin[:, :3].astype('<f4').tobytes())


def pool():
    """400 samples by area of every outfit part: kind, bone that moves it most, point, normal."""
    rng = np.random.default_rng(1)
    names, rows = list(BIND), []
    for folder in sorted(HUMAN.glob('*/*.skinned_model')):
        kind = next((at for at, kind in enumerate(KINDS) if kind in folder.name), None)
        if '_hud' in folder.name or kind is None or not (folder / 'render/bind_pose').exists():
            continue
        bind = bind_of(folder)
        own = list(bind)
        # A part bound in another pose than the rest is no sample of this one.
        if any(np.abs(bind[name][3, :3] - BIND[name][3, :3]).max() > .03 for name in own
               if name in BIND and name not in ('Weapon', 'Pistol', 'Item')):
            continue
        corners, movers = [], []
        for positions, bones, weights, triangles in detailed(folder / 'render'):
            corners.append(positions[triangles])
            movers.append(bones[np.arange(len(bones)), weights.argmax(1)][triangles])
        corners, movers = np.concatenate(corners), np.concatenate(movers)
        normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        areas = np.linalg.norm(normals, axis=1)
        picked = rng.choice(len(areas), 400, p=areas / areas.sum())
        where = rng.dirichlet((1, 1, 1), 400)
        points = np.einsum('ni,nij->nj', where, corners[picked])
        for point, bone, normal in zip(points, movers[picked, where.argmax(1)], normals[picked] / areas[picked, None]):
            if own[bone] in names:
                rows.append((kind, names.index(own[bone]), *point, *normal))
    np.save(OUT / 'pool.npy', np.array(rows))
    (OUT / 'names.txt').write_text('\n'.join(names))
    print(len(rows), 'samples')


OUT.mkdir(parents=True, exist_ok=True)
poses()
pool()
