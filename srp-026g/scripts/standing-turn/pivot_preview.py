"""Stationary 94-degree turn. Compare a head arc and a chord at equal heading.

Usage: python pivot_preview.py <stock assets> <output folder>
"""
from pathlib import Path
import argparse

import numpy as np
from PIL import Image, ImageDraw

from preview import Stance, align, head, merged_heading, panel, rotate, yaw


def chord_pose(stance, t, degrees):
    pose = stance.pose(t, degrees, False)
    start = head(stance.base)
    progress = merged_heading(t, degrees) / degrees
    target = start + (start @ yaw(degrees) - start) * progress

    # Tilt the lower spine at its socket. Carry everything above the chest
    # rigidly so head facing, grip, joint lengths and footwork stay intact.
    pivot = pose['Spin'][1]
    span = pose['Chest'][1] - pivot
    new_span = span.copy()
    new_span[[0, 2]] += (target - head(pose))[[0, 2]]
    new_span[1] = np.sqrt(span @ span - new_span[[0, 2]] @ new_span[[0, 2]])
    bend = align(span, new_span)
    shift = new_span - span
    for name in ('Spin', 'Spin_1'):
        pose[name] = rotate(pose[name], bend, pivot, pivot)
    for name, (basis, pos) in pose.items():
        parent = 'Chest' if name in ('Weapon', 'Pistol', 'Item') else name
        while parent is not None and parent != 'Chest':
            parent = stance.parents.get(parent)
        if parent == 'Chest':
            pose[name] = basis, pos + shift
    return pose


def compare(stance, degrees):
    differences = []
    for t in range(176):
        stock = stance.pose(t, degrees, False)
        trial = chord_pose(stance, t, degrees)
        for name in stock:
            if name in ('Hip', 'Root') or any(joint in name for joint in ('Leg', 'Toe', 'Foot', 'Knee')):
                assert all(np.array_equal(a,b) for a,b in zip(stock[name], trial[name]))
            if t in (0, 175):
                assert all(np.allclose(a,b) for a,b in zip(stock[name], trial[name]))
            parent = stance.parents.get(name)
            if parent in stock and name not in ('Weapon', 'Pistol', 'Item'):
                length = lambda w: np.linalg.norm(w[name][1] - w[parent][1])
                assert abs(length(trial)-length(stock)) < 1e-6
        assert np.array_equal(stock['Head'][0], trial['Head'][0])
        differences.append(np.linalg.norm((head(stock)-head(trial))[[0, 2]]))
    print(f'{degrees:+} degrees, maximum horizontal difference {max(differences)*100:.2f} cm')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('assets', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    stance = Stance(args.assets)
    for degrees in (-94, 94):
        compare(stance, degrees)
    args.out.mkdir(exist_ok=True, parents=True)
    frames = []
    for ms in range(-60, 561, 10):
        img = Image.new('RGB', (668,382), '#1c2630')
        t, initial, delta = (ms, 0, -94) if ms < 250 else (ms-250, -94, 94)
        for column, (label, pose) in enumerate((
                ('Merged turn', stance.pose(t, delta, False)),
                ('Straighter head path', chord_pose(stance, t, delta)))):
            orientation = yaw(initial)
            world = {n: (b @ orientation, p @ orientation) for n,(b,p) in pose.items()}
            img.paste(panel(stance.meshes, world), (column*334, 30))
            ImageDraw.Draw(img).text((column*334+12,9), label, fill='white')
        ImageDraw.Draw(img).text((590,9), f'{ms:4} ms', fill='white')
        frames.append(img)
    for name, duration, stride in [('game-speed', 20, 2), ('slow', 50, 1)]:
        shown = frames[::stride]
        shown[0].save(args.out/(name+'.gif'), save_all=True, append_images=shown[1:],
                      duration=duration, loop=0)


if __name__ == '__main__':
    main()
