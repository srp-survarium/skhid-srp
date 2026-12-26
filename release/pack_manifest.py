#!/usr/bin/env python3
"""A content pack's file list: the `files` of its pack.json, one row (path, sha256, size) for every
file of its folder but pack.json itself, so that two builds of a pack have two different pack.json
(and release/content.tsv's sha256 of it tells them apart) and a stale or half-copied folder is seen.

Every maker of a pack writes the list with seal(), after its last file; what lays a pack compares
the folder with it (differences()). A pack without the list was made before it and is accepted as it
is: a released pack is never rewritten.

    pack_manifest.py seal <pack folder> ...       write the list of a folder a maker outside this
                                                  tree has just written (it takes what is there)
    pack_manifest.py check <pack folder> ...      compare folders with their lists
    pack_manifest.py unlist <pack folder> ...     compare, then take the list out: the pack.json as
                                                  it was before lists, to reproduce a released one
    pack_manifest.py porter-view <pack> <folder>  the pack for resource-porter's vostok-port, whose
                                                  pack.json refuses fields it does not know

pack.json is written the same on every system: two-space JSON in ASCII, the maker's keys in the
maker's order, `files` last and sorted by path, one LF at the end.
"""
import hashlib
import json
import os
from pathlib import Path
import sys

MANIFEST = 'pack.json'
FILES = 'files'


class Mismatch(Exception):
    """A pack's folder is not what its list says; one line a file."""


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def file_sha256(file):
    digest = hashlib.sha256()
    with open(file, 'rb') as stream:
        while block := stream.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def encode(spec):
    return (json.dumps(spec, indent=2) + '\n').encode('ascii')


def without_list(spec):
    return {key: value for key, value in spec.items() if key != FILES}


def read_spec(folder):
    return json.loads((Path(folder) / MANIFEST).read_bytes())


def plain(data):
    """A pack.json's bytes as they would be without the list; unchanged when it has none."""
    spec = json.loads(data)
    return encode(without_list(spec)) if FILES in spec else data


def known_as(data, digest):
    """Whether `digest` is this pack.json's sha256: as it is, or, for a pin of a pack released
    before lists, without its list (a pack built again lists its files; the released one does not)."""
    return digest in (sha256(data), sha256(plain(data)))


def folder_files(folder):
    """{path: file} of every file under a pack's folder but its pack.json; paths with `/`."""
    folder = Path(folder)
    found = {}
    for at, _, names in os.walk(folder, followlinks=True):
        for name in names:
            file = Path(at) / name
            path = file.relative_to(folder).as_posix()
            if path != MANIFEST:
                found[path] = file
    return found


def seal(folder):
    """Writes the list of the folder's files into its pack.json; returns pack.json's new bytes."""
    spec = without_list(read_spec(folder))
    spec[FILES] = [{'path': path, 'sha256': file_sha256(file), 'size': file.stat().st_size}
                   for path, file in sorted(folder_files(folder).items())]
    data = encode(spec)
    (Path(folder) / MANIFEST).write_bytes(data)
    return data


def differences(folder, spec):
    """The lines that say how a pack's folder differs from its list (none: it is as listed), or
    None when its pack.json lists no files."""
    if FILES not in spec:
        return None
    name = f'pack {spec.get("id")}@{spec.get("version")} ({folder})'
    listed = {row['path']: row for row in spec[FILES]}
    if len(listed) != len(spec[FILES]):
        return [f'{name}: its list names a file twice']
    found = folder_files(folder)
    lines = []
    for path in sorted(listed.keys() | found.keys()):
        if path not in found:
            lines.append(f'{name}: {path} is missing')
        elif path not in listed:
            lines.append(f'{name}: {path} is extra, not in the pack\'s list')
        elif found[path].stat().st_size != listed[path]['size'] or file_sha256(found[path]) != listed[path]['sha256']:
            lines.append(f'{name}: {path} differs from the pack\'s list')
    return lines


def verify(folder):
    """Raises Mismatch when the folder is not as listed; False when there is no list."""
    lines = differences(folder, read_spec(folder))
    if lines:
        raise Mismatch('\n'.join(lines))
    return lines is not None


def unlisted_note(names):
    """The one line that says which packs were not compared."""
    return f'{len(names)} pack(s) with no file list (made before lists), files not compared: {", ".join(names)}'


def reproduces(folder, built):
    """True when the folder holds the files a maker built in memory ({path: bytes}, pack.json as
    the maker writes it, without a list), and is as its own list says if it has one."""
    folder = Path(folder)
    for path, data in built.items():
        found = (folder / path).read_bytes()
        if path == MANIFEST:
            found, data = plain(found), plain(data)
        if found != data:
            print(f'{path} differs from the pack as it is made now')
            return False
    verify(folder)
    return True


def unlist(folder):
    if verify(folder):
        file = Path(folder) / MANIFEST
        file.write_bytes(plain(file.read_bytes()))


def porter_view(folder, out):
    """`out`: the pack with links to its files and a pack.json that vostok-port reads."""
    folder, out = Path(folder), Path(out)
    verify(folder)
    out.mkdir()
    for entry in folder.iterdir():
        if entry.name != MANIFEST:
            (out / entry.name).symlink_to(entry.resolve())
    (out / MANIFEST).write_bytes(plain((folder / MANIFEST).read_bytes()))


def main(argv):
    command, folders = (argv[0], argv[1:]) if argv else (None, [])
    try:
        if command == 'porter-view' and len(folders) == 2:
            porter_view(*folders)
        elif command == 'seal' and folders:
            for folder in folders:
                print(f'{sha256(seal(folder))}  {folder}')
        elif command == 'unlist' and folders:
            for folder in folders:
                unlist(folder)
        elif command == 'check' and folders:
            unlisted, wrong = [], []
            for folder in folders:
                lines = differences(folder, read_spec(folder))
                if lines is None:
                    unlisted.append(str(folder))
                wrong += lines or []
            if unlisted:
                print(unlisted_note(unlisted))
            if wrong:
                raise Mismatch('\n'.join(wrong))
        else:
            sys.exit(__doc__)
    except Mismatch as mismatch:
        sys.exit(str(mismatch))


if __name__ == '__main__':
    main(sys.argv[1:])
