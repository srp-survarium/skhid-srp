"""Reproduce the 250 ms glance and held-turn examples on the stock 0.26 rifleman.

python angle_sweep.py <stock assets> <output dir> [angles...]
Negative angles turn left. Each GIF compares the same signed input on both rigs.
"""
import argparse
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from aim_turn_preview import aim_pose, timeline
from preview import Stance, head, merged_heading, panel, smooth, yaw


def arc_support(degrees, t, duration):
    # A test gesture of known signed extent. Divide it into contacts no larger
    # than a quarter-turn; both feet arrive exactly even for partial segments.
    pairs = math.ceil(abs(degrees)/90)
    span = degrees/pairs
    progress = float(np.clip(t/duration, 0, 1))
    # Ease the first and final 10 percent, preserving traversal through 360.
    ramp = .10
    if progress < ramp:
        progress = progress**2/(2*ramp*(1-ramp))
    elif progress > 1-ramp:
        progress = 1-(1-progress)**2/(2*ramp*(1-ramp))
    else:
        progress = (progress-ramp/2)/(1-ramp)
    phase = pairs*progress
    segment = min(int(phase), pairs-1)
    return span*segment, span, phase-segment


def samples(stance, degrees, kind):
    if abs(degrees) <= 94:
        inputs = [(0,degrees)]
        if kind == 'glance':
            inputs.append((250,-degrees))
        duration = 520 if kind == 'glance' else 990
        for aim,support in timeline(inputs,duration)[0]:
            yield aim,aim_pose(stance,aim,support),support
        return
    # At ordinary speed the input spans several simulation ticks. The flick
    # case deliberately puts the entire delta in one accepted input instead.
    count = max(1, round(abs(degrees)/30)) if kind == 'sweep' else 1
    times = np.arange(count)*50
    clock = np.arange(times[-1]+176)
    elapsed = np.maximum(0,clock[:,None]-times)
    fast = (degrees/count)*np.minimum(elapsed/50.,1.).sum(axis=1)
    travel = np.clip(elapsed,0,175)
    ramped = np.where(travel<20, travel**2/6200,
                      np.where(travel>155,1-(175-travel)**2/6200,(travel-10)/155))
    slow = (degrees/count)*ramped.sum(axis=1)
    lead = fast-slow
    u = np.clip(abs(lead)-3,0,6)
    aims = np.where(abs(lead)<=3,fast,slow+np.sign(lead)*(3+u*(1-u/12)))
    duration = int(times[-1]+175)
    if count==1:
        assert np.allclose(aims,[merged_heading(t,degrees) for t in clock])
    for ms,aim in enumerate(aims):
        support = arc_support(degrees, ms, duration)
        yield aim,aim_pose(stance,aim,support),support


def render(stance, degrees, kind, output):
    positions, headings, feet = [], [], []
    frames = []
    previous_contacts = set()
    for t,(aim,pose,support) in enumerate(samples(stance,degrees,kind)):
        rotation = yaw(aim)
        for n in ('Head','Weapon'):
            assert np.allclose(pose[n][0],stance.base[n][0] @ rotation,atol=1e-6)
        positions.append(head(pose))
        # Recover accumulated heading from the rendered joint, independently
        # of the commanded angle. A wrapped or reversed turn fails this check.
        relative = np.linalg.solve(stance.base['Head'][0],pose['Head'][0])
        headings.append(math.atan2(relative[0,2],relative[0,0]))
        ankles=np.array([pose[side+'Foot'][1] for side in ('Left','Right')])
        contacts=set()
        for idx,side in enumerate(('Left','Right')):
            lo,hi=stance.swing_window(side,support[1])
            if not support[1] or not lo < support[2]*240 < hi:
                contacts.add(idx)
                assert abs(ankles[idx,1]-stance.base[side+'Foot'][1][1])<1e-6
        assert contacts
        for idx in previous_contacts & contacts:
            assert np.linalg.norm(ankles[idx]-feet[-1][idx])<1e-6
        previous_contacts=contacts
        feet.append(ankles)
        if t%20:
            continue
        stock = {n:(b@rotation,p@rotation) for n,(b,p) in stance.base.items()}
        image = Image.new('RGB',(668,382),'#1c2630')
        for col,(label,bones) in enumerate([('Merged turn', stock),('Aim first',pose)]):
            image.paste(panel(stance.meshes,bones),(col*334,30))
            ImageDraw.Draw(image).text((col*334+12,9),label,fill='white')
        ImageDraw.Draw(image).text((438,9),f'{aim:+.0f} deg     {t} ms',fill='white')
        frames.append(image)
    measured=np.rad2deg(np.unwrap(headings))
    assert abs(max(abs(measured))-abs(degrees))<.001
    assert abs(measured[-1]-(0 if kind=='glance' else degrees))<.001
    if abs(degrees)>94:
        for n,(b,p) in stance.base.items():
            assert np.allclose(pose[n][0],b@rotation) and np.allclose(pose[n][1],p@rotation)
        # Include the exact settled pose when the final ms falls between frames.
        if t%20:
            image=Image.new('RGB',(668,382),'#1c2630')
            for col,label in enumerate(('Merged turn','Aim first')):
                image.paste(panel(stance.meshes,pose),(col*334,30))
                ImageDraw.Draw(image).text((col*334+12,9),label,fill='white')
            ImageDraw.Draw(image).text((438,9),f'{aim:+.0f} deg     {t} ms',fill='white')
            frames.append(image)
    target=output/f'{abs(degrees)}-{"left" if degrees<0 else "right"}-{kind}.gif'
    frames[0].save(target,save_all=True,append_images=frames[1:],loop=0,
                   duration=[20]*(len(frames)-1)+[500])
    p=np.asarray(positions)
    peak=np.linalg.norm(p[22:]-p[:-22],axis=1).max()*100
    speed=np.linalg.norm(np.diff(feet,axis=0),axis=2).max()*1000
    print(target.name,f'peak head / 22 ms {peak:.2f} cm, boot {speed:.2f} m/s',flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('angles',type=int,nargs='*',default=[-180,180,-360,360])
    args=parser.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    s=Stance(args.assets)
    for d in args.angles:
        for mode in (('glance','held') if abs(d)<=94 else ('sweep','flick')):
            render(s,d,mode,args.output)
