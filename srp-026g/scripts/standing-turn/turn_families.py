"""Bodycam-inspired turn families on the 0.26 stance, paired with the original glance.

Only accepted gesture and elapsed time are used. The thresholds and poses are trial
settings. There is no assumption about the threshold or foot trajectory in Bodycam.
"""
import argparse
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

from aim_turn_preview import aim_pose, timeline
from angle_sweep import arc_support
from preview import Stance, head, merged_heading, panel, smooth, yaw


def out_and_back(stance, degrees):
    inputs = [(0, degrees), (250, -degrees)]
    path, _ = timeline(inputs, 520)
    # Keep the small quick look. A half-turn has a distinct transfer, and a
    # full spin traverses two half-turns. Use signed, unwrapped input angles.
    for t,(aim,support) in enumerate(path):
        if abs(degrees) <= 94:
            pose=aim_pose(stance,aim,support)
        else:
            weight=smooth(abs(degrees),94,150)
            stance_delta=degrees*weight
            origin,delta,elapsed = (0,stance_delta,t) if t<250 else (stance_delta,-stance_delta,t-250)
            extent=abs(delta)
            template=90 if extent<150 else 180
            pairs=max(1,math.ceil(extent/template))
            _,_,progress=arc_support(90,elapsed,175)
            phase=progress*pairs
            index=min(int(phase),pairs-1)
            step=delta/pairs
            home=head(stance.base) @ yaw(origin)
            end=head(stance.base) @ yaw(origin+delta)
            centre=home+(end-home)*progress
            # At the small-turn boundary the quick-look solver supplies the
            # target head position. Blend toward the large-turn trajectory.
            if weight<1:
                small=head(aim_pose(stance,aim,support))
                centre=small+(centre-small)*weight
            pose=aim_pose(stance,aim,(origin+index*step,step,phase-index),centre)
        yield aim,pose


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets',type=Path)
    parser.add_argument('out',type=Path)
    args=parser.parse_args()
    args.out.mkdir(exist_ok=True,parents=True)
    s=Stance(args.assets)
    angles=[30,60,94,135,180,360]
    for sign in (-1,1):
        frames=[Image.new('RGB',(1002,764),'#1c2630') for _ in range(27)]
        for col,angle in enumerate(angles):
            turn=[]; centres=[]
            for t,(aim,pose) in enumerate(out_and_back(s,angle*sign)):
                basis=np.linalg.solve(s.base['Head'][0],pose['Head'][0])
                turn.append(math.atan2(basis[0,2],basis[0,0]))
                centres.append(head(pose))
                assert np.allclose(pose['Weapon'][0],s.base['Weapon'][0]@yaw(aim))
                if t%20==0:
                    image=frames[t//20];x,y=col%3*334,col//3*382
                    image.paste(panel(s.meshes,pose),(x,y+30))
                    draw=ImageDraw.Draw(image)
                    draw.text((x+12,y+9),f'{angle}° out and back',fill='white')
                    draw.text((x+246,y+9),f'{t:3} ms',fill='white')
            unwrapped=np.rad2deg(np.unwrap(turn))
            assert abs(unwrapped[249]-angle*sign)<1e-5 and abs(unwrapped[-1])<1e-5
            assert all(np.allclose(part,base) for n in s.base for part,base in zip(pose[n],s.base[n]))
            centres=np.asarray(centres)
            print(sign*angle, 'peak cm per 22ms',round(100*np.linalg.norm(centres[22:]-centres[:-22],axis=1).max(),2),flush=True)
        side='left' if sign<0 else 'right'
        frames[0].save(args.out/f'turn-families-{side}.gif',save_all=True,append_images=frames[1:],
                       duration=[20]*26+[500],loop=0)


if __name__=='__main__':
    main()
