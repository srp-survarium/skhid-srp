"""Measure fixed camera captures against one weather's native 0.11e references."""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


def pixels(path):
    with Image.open(path) as image:
        if image.size != (1280, 720):
            raise ValueError(f'{path} is {image.size}, expected a 1280x720 capture')
        return np.asarray(image, dtype=np.float32)[:, :, :3]


def reference_pixels(reference, pose):
    name = pose['name']
    original = json.loads((reference / f'{name}.json').read_text())['pose']
    for key in ('position', 'yaw', 'pitch', 'hfov'):
        if original[key] != pose[key]:
            raise ValueError(f'{reference / name} has a different {key}')
    return pixels(reference / f'{name}.png')


def pair(reference, capture, pose):
    return reference_pixels(reference, pose), pixels(capture / (pose['name'] + '.png'))


def compare(reference, capture, pose, repeat=None):
    ref, port = pair(reference, capture, pose)
    diff = port - ref
    luma = (0.2126, 0.7152, 0.0722)
    row = (np.abs(diff).mean(), np.sqrt(np.mean(diff * diff)),
           ref.mean(axis=(0, 1)) @ luma, port.mean(axis=(0, 1)) @ luma)
    if repeat is None:
        return row
    ref2, port2 = pair(*repeat, pose)
    diff2 = port2 - ref2
    # Keep both single-frame errors alongside the difference of the two-run means.
    return (*row, np.abs(diff2).mean(), np.abs(ref2 - ref).mean(),
            np.abs(port2 - port).mean(), np.abs((diff + diff2) / 2).mean())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('capture', type=Path)
    parser.add_argument('--views', type=Path, default=Path(__file__).with_name('views.json'),
                        help='the pose file used by capture.py (default: views.json)')
    parser.add_argument('--repeat', type=Path, nargs=2, metavar=('REFERENCE', 'CAPTURE'),
                        help='independent second runs of the same cameras and settings')
    args = parser.parse_args()
    poses = json.loads(args.views.read_text())['poses']
    rows = {p['name']: compare(args.reference, args.capture, p, args.repeat) for p in poses}
    rows['mean'] = np.mean(list(rows.values()), axis=0)
    columns = ['view', 'RGB MAE', 'RGB RMSE', '0.11e luma', 'port luma']
    if args.repeat:
        columns.extend(['second MAE', '0.11e repeat MAE', 'port repeat MAE', 'MAE of means'])
    print(*columns, sep='\t')
    for name, row in rows.items():
        print(name, *(f'{x:.2f}' for x in row), sep='\t')


if __name__ == '__main__':
    main()
