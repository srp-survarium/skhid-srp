"""The files of the 0.26g game, read in place from its archives, and of a folder of files laid over them.

    Archive(game, over=None).read(path) -> bytes

`game` is the game's folder with resources.db and its patches: the highest patch that has a file has it. `over` is a
folder of files at their game paths, which comes before all of them.
"""
import glob
import struct
import sys
from pathlib import Path

PACKED = 0x10
NOT_A_FILE = 0x1900          # folders' own records
LINK = 0x200
ROOT = 952


def _record_start(flags):
    """How far before its name's record a file's size and place stand."""
    for bit, far in ((8, ROOT), (1, 16), (0x300, 8), (0x800, 0), (0x1000, 16)):
        if flags & bit:
            return far
    if flags & 0x40:
        return 48 if flags & PACKED else 40
    return 32 if flags & PACKED else 24


def _index(path):
    """{file: (volume, flags, size, place, place in the index or None)} of one volume."""
    sys.setrecursionlimit(5000)
    with open(path, 'rb') as volume:
        head = volume.read(24)
        if not head.startswith(b'little-endian'):
            raise ValueError(f'{path}: not an archive')
        _, size = struct.unpack_from('<II', head, 16)
        table = volume.read(size)

    def long(at):
        return struct.unpack_from('<Q', table, at)[0]

    def entry(node):
        flags = struct.unpack_from('<H', table, node + 48)[0]
        if flags & LINK:
            target = long(node - 8)
            if not target:
                return None
            node, flags = target, struct.unpack_from('<H', table, target + 48)[0]
        if flags & NOT_A_FILE:
            return None
        at = node - _record_start(flags)
        length, place = struct.unpack_from('<I', table, at)[0], long(at + 8)
        inside = long(at + 24) if flags & 0x40 else None
        return (path, flags, length, place, None if inside is None else table[inside:inside + length])

    files = {}
    folders = [(long(64) or ROOT, '')]
    while folders:
        folder, prefix = folders.pop()
        child = long(folder - 16)
        while child:
            flags = struct.unpack_from('<H', table, child + 48)[0]
            name = table[child + 51:table.index(0, child + 51)].decode('latin1')
            name = f'{prefix}/{name}' if prefix else name
            if flags & 1:
                folders.append((child, name))
            else:
                found = entry(child)
                if found:
                    files[name] = found
            child = long(child + 24)
    return files


class Archive:
    def __init__(self, game, over=None):
        base = Path(game) / 'resources.db'
        patches = sorted(glob.glob(f'{base}.patch_*'), key=lambda name: int(name.rsplit('_', 1)[1]))
        self.files = {}
        for volume in [str(base), *patches]:
            self.files.update(_index(volume))
        self.over = Path(over) if over else None

    def has(self, name):
        return name in self.files or bool(self.over and (self.over / name).is_file())

    def read(self, name):
        if self.over and (self.over / name).is_file():
            return (self.over / name).read_bytes()
        volume, flags, size, place, inside = self.files[name]
        if flags & PACKED:
            raise ValueError(f'{name}: packed, which nothing here reads')
        if inside is not None:
            return inside
        with open(volume, 'rb') as opened:
            opened.seek(place)
            return opened.read(size)
