"""Offline stock-rifle trial. Delay a change of footing until the look settles.

Usage: python aim_turn_preview.py <assets from the ladder preview> <output dir>
All joint poses, contact trajectories and timing in this trial are ours.
"""
from pathlib import Path
import math
import argparse

import numpy as np
from PIL import Image, ImageDraw

from preview import SIDES, UP, Stance, align, head, merged_heading, panel, plant_leg, rotate, smooth, yaw

# Trial parameters for a stationary rifleman, in degrees and milliseconds.
START_ANGLE = 50
AIM_SPEED_LIMIT = 90  # degrees per second
HOLD = 140
STEP_TIME = 540


class Footing:
    def __init__(self):
        self.heading = 0.
        self.wait = 0
        self.step = None
        self.starts = []

    def advance(self, ms, aim, speed):
        """One millisecond. Finish a planted transfer before choosing another."""
        if self.step is not None:
            start, delta = self.step
            if ms < start + STEP_TIME:
                return self.heading, delta, (ms-start)/STEP_TIME
            self.heading += delta
            self.step = None
        offset = math.remainder(aim-self.heading, 360.)
        if abs(offset) < START_ANGLE or abs(speed) > AIM_SPEED_LIMIT:
            self.wait = 0
        else:
            self.wait += 1
        if self.wait >= HOLD:
            self.wait = 0
            delta = max(-95., min(95., offset))
            self.step = ms, delta
            self.starts.append(ms)
            return self.heading, delta, 0.
        return self.heading, 0., 0.


def aim_pose(stance, aim, support, head_target=None):
    origin, step, u = support
    stance_angle = origin + step*smooth(u, 0., 1.)
    offset = math.remainder(aim-stance_angle, 360.)
    pelvis = stance_angle + .28*offset
    pelvis_rotation = yaw(pelvis)
    pose = {n:(b @ pelvis_rotation, p @ pelvis_rotation) for n,(b,p) in stance.base.items()}
    for joint, fraction in [('Spin', .48), ('Spin_1', .32), ('Chest', .20)]:
        socket = pose[joint][1]
        rotation = yaw((1.-.28)*offset*fraction)
        for n in pose:
            ancestor = 'Chest' if n in ('Weapon', 'Pistol', 'Item') else n
            while ancestor is not None and ancestor != joint:
                ancestor = stance.parents.get(ancestor)
            if ancestor == joint:
                pose[n] = rotate(pose[n], rotation, socket, socket)
    # During a glance the rifle stance sweeps the head around the spine.
    # Reduce that excursion through the lower back, keeping both hands on the
    # weapon and the legs independent of the correction.
    center = head(stance.base) @ yaw(stance_angle)
    correction = .4*(center-head(pose))*[1.,0.,1.]
    if head_target is not None:
        correction = (head_target-head(pose))*[1.,0.,1.]
        # Split the shift between weight transfer and the lower spine. Limit
        # each to the displacement this staggered stance can support.
        distance = np.linalg.norm(correction)
        if distance > 0.:
            hip_shift = correction * min(.32, .055/distance)
            for n,(b,p) in pose.items():
                if n not in ('Root','object_movement'):
                    pose[n]=b,p+hip_shift
            correction = correction - hip_shift
            correction *= min(1.,.095/max(np.linalg.norm(correction),1e-8))
    socket = pose['Spin'][1]
    span = pose['Chest'][1]-socket
    target = span+correction
    target[1] = math.sqrt(span @ span - target[0]**2 - target[2]**2)
    bend = align(span,target)
    for n in ('Spin','Spin_1'):
        pose[n] = rotate(pose[n],bend,socket,socket)
    for n,(b,p) in pose.items():
        parent = 'Chest' if n in ('Weapon','Pistol','Item') else n
        while parent is not None and parent != 'Chest':
            parent = stance.parents.get(parent)
        if parent == 'Chest':
            pose[n] = b,p+(target-span)
    feet = {}
    drop = 0.
    for side in SIDES:
        begin, end = stance.swing_window(side, step)
        swing = smooth(u*240, begin, end)
        turn = yaw(origin + step*swing)
        basis, foot = stance.base[side+'Foot']
        ankle = foot @ turn + UP*(.03*math.sin(math.pi*swing)**2)
        feet[side] = ankle, basis @ turn
        thigh, knee, foot = (pose[side+n][1] for n in ('UpLeg', 'Leg', 'Foot'))
        length = np.linalg.norm(thigh-knee)+np.linalg.norm(knee-foot)
        x,y,z = thigh-ankle
        drop = max(drop, y-math.sqrt((.985*length)**2-x*x-z*z))
    if drop:
        for n,(b,p) in pose.items():
            if n not in ('Root','object_movement'):
                pose[n] = b,p-drop*UP
    for side, (point,basis) in feet.items():
        plant_leg(pose, side, point,basis)
    return pose


def timeline(inputs, end):
    feet = Footing()
    result = []
    last = 0.
    for t in range(end+1):
        aim = sum(merged_heading(t-at, delta) for at,delta in inputs if t>=at)
        support = feet.advance(t,aim,(aim-last)*1000)
        result.append((aim,support))
        last = aim
    return result, feet.starts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    stance = Stance(args.assets)
    for name, inputs, end in [('quick-return', [(0,-94), (250,94)], 520),
                              ('held-turn', [(0,-94)], 990)]:
        path, starts = timeline(inputs, end)
        print(name, 'foot transfers started at', starts)
        assert len(starts) == int(name == 'held-turn')
        frames = []
        previous = {}
        drift = 0.
        for t,(aim,support) in enumerate(path):
            pose = aim_pose(stance, aim, support)
            for n in ('Head','Weapon'):
                assert np.allclose(pose[n][0], stance.base[n][0] @ yaw(aim))
            for side in SIDES:
                a,b = stance.swing_window(side, support[1])
                planted = not support[1] or not a < support[2]*240 < b
                for joint in ('Foot','Toe'):
                    n = side+joint
                    if planted and previous.get(n, (False,))[0]:
                        drift = max(drift,np.linalg.norm(pose[n][1]-previous[n][1]))
                    previous[n] = planted,pose[n][1]
            if t%20:
                continue
            img = Image.new('RGB',(668,382),'#1c2630')
            stock = {n:(b @ yaw(aim), p @ yaw(aim)) for n,(b,p) in stance.base.items()}
            for i,(label,w) in enumerate([('Merged turn', stock),('Aim first, settle feet', pose)]):
                img.paste(panel(stance.meshes,w),(334*i,30))
                ImageDraw.Draw(img).text((334*i+12,9),label,fill='white')
            ImageDraw.Draw(img).text((590,9),f'{t:4} ms',fill='white')
            frames.append(img)
        assert drift < 1e-6
        expected = stance.pose(240, sum(d for _,d in inputs),False)
        assert all(np.allclose(part,target,atol=1e-6) for n in expected
                   for part,target in zip(pose[n],expected[n]))
        frames[0].save(args.output/(name+'.gif'),save_all=True,append_images=frames[1:],
                       loop=0,duration=[20]*(len(frames)-1)+[500])


if __name__ == '__main__':
    main()
