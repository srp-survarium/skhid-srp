"""Feed signed mouse samples to a turn-in-place controller on the stock 0.26 rig."""
import argparse
import math
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from aim_turn_preview import aim_pose
from preview import Stance, head, panel, smooth, yaw


@dataclass
class Transfer:
    start: int
    degrees: float
    duration: int


class Feet:
    def __init__(self):
        self.heading = 0.
        self.last_aim = 0.
        self.hold_ms = 0
        self.step = None

    def advance(self, ms, aim):
        # The offset is continuous through either half-turn boundary. A fast
        # spin carries the stance along once the torso exhausts its free twist.
        delta = aim - self.last_aim
        self.last_aim = aim
        if self.step and ms >= self.step.start + self.step.duration:
            self.heading += self.step.degrees
            self.step = None
        degrees = self.step.degrees if self.step else 0.
        u = (ms-self.step.start)/self.step.duration if self.step else 0.
        offset = aim - (self.heading + degrees*smooth(u, 0., 1.))
        if delta * offset > 0:
            self.heading += delta * smooth(abs(offset), 94., 116.)
        if self.step is None:
            offset = aim - self.heading
            if abs(delta)*1000 < 90 and abs(offset) >= 50:
                self.hold_ms += 1
            else:
                self.hold_ms = 0
            if self.hold_ms >= 140:
                # The standard Dirty Bomb quarter-turn runs for 600 ms.
                # Distance adaptation and the interruption policy are ours.
                self.step = Transfer(ms, offset, round(600 * max(.65, abs(offset)/90)))
                self.hold_ms = 0
        return self.heading, degrees, u


def response(age):
    fast = min(1., age/50)
    if age < 20:
        slow = age*age/6200
    elif age < 155:
        slow = (age-10)/155
    else:
        slow = 1-max(0,175-age)**2/6200
    return fast, slow


def visible_yaw(inputs, ms):
    fast = slow = 0.
    for at, degrees in inputs:
        if at > ms:
            break
        f, s = response(ms-at)
        fast += f*degrees
        slow += s*degrees
    lead = fast-slow
    if abs(lead) <= 3:
        return fast
    u = min(abs(lead)-3, 6)
    return slow+math.copysign(3+u*(1-u/12), lead)


def trial(stance, inputs, duration):
    feet = Feet()
    home = head(stance.base)
    centre = home.copy()
    for ms in range(duration+1):
        aim = visible_yaw(inputs, ms)
        # Causal low-pass for the lateral head excursion through the fast
        # swivel. Never change the upper body's pointing direction.
        centre += (home @ yaw(aim) - centre) * (1-math.exp(-1/90))
        support = feet.advance(ms, aim)
        pose = aim_pose(stance, aim, support)
        origin, step, u = support
        weight = smooth(abs(origin + step*smooth(u, 0., 1.)), 0, 40)
        if weight:
            original = head(pose)
            pose = aim_pose(stance, aim, support, original+(centre-original)*weight)
        yield ms, aim, pose


def compare(stance, output):
    scenarios = [
        ('94° glance', [(0, 94), (250, -94)]),
        ('180° in six inputs', [(50*i, 30) for i in range(6)]),
        ('360° in twelve inputs', [(50*i, 30) for i in range(12)]),
        ('360° flick', [(0, 360)]),
        ('Left sweep, reverse early', [(50*i, -30 if i < 5 else 30) for i in range(10)]),
        ('Left sweep through 360°', [(50*i, -30) for i in range(12)]),
    ]
    duration = 1800
    frames = [Image.new('RGB',(1002,764),'#1c2630') for _ in range(duration//40+1)]
    for column, (label, inputs) in enumerate(scenarios):
        centres, headings, ankles = [], [], []
        for ms, aim, pose in trial(stance, inputs, duration):
            relative = np.linalg.solve(stance.base['Head'][0], pose['Head'][0])
            headings.append(math.atan2(relative[0,2], relative[0,0]))
            assert np.allclose(pose['Weapon'][0], stance.base['Weapon'][0] @ yaw(aim))
            centres.append(head(pose))
            ankles.append([pose[s+'Foot'][1] for s in ('Left','Right')])
            if ms % 40 == 0:
                x, y = column%3*334, column//3*382
                frame = frames[ms//40]
                frame.paste(panel(stance.meshes, pose), (x,y+30))
                ImageDraw.Draw(frame).text((x+10,y+8), label, fill='white')
                ImageDraw.Draw(frame).text((x+245,y+8), f'{ms} ms', fill='white')
        measured = np.rad2deg(np.unwrap(headings))
        assert np.allclose(measured, [visible_yaw(inputs, t) for t in range(duration+1)], atol=.0001)
        p = np.array(centres)
        speeds = np.linalg.norm(np.diff(ankles, axis=0), axis=2)*1000
        print(f'{label}: head {100*np.linalg.norm(p[22:]-p[:-22], axis=1).max():.2f} cm/22ms, '
              f'peak boot {speeds.max():.2f} m/s', flush=True)
    frames[0].save(output, save_all=True, append_images=frames[1:], loop=0,
                   duration=[40]*(len(frames)-1)+[500])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    compare(Stance(args.assets), args.output)
