#!/usr/bin/env python3
"""The content pack of the motions' clips (docs/notes/calm_walk.md).

    python3 -I make_pack.py --version <n> --clips <folder> --out <packs folder>/motions-<n>

--clips  every clip of clips.tsv on the game's skeleton, <name>.b-spline and <name>.bones_names
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row

Each clip is measured first. One of another length than its row's is refused, for the match server and the rule end the motion
by the row; so is one of more than one piece, and one that moves the body, for he stands where he is under it.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'battery-hit')]
import clips as spline  # noqa: E402
import make_list  # noqa: E402

PACK_ID = 'motions'
FRAMES_A_SECOND = 30
MS_OFF, MOVES_OFF = 1, 0.001
ROOT_MOTION = 'object_movement'
PIECES = 'anim_intervals'


def faults(clip, names, ms):
    """What makes a clip of a row of so many ms unfit."""
    bones, _ = spline.parse_clip(clip)
    end = spline.clip_end(bones)
    length = end / FRAMES_A_SECOND * 1000
    if abs(length - ms) > MS_OFF:
        yield f'it is {length:.0f} ms long, its row says {ms}'
    if any(event['name'] == PIECES for event in spline.content.clip_parse(clip)[3]):
        yield 'it has more than one piece'
    root = bones[spline.parse_names(names).index(ROOT_MOTION)]
    moved = max(abs(channel.evaluate(frame) - channel.evaluate(0)) for channel in root[:6] for frame in range(int(end) + 1))
    if moved > MOVES_OFF:
        yield f'it moves the body ({moved:.3f})'


def pack_files(folder):
    files, unfit = {}, []
    for row in make_list.clips():
        clip, names = ((folder / f'{row.name}.{kind}').read_bytes() for kind in ('b-spline', 'bones_names'))
        unfit += [f'{row.name}: {fault}' for fault in faults(clip, names, row.ms)]
        files[f'{make_list.CLIP_FOLDER}{row.name}.b-spline'] = clip
        files[f'{make_list.CLIP_FOLDER}{row.name}.bones_names'] = names
    if unfit:
        sys.exit('\n'.join(unfit))
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--version', required=True)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    files = pack_files(args.clips)
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': args.version, 'target_build': '0.26g',
        'description': "The clips of the motions that a mission's calm men can be told to play: gestures and poses with a weapon "
                       'in the right hand (docs/notes/calm_walk.md). Only the motions\' clip list (content-edit/motions-1.json) '
                       'names them.',
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest)
    print(f'pack\t{PACK_ID}@{args.version}\t{hashlib.sha256(manifest).hexdigest()}\t{pack["description"]}')


if __name__ == '__main__':
    main()
