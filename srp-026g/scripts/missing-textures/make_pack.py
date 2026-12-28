#!/usr/bin/env python3
"""make_pack.py: the content pack of textures the live data names but no archive of 0.26g has,
taken from the Survarium build that has them (docs/notes/missing-textures.md).

usage: python3 -I make_pack.py --srp-game-data <program> --builds <folder> --out <packs folder>/missing-textures-<version>

--srp-game-data  srp-026g's srp-game-data (its `get` reads a build's resources.db)
--builds         the builds' archives: <folder>/<build>/<archive> as SOURCES names them
                 (/mnt/toshiba/surv-resources: 0.21d/resources.db, ...)
--out            the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
                 manifest's `pack` row (release/content.tsv)

Each file is the source build's own, byte for byte (pinned by its sha256), at the path the live
material names. Version 1 (#466, 2026-10-25) was never released; its folder stays as it is.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = 'missing-textures'
VERSION = '2'
URAN_21 = 'textures/fx/level_05_anomaly/uran_crystals/diffuse_small_smap'
URAN_PORT = 'textures/ported/v021d/fx/level_05_anomaly/uran_crystals/diffuse_small_smap'
# game path: (build, archive, the build's path, sha256, why)
SOURCES = {
    URAN_PORT + '.dds': ('0.21d', 'resources.db', URAN_21 + '.dds',
                         '335f9f155652ab17494a73016e04bca6dd4dcd29c4726aec801e0bae01711f87',
                         "the roughness map of the v0.21 maps' uranium crystals (level 5): 0.21d's material names it "
                         "beside the diffuse_small the port has, byte for byte; the port named 0.26g's uran_smap, "
                         "which no build has (missing-textures-1.json points it here)"),
    URAN_PORT + '.options': ('0.21d', 'resources.db', URAN_21 + '.options',
                             '068bad0e3a75fd45b4185b1d38c441ebbf8e38a8580e7ea8e9aa5ac5d6980291', ''),
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ap.add_argument('--srp-game-data', required=True)
    ap.add_argument('--builds', required=True)
    ap.add_argument('--out', required=True)
    a = ap.parse_args()
    out = Path(a.out)
    if out.exists():
        sys.exit(f'{out}: already there')
    by_archive = {}
    for path, (build, archive, source, _, _) in SOURCES.items():
        by_archive.setdefault((build, archive), []).append((path, source))
    got = {}
    with tempfile.TemporaryDirectory() as tmp:
        for (build, archive), paths in sorted(by_archive.items()):
            folder = Path(tmp) / build / archive
            subprocess.run([a.srp_game_data, 'get', '--db', str(Path(a.builds) / build / archive), '--out', str(folder)]
                           + [source for _, source in paths], check=True, stdout=subprocess.DEVNULL)
            for path, source in paths:
                got[path] = (folder / source).read_bytes()
    operations, notes = [], []
    for path in sorted(SOURCES):
        build, archive, source, want, why = SOURCES[path]
        data = got[path]
        if sha256(data) != want:
            sys.exit(f'{source} of {build}/{archive}: sha256 {sha256(data)}, not {want}')
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        operations.append({'op': 'add_file', 'path': path})
        if why:
            notes.append(f'{path}: {build} ({archive}, {source}): {why}')
    manifest = {'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
                'description': 'textures the live data names that no 0.26g archive has, from the Survarium build '
                               'that has them (srp-026g/scripts/missing-textures/make_pack.py)',
                'operations': operations, 'notes': notes}
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    pack_manifest.seal(out)
    print(f'pack {PACK_ID}@{VERSION}: {len(operations)} files; pack.json sha256 {sha256((out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
