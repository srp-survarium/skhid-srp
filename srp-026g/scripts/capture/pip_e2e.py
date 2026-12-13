"""Run the same first-person replay with the saved PiP setting off and on.

Run under ~/.cache/skhid-heavy/run --capture with Python 3 and Pillow. Use
--exe from tools/test-build and the matching --game-data. No live server.
"""
import argparse
import json
import os
from pathlib import Path
import re
import tempfile

from PIL import Image, ImageChops, ImageStat

import capture


def scene(args, root, setting):
    out = root / setting
    out.mkdir()
    poses = out / 'poses.json'
    poses.write_text(json.dumps({
        'capture': {'follow': 0, 'size': '1280x720', 'settle': 'time', 'wait_ms': 7000,
                    'user_cfg': {'srp_pip_scopes': setting}},
        'poses': [{'name': 'before', 'eyes': True, 'settle_ms': 2000},
                  {'name': 'aimed', 'eyes': True, 'settle_ms': 16000},
                  {'name': 'steady', 'eyes': True, 'settle_ms': 1500}],
    }))
    # Use the saved setting, without forcing a second view via the probe.
    plan = capture.Plan(argparse.Namespace(
        exe=args.exe, game=args.game, game_data=args.game_data, content=args.content,
        map=39, hold='14:2104:51', turn='180:10', move_ms=None,
        aim_ms=15000, poses=poses, out=out, env=['SKHID_PIP_LOG=on'],
        uncapped=False, timeout=240))
    lines = capture.run_fresh(plan, root / 'runtime')
    trace = '\n'.join(line for line in lines if 'pip:' in line)
    (out / 'lens.log').write_text(trace)
    frames = {}
    for name in ('before', 'aimed', 'steady'):
        with Image.open(out / (name + '.png')) as image:
            if image.size != plan.size:
                raise AssertionError(f'wrong resolution {image.size}')
            frames[name] = image.convert('RGB')
    return frames, trace


def zoom_error(stock, pip, scale):
    # Compare the same wall texture at three magnifications. The two
    # playbacks can differ by a few frames of idle motion and exposure.
    sample = stock.crop((504, 232, 744, 472)).resize((60, 60))
    half = round(120 * scale)
    area = (624 - half - 24, 352 - half - 24, 624 + half + 24, 352 + half + 24)
    search = pip.crop(area).resize((72, 72))
    return min(ImageStat.Stat(ImageChops.subtract(
        sample, search.crop((x, y, x + 60, y + 60)), offset=128)).stddev[0]
        for x in range(13) for y in range(13))


def verify(off, on):
    stock, disabled = off
    pip, enabled = on
    if 'second view made' in disabled or 'lens at (clip)' in disabled:
        raise AssertionError('the off setting still activates the second view')
    lenses = re.findall(r'aim: lens at \(clip\) (-?\d+) (-?\d+), radii (\d+) (\d+)', enabled)
    if not lenses or 'second view made' not in enabled or 'setup failed' in enabled:
        raise AssertionError('the active optic never produced a usable PiP lens')
    x, y, rx, ry = map(int, lenses[-1])
    if not (abs(x) < rx and abs(y) < ry and 0 < rx < 1000 and 0 < ry < 1200):
        raise AssertionError(f'implausible lens placement {lenses[-1]}')
    # Compare visible scenery outside the housing on both sides. The region
    # inside the optic excludes the red chevron, so it alone cannot pass.
    edges = ((0, 0, 60, 275), (1220, 0, 1280, 275))
    inside = (490, 400, 810, 540)

    def difference(name, box):
        delta = ImageChops.difference(stock[name].convert('L'), pip[name].convert('L'))
        return ImageStat.Stat(delta.crop(box)).mean[0]

    for name in ('aimed', 'steady'):
        contrast = ImageStat.Stat(pip[name].crop(inside).convert('L')).stddev[0]
        if contrast < 4:
            raise AssertionError(f'{name} has a blank lens, contrast {contrast:.1f}')
        pixels = pip[name].crop((610, 330, 670, 390))
        red = []
        for x in range(60):
            for y in range(60):
                r, g, b = pixels.getpixel((x, y))
                if r > 130 and r > 2 * max(g, b):
                    red.append((x - 30, y - 30))
        if len(red) < 15 or abs(sum(x for x, _ in red) / len(red)) > 3 or abs(min(y for _, y in red)) > 3:
            raise AssertionError(f'{name} missing or off-centre Hyperon chevron')
        reference, rendered = stock[name].convert('L'), pip[name].convert('L')
        small, same, large = (zoom_error(reference, rendered, scale) for scale in (0.75, 1, 1.25))
        print(f'{name} error at 75%, 100%, 125% zoom: {small:.2f}, {same:.2f}, {large:.2f}')
        if same * 2 >= min(small, large):
            raise AssertionError('lens magnification does not match the stock sight')
        for edge in edges:
            before, during = difference('before', edge), difference(name, edge)
            print(f'{name} edge x={edge[0]} before {before:.2f}, aimed {during:.2f}')
            if during < max(before * 2, 8):
                raise AssertionError('the peripheral scene did not change during aim')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--game', type=Path, default=capture.GAME)
    parser.add_argument('--game-data', type=Path, required=True)
    parser.add_argument('--content', type=Path, action='append', default=[])
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if not os.environ.get('SKHID_CAPTURE_SLOT'):
        parser.error('run through ~/.cache/skhid-heavy/run --capture')
    for key in ('SKHID_PIP_SCOPES', 'SKHID_PIP_PROBE'):
        os.environ.pop(key, None)
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix='pip-', dir=root))
    print(f'Replay results in {folder}', flush=True)
    on = scene(args, folder, 'on')
    off = scene(args, folder, 'off')
    verify(off, on)
    print('PASS saved PiP option and first-person lens')


if __name__ == '__main__':
    main()
