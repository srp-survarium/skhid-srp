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


def check_phase(rig, files, phase, duration, engine):
    path = files / m.motion(phase)
    assert path.with_suffix('.bones_names').read_bytes() == rig.name_data
    data = path.with_suffix('.b-spline').read_bytes()
    tracks, kind = clips.parse_clip(data)
    assert kind == 0 and len(tracks) == len(rig.names) == 70
    events = ce.clip_parse(data)[3]
    assert events == [dict(name=f'{side}_hand_{channel}', type=2, knots=[1], domains=[0])
                      for channel in ('ik', 'corrector') for side in ('left', 'right')]
    event_check.check_events(engine, path, events, duration)
    for name, channels in zip(rig.names, tracks):
        for i, channel in enumerate(channels):
            assert channel.knots == sorted(channel.knots) and channel.knots[-1] == duration
            assert np.isfinite(channel.points).all()
            if i >= 6:
                assert channel.points[:-1] == [1] * 4
            if i < 3 and name != 'Hip':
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


def check(private, out):
    base = private / 'idle-poses-069/base'
    donor = private / 'lobby-rest'
    digest = m.pack(base, donor, out)
    manifest = (HERE.parents[2] / 'release/content.tsv').read_text()
    assert f'pack\tlobby-rest-stk2@1\t{digest}\t' in manifest
    rig = m.Rig(base, donor)
    engine = event_check.engine(private / 'function-map/inputs/026g/survarium.exe')
    down, idle, up = [check_phase(rig, out / 'files', phase, frames, engine)
                      for phase, frames in [('in', 60), ('idle', 50), ('out', 60)]]
    for end, start in [(rig.stand, down[0]), (down[-1], idle[0]), (idle[-1], idle[0]),
                       (idle[-1], up[0]), (up[-1], rig.stand)]:
        for name in rig.names:
            for a, b in zip(end[name], start[name]):
                np.testing.assert_allclose(a, b, atol=2e-6, err_msg=name)
    # The stock soles sit a few millimetres below zero. Keep a support
    # foot within 7 mm of its original height throughout each step.
    soles = sole_heights(donor / BOOT, [rig.stand] + down + idle + up)
    assert np.abs(soles[:, 0]).max() < .01
    relative = soles[:, 1:] - soles[:, :1]
    assert relative.min() > -.007 and relative.min(axis=0).max() < .007
    print('All motion joins, the loop, hand releases, joint lengths and foot placement passed.')


if __name__ == '__main__':
    check(*map(Path, sys.argv[1:]))
