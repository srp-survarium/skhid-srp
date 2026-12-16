"""Retarget the STK2 camp squat to the 0.26g lobby character."""
import argparse
import ast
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
        self.parents = clips.skeleton_parents((base / RIG).read_bytes())
        self.donor_parents = parents(donor / 'animations/skeletons/neutral_01.skeleton')
        self.name_data = (base / STAND.with_suffix('.bones_names')).read_bytes()
        self.names = clips.parse_names(self.name_data)
        standing, _ = clips.parse_clip((base / STAND.with_suffix('.b-spline')).read_bytes())
        # Stock eye and jaw transforms sit at the negative Y Euler pole.
        # Preserve their exact representation across all three motions.
        self.face = {name: [c.evaluate(0) for c in channels[3:6]]
                     for name, channels in zip(self.names, standing) if name in ('Jaw', 'LeftEye', 'RightEye')}
        self.rest = clips.local_pose(standing, self.names, 0)
        self.stand = clips.world_pose(self.rest, self.parents, self.names)
        self.map = dict(mappings(bind((base / BIND).read_bytes()), bind((donor / MODEL).read_bytes())))

    def transfer(self, src, phase, frame):
        world = clips.world_pose(src, self.donor_parents, src)
        basis = {bone: rotation @ world[key][0] @ TURN for bone, (key, rotation) in self.map.items()}
        # Keep the lobby stance at the two standing endpoints. The donor
        # starts in a long stride, then shifts weight one foot at a time.
        blend = ease((frame if phase == 'in' else 60 - frame) / 16) if phase != 'idle' else 1.
        height = ease((world['Hips'][1][1] - .42) / .5)
        hip = world['Hips'][1] @ TURN + [0, .057 * height, -.310 + .104 * height]
        hip = self.stand['Hip'][1] * (1 - blend) + hip * blend
        basis['Hip'] = mix_rotation(self.stand['Hip'][0], basis['Hip'], blend)
        ankles = {}
        for side in SIDES:
            foot, toe = side + 'Foot', side + 'Toe'
            for key in (foot, toe):
                basis[key] = mix_rotation(self.stand[key][0], basis[key], blend)
            # Plant each toe through the squat, retaining the lifted heel
            # and the step in the original entrance and exit.
            start = self.stand[toe][1]
            landing = np.array([-.150 if side == 'Left' else .167, start[1], -.104])
            if phase == 'in':
                progress = ease((frame - (13 if side == 'Left' else 35)) / 13)
            elif phase == 'out':
                progress = ease(1 - (frame - (1 if side == 'Left' else 31)) / 12)
            else:
                progress = 1.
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
        if blend < 1:
            for n in self.names:
                if n == 'Hip' or n.endswith(('Leg', 'Knee', 'Foot', 'Toe')):
                    continue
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


def convert(rig, donor):
    source = {}
    for phase, length in [('in', 60), ('idle', 50), ('out', 60)]:
        names, tracks = read_source(donor / motion(phase).with_suffix('.clip'))
        if set(names) != rig.donor_parents.keys() - {'item'} or clips.clip_end(tracks) != length:
            raise ValueError(f'unexpected STK2 skeleton or duration in {phase}')
        source[phase] = list(samples(names, tracks))
    crouch = source['idle'][0]
    for phase, frames in source.items():
        poses = []
        for i, frame in enumerate(frames):
            # The exports end a few frames apart. Join them in source
            # space, before solving the legs, so the toes remain planted.
            distance = i if phase == 'out' else len(frames) - i - 1
            if distance < 10:
                t = ease(distance / 10)
                frame = {n: (mix_rotation(crouch[n][0], r, t), (1 - t) * crouch[n][1] + t * p)
                         for n, (r, p) in frame.items()}
            poses.append(rig.transfer(frame, phase, i))
        if phase == 'in':
            poses[0] = rig.rest
        if phase == 'out':
            poses[-1] = rig.rest
        yield phase, encode(poses, rig)


def encode(poses, rig):
    tracks = []
    times = np.arange(len(poses))
    for name in rig.names:
        if name in rig.face:
            angles = np.tile(rig.face[name], (len(poses), 1))
        else:
            angles = np.unwrap([clips.euler(pose[name][0]) for pose in poses], axis=0)
        # A few isolated finger controls in the donor jump by close to
        # a radian. Soften these over 5 frames, preserving both endpoints.
        if name[-1].isdigit() and 'Spin' not in name:
            padded = np.pad(angles, ((2, 2), (0, 0)), mode='reflect', reflect_type='odd')
            angles = sum(w * padded[i:i + len(angles)] for i, w in enumerate((1, 2, 3, 2, 1))) / 9
        positions = np.array([pose[name][1] for pose in poses])
        for v in [*positions.T, *angles.T, *np.ones((3, len(poses)))]:
            if np.ptp(v) < 1e-6:
                channel = clips.Channel.constant(v[0], times[-1])
            else:
                slopes = np.gradient(v)
                slopes[0] = slopes[-1] = 0
                channel = clips.Channel.bezier(times, v, slopes)
            tracks.append((channel.knots, channel.points))
    # Frame 1 is the first non-wrapping knot of the 0.26g event iterator.
    events = [dict(name=n, type=2, knots=[1], domains=[0]) for n in HANDS]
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
    manifest = dict(format_version=1, id='lobby-rest-stk2', version='1', target_build='0.26g',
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
