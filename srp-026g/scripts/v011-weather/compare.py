"""Measure the ten views.json captures against one weather's native 0.11e references."""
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


def compare(reference, capture, pose):
    name = pose['name']
    original = json.loads((reference / f'{name}.json').read_text())['pose']
    for key in ('position', 'yaw', 'pitch', 'hfov'):
        if original[key] != pose[key]:
            raise ValueError(f'{name} has a different {key} in the reference')
    ref = pixels(reference / f'{name}.png')
    port = pixels(capture / f'{name}.png')
    diff = port - ref
    luma = (0.2126, 0.7152, 0.0722)
    return (np.abs(diff).mean(), np.sqrt(np.mean(diff * diff)),
            ref.mean(axis=(0, 1)) @ luma, port.mean(axis=(0, 1)) @ luma)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('reference', type=Path)
    parser.add_argument('capture', type=Path)
    args = parser.parse_args()
    poses = json.loads(Path(__file__).with_name('views.json').read_text())['poses']
    rows = {p['name']: compare(args.reference, args.capture, p) for p in poses}
    rows['mean'] = np.mean(list(rows.values()), axis=0)
    print('view', 'RGB MAE', 'RGB RMSE', '0.11e luma', 'port luma', sep='\t')
    for name, row in rows.items():
        print(name, *(f'{x:.2f}' for x in row), sep='\t')


if __name__ == '__main__':
    main()
