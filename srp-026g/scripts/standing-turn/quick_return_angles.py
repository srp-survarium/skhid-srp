"""The original quick-return GIF at other angles, with identical shot and timing."""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw
import numpy as np
from aim_turn_preview import aim_pose, timeline
from preview import Stance, panel


def sheet(stance, angles, output):
    paths = [timeline([(0,-a),(250,a)], 520)[0] for a in angles]
    frames=[]
    for t in range(0,521,20):
        img=Image.new('RGB',(334*3,382*2),'#1c2630')
        draw=ImageDraw.Draw(img)
        for i,(angle,path) in enumerate(zip(angles,paths)):
            x,y=i%3*334,i//3*382
            aim,support=path[t]
            pose=aim_pose(stance,aim,support)
            img.paste(panel(stance.meshes,pose),(x,y+30))
            draw.text((x+12,y+9),f'{angle}° out and back',fill='white')
            draw.text((x+246,y+9),f'{t:3} ms',fill='white')
        frames.append(img)
    frames[0].save(output,save_all=True,append_images=frames[1:],loop=0,duration=[20]*26+[500])


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    args.output.parent.mkdir(exist_ok=True,parents=True)
    sheet(Stance(args.assets),[30,60,94,135,180,360],args.output)
