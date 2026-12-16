"""Retarget the STK2 camp squat to the 0.26g lobby character."""
import argparse
import ast
import copy
import hashlib
import json
import math
import re
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'battery-hit'))
import clips
import content_edit as ce

CAMP = Path('animations/single/human/camp')
MODEL = Path('models/character/human/neutral/neutral_01/neutral_01.skinned_model')
BIND = Path('models/character/human/scavengers/scavengers_03_hand.skinned_model/render/bind_pose')
RIG = Path('animations/skeletons/scavengers_01.skeleton')
STAND = Path('animations/single/weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby')
TURN = np.diag([-1., 1., -1.])
SIDES = ('Left', 'Right')
HANDS = ('left_hand_ik', 'right_hand_ik', 'left_hand_corrector', 'right_hand_corrector')


def motion(phase):
    return CAMP / f'sit_ground_foot_{phase}'


def read_source(path):
    # The export is a Lua table of cubic control points. Only the numeric
    # table is needed. It has the same cubic basis and time units as 0.26g.
    text = path.read_text()
    if 'is_additive = false' not in text:
        raise ValueError(f'{path} is not a full body motion')
    header, data = text.split('data = ')
    names = re.findall(r'"(\w+)"', header)
    table = re.sub('--.*', '', data.split('is_additive')[0]).strip().removesuffix(',')
    bones = ast.literal_eval(table.replace('{', '[').replace('}', ']'))
    if len(bones) != len(names) or any(len(b) != 9 for b in bones):
        raise ValueError(f'{path} has invalid channels')
    return names, [[clips.Channel(*zip(*c)) for c in bone] for bone in bones]


def parents(path):
    out, stack = {}, []
    for line in path.read_text().splitlines():
        if '=' in line:
            name = line.split()[0]
            out[name] = stack[-1] if stack else None
            stack.append(name)
        elif '}' in line:
            stack.pop()
    return out


def bind(data):
    # STK2 embeds the same bind_pose record in its packed skinned model.
    pos = data.index(b'Root\0')
    out = {}
    for _ in range(struct.unpack_from('<H', data, pos - 2)[0]):
        end = data.index(0, pos)
        pose = struct.unpack_from('<9f', data, end + 1)
        out[data[pos:end].decode()] = clips.rotation(pose[3:6]), np.array(pose[:3])
        pos = end + 37
    return out


def sample(channel, frames):
    # Compute each span once, including for the check's subframe samples.
    starts, coeff = zip(*channel.spans())
    idx = np.searchsorted(starts, frames, side='right') - 1
    t = frames - np.array(starts)[idx]
    a, b, c, d = np.array(coeff)[idx].T
    return ((d * t + c) * t + b) * t + a


def samples(names, channels, step=1):
    frames = np.arange(0, clips.clip_end(channels) + step / 2, step)
    values = np.array([[sample(c, frames) for c in bone] for bone in channels])
    for row in values.transpose(2, 0, 1):
        yield {name: (clips.rotation(v[3:6]), v[:3]) for name, v in zip(names, row)}


def unit(axis):
    return axis / np.linalg.norm(axis)


def hand_axes(poses, side, fingers):
    # Basis of the palm in model space from the wrist and two knuckles.
    index, pinky = (poses[side + finger][1] for finger in fingers)
    x = unit((index + pinky) / 2 - poses[side + 'Hand'][1])
    z = unit(np.cross(x, pinky - index))
    return np.array([x, np.cross(z, x), z])


def mappings(target, source):
    """For each matching joint, the source name and change of local basis."""
    same = {'Hip': 'Hips', 'Spin': 'Spine', 'Spin_1': 'Spine1', 'Chest': 'Spine_2',
            'Neck': 'Neck', 'Head': 'Head'}
    for side in SIDES:
        same[side + 'Clavicle'] = side + 'Collar'
        for part in ('Foot', 'Toe'):
            same[side + part] = side + part
    for name, donor in same.items():
        yield name, (donor, target[name][0] @ TURN @ source[donor][0].T)
    for side in SIDES:
        # The two A poses differ in elbow flexion. Match the hinge axes
        # directly. STK2 bends the left elbow about Y, both 0.26g elbows about Z.
        elbow = ([[1, 0, 0], [0, 0, -1], [0, 1, 0]] if side == 'Left' else
                 [[-1, 0, 0], [0, -1, 0], [0, 0, 1]])
        for part in ('Arm', 'ForeArm'):
            yield side + part, (side + part, np.array(elbow))
        palm = (hand_axes(target, side, ('Index1', 'Pinky1')).T
                @ hand_axes(source, side, ('HandIndex_1', 'HandPink_1')))
        yield side + 'Hand', (side + 'Hand', target[side + 'Hand'][0] @ palm @ source[side + 'Hand'][0].T)
        for finger in ('Index', 'Middle', 'Ring', 'Pinky', 'Thumb'):
            for joint in range(1, 4):
                name = f'{side}{finger}{joint}'
                donor = f'{side}Hand{finger.removesuffix("y")}_{joint}'
                yield name, (donor, target[name][0] @ palm @ source[donor][0].T)


def ease(t):
    x = min(max(t, 0.), 1.)
    return x * x * (3 - 2 * x)


def mix_rotation(a, b, t):
    if t == 0:
        return a
    if t == 1:
        return b
    # Rodrigues' formula along the short arc between two local bases.
    r = b @ a.T
    skew = (r - r.T) / 2
    sine = np.linalg.norm(skew) / math.sqrt(2)
    if sine < 1e-8:
        return a
    axis = skew / sine
    angle = t * math.atan2(sine, (r.trace() - 1) / 2)
    return (np.eye(3) + math.sin(angle) * axis + (1 - math.cos(angle)) * axis @ axis) @ a


def solve_leg(offsets, side, hip, ankle, knee):
    """Aim the three rigid segments at the foot, folding the two knee
    joints equally. In the middle segment's frame the end lies at
    (b + (a+c)cos(theta), (c-a)sin(theta))."""
    a, b, c = (np.linalg.norm(offsets[side + key][1]) for key in ('Knee', 'Leg', 'Foot'))
    distance = np.linalg.norm(ankle - hip)
    ac = 4 * a * c
    h = b * (a + c)
    cos = (math.sqrt(h*h - ac * (b*b + (a - c)**2 - distance**2)) - h) / ac
    theta = math.acos(np.clip(cos, -1, 1))
    phi = theta + math.atan2((c - a) * math.sin(theta), b + (a + c) * cos)
    axis = unit(ankle - hip)
    z = unit(np.cross(knee, axis))
    x = math.cos(phi) * axis + math.sin(phi) * np.cross(axis, z)
    if side == 'Right':
        x = -x
    thigh = np.array([x, np.cross(z, x), z])
    bend = clips.rotation((0, 0, -theta))
    return thigh, bend @ thigh, bend @ bend @ thigh


class Rig:
    def __init__(self, base, donor):
        self.base = base
        self.parents = clips.skeleton_parents((base / RIG).read_bytes())
        self.donor_parents = parents(donor / 'animations/skeletons/neutral_01.skeleton')
        self.name_data = (base / STAND.with_suffix('.bones_names')).read_bytes()
        self.names = clips.parse_names(self.name_data)
        self.upper = self.names[self.names.index("Spin"):self.names.index("LeftUpLeg")]
        standing, _ = clips.parse_clip((base / STAND.with_suffix('.b-spline')).read_bytes())
        # Stock eye and jaw transforms sit at the negative Y Euler pole.
        # Preserve their exact representation across all three motions.
        self.face = {name: [c.evaluate(0) for c in channels[3:6]]
                     for name, channels in zip(self.names, standing) if name in ('Jaw', 'LeftEye', 'RightEye')}
        self.rest = clips.local_pose(standing, self.names, 0)
        self.stand = clips.world_pose(self.rest, self.parents, self.names)
        self.floor = {side: self.stand[side + 'Toe'][1][1] for side in SIDES}
        self.map = dict(mappings(bind((base / BIND).read_bytes()), bind((donor / MODEL).read_bytes())))

    def stance(self, donor, style):
        if style == 'empty':
            path = donor / 'empty' / STAND.parent / 'idle_lobby'
            tracks = stock_clip(self, path, 265, 0)
        elif style == 'heavy':
            path = self.base / str(STAND).replace('/ak/', '/pkp_pecheneg/')
            tracks = stock_clip(self, Path(str(path) + '_pkp_pecheneg01'), 380, 0)
        else:
            return self
        result = copy.copy(self)
        result.rest = clips.local_pose(tracks, self.names, 0)
        # Use the same joint lengths and helper bones at the common loop.
        for key, (r, pos) in result.rest.items():
            if key in ('Item', 'Pistol', 'LeftShoulder', 'RightShoulder'):
                result.rest[key] = self.rest[key]
            elif key not in ('Hip', 'Weapon'):
                result.rest[key] = r, self.rest[key][1]
        result.stand = clips.world_pose(result.rest, self.parents, self.names)
        return result

    def angles(self, name, poses):
        if name in self.face:
            return np.tile(self.face[name], (len(poses), 1))
        rotations = np.array([pose[name][0] for pose in poses])
        angles = np.unwrap([clips.euler(r) for r in rotations], axis=0)
        # Match the standing clip's winding even when leaving the squat.
        start = np.array(clips.euler(self.rest[name][0]))
        return angles + math.tau * np.rint((start - angles[0]) / math.tau)

    def transfer(self, src, phase, frame):
        world = clips.world_pose(src, self.donor_parents, src)
        basis = {bone: rotation @ world[key][0] @ TURN for bone, (key, rotation) in self.map.items()}
        # Keep the lobby stance at the two standing endpoints. The donor
        # starts in a long stride, then shifts weight one foot at a time.
        blend = ease((frame if phase == 'in' else 60 - frame) / 16) if phase != 'idle' else 1.
        height = ease((world['Hips'][1][1] - .42) / .5)
        hip = world['Hips'][1] @ TURN + [0, .057 * height, -.310 + .104 * height]
        hip = self.stand['Hip'][1] * (1 - blend) + hip * blend
        if phase == 'in':
            # The source shifts backwards over a long stride, then springs
            # upright before bending its knees. Keep that weight transfer
            # over the closer lobby foot anchors and lower the hips once.
            centre = self.stand['Hip'][1]
            hip[2] = centre[2] + (hip[2] - centre[2]) * (.45 + .55 * ease((frame - 22) / 18))
            t = min(1., frame / 40)
            height = centre[1] - .068 * t**2
            hip[1] = height + (hip[1] - height) * ease((frame - 32) / 11)
        basis['Hip'] = mix_rotation(self.stand['Hip'][0], basis['Hip'], blend)
        ankles = {}
        for side in SIDES:
            foot, toe = side + 'Foot', side + 'Toe'
            # Plant each toe through the squat, retaining the lifted heel
            # and the step in the original entrance and exit.
            start = self.stand[toe][1]
            landing = np.array([-.150 if side == 'Left' else .167, self.floor[side], -.104])
            if phase == 'in':
                progress = ease((frame - (13 if side == 'Left' else 35)) / 13)
            elif phase == 'out':
                progress = ease(1 - (frame - (1 if side == 'Left' else 31)) / 12)
            else:
                progress = 1.
            for key in (foot, toe):
                basis[key] = mix_rotation(self.stand[key][0], basis[key], progress)
            target = start + progress * (landing - start)
            target[1] += .027 * math.sin(math.pi * progress)
            ankle = target - self.rest[toe][1] @ basis[foot]
            offset = self.rest[side + 'UpLeg'][1] @ basis['Hip']
            ankles[side] = ankle, offset
            reach = sum(np.linalg.norm(self.rest[side + n][1]) for n in ('Knee', 'Leg', 'Foot')) - .003
            x, _, z = ankle - hip - offset
            hip[1] = min(hip[1], ankle[1] - offset[1] + math.sqrt(reach**2 - x*x - z*z))
        for side, (ankle, offset) in ankles.items():
            up, knee, lower = side + 'UpLeg', side + 'Knee', side + 'Leg'
            pole = (world[lower][1] - world[up][1]) @ TURN
            # The near-straight leg's small sideways offsets make a poor
            # pole. Blend from the stock knee plane at the standing end.
            ref = self.stand[knee][1] - self.stand[up][1]
            direction = ref * (1 - blend) + pole * blend
            basis[up], basis[knee], basis[lower] = solve_leg(self.rest, side, hip + offset, ankle, direction)
        out = self.rest.copy()
        for bone, r in basis.items():
            parent = self.parents[bone]
            pr = basis[parent] if parent in basis else self.stand[parent][0]
            pos = hip @ pr.T if bone == 'Hip' else self.rest[bone][1]
            out[bone] = r @ pr.T, pos
        for side in SIDES:
            sign = 1 if side == 'Left' else -1
            for part, source in [('UpLeg', 'UpLegRoll'), ('Arm', 'SholderRoll'), ('ForeArm', 'HandRoll')]:
                key = side + part + '_Roll'
                twist = clips.euler(src[side + source][0])[0]
                out[key] = clips.rotation((sign * twist, 0, 0)), self.rest[key][1]
        # Only the leg roll belongs to the lower-body transition. The
        # standing arms would otherwise reappear partway through the rise.
        for side in SIDES:
            n = side + 'UpLeg_Roll'
            out[n] = mix_rotation(self.rest[n][0], out[n][0], blend), out[n][1]
        # Shorter forearms bring the two gloves into one another when
        # crossing. Swing the left arm forward at the shoulder for clearance.
        pose = clips.world_pose(out, self.parents, self.names)
        separation = pose['LeftHand'][1] - pose['RightHand'][1]
        crossing = ease((.26 - abs(separation[0])) / .18) * ease((.16 - abs(separation[1])) / .14)
        clearance = crossing * max(0, .13 - separation[2])
        shoulder = pose['LeftClavicle'][0]
        swing = clips.rotation((clearance / .27, 0, 0))
        out['LeftArm'] = pose['LeftArm'][0] @ swing @ shoulder.T, self.rest['LeftArm'][1]
        return out


TAIL = 24
SIDE = Path('animations/single/weapons/tt33/player/stand/3rd_view/on_site')


def stock_clip(rig, path, length, kind):
    tracks, mode = clips.parse_clip(path.with_suffix('.b-spline').read_bytes())
    if (clips.parse_names(path.with_suffix('.bones_names').read_bytes()) != rig.names
            or clips.clip_end(tracks) != length or mode != kind):
        raise ValueError(f'unexpected stock switch clip {path}')
    return tracks


def upper(rig, pose):
    # The unarmed stance has the same feet but a different hip position.
    # Use one lower body and one set of bone lengths throughout the sequence.
    out = rig.rest.copy()
    for name in rig.upper:
        out[name] = pose[name][0], rig.rest[name][1]
    out['Weapon'] = pose['Weapon']
    return out


def mix_pose(start, end, t):
    return {n: (mix_rotation(r, end[n][0], t), p) for n, (r, p) in start.items()}


def wrist_offset(world, hand):
    r, p = world['Weapon']
    return (p - world[hand][1]) @ r.T


def switch(rig, donor, phase, style):
    if style == 'empty':
        return [rig.rest.copy()]

    base = stock_clip(rig, donor / 'stand' / STAND.parent / 'on_site_idle', 36, 0)
    base = clips.local_pose(base, rig.names, 0)
    hide = phase == 'in'
    stem = 'hands_only/hide' if hide else 'hands_only/show'
    if style == 'side':
        folder = donor / 'side' / SIDE
        motion = stock_clip(rig, folder / stem, 36 if hide else 44, 1)
        idle = stock_clip(rig, folder / STAND.name, 275, 0)
        held = upper(rig, clips.local_pose(idle, rig.names, 0))
    else:
        folder = donor / 'stand' / STAND.parent
        motion = stock_clip(rig, folder / stem, 40 if hide else 41, 1)
        held = rig.rest
    poses = []
    for delta in samples(rig.names, motion):
        stock = {n: (r @ delta[n][0], p + delta[n][1]) for n, (r, p) in base.items()}
        # Rebase the stock additive switch on the taller lobby stance.
        world = clips.world_pose(stock, rig.parents, rig.names)
        pose = upper(rig, stock)
        pose['Spin'] = world['Spin'][0] @ rig.stand['Hip'][0].T, rig.rest['Spin'][1]
        offset = rig.stand['Spin'][1] - world['Spin'][1]
        pose['Weapon'] = stock['Weapon'][0], stock['Weapon'][1] + offset @ rig.stand['Root'][0].T
        poses.append(pose)
    if style == 'side':
        return side_switch(rig, held, poses, hide)

    # Enter the vertical part of the sling arc directly from the relaxed
    # low carry. The first part of the stock clip assumes an aimed stance.
    # Keep the contact point in the left palm until the release.
    if not hide:
        poses.reverse()
    join = 15 if hide else 17
    start = wrist_offset(clips.world_pose(held, rig.parents, rig.names), 'LeftHand')
    end = wrist_offset(clips.world_pose(poses[join], rig.parents, rig.names), 'LeftHand')
    for frame in range(join):
        t = ease(frame / join)
        pose = mix_pose(held, poses[join], t)
        pose['Hip'] = pose['Hip'][0], (1 - t) * held['Hip'][1] + t * poses[join]['Hip'][1]
        # Keep the swing to the side of the body as it comes upright.
        arc = math.sin(math.pi * t)
        # Roll the shoulder slightly outward around the Euler pole and
        # counter-rotate the arm so that the wrist follows the same arc.
        r, p = pose['LeftClavicle']
        lift = clips.rotation((.25 * arc, 0, 0))
        pose['LeftClavicle'] = r @ lift, p
        a, b = pose['LeftArm']
        pose['LeftArm'] = a @ r @ lift.T @ r.T, b
        turn = clips.rotation((0, .44 * arc, 0))
        r, p = pose['Weapon']
        pose['Weapon'] = r @ turn, p
        world = clips.world_pose(pose, rig.parents, rig.names)
        p = world['LeftHand'][1] + ((1 - t) * start + t * end) @ world['Weapon'][0]
        pose['Weapon'] = pose['Weapon'][0], p @ rig.stand['Root'][0].T
        poses[frame] = pose
    return poses if hide else poses[::-1]


def side_switch(rig, held, poses, hide):
    # The lobby already holds this item at the character's side. Keep the
    # stock hip-level part of the switch and leave the other arm relaxed.
    # The match uses the item's own clip for its transform. In the lobby
    # carry the item from the wrist until it reaches the hip instead.
    if hide:
        poses = poses[12:]
    else:
        poses = poses[:25][::-1]
    start = clips.world_pose(held, rig.parents, rig.names)
    relative = start['Weapon'][0] @ start['RightHand'][0].T
    offset = wrist_offset(start, 'RightHand')
    for frame, stock in enumerate(poses):
        t = ease(frame / 10)
        pose = mix_pose(held, stock, t)
        for n in rig.upper:
            if n.startswith('Left'):
                pose[n] = held[n]
        r, p = clips.world_pose(pose, rig.parents, rig.names)['RightHand']
        r = relative @ r
        pose['Weapon'] = r @ rig.stand['Root'][0].T, (p + offset @ r) @ rig.stand['Root'][0].T
        poses[frame] = pose
    return poses if hide else poses[::-1]


def cues(phase, style):
    # Finish with the next lobby idle's own targets. In particular a
    # sidearm never has a left-hand target, even during the handoff.
    if phase == 'in' and style in ('long', 'heavy'):
        return [(20, 0), (1, 0), (20, 0), (1, 0)]
    if phase == 'out':
        if style == 'long':
            return [(77, 10), (92, 10), (77, 8), (92, 8)]
        if style == 'heavy':
            return [(77, 2), (92, 2), (1, 0), (1, 0)]
        if style == 'side':
            return [(1, 0), (75, 10), (1, 0), (75, 8)]
    return [(1, 0)] * 4


def anchor(rig, side, home):
    # Build a rigid attachment relative to a real joint on the standing
    # model. The same transform then follows the chest or outer thigh
    # through the steps, the crouch and the breathing cycle.
    bone = 'RightUpLeg' if side else 'Chest'
    r, p = rig.stand[bone]
    if side:
        held = clips.world_pose(home, rig.parents, rig.names)
        rotation = held['Weapon'][0]
        offset = np.array([.155, -.15, -.015])
    else:
        # Tilt the stock sling slightly outward to clear the backpack.
        rotation = home['Weapon'][0] @ rig.stand['Root'][0].T @ clips.rotation((.38, 0, .18))
        offset = np.array([.155, -.135, -.35])
    return bone, rotation @ r.T, offset @ r.T


def attach(rig, pose, mount, t):
    if t == 0:
        return
    bone, rotation, offset = mount
    world = clips.world_pose(pose, rig.parents, rig.names)
    r, p = world[bone]
    root = world['Root'][0].T
    prev, pos = pose['Weapon']
    pose['Weapon'] = (mix_rotation(prev, rotation @ r @ root, t),
                      (1 - t) * pos + t * (offset @ r + p) @ root)


def release(rig, change, free, down):
    # After release the stock supporting arm continues across the
    # torso, then whips back as the stock hand targets go away.
    # Start letting the elbow fall when the hand comes off the prop.
    path = change if down else change[::-1]
    join = 19 if down else 20
    elbow = path[-10].copy()
    for i, pose in enumerate(path[join:], join):
        t = ease((i - join) / (len(path) - 1 - join))
        for name in rig.upper:
            if name.startswith('Left'):
                r, p = path[join][name]
                a = mix_rotation(r, elbow[name][0], t)
                b = mix_rotation(elbow[name][0], free[name][0], t)
                pose[name] = mix_rotation(a, b, t), p


def camp(rig, poses, free, phase):
    # The donor reaches across the body even in the middle of the rise.
    # Take only the open-arm balance key and the final folded arms. Time
    # their overlap to the weight shift in each direction.
    down = phase == 'in'
    balance = poses[36 if down else 40].copy()
    seated = poses[-1 if down else 0].copy()
    for i, pose in enumerate(poses):
        distance = i if down else 60 - i
        reach = ease(distance / (40 if down else 26))
        fold = ease((distance - (30 if down else 17)) / (30 if down else 43))
        for name in rig.upper:
            base = mix_rotation(free[name][0], balance[name][0], reach)
            pose[name] = mix_rotation(base, seated[name][0], fold), pose[name][1]
        # Start at the exact standing knee angles before the leg solve.
        lower = ease(distance / 6)
        for name in rig.names:
            if name == 'Hip' or name.endswith(('Leg', 'Knee', 'Foot', 'Toe', 'UpLeg_Roll')):
                r, p = pose[name]
                pose[name] = mix_rotation(free[name][0], r, lower), free[name][1] * (1 - lower) + p * lower


def smooth_switch(rig, poses, style, down):
    if len(poses) == 1:
        return
    # One time kernel for the character and the carried prop. Work on
    # rotation bases so an Euler wrap can't send a wrist the long way.
    hand = 'RightHand' if style == 'side' else 'LeftHand'
    offsets = [wrist_offset(clips.world_pose(p, rig.parents, rig.names), hand) for p in poses]
    frames = np.arange(len(poses))
    delta = frames[:, None] - frames

    def bell(x):
        return np.exp(-.5 * (x / 2.25)**2)

    # Reflect the motion at the boundaries for zero endpoint velocity.
    weights = bell(delta) + bell(frames[:, None] + frames) + bell(frames[:, None] + frames - 2 * frames[-1])
    weights[:, [0, -1]] *= .5
    weights /= weights.sum(axis=1, keepdims=True)
    for i in (0, -1):
        correction = np.eye(len(frames))[i] - weights[i]
        t = np.minimum(1, abs(delta[i]) / 12)
        weights += (1 - t*t*(3 - 2*t))[:, None] * correction
    for name in [*rig.upper, 'Weapon']:
        basis = np.array([pose[name][0] for pose in poses])
        rotations = (weights @ basis.reshape(len(poses), 9)).reshape(basis.shape)
        # Re-orthogonalize the weighted rotations.
        u, _, vh = np.linalg.svd(rotations)
        # Small differences between LAPACK builds would survive in
        # near-zero spline controls and change the pack's byte digest.
        for pose, r in zip(poses[1:-1], np.round(u @ vh, 9)[1:-1]):
            pose[name] = r, pose[name][1]
    positions = weights @ np.array([pose['Weapon'][1] for pose in poses])
    # The carried prop moves with the hand until the release. Smoothing
    # their world positions independently lets the prop drift out of it.
    for i, (pose, pos, offset) in enumerate(zip(poses, positions, offsets)):
        if i in (0, len(poses) - 1):
            continue
        frame = i if down else frames[-1] - i
        t = ease((frame - (6 if style == 'side' else 14)) / 6)
        world = clips.world_pose(pose, rig.parents, rig.names)
        wrist = (world[hand][1] + offset @ world['Weapon'][0]) @ world['Root'][0].T
        pose['Weapon'] = pose['Weapon'][0], np.round(wrist * (1 - t) + pos * t, 9)


def convert(base, donor):
    rig = base
    source = {}
    for phase, length in [('in', 60), ('idle', 50), ('out', 60)]:
        names, tracks = read_source(donor / motion(phase).with_suffix('.clip'))
        if set(names) != rig.donor_parents.keys() - {'item'} or clips.clip_end(tracks) != length:
            raise ValueError(f'unexpected STK2 skeleton or duration in {phase}')
        source[phase] = list(samples(names, tracks))
    crouch = source['idle'][0]
    mounts = {style: anchor(rig, style == 'side', switch(rig, donor, 'in', style)[-1 if style == 'long' else 0])
              for style in ('long', 'side')}
    for phase, style in [('in', 'long'), ('idle', 'long'), ('out', 'long'),
                         ('in', 'side'), ('out', 'side'), ('in', 'empty'), ('out', 'empty'),
                         ('idle', 'side'), ('in', 'heavy'), ('out', 'heavy')]:
        rig = base.stance(donor, style)
        frames = source[phase]
        poses = []
        if phase != 'idle':
            change = switch(rig, donor, phase, style)
        for i, frame in enumerate(frames):
            # The exports end a few frames apart. Join them in source
            # space, before solving the legs, so the toes remain planted.
            distance = i if phase == 'out' else len(frames) - i - 1
            if distance < 10:
                t = ease(distance / 10)
                frame = {n: (mix_rotation(crouch[n][0], r, t), (1 - t) * crouch[n][1] + t * p)
                         for n, (r, p) in frame.items()}
            poses.append(rig.transfer(frame, phase, i))
        mount = mounts['side' if style == 'side' else 'long']
        if phase != 'idle':
            # Leave the hands at rest while rising, reaching for the
            # stowed prop only once the player is upright.
            free = upper(rig, base.stance(donor, 'empty').rest)
            camp(rig, poses, free, phase)
            # Finish or begin the switch with relaxed hands at the sides.
            down = phase == 'in'
            for i, pose in enumerate(change):
                at = len(change) - 1 - i if down else i
                fade = ease(at / (10 if style == 'side' else 13))
                for n in rig.upper:
                    pose[n] = mix_rotation(free[n][0], pose[n][0], fade), pose[n][1]
                attach(rig, pose, mount, 1 - ease(at / (15 if style == 'side' else 16)))
            if style in ('long', 'heavy'):
                release(rig, change, free, down)
            smooth_switch(rig, change, style, down)
            for pose in poses:
                attach(rig, pose, mount, 1.)
            poses = change + poses[1:] if down else poses[:-1] + change
            # The preview player loops while it blends out. Give the
            # next selection 0.8 seconds of the settled pose to blend over.
            poses.extend([poses[-1]] * TAIL)
        else:
            for pose in poses:
                attach(rig, pose, mount, 1.)
        key = phase if style == 'long' else f'{phase}_{style}'
        yield key, encode(poses, rig, phase, style)


def encode(poses, rig, phase, style):
    tracks = []
    times = np.arange(len(poses))
    for name in rig.names:
        angles = rig.angles(name, poses)
        # A few isolated finger controls in the donor jump by close to
        # a radian. Soften these over 5 frames, preserving both endpoints.
        if name[-1].isdigit() and 'Spin' not in name:
            padded = np.pad(angles, ((2, 2), (0, 0)), mode='reflect', reflect_type='odd')
            angles = sum(w * padded[i:i + len(angles)] for i, w in enumerate((1, 2, 3, 2, 1))) / 9
        positions = np.array([pose[name][1] for pose in poses])
        for v in [*positions.T, *angles.T, *np.ones((3, len(poses)))]:
            if phase != 'idle':
                v[-TAIL - 1:] = v[-1]
            if np.ptp(v) < 1e-6:
                channel = clips.Channel.constant(v[0], times[-1])
            else:
                slopes = np.gradient(v)
                slopes[0] = slopes[-1] = 0
                if phase != 'idle':
                    slopes[-TAIL - 1] = 0
                channel = clips.Channel.bezier(times, v, slopes)
            tracks.append((channel.knots, channel.points))
    events = [dict(name=n, type=2, knots=[frame], domains=[domain])
              for n, (frame, domain) in zip(HANDS, cues(phase, style))]
    head = ce.CLIP_HEAD.pack(len(rig.names), len(events), 0) + bytes(len(rig.names) * ce.CLIP_BONE)
    headers = [struct.pack('<8xHBB4x', 1, 1, e['type']) for e in events]
    return bytes(ce.clip_bytes(head, headers, ce._spline_bytes(tracks), events, []))


def pack(base, donor, out):
    rig = Rig(base, donor)
    operations = []
    outputs = hashlib.sha256()
    for phase, spline in convert(rig, donor):
        for suffix, data in [('.b-spline', spline), ('.bones_names', rig.name_data)]:
            path = motion(phase).with_suffix(suffix)
            file = out / 'files' / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(data)
            operations.append(dict(op='add_file', path=str(path)))
            outputs.update(f'{hashlib.sha256(data).hexdigest()}  {path}\n'.encode())
    manifest = dict(format_version=1, id='lobby-rest-stk2', version='5', target_build='0.26g',
                    description='STK2 camp squat, idle and stand transitions for the 0.26g lobby.',
                    operations=operations, notes=['SHA-256 of sha256sum lines in operation order ' + outputs.hexdigest()])
    data = (json.dumps(manifest, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()
    print(f'{len(operations)} additions, pack.json SHA-256 {digest}')
    return digest


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ['base', 'donor', 'out']:
        parser.add_argument('--' + key, type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists() and any(args.out.iterdir()):
        parser.error('output folder must be empty')
    pack(args.base, args.donor, args.out)
