"""The capsules a person casts occlusion by (`ao_grid::movers::PERSON`), fitted to samples of every outfit's surface in
the bind pose. Needs numpy and scipy.

    python3 -I fit_person.py <pose.py's out folder>

Each part's axis runs between two joints and is moved, with a radius at each end, to the least distance (soft_l1, 2 cm)
of the samples its bones move; backpacks are left out. Prints each part's error and its line of PERSON's table. A part
of the right side is fitted to both sides' samples and mirrored."""
import sys
from pathlib import Path

import numpy as np
from scipy.optimize import least_squares

FINGERS = [f'Right{finger}{joint}' for finger in ('Index', 'Thumb', 'Ring', 'Middle', 'Pinky') for joint in (1, 2, 3)]
# The bones whose samples it is fitted to, its first ends and radius, the bone it follows.
PARTS = {
    'head': (['Head', 'Jaw', 'LeftEye', 'RightEye'], [0, 1.62, -.02], [0, 1.72, 0], .1, 'Head'),
    'pelvis': (['Hip'], [-.08, 1, 0], [.08, 1, 0], .13, 'Hip'),
    'belly': (['Spin', 'Spin_1'], [-.07, 1.15, 0], [.07, 1.15, 0], .13, 'Spin'),
    'chest': (['Chest', 'RightClavicle', 'LeftClavicle'], [-.1, 1.35, 0], [.1, 1.35, 0], .14, 'Chest'),
    'arm': (['RightArm', 'RightArm_Roll', 'RightShoulder'], [.202, 1.444, -.026], [.374, 1.235, -.01], .06, 'RightArm'),
    'forearm': (['RightForeArm', 'RightForeArm_Roll'], [.374, 1.235, -.01], [.543, 1.027, .05], .045, 'RightForeArm'),
    'hand': (['RightHand', *FINGERS], [.55, 1.02, .05], [.61, .95, .08], .04, 'RightHand'),
    'thigh': (['RightUpLeg', 'RightUpLeg_Roll'], [.097, .9, .02], [.13, .52, -.015], .08, 'RightUpLeg'),
    'shin': (['RightLeg', 'RightKnee'], [.13, .5, -.02], [.159, .12, -.07], .06, 'RightLeg'),
    'foot': (['RightFoot', 'RightToe'], [.159, .06, -.09], [.19, .05, .08], .05, 'RightFoot'),
}
BACKPACK = 6  # pose.py's kind


def distance(points, shape):
    """From points to a capsule's surface, negative inside; its radius goes from one end's to the other's."""
    a, b, ra, rb = shape[:3], shape[3:6], shape[6], shape[7]
    length = np.linalg.norm(b - a)
    axis = (b - a) / length
    along = (points - a) @ axis
    out = np.linalg.norm(points - a - along[:, None] * axis, axis=1)
    lean = np.clip((ra - rb) / length, -.999, .999)
    place = np.clip(along + out * lean / np.sqrt(1 - lean * lean), 0, length)
    return np.hypot(along - place, out) - (ra + (rb - ra) * place / length)


def main():
    folder = Path(sys.argv[1])
    pool, names = np.load(folder / 'pool.npy'), (folder / 'names.txt').read_text().split('\n')
    pool = pool[pool[:, 0] != BACKPACK]

    def samples(bones):
        return pool[np.isin(pool[:, 1], [names.index(bone) for bone in bones])][:, 2:5]

    for part, (bones, a, b, radius, bone) in PARTS.items():
        middle = part in ('head', 'pelvis', 'belly', 'chest')
        points = samples(bones)
        other = points if middle else samples([name.replace('Right', 'Left') for name in bones])
        points = np.r_[points, other * [-1, 1, 1]]
        if part == 'head':
            points = points[points[:, 1] > 1.55]  # the neck's samples follow the head
        if len(points) > 15000:
            points = points[np.random.default_rng(0).choice(len(points), 15000, False)]
        if part == 'head':  # in the middle plane
            start = [a[1], a[2], b[1], b[2], radius, radius]
            whole = lambda v: np.array([0, v[0], v[1], 0, v[2], v[3], v[4], v[5]])
        elif middle:  # across it, the same on both sides
            start = [*b, radius]
            whole = lambda v: np.array([-v[0], v[1], v[2], v[0], v[1], v[2], v[3], v[3]])
        else:
            start = [*a, *b, radius, radius]
            whole = np.array
        start = np.array(start, float)
        weight = .1 * np.sqrt(len(points))
        shape = whole(least_squares(lambda v: np.r_[distance(points, whole(v)), weight * (v - start)], start,
                                    loss='soft_l1', f_scale=.02).x)
        error = distance(points, shape) * 1000
        low, high = np.percentile(error, (5, 95))
        print(f'{part:8} {len(points):6} samples, rms {np.sqrt((error ** 2).mean()):5.1f} mm, 5 % {low:6.1f}, 95 % {high:6.1f}')
        for side in ((1, bone),) if middle else ((1, bone), (-1, bone.replace('Right', 'Left'))):
            print('   ', side[1], names.index(side[1]), *(shape * [side[0], 1, 1, side[0], 1, 1, 1, 1]).round(4))


main()
