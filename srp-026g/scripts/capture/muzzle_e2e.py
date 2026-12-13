"""Play one local match recording twice and compare the actual game writes."""

import argparse
import math
import os
from pathlib import Path
import re
import struct
import tempfile
import time
from types import SimpleNamespace

import capture


SHOT = re.compile(r'muzzle_shots: bits, place (\d+) at (\d+) ms: eye (.*)')
SAMPLE = 150


def play(plan, folder, fps):
    game = capture.Game(plan, folder)
    game.work.mkdir(exist_ok=True)
    try:
        game.folder()
        game.prefix({})
        game.display()
        game.env.pop('SKHID_CAPTURE', None)
        game.env['SKHID_SHOT_LOG'] = 'on'
        process = game.client(None, fps=fps)
        deadline = time.monotonic() + 180
        count = 0
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(f'{fps} fps client exited early, see {game.work}')
            time.sleep(1)
            path = game.patches_log()
            if path:
                lines = [line for line in path.read_text(errors='replace').splitlines(keepends=True)
                         if 'muzzle_shots: bits,' in line and line.endswith('\n')]
                count = len(lines)
                if count >= SAMPLE:
                    (folder / f'{fps}.log').write_text(''.join(lines[:SAMPLE]))
                    return shots(lines[:SAMPLE], fps)
        raise TimeoutError(f'{fps} fps replay logged only {count}/{SAMPLE} shots, see {folder}')
    finally:
        game.stop()


def shots(lines, fps):
    results = {}
    moved = 0
    for line in lines:
        shot = SHOT.search(line)
        if not shot:
            raise ValueError(f'Bad shot line {line!r}')
        place, tick, trace = shot.groups()
        words = re.findall(r'0x[0-9a-fA-F]{8}', trace)
        if len(words) != 12:
            raise ValueError(f'Bad shot trace {trace!r}')
        raw = bytes.fromhex(''.join(w[2:] for w in words))
        values = struct.unpack('!12f', raw)
        if not all(map(math.isfinite, values)) or abs(math.hypot(*values[6:9]) - 1) > 0.001:
            raise AssertionError(f'Invalid shot at {place=} {tick=}: {trace}')
        if math.dist(values[3:6], values[9:12]) > 0.1:
            moved += 1
        key = (place, tick, raw[:24])
        if results.setdefault(key, raw[24:]) != raw[24:]:
            raise AssertionError(f'Conflicting shots at {place=} {tick=}')
    print(f'{fps} fps, {len(results)} distinct inputs, {moved} shots displaced by over 10 cm')
    if moved < SAMPLE // 2:
        raise AssertionError('Expected the replay to exercise displaced shot origins')
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game', type=Path, default=capture.GAME)
    parser.add_argument('--content', type=Path, action='append', default=[])
    for name in ('exe', 'replay', 'out'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    if not os.environ.get('SKHID_CAPTURE_SLOT'):
        parser.error('run through ~/.cache/skhid-heavy/run --capture')
    args.out.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(dir=args.out.resolve(), prefix='muzzle-'))
    print(f'Logs in {folder}', flush=True)
    plan = SimpleNamespace(a=args, size=(1280, 720), wine=capture.find_wine(), sur=args.replay.resolve(strict=True))
    fast, slow = (play(plan, folder, fps) for fps in (60, 27))
    # Replay stepping moves some events between ticks. Pair only identical inputs.
    paired = fast.keys() & slow.keys()
    if len(paired) < 10:
        raise AssertionError(f'Insufficient overlap, only {len(paired)} identical inputs')
    for key in paired:
        if fast[key] != slow[key]:
            raise AssertionError(f'{key[:2]} differs at 60 and 27 fps: {fast[key].hex()} vs {slow[key].hex()}')
    print(f'All {len(paired)} paired shot directions and origins match bit for bit.')


if __name__ == '__main__':
    main()
