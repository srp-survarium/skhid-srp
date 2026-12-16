"""Rebuild the lobby rest pack and examine the actual cooked tracks."""
import math
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'lobby-idles')]
import make_pack as m
import clips
import content_edit as ce
import event_check

BOOT = Path('models/character/human/scavengers/scavengers_03_boot.skinned_model/render')


def sole_heights(folder, frames):
    """Skin the reference boots so the floor check includes the heels."""
    bind = m.bind((folder / 'bind_pose').read_bytes())
    raw = (folder / 'scavengers_03_boot_s/converted_model').read_bytes()
    kind, size, count = struct.unpack_from('<III', raw)
    stride = (size - 4) // count
    assert kind == 3 and stride in (36, 40, 44, 48)
    influences = (stride - 36) // 4 + 1
    points = np.ndarray((count, 3), '<f4', raw, 12, (stride, 4))
    ids = np.ndarray((count, influences), 'u1', raw, 24, (stride, 1))
    w = np.ndarray((count, influences - 1), '<f4', raw, 28, (stride, 4))
    weights = np.column_stack((w, 1 - w.sum(axis=1)))
    heights = np.zeros((len(frames), len(points)))
    for i, (name, (rotation, position)) in enumerate(bind.items()):
        influence = np.where(ids == i, weights, 0).sum(axis=1)
        if not influence.any():
            continue
        local = (points - position) @ rotation.T
        for row, frame in zip(heights, frames):
            r, p = frame[name]
            row += (local @ r[:, 1] + p[1]) * influence
    return np.array([heights[:, sign * points[:, 0] > 0].min(axis=1) for sign in (-1, 1)])


def check_steps(rig, tracks, phase):
    """Check all the way through both steps, including the blends."""
    if phase == 'idle':
        return
    names = ['object_movement', 'Root', 'Hip', 'LeftUpLeg', 'RightUpLeg', 'LeftKnee', 'RightKnee']
    legs = [tracks[rig.names.index(name)] for name in names]
    # Sample the final cubic splines at 480 Hz. Permit only sub-millimetre
    # rounding at the ends of the lowering and rising motion.
    step = 1 / 16
    poses = [clips.world_pose(p, rig.parents, names) for p in m.samples(names, legs, step)]
    heights = np.array([pose['Hip'][1][1] for pose in poses])
    if phase == 'in':
        heights = heights[::-1]
    assert (np.maximum.accumulate(heights) - heights).max() < .001, phase
    for side in m.SIDES:
        # Rapid opposite turns of X and Z near a shoulder's Euler
        # pole can cancel out in the sampled matrices alone.
        shoulder = tracks[rig.names.index(side + 'Clavicle')]
        frames = np.arange(len(poses)) * step
        for channel in shoulder[3:6]:
            speed = np.max(np.abs(np.diff(m.sample(channel, frames)))) / step
            assert speed < math.radians(75), (phase, side, speed)
        knee = np.array([pose[side + 'Knee'][1] for pose in poses])
        speed = np.diff(knee, axis=0) / step
        assert np.linalg.norm(speed, axis=1).max() < .035, (phase, side)
        assert np.linalg.norm(np.diff(speed, axis=0), axis=1).max() / step < .017, (phase, side)


def check_momentum(poses, name, linear_limit, angular_limit, label):
    """Measure changes of velocity in model space at 30 Hz, starting
    at each quarter-frame. A reversal can keep the same scalar speed."""
    step = 4
    positions = np.array([p[name][1] for p in poses])
    velocity = positions[step:] - positions[:-step]
    rotations = np.array([p[name][0] for p in poses])
    # Row-vector bases. Express each incremental turn in the same frame
    # before comparing it with the preceding turn.
    turn = rotations[:-step].transpose(0, 2, 1) @ rotations[step:]
    delta = turn[:-step].transpose(0, 2, 1) @ turn[step:]
    angle = np.arccos(np.clip((delta.trace(axis1=1, axis2=2) - 1) / 2, -1, 1))
    accel = np.linalg.norm(velocity[step:] - velocity[:-step], axis=1)
    for values, limit in ((accel, linear_limit), (np.degrees(angle), angular_limit)):
        at = np.argmax(values)
        assert values[at] < limit, (label, name, 1 + at / step, values[at], limit)


def check_arms(poses, start, label):
    # Check the whole motion including both sides of the switch join.
    # The unladen 60 frames have much less momentum than the switch.
    camp = poses[start:start + 60 * 4 + 1]
    check_momentum(poses, 'Weapon', .028, 6, label)
    for side, sign in [('Left', -1), ('Right', 1)]:
        for joint in ('Arm', 'ForeArm', 'Hand'):
            check_momentum(poses, side + joint, .024, 5, label)
            check_momentum(camp, side + joint, .010, 1.5, label)
        # Compare from standing towards sitting in both directions. The
        # hands open for balance, then fold once over the knees. Even a
        # slow reach across the body and back would pass acceleration alone.
        fold = camp if label.startswith('in') else camp[::-1]
        x = sign * np.array([p[side + 'Hand'][1][0] for p in fold[30 * 4:]])
        assert x.min() > -.012, (label, side, x.min())
        assert (x - np.minimum.accumulate(x)).max() < .010, (label, side, 'reach')


def check_phase(rig, files, phase, duration, engine):
    path = files / m.motion(phase)
    phase, _, style = phase.partition('_')
    assert path.with_suffix('.bones_names').read_bytes() == rig.name_data
    data = path.with_suffix('.b-spline').read_bytes()
    tracks, kind = clips.parse_clip(data)
    assert kind == 0 and len(tracks) == len(rig.names) == 70
    check_steps(rig, tracks, phase)
    events = ce.clip_parse(data)[3]
    cues = [(1, 0)] * 4
    if phase == 'in' and style in ('', 'heavy'):
        cues = [(20, 0), (1, 0), (20, 0), (1, 0)]
    if phase == 'out':
        if not style:
            cues = [(77, 10), (92, 10), (77, 8), (92, 8)]
        if style == 'heavy':
            cues = [(77, 2), (92, 2), (1, 0), (1, 0)]
        if style == 'side':
            cues = [(1, 0), (59, 10), (1, 0), (59, 8)]
    assert events == [dict(name=name, type=2, knots=[frame], domains=[domain])
                      for name, (frame, domain) in zip(m.HANDS, cues)]
    event_check.check_events(engine, path, events, duration)
    for name, channels in zip(rig.names, tracks):
        for i, channel in enumerate(channels):
            assert channel.knots == sorted(channel.knots) and channel.knots[-1] == duration
            assert np.isfinite(channel.points).all()
            if i >= 6:
                assert channel.points[:-1] == [1] * 4
            if i < 3 and name not in ('Hip', 'Weapon'):
                assert channel.points[:-1] == [np.float32(rig.rest[name][1][i])] * 4

    # Quarter frames catch interpolation through the wrong Euler branch.
    local = list(m.samples(rig.names, tracks, step=.25))
    for name in rig.names:
        rotations = np.array([pose[name][0] for pose in local])
        delta = rotations[1:] @ rotations[:-1].transpose(0, 2, 1)
        assert np.all(delta.trace(axis1=1, axis2=2) > 1 + 2 * math.cos(math.radians(7))), (phase, name)
    world = [clips.world_pose(p, rig.parents, rig.names) for p in local]
    for pose in world:
        hands = [pose[s + 'Hand'][1] for s in m.SIDES]
        assert np.linalg.norm(hands[0] - hands[1]) > .11
        for hand in hands:
            assert min(np.linalg.norm(hand - pose[b][1]) for b in ('Hip', 'Spin', 'Spin_1', 'Chest')) > .16
    if phase == 'idle':
        assert all(.40 < pose['Hip'][1][1] < .45 for pose in world)
        for side in m.SIDES:
            toes = np.array([pose[side + 'Toe'][1] for pose in world])
            assert np.ptp(toes, axis=0).max() < .001
        assert np.ptp([pose['Head'][1][1] for pose in world]) > .001
    return world


def check_transition(rig, donor, files, engine, idle, style, entrance, exit_frames):
    rig = rig.stance(donor, style)
    suffix = '' if style == 'long' else '_' + style
    down = check_phase(rig, files, 'in' + suffix, entrance + 24, engine)
    up = check_phase(rig, files, 'out' + suffix, exit_frames + 24, engine)
    start = (entrance - 60) * 4
    check_arms(down, start, 'in' + suffix)
    check_arms(up, 0, 'out' + suffix)
    # The descent accelerates once and brakes once. A monotone position
    # alone still allowed the hips to hesitate and then fall twice.
    height = np.array([p['Hip'][1][1] for p in down[start:entrance * 4 + 1:4]])
    speed = -np.diff(height)
    peak = np.argmax(speed)
    assert speed[peak] < (.020 if style in ('side', 'empty') else .026), style
    assert np.abs(np.diff(speed)).max() < .002, style
    assert np.diff(speed[:peak + 1]).min() > -.0001, style
    assert np.diff(speed[peak:]).max() < .0001, style
    if style in ('long', 'heavy'):
        # The prop stays across the body until it swings upright. No
        # aimed pose between the relaxed idle and the shoulder pass.
        for pose in down[:33 * 4 + 1] + up[60 * 4:]:
            assert -pose['Weapon'][0][2, 2] < .51
        for pose in (down[33 * 4], up[60 * 4]):
            assert pose['Weapon'][1][2] < pose['Chest'][1][2] - .15
        # The pack in the test kits sits 22–26 cm behind the chest.
        # Check the resting mount in the upright character's frame.
        offset = down[start]['Weapon'][1] - down[start]['Chest'][1]
        assert -.27 < offset[2] < -.24 and .08 < offset[0] < .13, (style, offset)
        mount = []
        for pose in down[start:] + idle + up[:60 * 4 + 1]:
            r, p = pose['Chest']
            rot, pos = pose['Weapon']
            mount.append(np.vstack((rot @ r.T, (pos - p) @ r.T)))
        assert np.abs(np.array(mount) - mount[0]).max() < .004, style
    elif style == 'side':
        # No holster action on either side of the squat.
        for pose in down[:15 * 4] + up[45 * 4:]:
            assert pose['LeftHand'][1][0] < -.1
            assert pose['RightHand'][1][0] > .1
    # The hands stay apart and low through the donor's backpack
    # gesture and while rising back to the relaxed standing position.
    for pose in down[start:start + 30 * 4] + up[42 * 4:60 * 4 + 1]:
        left, right = (pose[side + 'Hand'][1] for side in m.SIDES)
        assert max(left[1], right[1]) < pose['Chest'][1][1] - .15
        assert left[0] < -.12 and right[0] > .11
    for pose in down[:start + 1] + up[60 * 4:]:
        # The cubic tangent into the first step moves less than 0.1 mm.
        np.testing.assert_allclose(pose['Hip'][1], rig.stand['Hip'][1], atol=.0001)
    for frames, end in [(down, entrance), (up, exit_frames)]:
        for name in rig.names:
            for i in (0, 1):
                tail = np.array([pose[name][i] for pose in frames[4 * end:]])
                assert np.max(np.abs(tail - tail[0])) < 2e-6, name
    standing = clips.world_pose(m.switch(rig, donor, 'in', style)[0], rig.parents, rig.names)
    for end, start in [(standing, down[0]), (down[-1], idle[0]), (idle[-1], idle[0]),
                       (idle[-1], up[0]), (up[-1], standing)]:
        for name in rig.names:
            for a, b in zip(end[name], start[name]):
                np.testing.assert_allclose(a, b, atol=2e-6, err_msg=name)
    # The stock soles sit a few millimetres below zero. Keep a support
    # foot within 7 mm of its original height throughout each step.
    soles = sole_heights(donor / BOOT, [rig.stand] + down + idle + up)
    assert np.abs(soles[:, 0]).max() < .01
    relative = soles[:, 1:] - soles[:, :1]
    assert relative.min() > -.007 and relative.min(axis=0).max() < .007


def check(private, out):
    base = private / 'idle-poses-069/base'
    donor = private / 'lobby-rest'
    digest = m.pack(base, donor, out)
    manifest = (HERE.parents[2] / 'release/content.tsv').read_text()
    assert f'pack\tlobby-rest-stk2@6\t{digest}\t' in manifest
    rig = m.Rig(base, donor)
    engine = event_check.engine(private / 'function-map/inputs/026g/survarium.exe')
    idle = check_phase(rig, out / 'files', 'idle', 50, engine)
    for style, down, up in [('long', 100, 101), ('side', 60, 60), ('empty', 60, 60), ('heavy', 100, 101)]:
        check_transition(rig, donor, out / 'files', engine, idle, style, down, up)
    print('Motion joins, momentum, the loop, hand releases, joint lengths and foot placement passed.')


if __name__ == '__main__':
    check(*map(Path, sys.argv[1:]))
