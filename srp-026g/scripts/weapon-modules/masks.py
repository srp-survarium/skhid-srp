#!/usr/bin/env python3
"""The camouflage masks into a weapon-modules bundle (make_pack.sh, step 3).

usage: python3 -I masks.py <masks folder> <bundle> [<previous weapon-modules pack>]

<masks folder>  weapon_camo.py's out folder: textures/<texture>_aoac.dds and .options
<bundle>        port-modules' bundle: each mask is copied into its overlay and listed in its
                port-manifest.json, as the files the porter made are (pack from-bundle refuses a
                file the manifest does not list)
"""
import hashlib
import json
import shutil
import sys
from pathlib import Path


def add_file(bundle, manifest, path, source, origin):
    dst = bundle / 'overlay' / path
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, dst)
    data = dst.read_bytes()
    manifest['files'].append({'path': path, 'sha256': hashlib.sha256(data).hexdigest(),
                              'size': len(data), 'source': origin})


def keep_sources(bundle, manifest, source_pack):
    """Carry forward the published material maps and the source meshes needed by weapon-decal-uv."""
    if json.loads((source_pack / 'pack.json').read_text())['id'] != 'weapon-modules':
        raise ValueError(f'{source_pack}: expected a weapon-modules pack')
    for entry in manifest['files']:
        path = entry['path']
        if not path.endswith(('_fmap.dds', '_smap.dds')):
            continue
        source = source_pack / 'files' / path
        if source.is_file():
            data = source.read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            if entry['sha256'] != digest:
                (bundle / 'overlay' / path).write_bytes(data)
                entry.update(sha256=digest, size=len(data), source=f'{source_pack.name}/{path}')
                print(f'Kept {path} from {source_pack.name}')
    # Decal UVs replace the packed mesh at its path. Installed copies survive when a model
    # stops drawing that surface, so the decal pack still needs its original mesh to reproduce it.
    files = source_pack / 'files'
    for mesh in sorted((files / 'models/weapons/remodel_069').glob('*/*.skinned_model/render/*/converted_model')):
        if not (bundle / 'overlay' / mesh.relative_to(files)).exists():
            for src in (mesh, mesh.with_name('export_properties')):
                path = src.relative_to(files)
                if not (bundle / 'overlay' / path).exists():
                    add_file(bundle, manifest, path.as_posix(), src, source_pack.name)


def main():
    masks, bundle = Path(sys.argv[1]), Path(sys.argv[2])
    manifest = json.loads((bundle / 'port-manifest.json').read_text())
    if len(sys.argv) > 3:
        keep_sources(bundle, manifest, Path(sys.argv[3]))
    listed = {f['path'] for f in manifest['files']}
    added = 0
    for src in sorted(p for p in masks.rglob('*') if p.is_file()):
        path = src.relative_to(masks).as_posix()
        dst = bundle / 'overlay' / path
        assert path not in listed and not dst.exists(), f'{path}: the bundle has it'
        add_file(bundle, manifest, path, src, 'weapon_camo.py')
        added += 1
    (bundle / 'port-manifest.json').write_text(json.dumps(manifest, indent=2))
    print(f'{added} mask files into the bundle')


if __name__ == '__main__':
    main()
