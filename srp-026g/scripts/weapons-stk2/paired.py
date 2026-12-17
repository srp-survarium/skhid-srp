"""Cook four hand performances and two synchronized item tracks for state 314,
a paired form's reload: the AK-74's (make) and the A-545's (make_a545).

The hands are the clock. Each item has a common lead-in and an empty-only
tail. The tactical hand track exits before that tail's action and sounds.
"""
from pathlib import Path
import math
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'battery-hit'))
import clips as C
import bipod as mesh

ROOT = 'animations/single/weapons/ak74_pair/'
# Frames at 30 Hz. The two tactical takes average the original 72 frames.
FAST = (60, 96)
SLOW = (84, 120)


# The second shell is +X in model space. The bind maps it to -X
# locally, so the rig slides +X to present it. See second_sights.rs.
TRAVEL = .044
STAGGER = .014


def shells(model):
    raw = (model / 'render/ak74_01_s/converted_model').read_bytes()
    rows, stride, tris = mesh.mesh(raw)
    assert stride == 36
    labels = mesh.parts(rows, tris)
    a, b = [mesh.positions(rows[labels == k]) for k in np.unique(labels[rows[:, 12] == 3])
            if np.count_nonzero(labels == k) > 200]
    a, b = sorted((a, b), key=lambda x: x[:, 0].mean())
    assert np.allclose(b - a, [TRAVEL, 0, STAGGER], atol=1e-6)
    return a, b


def sample(channel, times):
    spans = channel.spans()
    if not spans:
        return np.full_like(times, channel.points[0])
    starts, coefs = map(np.array, zip(*spans))
    idx = np.clip(np.searchsorted(starts, times, side='right') - 1, 0, len(starts) - 1)
    dt = np.clip(times, starts[0], channel.knots[-1]) - starts[idx]
    constant, linear, quadratic, cubic = coefs[idx].T
    values = ((cubic * dt + quadratic) * dt + linear) * dt + constant
    # Match the scalar game evaluator at the start, an inner sample and the end.
    for i in (0, len(times) // 2, -1):
        assert math.isclose(values[i], channel.evaluate(times[i]), abs_tol=1e-6)
    return values


def smooth(x):
    x = np.clip(x, 0., 1.)
    return x * x * (3 - 2 * x)


def read(folder, stem):
    data = (folder / (stem + '.b-spline')).read_bytes()
    names = (folder / (stem + '.bones_names')).read_bytes()
    bones, kind = C.parse_clip(data)
    assert kind == int(stem.startswith('hands'))
    return data, names, dict(zip(C.parse_names(names), bones, strict=True))


def curves(channels, times):
    return np.column_stack([sample(c, times) for c in channels])


def cook(data, poses, frames, events):
    start, heads, _, _, pads = C.content.clip_parse(data)
    def curve(v):
        if np.ptp(v) < 1e-7:
            return C.Channel.constant(v[0], frames[-1])
        return C.Channel.bezier(frames, v)

    result = [[curve(v) for v in pose.T] for pose in poses.values()]
    tracks = C.content.clip_parse(C.write_clip(result, C.parse_clip(data)[1]))[2]
    blob = bytes(C.content.clip_bytes(start, heads, tracks, events, pads))
    assert C.clip_end(C.parse_clip(blob)[0]) == frames[-1]
    return blob


def timeline(fast):
    # Keep one frame per frame on the approach, contact, return and empty
    # ending. Replace the trip out of view with a short turn. The extra
    # time on replacement belongs only to the exchange out of view.
    if fast:
        return [0, 18, 32, 96], [0, 18, 38, 102]
    return [0, 24, 50, 120], [0, 24, 32, 102]


def slide(mag, phase, shift=(TRAVEL, 0, STAGGER)):
    """Each pose of `mag` moved `phase` of `shift` along its own axes: the pair
    turned from its first magazine toward its second."""
    for row, t in zip(mag, phase, strict=True):
        row[:3] += (np.array(shift) * t) @ C.rotation(row[3:6])


def wrist(poses, frames):
    # A continuous 28-frame exchange between the two held poses. Leave
    # the donor's reach and release at their original rate. The sideways
    # travel begins before the descent ends and settles during the return.
    phase = smooth((frames - 17) / 18)
    down = smooth((frames - 12) / 10) * smooth((40 - frames) / 11)
    lift = .087 * smooth((frames - 4) / 15) * smooth((49 - frames) / 15)
    f = smooth((frames[12:41, None] - 12) / 28)
    for name, pose in poses.items():
        if name in ('magazin', 'left_hand_cont') or name.startswith('Left'):
            pose[12:41] = (1 - f) * pose[12] + f * pose[40]
    if 'offset' in poses:
        poses['offset'][:, 1] += lift
        mag = poses['magazin']
        mag[:, 1] -= .086 * down
        mag[:, 2] += .012 * down
        mag[:, 3] -= .14 * down
        mag[:, 5] += .11 * np.sin(2 * math.pi * phase)
        slide(mag, phase)
    else:
        for side in ('Left', 'Right'):
            poses[side+'Clavicle'][:, :3] += lift[:, None] * [.896, -.438, .068]


def follow_pair(poses):
    """Keep the original grasp on the moving model through the slide."""
    mag, control = poses['magazin'], poses['left_hand_cont']
    start = C.rotation(mag[12, 3:6])
    point = (control[12, :3] - mag[12, :3]) @ start.T
    basis = C.rotation(control[12, 3:6]) @ start.T
    for i in range(12, 47):
        weight = smooth((46 - i) / 6)
        rot = C.rotation(mag[i, 3:6])
        control[i, :3] += weight * (point @ rot + mag[i, :3] - control[i, :3])
        angles = control[i, 3:6]
        angles += weight * ((C.euler(basis @ rot) - angles + math.pi) % (2 * math.pi) - math.pi)
    control[:, 3:6] = np.unwrap(control[:, 3:6], axis=0)


def contact(hands, item, stance):
    """Match the visible hand to its moving controller in the HUD rig.
    Correct the reach at the shoulder and orientation at the wrist, leaving
    forearm lengths and finger articulation alone.
    """
    base, parents, order = stance
    for i in range(3, 50):
        local = {}
        for name in order:
            basis, point = base[name]
            if name in hands:
                h = hands[name][i]
                basis, point = basis @ C.rotation(h[3:6]), point + h[:3]
            local[name] = basis, point
        world = C.world_pose(local, parents, order)
        wr, wp = world['Weapon']
        wr = C.rotation([0, math.pi, 0]) @ wr
        for name in ('wpn_ak74', 'offset', 'left_hand_cont'):
            p = item[name][i]
            wp = p[:3] @ wr + wp
            wr = C.rotation(p[3:6]) @ wr
        weight = smooth((i - 3) / 3) * smooth((50 - i) / 3)
        delta = (wp - world['LeftHand'][1]) @ world['Chest'][0].T
        hands['LeftClavicle'][i, :3] += weight * delta
        target = base['LeftHand'][0].T @ wr @ world['LeftForeArm'][0].T
        angles = hands['LeftHand'][i, 3:6]
        angles += weight * ((C.euler(target) - angles + math.pi) % (2 * math.pi) - math.pi)
    hands['LeftHand'][:, 3:6] = np.unwrap(hands['LeftHand'][:, 3:6], axis=0)


def stance_at_rest(folder):
    import contacts as hud
    live = folder.parents[4]
    player = hud.Player(live)
    base = hud.read_clip(live, hud.M.config(live / hud.SETS)['stand_hud'][0])
    local = {n: hud.sample(base, n, 0) or (np.eye(3), np.zeros(3)) for n in player.order}
    return local, player.parents, player.order


def track(donors, fast, empty, item, stance, exchange):
    frames = np.arange((FAST if fast else SLOW)[int(empty)] + 1, dtype=float)
    knots, source = timeline(fast)
    clock = np.interp(frames, knots, source)
    # Omit the seated hold and trailing rest. At frame 66 the tactical
    # action is at idle, before the first empty-only movement and sound.
    tactical = np.interp(clock, [0, 49, 51, 64, 66], [0, 49, 54, 67, 72])
    stem = 'item_' if item else 'hands_'
    data, names, basic = donors[stem+'0']
    extended, other_names, full = donors[stem+'1']
    assert basic.keys() == full.keys() and C.parse_names(names) == C.parse_names(other_names)
    poses = {name: curves(channels, tactical) for name, channels in basic.items()}
    blend = smooth((clock - 48) / 5)
    if item:
        poses['zatvor'] = curves(full['zatvor'], clock)
    elif empty:
        for name, pose in poses.items():
            longer = curves(full[name], clock)
            pose += (longer - pose) * blend[:, None]
        # The two item resources belong to the two speeds. Keep their
        # shared offset on the tactical path. Put the empty ending's own
        # offset on the additive Weapon bone of the longer hand take.
        common = curves(donors['item_0'][2]['offset'], tactical)
        extra = curves(donors['item_1'][2]['offset'], clock)
        for i, (a, b) in enumerate(zip(common, extra, strict=True)):
            delta = C.rotation(a[3:6]).T @ C.rotation(b[3:6])
            poses['Weapon'][i, :3] += blend[i] * (b[:3] - a[:3] @ delta)
            poses['Weapon'][i, 3:6] += blend[i] * np.array(C.euler(delta))
    if fast:
        wrist(poses, frames)
    elif item:
        slide(poses['magazin'], 1 - smooth((clock-26)/4))
    if item:
        if fast:
            follow_pair(poses)
        else:
            offset = smooth((clock-3)/7) * (1 - smooth((clock-26)/4))
            poses['left_hand_cont'][:, :3] += offset[:, None] * [TRAVEL, 0, STAGGER]
        exchange[fast] = poses
    else:
        contact(poses, exchange[fast], stance)
    # Keep the header and padding of the matching event list.
    if empty:
        data = extended
    events = C.content.clip_parse(data)[3]
    if item:
        cues = {e['name']: e for e in events}
        for e in C.content.clip_parse(donors['item_0'][0])[3]:
            cues[e['name']]['knots'][:len(e['knots'])] = e['knots']
        assert cues['reload_commit']['knots'] == cues['sound_events']['knots'][1:2]
    for event in events:
        event['knots'] = np.interp(event['knots'], source, knots).tolist()
        if not item:
            event['knots'][-1] = frames[-1] - .5
    return names, cook(data, poses, frames, events)


def make(folder):
    stance = stance_at_rest(folder)
    exchange = {}
    donors = {name: read(folder, name) for name in ('item_0', 'item_1', 'hands_0', 'hands_1')}
    out = {}
    for stem, count in [('item_', 2), ('hands_', 4)]:
        item = stem == 'item_'
        for index in range(count):
            fast = index == 0 if item else index < 2
            empty = item or index % 2 == 1
            dest = ROOT + stem + str(index)
            names, blob = track(donors, fast, empty, item, stance, exchange)
            out[dest + '.bones_names'] = names
            out[dest + '.b-spline'] = blob
    return out


# The A-545 (scripts/weapon-modules/pair.py's form) on its own state-314 clips,
# the tactical (78 frames) and the empty (108). Its right hand changes the
# magazine while the left holds the handguard: the hand brings the fresh one
# (magazin1) from the pouch, knocks the old one (magazin) out with it and rocks
# the fresh one in. Both bones carry a pair; patch 206 shows magazin1's only
# while the slow take plays.
A545_ROOT = 'animations/single/weapons/a545_pair/'
# The quick and the slow takes, tactical and empty: the AK-74's shares of the
# A-545's own 2.6 and 3.6 s (2.0/2.4 and 2.8/2.4, 3.2/3.4 and 4.0/3.4).
A545_FRAMES = {'swap': (65, 102), 'replace': (91, 127)}
A545_SHIFT = (.044, 0., 0.)   # pair.py's SHIFT, in the magazine bone's own frame
# The tactical clip's frame at each frame of a take ((frame, clip frame)
# knots). The quick take plays the hand's way back from the seated magazine
# backwards to reach it and the rocking in backwards to take the pair out,
# holds while the pair slides across (A545_SLIDE), then rocks the other
# magazine in and goes back. The slow take is the clip's own, slower to the
# seat: the trip to the pouch for the pair twice as long, the rest a quarter.
A545_TAKES = {'swap': [(0, 78), (13, 48), (22, 33), (31, 33), (43, 48), (65, 78)],
              'replace': [(0, 0), (6, 6), (26, 15), (68, 48), (91, 78)]}
# The empty clip's frame from the seat on: its way to the bolt slower, so that
# the bolt and its sounds come after the tactical take has ended.
A545_EMPTY = {'swap': [(43, 54), (68, 72), (102, 108)], 'replace': [(68, 54), (93, 72), (127, 108)]}
A545_SEAT = {'swap': 43, 'replace': 68}
A545_SLIDE = (22, 31)
# The clips' events (their frames in the tactical clip, the empty's, A545_SEAT's
# own): the knock (the quick take's at the pair's pull), the magazine in and the
# load, the bolt's two.
A545_KNOCK, A545_IN = 22.42, 44.85
A545_BOLT = (71.28, 82.08)
A545_SHOOT = (46.8, 67.27)


def warp(frames, knots):
    clock, source = zip(*knots)
    return np.interp(frames, clock, source)


def a545_events(take):
    """{channel: knots} of a take's item clip, by the take's frames."""
    tactical = A545_TAKES[take]
    forward = lambda t: next(c0 + (t - s0) * (c1 - c0) / (s1 - s0)
                             for (c0, s0), (c1, s1) in reversed(list(zip(tactical, tactical[1:])))
                             if s0 < s1 and s0 <= t <= s1)
    knock = forward(A545_KNOCK) if take == 'replace' else 14.
    seat = forward(A545_IN)
    clock, source = zip(*A545_EMPTY[take])
    bolt = [float(np.interp(t, source, clock)) for t in A545_BOLT]
    return {'sound_events': [knock, seat, *bolt], 'reload_commit': [seat],
            'shoot': [forward(A545_SHOOT[0]), forward(A545_SHOOT[1])]}


def a545_item(donors, take, frames):
    """The take's item poses: the tactical clip by A545_TAKES, the bolt the
    empty clip's, each pair where it goes."""
    src, src_e = warp(frames, A545_TAKES[take]), warp(frames, A545_EMPTY[take])
    tactical, empty = donors['item_0'][2], donors['item_1'][2]
    poses = {name: curves(channels, src) for name, channels in tactical.items()}
    poses['zatvor'] = curves(empty['zatvor'], src_e)
    fresh = poses['magazin1'].copy()
    if take == 'swap':
        # The pair in the gun is taken out the way the fresh one went in.
        phase = smooth((frames - A545_SLIDE[0]) / (A545_SLIDE[1] - A545_SLIDE[0]))
        held = fresh.copy()
        slide(held, phase, A545_SHIFT)
        poses['magazin'], poses['magazin1'] = held, held.copy()
        # The right hand holds the pair through the slide, then lets go.
        moved = held[:, :3] - fresh[:, :3]
        weight = smooth((frames - 7) / 6) * smooth((A545_SEAT[take] + 6 - frames) / 6)
        poses['right_hand_cont'][:, :3] += weight[:, None] * moved
    else:
        # The old pair, turned to its second, until it has flown out of view;
        # then on the fresh one, so that patch 206's rounds ride the pair seated.
        old = poses['magazin']
        slide(old, np.ones(len(frames)), A545_SHIFT)
        gone = src >= 42
        old[gone] = fresh[gone]
    return poses


def a545_contact(hands, item, new_item, stance, frames):
    """The right hand moved with its controller (right_hand_cont), which the
    quick take's slide carries: the clavicle by the controller's move."""
    base, parents, order = stance
    for i in range(len(frames)):
        local = {}
        for name in order:
            basis, point = base[name]
            if name in hands:
                h = hands[name][i]
                basis, point = basis @ C.rotation(h[3:6]), point + h[:3]
            local[name] = basis, point
        world = C.world_pose(local, parents, order)
        moved = []
        for poses in (item, new_item):
            wr, wp = world['Weapon']
            wr = C.rotation([0, math.pi, 0]) @ wr
            for name in ('wpn_ak74', 'offset', 'right_hand_cont'):
                p = poses[name][i]
                wp = p[:3] @ wr + wp
                wr = C.rotation(p[3:6]) @ wr
            moved.append(wp)
        hands['RightClavicle'][i, :3] += (moved[1] - moved[0]) @ world['Chest'][0].T


def a545_hands(donors, take, empty, item, stance):
    """A take's hands: the tactical clip by A545_TAKES; an empty take the empty
    clip from the seat on, and the gun as the empty clip turns it there (on the
    additive Weapon bone: the item clip is the tactical's)."""
    frames = np.arange(A545_FRAMES[take][int(empty)] + 1, dtype=float)
    src, src_e = warp(frames, A545_TAKES[take]), warp(frames, A545_EMPTY[take])
    data, names, tactical = donors['hands_0']
    extended, other_names, full = donors['hands_1']
    assert tactical.keys() == full.keys() and C.parse_names(names) == C.parse_names(other_names)
    poses = {name: curves(channels, src) for name, channels in tactical.items()}
    if empty:
        blend = smooth((frames - A545_SEAT[take]) / 5)
        for name, pose in poses.items():
            pose += (curves(full[name], src_e) - pose) * blend[:, None]
        common = curves(donors['item_0'][2]['offset'], src)
        extra = curves(donors['item_1'][2]['offset'], src_e)
        for i, (a, b) in enumerate(zip(common, extra, strict=True)):
            delta = C.rotation(a[3:6]).T @ C.rotation(b[3:6])
            poses['Weapon'][i, :3] += blend[i] * (b[:3] - a[:3] @ delta)
            poses['Weapon'][i, 3:6] += blend[i] * np.array(C.euler(delta))
        data = extended
    if take == 'swap':
        n = len(frames)
        source = {name: curves(donors['item_0'][2][name], src[:n]) for name in ('wpn_ak74', 'offset', 'right_hand_cont')}
        a545_contact(poses, source, {k: v[:n] for k, v in item.items()}, stance, frames)
    events = C.content.clip_parse(data)[3]
    end = (A545_FRAMES[take][int(empty)])
    source_end = 108. if empty else 78.
    for event in events:
        # The arms' IK and finger correction: off from the start, on again as
        # far before the end as in the clip.
        first, last = event['knots']
        event['knots'] = [first, end - (source_end - last)]
    return names, cook(data, poses, frames, events)


def make_a545(folder):
    """{game path: bytes} of the A-545's four hand takes and two item clips (the
    quick take's bank, item_0 and hands_0/1; the slow take's, item_1 and
    hands_2/3) from its own clips in `folder` (srp_reload/wpn_a545)."""
    stance = stance_at_rest(folder)
    donors = {name: read(folder, name) for name in ('item_0', 'item_1', 'hands_0', 'hands_1')}
    assert list(donors['item_0'][2]) == list(donors['item_1'][2])
    out = {}
    items = {}
    for index, take in enumerate(('swap', 'replace')):
        frames = np.arange(A545_FRAMES[take][1] + 1, dtype=float)
        poses = a545_item(donors, take, frames)
        items[take] = poses
        data, names, _ = donors['item_1']
        events = C.content.clip_parse(data)[3]
        knots = a545_events(take)
        for event in events:
            event['knots'] = knots[event['name']]
        dest = A545_ROOT + f'item_{index}'
        out[dest + '.bones_names'] = names
        out[dest + '.b-spline'] = cook(data, poses, frames, events)
    for index, (take, empty) in enumerate([('swap', False), ('swap', True), ('replace', False), ('replace', True)]):
        names, blob = a545_hands(donors, take, empty, items[take], stance)
        dest = A545_ROOT + f'hands_{index}'
        out[dest + '.bones_names'] = names
        out[dest + '.b-spline'] = blob
    return out
