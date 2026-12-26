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

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = 'motions'
FRAMES_A_SECOND = 30
MS_OFF, MOVES_OFF = 1, 0.001
# A clip with this behind its name is the twin of that clip for a man in bulky armour (mission_rule::twins).
TWIN = '_bulky'
ROOT_MOTION = 'object_movement'
PIECES = 'anim_intervals'


def way(clip, names):
    """A clip's last frame, and how it moves the body: from its first frame to any other, by the frame and the channel."""
    bones, _ = spline.parse_clip(clip)
    end = spline.clip_end(bones)
    root = bones[spline.parse_names(names).index(ROOT_MOTION)]
    return end, [[channel.evaluate(frame) - channel.evaluate(0) for channel in root[:6]] for frame in range(int(end) + 1)]


def shape_faults(clip, end, ms):
    """What makes a clip that ends at the frame `end` unfit for a row of so many ms, whether it moves the body or not."""
    length = end / FRAMES_A_SECOND * 1000
    if abs(length - ms) > MS_OFF:
        yield f'it is {length:.0f} ms long, its row says {ms}'
    if any(event['name'] == PIECES for event in spline.content.clip_parse(clip)[3]):
        yield 'it has more than one piece'


def faults(clip, names, ms):
    """What makes a clip of a row of so many ms unfit."""
    end, moves = way(clip, names)
    yield from shape_faults(clip, end, ms)
    moved = max(abs(value) for frame in moves for value in frame)
    if moved > MOVES_OFF:
        yield f'it moves the body ({moved:.3f})'


def source_of(folder, name):
    """The name whose files `folder` gives the clip `name`: a twin that has none yet is its plain clip."""
    if name.endswith(TWIN) and not (folder / f'{name}.b-spline').is_file():
        return name.removesuffix(TWIN)
    return name


def files_of(folder, rows, in_game, faults_of):
    """A pack's files by their game paths: the clip of each row from `folder`, which `faults_of(row, clip, names)` passes."""
    files, unfit = {}, []
    for row in rows:
        source = source_of(folder, row.name)
        clip, names = ((folder / f'{source}.{kind}').read_bytes() for kind in ('b-spline', 'bones_names'))
        unfit += [f'{row.name}: {fault}' for fault in faults_of(row, clip, names)]
        files[f'{in_game}{row.name}.b-spline'] = clip
        files[f'{in_game}{row.name}.bones_names'] = names
    if unfit:
        sys.exit('\n'.join(unfit))
    return files


def pack_files(folder):
    return files_of(folder, make_list.clips(), make_list.CLIP_FOLDER, lambda row, clip, names: faults(clip, names, row.ms))


def write(out, pack_id, version, description, files):
    """The pack's folder `out`, a new one, and its row for the manifest."""
    pack = {
        'format_version': 1, 'id': pack_id, 'version': version, 'target_build': '0.26g', 'description': description,
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    for path, data in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = (json.dumps(pack, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(manifest)
    manifest = pack_manifest.seal(out)
    print(f'pack\t{pack_id}@{version}\t{hashlib.sha256(manifest).hexdigest()}\t{description}')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--version', required=True)
    parser.add_argument('--clips', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    write(args.out, PACK_ID, args.version,
          "The clips of the motions that a mission's calm men can be told to play: gestures and poses with a weapon "
          "in the right hand (docs/notes/calm_walk.md). Only the motions' clip list (content-edit/motions-1.json) "
          'names them.', pack_files(args.clips))


if __name__ == '__main__':
    main()
