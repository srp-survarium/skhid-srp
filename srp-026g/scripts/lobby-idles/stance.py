"""Rebase each foot's motion on the standing preview, in model space."""
import bisect
import math

import numpy as np

import clips

SIDES = ('Left', 'Right')
BONES = ['object_movement', 'Root', 'Hip'] + [
    side + joint for side in SIDES for joint in ('UpLeg', 'Knee', 'Leg', 'Foot', 'Toe')]


def sample(channel, t):
    i = min(len(channel.knots) - 2, bisect.bisect_right(channel.knots, t) - 1)
    a, b, c, d = channel.coefficients(i)
    t -= channel.knots[i]
    return a + t * (b + t * (c + t * d))


def channels(motion):
    return {bone: [clips.Channel(*track) for track in motion.tracks[i * 9:i * 9 + 6]]
            for i, bone in enumerate(motion.bones) if bone in BONES}


def pose(curves, parents, t):
    local = {}
    for bone, axes in curves.items():
        v = [sample(c, t) for c in axes]
        local[bone] = clips.rotation(v[3:]), np.array(v[:3])
    return local, clips.world_pose(local, parents, BONES)


def align(a, b):
    # Shortest rotation from a to b (row vectors). The two vectors are
    # directions along the same leg, always close to parallel.
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    cross = np.outer(a, b) - np.outer(b, a)
    return np.eye(3) + cross + (cross @ cross) / (1 + a @ b)


def angles(basis, reference):
    # Choose the branch and winding nearest the stock pose. The feet
    # use the second Euler solution (Y near -pi).
    x, y, z = clips.euler(basis)
    if math.cos(reference[1]) < 0:
        x, y, z = x + math.pi, math.pi - y, z + math.pi
    return [r + math.remainder(v - r, math.tau) for v, r in zip((x, y, z), reference)]


def solve(side, offset, local, world, start, rest, reference):
    up, knee, leg, foot = (side + b for b in ('UpLeg', 'Knee', 'Leg', 'Foot'))
    goal = rest[foot][1] + (world[foot][1] - start[foot][1]) - (world[up][1] + offset)
    length = np.linalg.norm(goal)
    # This rig splits the knee bend between two pivots 52 mm apart.
    # Keep both rigid links and distribute the bend as at rest.
    def bent(angle):
        a = clips.rotation((0, 0, -.55 * angle))
        b = clips.rotation((0, 0, -.45 * angle))
        return local[knee][1] + (local[leg][1] + local[foot][1] @ b) @ a, a, b

    if length > np.linalg.norm(bent(0)[0]):
        raise ValueError(f'{side} ankle beyond reach at {length:.5f} m')
    lo, hi = 0., math.pi / 2
    for _ in range(20):
        mid = (lo + hi) / 2
        if np.linalg.norm(bent(mid)[0]) > length:
            lo = mid
        else:
            hi = mid
    link, a, b = bent(mid)
    # Preserve the animated turn of the knee and the roll of the shoe,
    # expressed relative to their original resting directions.
    thigh = world[up][0] @ start[up][0].T @ rest[up][0]
    thigh = thigh @ align(link @ thigh, goal)
    shoe = world[foot][0] @ start[foot][0].T @ rest[foot][0]
    return {up: angles(thigh @ world['Hip'][0].T, reference[up]),
            knee: [0., 0., -.55 * mid], leg: [0., 0., -.45 * mid],
            foot: angles(shoe @ (b @ a @ thigh).T, reference[foot])}


def rebase(old, new, parents):
    stock, donor = channels(old), channels(new)
    _, rest = pose(stock, parents, 0)
    _, start = pose(donor, parents, 0)
    # Centre the pelvis horizontally over the old stance. Leave 3 mm
    # more room for knee extension at the widest authored strides.
    offset = rest['Hip'][1] - start['Hip'][1]
    offset[1] = -.003
    shift = offset @ start['Root'][0].T
    reference = {b: [c.points[0] for c in row[3:]] for b, row in stock.items()}
    times = list(range(int(new.end))) + [new.end]
    rotations = {}
    for t in times:
        local, world = pose(donor, parents, t)
        for side in SIDES:
            for bone, values in solve(side, offset, local, world, start, rest, reference).items():
                rotations.setdefault(bone, []).append(values)
    result = {}
    for bone, values in rotations.items():
        for axis, points in enumerate(zip(*values), 3):
            c = clips.Channel.bezier(times, points)
            result[bone, axis] = c.knots, c.points
    return result, shift
