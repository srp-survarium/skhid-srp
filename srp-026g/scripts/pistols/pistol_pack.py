#!/usr/bin/env python3
"""The content pack of the clips of a man with a pistol (docs/notes/calm_walk.md).

    python3 -I pistol_pack.py --version <n> --clips <folder> --out <packs folder>/pistols-<n>

--clips  a folder for each family of pistols, in each the clips of the calm walk, of the motions and of the fallen player,
         <name>.b-spline and <name>.bones_names
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row

Each clip is measured by the same rule as the long gun's clip in whose place a man with a pistol plays it: the server
moves and times him by one set of numbers.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import families  # noqa: E402
import downed_list  # noqa: E402
import downed_pack  # noqa: E402
import make_list as motions  # noqa: E402
import make_pack as motions_pack  # noqa: E402

calm = families.of_calm_walk('make_pack')

PACK_ID = 'pistols'


def pack_files(folder):
    files = {}
    for family in families.FAMILIES:
        clips, in_game = folder / family, families.clip_folder(family)
        files |= calm.pack_files(clips, in_game)
        files |= motions_pack.files_of(clips, motions.clips(), in_game,
                                       lambda row, clip, names: motions_pack.faults(clip, names, row.ms))
        files |= motions_pack.files_of(clips, downed_list.clips(), in_game, downed_pack.faults)
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--version', required=True)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    motions_pack.write(args.out, PACK_ID, args.version,
                       "The clips of a man of a mission with a pistol: standing, walking, motions and the fallen player's. "
                       'Only their clip lists (content-edit/pistols-1.json) name them.', pack_files(args.clips))


if __name__ == '__main__':
    main()
