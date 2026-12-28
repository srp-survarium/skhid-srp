"""No model surface of the content is too large for the game to load (build_content.py).

As the game loads some meshes it sets arrays of one entry a triangle on its stack, 16 bytes a triangle of the stack's
1 MB. A mission's wrecked radio of 63,736 triangles in one surface overflowed it: the game ended as the map loaded.
The limit is under the largest surface of a placed static model among the game's own (a station of a ported level,
44,349), which it loads, with a margin: 40,000 take 640 KB of the stack, and the rest of the stack in use as a map
is loaded was measured at 18 KB. What is in use when a model is first shown in play is not measured yet.
"""
import struct

MOST_TRIANGLES = 40000
SURFACE_FILE = '/converted_model'
# A surface's file is chunks of (id, size, bytes); this one begins with the count of indices, three a triangle.
INDEX_CHUNK = 4


def triangles(data):
    """The triangles of a surface's file, or None when it has no index chunk."""
    at = 0
    while at + 8 <= len(data):
        kind, size = struct.unpack_from('<II', data, at)
        if size > len(data) - at - 8:
            break
        if kind == INDEX_CHUNK and size >= 4:
            return struct.unpack_from('<I', data, at + 8)[0] // 3
        at += 8 + size
    return None


def problems(surfaces):
    """One line for each unfit surface of `surfaces`, a mapping of path to bytes."""
    found = []
    for path, data in sorted(surfaces.items()):
        count = triangles(data)
        if count is None:
            found.append(f'{path}: its triangles cannot be read')
        elif count > MOST_TRIANGLES:
            found.append(f'{path}: {count:,} triangles, at most {MOST_TRIANGLES:,}: the game would overflow its stack')
    return found
