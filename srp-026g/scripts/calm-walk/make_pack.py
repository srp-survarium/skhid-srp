#!/usr/bin/env python3
"""The content pack of the calm walk's clips (docs/notes/calm_walk.md).

    python3 -I make_pack.py --clips <folder> --out <packs folder>/calm-walk-<version>

--clips  the six clips on the game's skeleton, <name>.b-spline and <name>.bones_names for each of rifle.CLIPS
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row

Each clip is measured first: how long it plays with the calm rifle and how far it takes the body. One that does not
do what rifle.py says is refused, for the server reckons the body by the same numbers.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'battery-hit')]
import clips  # noqa: E402
import rifle  # noqa: E402

PACK_ID, VERSION = 'calm-walk', '1'
SECONDS_OFF, METRES_OFF = 0.002, 0.05
ROOT_MOTION, FORWARD = 'object_movement', 2


def measured(clip, names, name):
    """(seconds it plays, metres forward) of a clip as the calm rifle plays it."""
    channels, _ = clips.parse_clip(clip)
    end = clips.clip_end(channels)
    way = channels[clips.parse_names(names).index(ROOT_MOTION)][FORWARD]
    return end / rifle.FRAMES_A_SECOND / rifle.rate(name), way.evaluate(end) - way.evaluate(0)


def pack_files(folder):
    files = {}
    for name, want in rifle.CLIPS.items():
        clip, names = ((folder / f'{name}.{kind}').read_bytes() for kind in ('b-spline', 'bones_names'))
        seconds, metres = measured(clip, names, name)
        print(f'{name}: {seconds:.3f} s, {metres:.3f} m')
        if abs(seconds - want.seconds) > SECONDS_OFF or abs(metres - want.metres) > METRES_OFF:
            sys.exit(f'{name}: not the clip rifle.py describes ({want.seconds} s, {want.metres} m)')
        files[f'{rifle.CLIP_FOLDER}{name}.b-spline'] = clip
        files[f'{rifle.CLIP_FOLDER}{name}.bones_names'] = names
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    files = pack_files(args.clips)
    walk = rifle.CLIPS['walk']
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': f'The clips of a man who walks calmly with a lowered rifle, {walk.metres / walk.seconds:.1f} m/s: '
                       'standing, walking, setting off, stopping and turning on the spot to either side '
                       '(docs/notes/calm_walk.md). Only the calm rifle (content-edit/calm-rifle-1.json) names them.',
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest)
    print(f'pack\t{PACK_ID}@{VERSION}\t{hashlib.sha256(manifest).hexdigest()}\t{pack["description"]}')


if __name__ == '__main__':
    main()
