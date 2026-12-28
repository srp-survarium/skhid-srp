#!/usr/bin/env python3
"""Make the four mono point sounds for Sense of Nature (#4218).

Run with --stock <extracted stock 0.26g files> --out <packs>/artefact-sense-mono-2
and ffmpeg with libvorbis on PATH. Add --check to reproduce the pack in memory
and compare it with an existing build, including the decoded RMS envelopes.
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
spec = importlib.util.spec_from_file_location('content_edit', scripts / 'content-edit/content_edit.py')
edit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(edit)

SAMPLES = {
    'artefact_appear_01': '3232a37e4d7fbae3c767abecc3e12d0dade45bd393268a07e1862172f78111f7',
    'artefact_appear_02': 'b5796bbf24db4abcdff07c9f648dcce02533691cce746bc3be90a219b4029ce9',
    'artefact_appear_distant_01': 'dcb0de6b950601a5b1b28750862f361b01ee99cd7a3a022cfe379c6aec9ac350',
    'artefact_appear_distant_02': 'd2a31f55e6387956d8cf83b3e02f1d265f51fde38f92ac1800569b1c7c6f40f8',
}


def build(stock):
    files = {}
    for name, digest in SAMPLES.items():
        src = stock / f'sounds/single/artefacts/default/{name}.high.ogg'
        data = src.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            sys.exit(f'{src}: stock recording changed')
        # Equally weighted mix. The native mono path supplies the direction
        # from the listener and proxy each tick, including across rooms.
        ogg = music.ffmpeg(['-v', 'error', '-i', 'pipe:0', '-af', 'pan=mono|c0=0.5*c0+0.5*c1',
                            '-c:a', 'libvorbis', '-q:a', '6', '-map_metadata', '-1', '-fflags', '+bitexact',
                            '-flags:a', '+bitexact', '-f', 'ogg', 'pipe:1'], data).stdout
        assert struct.unpack_from('<BI', ogg, ogg.index(b'\x01vorbis') + 11) == (1, music.RATE)
        path = f'sounds/single/artefacts/sense/{name}.high'
        files[path + '.ogg'] = ogg
        files[path + '.rms'] = music.rms_cache(ogg)
        # The porter validates each pack before the content edits run. Include
        # the 0.26g options here so every recording has its playback settings.
        options = bytearray(src.with_name(name + '.raw_options').read_bytes())
        edit.set_string(options, 'options/spl_preset', 'artefact_appear', 'artefact_sense')
        files[f'sounds/single/artefacts/sense/{name}.raw_options'] = options
    pack = {
        'format_version': 1, 'id': 'artefact-sense-mono', 'version': '2', 'target_build': '0.26g',
        'description': 'Sense of Nature point sounds for patch 111, mono close and distant recordings.',
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ['Made by srp-026g/scripts/artefact-sense/make_pack.py from stock 0.26g stereo recordings.'],
    }
    return {'pack.json': (json.dumps(pack, indent=2) + '\n').encode(),
            **{'files/' + path: data for path, data in files.items()}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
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
    print(f"{args.out}: {len(SAMPLES)} mono recordings with RMS, pack.json sha256 {hashlib.sha256(files['pack.json']).hexdigest()}")


if __name__ == '__main__':
    main()
