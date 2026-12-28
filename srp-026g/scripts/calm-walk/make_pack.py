#!/usr/bin/env python3
"""The content pack of the calm walk's clips (docs/notes/calm_walk.md).

    python3 -I make_pack.py --clips <folder> --out <packs folder>/calm-walk-<version>

--clips  the seven clips on the game's skeleton, <name>.b-spline and <name>.bones_names for each of calm_clips.CLIPS
--out    the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row

Each clip is measured first: its length, where its second piece begins and how far it takes the body. One that is not
what calm_clips.py says is refused, for the server moves the body by the same numbers.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'battery-hit')]
import calm_clips  # noqa: E402
import clips  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID, VERSION = 'calm-walk', '5'
FRAMES_OFF, METRES_OFF = 0.01, 0.001
ROOT_MOTION, FORWARD = 'object_movement', 2
PIECES = 'anim_intervals'


def measured(clip, names):
    """(frames, the second piece's first frame, metres forward) of a clip."""
    bones, _ = clips.parse_clip(clip)
    end = clips.clip_end(bones)
    way = bones[clips.parse_names(names).index(ROOT_MOTION)][FORWARD]
    events = clips.content.clip_parse(clip)[3]
    [(_, second_piece)] = [event['knots'] for event in events if event['name'] == PIECES]
    return end, second_piece, way.evaluate(end) - way.evaluate(0)


def pack_files(folder, in_game=calm_clips.CLIP_FOLDER):
    """The clips of `folder`, each measured, by the game paths that they get under `in_game`."""
    files = {}
    for name, want in calm_clips.CLIPS.items():
        clip, names = ((folder / f'{name}.{kind}').read_bytes() for kind in ('b-spline', 'bones_names'))
        frames, second_piece, metres = measured(clip, names)
        print(f'{name}: {frames:.4f} frames, the second piece at {second_piece:.4f}, {metres:.4f} m')
        if (abs(frames - want.frames) > FRAMES_OFF or abs(second_piece - want.second_piece) > FRAMES_OFF
                or abs(metres - want.metres) > METRES_OFF):
            sys.exit(f'{name}: not the clip calm_clips.py describes ({want})')
        files[f'{in_game}{name}.b-spline'] = clip
        files[f'{in_game}{name}.bones_names'] = names
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--version', default=VERSION)
    args = parser.parse_args()
    version = args.version
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    files = pack_files(args.clips)
    walks, jogs = (calm_clips.pace(calm_clips.CLIPS[name]) for name in ('walk', 'jog'))
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': version, 'target_build': '0.26g',
        'description': f'The clips of a man who walks calmly with a lowered weapon, {walks:.2f} m/s without a load: '
                       'standing, walking, setting off, stopping, turning on the spot to either side, and '
                       f'jogging at {jogs:.2f} m/s '
                       '(docs/notes/calm_walk.md). Only the calm clip list (content-edit/calm-walk-1.json) names them.',
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(manifest)
    manifest = pack_manifest.seal(args.out)
    print(f'pack\t{PACK_ID}@{version}\t{hashlib.sha256(manifest).hexdigest()}\t{pack["description"]}')


if __name__ == '__main__':
    main()
