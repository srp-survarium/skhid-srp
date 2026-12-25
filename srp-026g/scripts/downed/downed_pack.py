#!/usr/bin/env python3
"""The content pack of the clips of a fallen player and his helper.

    python3 -I downed_pack.py --version <n> --clips <folder> --out <packs folder>/downed-<n>

--clips  every clip of clips.tsv on the game's skeleton, <name>.b-spline and <name>.bones_names
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row

Each clip is measured first. One that is not as long as its row says, that has more than one piece or that leaves the body
elsewhere is refused: the rows are the clips' lengths and ways, and the game's controller takes the body the clip's way.
"""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'motions'), str(HERE.parent / 'battery-hit')]
import downed_list  # noqa: E402
import make_pack as motions  # noqa: E402

PACK_ID = 'downed'
# the channels of object_movement that are the body's way in plan
RIGHT, AHEAD = 0, 2
METRES_OFF = 0.002


def faults(row, clip, names):
    """What makes a clip unfit for its row of clips.tsv."""
    end, moves = motions.way(clip, names)
    yield from motions.shape_faults(clip, end, row.ms)
    right, ahead = moves[-1][RIGHT], moves[-1][AHEAD]
    if abs(right - row.right) > METRES_OFF or abs(ahead - row.ahead) > METRES_OFF:
        yield f'it leaves the body {right:.3f} right and {ahead:.3f} ahead, its row says {row.right} and {row.ahead}'


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--version', required=True)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    motions.write(args.out, PACK_ID, args.version,
                  "The clips of a mission's fallen player and his helper: the fall, lying, the help and getting up. Only their "
                  'clip list (content-edit/downed-1.json) names them.',
                  motions.files_of(args.clips, downed_list.clips(), downed_list.CLIP_FOLDER, faults))


if __name__ == '__main__':
    main()
