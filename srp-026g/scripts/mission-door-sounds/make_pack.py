#!/usr/bin/env python3
"""Make the two mono sounds of a mission's doors (exe patch 614).

Run with --stock <extracted stock 0.26g files> --out <packs>/mission-door-sounds-2
and ffmpeg with libvorbis on PATH. Add --check to reproduce the pack in memory
and compare it with an existing build.

The game pans no stereo recording, so the stock takes would sound from nowhere. Each is mixed to mono in equal parts,
given back the mean level that the mix loses (the two channels differ), and has its stock playback options. The sound
begins as the leaf sets off, and the leaf is open or shut a second later: a take whose loud part comes after that has
its front cut off.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

scripts = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('music_pack', scripts / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)

# the pack's name of a take: the stock recording, its digest, the dB that its mix is under its two channels and the
# seconds cut off its front (the opening's loudest is 1.7 s into the stock take)
TAKES = {
    'opens': ('door_upstairs_01', '8c5fcc98032eda49d43a5c80f1666995f63a18641356bfd33cc588cf800b1366', 2.2, 1.2),
    'shuts': ('door_closed', '1c791cc32c3da988bf2e2fd986e4a0e4126cf4ff2be0b3017b9cdfeaa79a73c5', 1.3, 0.0),
}
# A cut take comes in over so long, seconds, so that it does not begin with a click.
FADE_S = 0.02


def build(stock):
    files = {}
    for take, (name, digest, gain, cut) in TAKES.items():
        source = stock / f'sounds/single/scapes/level_02/{name}'
        data = source.with_name(name + '.high.ogg').read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            sys.exit(f'{source}: stock recording changed')
        filters = f'pan=mono|c0=0.5*c0+0.5*c1,volume={gain}dB'
        if cut:
            filters += f',atrim=start={cut},asetpts=PTS-STARTPTS,afade=t=in:d={FADE_S}'
        ogg = music.ffmpeg(['-v', 'error', '-i', 'pipe:0', '-af', filters,
                            '-c:a', 'libvorbis', '-q:a', '6', '-map_metadata', '-1', '-fflags', '+bitexact',
                            '-flags:a', '+bitexact', '-f', 'ogg', 'pipe:1'], data).stdout
        assert struct.unpack_from('<BI', ogg, ogg.index(b'\x01vorbis') + 11) == (1, music.RATE)
        path = f'sounds/single/props/mission_door_srp/{take}'
        files[path + '.high.ogg'] = ogg
        files[path + '.high.rms'] = music.rms_cache(ogg)
        files[path + '.raw_options'] = source.with_name(name + '.raw_options').read_bytes()
    pack = {
        'format_version': 1, 'id': 'mission-door-sounds', 'version': '2', 'target_build': '0.26g',
        'description': "A mission's door that opens and shuts (exe patch 614), mono.",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ['Made by srp-026g/scripts/mission-door-sounds/make_pack.py from stock 0.26g stereo recordings.'],
    }
    return {'pack.json': (json.dumps(pack, indent=2) + '\n').encode(),
            **{'files/' + path: data for path, data in files.items()}}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--stock', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    files = build(args.stock)
    if args.check:
        if not pack_manifest.reproduces(args.out, files):
            sys.exit(f'{args.out} differs from the regenerated pack')
    else:
        args.out.mkdir()
        for path, data in files.items():
            target = args.out / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        files['pack.json'] = pack_manifest.seal(args.out)
    print(f"{args.out}: {len(TAKES)} mono recordings, pack.json sha256 {hashlib.sha256(files['pack.json']).hexdigest()}")


if __name__ == '__main__':
    main()
