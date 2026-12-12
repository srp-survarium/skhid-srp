"""Reproject the five Rising Sun plates onto the high-detail model in the engine's frame."""
import argparse
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'ravens'))
import bake  # noqa: E402

# The artwork is a continuous 1600 × 680 canvas. The last coordinate fades the ink out.
STORIES = (
    ('bread', 'saiga_12', 1082),
    ('save', 'kriss_vector', 1540),
    ('snip', 'scar_h', 1148),
    ('rush', 'ash_12', 1356),
    ('pop', 'fn_p90', 1410),
)


def project(files, out):
    with tempfile.TemporaryDirectory() as work:
        for key, model, end in STORIES:
            plate = Path(work) / (key + '.png')
            subprocess.run(['resvg', '--zoom', '3', HERE / (key + '.svg'), plate], check=True)
            ink = np.asarray(Image.open(plate).convert('RGBA'))
            assert ink.shape == (2040, 4800, 4)
            parts = bake.materials(files, model)
            mid, scale = bake.bounds(parts)
            for path, group in bake.group(parts).items():
                if '/ironsights/' in path:
                    continue
                print(key, path, flush=True)
                bake.render(files, group[0], bake.atlas(group, mid, scale), ink, out / key, end)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('modules', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    project(args.modules / 'files', args.output)
