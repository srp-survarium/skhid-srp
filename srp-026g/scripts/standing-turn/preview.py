"""Compare the merged 0.26g turn with a planted turn on the stock standing rig.

Usage: python preview.py <extracted stock assets> <output folder>
Uses the flat asset names from the ladder preview. Times are milliseconds.
"""
import argparse
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'battery-hit'))
import clips
from rig import BASE, Skinned, bind_pose

SIDES = ('Left', 'Right')
HEAD_CENTER = np.array([.076, .016, .001])  # stock head sphere in Head space
UP = np.array([0., 1., 0.])


def smooth(t, start, end):
    u = np.clip((t - start) / (end - start), 0., 1.)
    return u * u * (3 - 2 * u)


def weight_transfer(t):
    # Ramp up to a steady weight shift and slow down again. A smoothstep over
    # the same interval moved the head farther in its busiest frame than main.
    start, end, ramp = 40., 240., 25.
    elapsed = np.clip(t, start, end) - start
    duration = end - start
    remaining = duration - elapsed
    def from_rest(time):
        return .5 * (time - ramp / math.pi * math.sin(math.pi*time / ramp))
    if elapsed < ramp:
        return from_rest(elapsed) / (duration-ramp)
    if remaining < ramp:
        return 1 - from_rest(remaining) / (duration-ramp)
    return (elapsed - ramp/2) / (duration-ramp)


def merged_heading(t, degrees):
    """Single accepted impulse, from observer_turn.rs on the merged branch."""
    t = np.clip(t, 0., 175.)
    if t < 20:
        applied = t*t / 6200
    elif t > 155:
        applied = 1 - (175-t)**2 / 6200
    else:
        applied = (t-10) / 155
    slow = degrees * applied
    lead = degrees * min(t / 50, 1.) - slow
    if abs(lead) <= 3:
        return slow + lead
    u = min(abs(lead)-3, 6)
    return slow + math.copysign(3 + u*(1-u/12), lead)


def yaw(degrees):
    return clips.rotation([0., math.radians(degrees), 0.])


def rotate(bone, r, origin, target):
    basis, pos = bone
    return basis @ r, (pos-origin) @ r + target


def head(pose):
    r, p = pose['Head']
    return HEAD_CENTER @ r + p


def unit(v):
    return v / np.linalg.norm(v)


def align(a, b):
    """Shortest rotation between the two leg directions, for row vectors."""
    a, b = unit(a), unit(b)
    v = np.cross(a, b)
    x, y, z = v
    skew = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return (np.eye(3) + skew + skew @ skew / (1 + a @ b)).T


def plant_leg(pose, side, ankle, foot_basis):
    """Solve thigh and shin at their stock lengths, preserving the bent-knee plane."""
    thigh, joint, foot = (pose[side+n][1] for n in ('UpLeg', 'Leg', 'Foot'))
    upper, lower = np.linalg.norm(joint-thigh), np.linalg.norm(foot-joint)
    axis = unit(ankle-thigh)
    reach = np.linalg.norm(ankle-thigh)
    if not abs(upper-lower) < reach < upper+lower:
        raise ValueError(f'{side} foot outside leg reach by {reach-upper-lower:.4f} m')
    along = (upper**2 - lower**2 + reach**2) / (2*reach)
    bend = unit(joint-thigh - axis*((joint-thigh) @ axis))
    knee = thigh + along*axis + math.sqrt(upper**2-along**2)*bend
    first = align(joint-thigh, knee-thigh)
    second = align(foot-joint, ankle-knee)
    for n in ('UpLeg', 'UpLeg_Roll', 'Knee'):
        pose[side+n] = rotate(pose[side+n], first, thigh, thigh)
    pose[side+'Leg'] = rotate(pose[side+'Leg'], second, joint, knee)
    old_foot_basis = pose[side+'Foot'][0]
    pose[side+'Toe'] = rotate(pose[side+'Toe'], old_foot_basis.T @ foot_basis, foot, ankle)
    pose[side+'Foot'] = foot_basis, ankle


class Stance:
    def __init__(self, assets):
        names = clips.parse_names((assets / (BASE+'.bones_names')).read_bytes())
        clip = clips.parse_clip((assets / (BASE+'.b-spline')).read_bytes())[0]
        self.parents = clips.skeleton_parents((assets/'animations_skeletons_scavengers_01.skeleton').read_bytes())
        self.base = clips.world_pose(clips.local_pose(clip, names, 0), self.parents, names)
        self.meshes = []
        prefix = 'models_character_human_base_base_character_full.skinned_model_render_'
        bind = bind_pose((assets / (prefix+'bind_pose')).read_bytes())
        for part, color in [('base_character_torso_s', [122,143,122]), ('base_character_legs_s', [105,123,135]),
                            ('base_character_boot_s', [100,90,82]), ('base_character_hand_s', [182,153,129]),
                            ('black_market_01_heag_s', [191,167,145])]:
            self.meshes.append(Skinned(bind, (assets/(prefix+part+'_converted_model')).read_bytes(), color))

    def swing_window(self, side, degrees):
        # The stock rifle stance is staggered. The rear boot has much farther
        # to travel. Give it a proportional share of the transfer time.
        first, second = SIDES if degrees < 0 else SIDES[::-1]
        radius = lambda foot: np.linalg.norm(self.base[foot+'Foot'][1][[0, 2]])
        split = round(240 * radius(first) / (radius(first) + radius(second)))
        return (0, split) if side == first else (split, 240)

    def pose(self, t, degrees, planted):
        base = self.base
        if not planted:
            r = yaw(merged_heading(t, degrees))
            return {n: (b @ r, p @ r) for n, (b, p) in base.items()}
        pelvis = degrees*smooth(t, 0, 240)
        look = merged_heading(t, degrees)
        chest = pelvis + .6*(look-pelvis)
        r = yaw(pelvis)
        pose = {n: (b @ r, p @ r) for n, (b, p) in base.items()}
        # Keep each socket attached. The held item follows the same chest motion as the hands.
        for joint, angle in [('Spin', (chest-pelvis)/2), ('Chest', (chest-pelvis)/2), ('Neck', look-chest)]:
            pivot = pose[joint][1]
            for n in pose:
                ancestor = 'Chest' if n in ('Weapon', 'Pistol', 'Item') else n
                while ancestor is not None and ancestor != joint:
                    ancestor = self.parents.get(ancestor)
                if ancestor == joint:
                    pose[n] = rotate(pose[n], yaw(angle), pivot, pivot)
        # Lead with the eyes. Transfer the body's weight along the head's chord afterwards.
        home = head(base)
        target = home + (home @ yaw(degrees)-home)*weight_transfer(t)
        shift = (target-head(pose))*[1, 0, 1]
        for n, (b, p) in pose.items():
            if n not in ('Root', 'object_movement'):
                pose[n] = b, p+shift
        feet = {}
        lower_by = 0.
        for side in SIDES:
            start, end = self.swing_window(side, degrees)
            u = smooth(t, start, end)
            foot_basis, foot = base[side+'Foot']
            step = yaw(degrees*u)
            ankle = foot @ step + UP*(.055 * math.sin(math.pi*u)**2)
            feet[side] = ankle, foot_basis @ step
            thigh, knee, foot = (pose[side+n][1] for n in ('UpLeg', 'Leg', 'Foot'))
            leg_length = np.linalg.norm(knee-thigh) + np.linalg.norm(foot-knee)
            dx, dy, dz = thigh-ankle
            # Keep some flexion in the supporting knee as weight moves across it.
            height = math.sqrt((leg_length*.985)**2 - dx*dx - dz*dz)
            lower_by = max(lower_by, dy-height)
        if lower_by:
            pose = {n: (b, p-UP*lower_by if n not in ('Root', 'object_movement') else p)
                    for n, (b,p) in pose.items()}
        for side, (ankle, basis) in feet.items():
            plant_leg(pose, side, ankle, basis)
        return pose


def panel(meshes, pose):
    # Orthographic three-quarter view. Sort all surfaces together by depth.
    camera = unit(np.array([1.0, .35, 1.45]))
    right = unit(np.cross(UP, camera))
    axes = np.array([right, -np.cross(camera, right), camera])
    polys, depths, colors = [], [], []
    for m in meshes:
        v = m.pose(pose) @ axes.T
        tri = v[m.triangles]
        normals = np.cross(tri[:,1]-tri[:,0], tri[:,2]-tri[:,0])
        normals /= np.maximum(np.linalg.norm(normals, axis=1)[:,None], 1e-10)
        shade = .43+.57*abs(normals @ unit(np.array([-.25,-.6,.76])))
        colors.extend((shade[:,None]*m.color).astype('uint8'))
        polys.extend((tri[:,:,:2]*173+[166,325]).astype(int))
        depths.extend(tri[:,:,2].mean(axis=1))
    img = Image.new('RGB',(334,352),'#1c2630')
    draw = ImageDraw.Draw(img)
    for g in np.arange(-.8, .81, .2):
        for ends in [((g,0,-.8),(g,0,.8)),((-.8,0,g),(.8,0,g))]:
            points = np.array(ends) @ axes[:2].T*173+[166,325]
            draw.line(list(map(tuple,points)), fill='#344350')
    for i in np.argsort(depths):
        draw.polygon([tuple(p) for p in polys[i]], fill=tuple(colors[i]))
    return img


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(exist_ok=True, parents=True)
    stance = Stance(args.assets)
    for degrees in (-94, 94):
        for planted in (False, True):
            series = [stance.pose(t, degrees, planted) for t in range(241)]
            track = np.array([head(p) for p in series])
            travel = lambda path: np.linalg.norm(np.diff(path, axis=0), axis=1).sum()*100
            support = []
            for side in SIDES:
                start, end = stance.swing_window(side, degrees)
                contact = series[end:] if start == 0 else series[:start+1]
                support.append(max(travel(np.array([p[side+n][1] for p in contact])) for n in ('Toe','Foot')))
            horizontal = track[:, [0, 2]]
            frame_travel = np.linalg.norm(horizontal[22:] - horizontal[:-22], axis=1)
            boots = [np.array([p[side+'Foot'][1] for p in series]) for side in SIDES]
            print(f'{degrees:+} degrees, planted={planted}: '
                  f'head first 50 ms {travel(horizontal[:51]):.2f} cm, '
                  f'largest 22 ms {100*max(frame_travel):.2f} cm, '
                  f'net {np.linalg.norm(track[-1]-track[0])*100:.2f} cm, '
                  f'head height range {100*np.ptp(track[:,1]):.2f} cm, '
                  f'contact travel L/R {support[0]:.2f}/{support[1]:.2f} cm, '
                  f'fastest boot {max(1000*np.max(np.linalg.norm(np.diff(b,axis=0),axis=1)) for b in boots):.2f} m/s')
            expected = stance.pose(240, degrees, False)
            assert all(np.allclose(part, target, atol=1e-6) for n in expected
                       for part, target in zip(series[-1][n], expected[n]))
            if planted:
                assert max(support) < 1e-5
                for n, initial in stance.base.items():
                    assert all(np.allclose(a, b, atol=1e-6) for a,b in zip(series[0][n], initial))
                for t, p in enumerate(series):
                    facing = stance.base['Head'][0] @ yaw(merged_heading(t, degrees))
                    assert np.allclose(p['Head'][0], facing)
                    assert np.allclose(p['Root'][1], stance.base['Root'][1])
                    for side in SIDES:
                        for a,b in [('UpLeg','Leg'), ('Leg','Foot')]:
                            length = lambda w: np.linalg.norm(w[side+a][1]-w[side+b][1])
                            assert abs(length(p)-length(stance.base)) < 1e-6
    frames = []
    for ms in range(-60, 561, 10):
        img = Image.new('RGB', (668,382), '#1c2630')
        for col, name in enumerate(('Merged turn', 'Head leads, feet step')):
            t, initial, delta = (ms, 0, -94) if ms < 250 else (ms-250, -94, 94)
            start = yaw(initial)
            pose = {n: (b@start,p@start) for n,(b,p) in stance.pose(t,delta,bool(col)).items()}
            img.paste(panel(stance.meshes, pose),(col*334,30))
            ImageDraw.Draw(img).text((col*334+12,9), name, fill='white')
        ImageDraw.Draw(img).text((590,9), f'{ms:4} ms', fill='white')
        frames.append(img)
    for name, duration, stride in [('game-speed', 20, 2), ('slow', 50, 1)]:
        shown = frames[::stride]
        shown[0].save(args.output/(name+'.gif'), save_all=True, append_images=shown[1:],
                      duration=duration, loop=0)

if __name__ == '__main__':
    main()
