#!/usr/bin/env python3
"""content_edit.py: make a resources.db patch folder by editing game configs in place.

usage: python3 -I content_edit.py <edits.json | <table>.tsv> <live folder> <out folder> [--check] [--rows=<listing>]

<live folder>  the live game files, at their game paths (gameplay/items/...) or flattened as
               `dbgrab <server-game-data.db> get gameplay/ <dir>` writes them (gameplay__items__...).
               Take them from the live server game data, which holds the files the players' game
               mounts (stock resources.db with every offered patch over it).
<out folder>   gets every edited file at its game path, for `release/build-patch <out> <rev>`.
               Must not exist yet.
--check        edit in memory and report, write nothing.
--rows         of a table, only the rows a file names, a row a line (release/build: those changed since
               the last release); configs without a row, and rows not named, are not looked at.

A Vostok binary config has no header: the root value is at 0, every value is 24 bytes
(+0 data or the offset of its children, +8 offset of its name, +0x10 CRC32 of the name, +0x14 u16 type,
+0x16 u16 count), names and strings after the values. The game's lookup (0xF6B10 -> 0xF6D50)
binary-searches a table's children by name CRC and has no end check (srp-026g/docs/notes/replay_sur.md),
so the files are never re-made: every edit changes the fewest bytes possible and a renamed key's
table is re-sorted by CRC.

Edits (edits.json):
  "set":            [{"file", "path", "from", "to"}]   a number (float or int, its type kept); `from` must
                                                       be the live value (a stale base is refused); the
                                                       path's `name[i]` is item i of an indexed table
  "set_vector":     [{"file", "path", "from", "to"}]   a float2/3/4 (e.g. a model's `bounding_box/min`): `from` the
                                                       live components, `to` the new ones, in place
  "vertex_boxes":   [{"files" (glob on surfaces' export_properties)}]
                    each skinned surface's box becomes its converted_model vertices' box (declare
                    the converted_models in _inputs); its live box must be that box turned half a
                    turn about the up axis (-x, y, -z), as the exporters stored it (vertex_box)
  "set_bool":       [{"file", "path", "from", "to"}]   a native boolean; both values must be JSON booleans,
                                                       type and every other byte are preserved
  "rename_key":     [{"files" (glob on the game path), "table", "from", "to"}]
                    renames a key of the named table in every matching file that has it; the new name
                    is appended after the file's last byte, the table's children re-sorted by CRC
  "remove_key":     [{"files" (glob on the game path), "keys"}]
                    each key path (`parameters/arp`) taken out of every matching file that has it: its
                    table's later records move down in place, the count drops by 1; a key no matching
                    file has is refused
  "replace_string": [{"files", "from", "to"}]          every string value equal to `from`, appended: every
                                                       key's (a gun's `skeleton` too, when it names the same
                                                       path as its `model`); one key's is set_string
  "set_string":     [{"file", "path", "from", "to"}]   the one text at `path`: `from` must be the live
                                                       value (a stale base is refused), `to` appended
  "edit_text":      [{"file", "path", "from", "to"}]   in one text (UTF-8, as the localization tables
                                                       keep it), its one `from` becomes `to`
  "add_entry":      [{"files", "list", "after" | "at_end", "like", "values" | "copies", "only_if", "expected_files"}]
                    a new entry of the indexed table `list` (a lobby card's `ui_desc/props_list`, the
                    card lines' `ui_properties`) after the entry whose keys match `after` (with
                    "at_end": true instead, after its last entry: a project's new visuals, whose
                    last may have a twin), made like
                    the entry matching `like` with `values` set; a value "{a/b}" is that number of
                    the same file, a list of numbers a vector (a position), a list of vectors an
                    indexed table of vectors (a wire's points) made anew; a key of `values` may be a
                    path in the entry (`spawned_item/position`): the tables on its way are copied
                    anew, the like entry's own stay as they are; files without `only_if`, the table
                    or those entries are left alone, unless `expected_files` says how many files
                    must take the entry (a project's object: any other number is refused).
                    With "at_end": true, "copies" may replace "values" with a nonempty list of
                    such objects. The one matching template is copied once per object in order.
  "_inputs":        [{"files" (glob)}]               read-only dependencies supplied by release/build.
                    add_entry with reload_clip_ratio:true copies the empty/tactical hands-clip
                    duration ratio into prop_value, only for state 314. Declare its clips here.
  "retime_reload":  [{"files" (glob)}]               compile explicit reload_empty_time pairs after
                    weapon-stats.tsv. Private hands/item clips and event times follow the pair;
                    declare source .b-spline and .bones_names dependencies in _inputs.
                    shared_hands maps a weapon to the donor of all eight compiled hand clips.
  "derive_tactical_reload": [{"file", "frames", "cut", "blend", "hands_sha256", "item_sha256"}]
                    a one-clip reload in retime_reload: keep the empty clip and derive the tactical
                    hands and item from it. Replace the frames between the two cut points with a
                    smooth return lasting blend frames, dropping the sounds of the removed motion.
  "reload_commit":  [{"files" (glob)}]               each item reload clip of a magazine reload
                    (state 303, 311, 314) gets the `reload_commit` channel: one knot, domain 1, at
                    the clip's own seat sound (reload_seat: the last sound event of a magazine,
                    belt, shell or stripper going in), where client patch 205 counts the new
                    ammunition; a clip two guns read at two seats, or one without a seat sound,
                    stops it. After retime_reload (it reads the clips as they are); declare the
                    clips in _inputs (docs/notes/reload-commit.md). For imported clips with a
                    reload_commit already authored, authored pins the one expected frame per clip.
                    seat_aliases maps exact sound paths to their seat names on a shared animation.
  "append_entry":  [{"file", "list", "expected_count", "unique_key", "value" | "values"}]
                    append a new indexed record, refusing duplicate identities and stale counts;
                    a keyed list may leave the count out (`maps_dict`: the identity is the guard,
                    and a list adding rows before it shifts no count); "unique_key": null for a
                    list whose entries are known by their index (the game reads them by it: a
                    battery's `states`), the count check alone, required;
                    arrays in the new value are indexed tables, leaving existing records intact;
                    "files" and "expected_counts" (two lists, a count a file) in place of
                    "file" and "expected_count" append the same record to each file; with
                    "vectors": true a list of 2 to 4 numbers is a native vector (a position)
                    and [] an empty indexed table, as the game's own objects have them.
                    "values" appends a nonempty list of objects in order, checking the starting
                    count once and each identity against the table and all earlier additions.
  "add_key":        [{"file", "table", "key", "text"}] a new text of a localization table
  "add_value":      [{"files" (a list of game paths), "table" ("" the root), "key", "value"}]
                    a new key of the named table in each file, in its place by name CRC: a bool,
                    an int, a float (a number with a point), a text, a vector (a list of 2-4
                    numbers: a float2..float4, as a position), or an object (a named table of
                    those); a file that has the key already is refused. With "vectors": true, a
                    list of any other kind is an indexed table (of tables, say), as append_entry's.
                    With "indexed": true every list is an indexed table, including numeric lists.
                    "copy_of": {"file", "path"} in place of "value": that config's value, as the
                    rows above leave it, whole (its tables and types); declare the file in _inputs
  "remove_item":   [{"file", "path", "value"}]        the one item equal to `value` of an indexed table of
                                                       numbers (an item's `default_modifications`) or of
                                                       strings (a weapon's `death` animations); the
                                                       later items move down in place, the count drops by 1
  "promote_rolled_defaults": [{"categories", "from_top"}]
                    every item of those `items_dict` categories: each of its `default_modifications`
                    of a kind that rolls (a row of the kind with a drop weight, as the server's
                    Modification::rolls) weaker than that kind's `from_top`-th strongest row (1
                    the rarest: the rows by drop weight, commonest first, as the server and the
                    wiki order them) becomes it; a stronger one stays (it only raises);
                    kinds that never roll stay; applied as `set` edits, before them
  "append_item":    [{"file", "path", "value"}]        `value` after the items of the indexed table of
                                                       numbers or strings `path` (an item's
                                                       `default_modifications`), made like its first item;
                                                       a value the table holds already is refused; applied
                                                       after remove_item
  "copy":           [{"files", "from", "to"}]          every live file the glob matches (its path starts
                                                       with `from`) is also a new file at `to` + the rest
                                                       of its path, a path no live file has; applied first,
                                                       the globs below see the copies
  "part_sets":      [{"file", "key", "base", "slots", "modifications", "legacy"}]
                    A weapon's logical slots, part items and per-fit modification ids (scripts/weapon-parts).
                    Adds srp_module_sets/<key> to the dictionary and pairs the weapon with its parts.
                    Writes the same fits as non-rolling rows in MODIFICATIONS. A magazine can supply its
                    own capacity, reload times and clip bank. Declare MODIFICATIONS, the gun's config and
                    any clips to retime in _inputs. Historical ids in legacy are for conversion only.
  "set_value":      [{"files", "path", "value"}]
                    the value at `path` (a named key) of each of `files` made `value`, as add_value
                    makes one (an object a named table, a list an indexed one, a number its JSON
                    type: 1 an int, 1.0 a float), whatever it was (the one PPSh's states, 0.69d0's:
                    its clips, sounds and state types). Runs just after copy_entries, before
                    individual edits.
  "copy_entries":   [{"source", "files", "list", "where", "expected_count", "action"}]
                    take the matching records of a source list in order, preserving native types.
                    In each file's same list, "replace" fills exactly as many matching slots without
                    moving any neighbours. "append" requires no matches and puts them at the end.
                    Declare the source in _inputs. Runs just after copy, before individual edits.
  "localization":   "relative/path/to/tsv/folder"
                    compile every registered language from its complete TSV dictionary;
                    preserve all source keys, check formats and the native text buffer limit;
                    fill in the texts' numbers of the game data from the gameplay configs
                    (localization_026g.VALUE);
                    map each of srp's own texts (st_srp_*) to itself in the UI mapping of the
                    movies that read them (localization_026g.FLASH_MOVIES: each movie its
                    prefix's), after their rows, and in the lobby's the keys the game mode
                    configs name their maps by (MAP_NAMES_MOVIE).
  "scale":          [{"files", "path", "by"}]          the number at `path` of every matching file times
                                                       `by`, as a float (a matching file without it is
                                                       refused)
  "prefix_string":  [{"files", "key", "prefix"}]       every string value named `key` of the matching files
                                                       gets `prefix` in front, appended
  "set_entry":      [{"file", "list", "where", "from", "to", "as_float"?}]
                    the one entry of the indexed table `list` whose keys match `where`: each key of
                    `from` must hold that value, then takes the value in `to` (a number keeps its type,
                    but an int becomes a float with `as_float`; a string or a vector, a list of 2-4
                    numbers, is appended; an indexed table takes
                    the list given, made as append_entry makes one, so it may shrink or grow: a
                    skill's `modifiers`); a key of `from` and `to`
                    may be a path in the entry (`spawned_item/position`, `collision_geometries[0]/name`)
  "append_rows":    [{"file", "path", "rows"}]         append rows of strings to an indexed UI table
  "add_item":       [{"file", "list", "where", "key", "value"}]
                    the one entry of the indexed table `list` whose keys match `where`: its indexed
                    table `key` (a path in the entry) of strings or numbers gets `value` after its
                    items, made like its first item (an anomaly's `artefact_containers`); applied after
                    add_entry, before remove_entry
  "remove_entry":   [{"file", "list", "where"}]        the one entry of the indexed table `list` whose keys
                                                       match `where` taken out (a scene's object, model or
                                                       collision); the later entries move down in place, the
                                                       count drops by 1. Applied last: the paths of the edits
                                                       above are the live file's
  "sort_entries":   [{"file", "list", "key"}]          the entries of the indexed table `list` in ascending
                                                       order of their number `key` (equal ones keep their
                                                       order), the records moved in place; applied after
                                                       remove_entry, on a list no other edit of the file
                                                       touches. The game's items_dict reader
                                                       (items_dictionary_cook::on_configs_loaded 0x2C8FC2)
                                                       logs "old items dictionary format" for each id lower
                                                       than the one before it, then sorts the table itself
  "remove_lines":   [{"file", "lines"}]                a text file (startup.cfg) without those lines, each
                                                       one of its lines exactly once; the rest byte for byte
  "add_event_channel": [{"file", "from", "add"}]       an animation clip (`.b-spline`, not a config): `from`
                                                       is its live event channels, `add` one more after them,
                                                       each {"name", "type", "knots", "domains"}; the bone
                                                       tracks stay byte for byte (see clip_parse)
  "movement_sound_track": [{"file", "from", "to"}]     replace the sound channel of a movement loop;
                                                       frames, knots and domains at both ends are explicit;
                                                       a player_sound_events target keeps the native one.
  "rotate_clip": [{"files", "frames", "moved"}]        a looping clip started `frames` later (rotate_clip):
                                                       every `.b-spline` a glob (or a list of globs) matches (its `.bones_names` beside
                                                       it); `moved` each event knot the bones carried away
                                                       and the frame of the clip's own it is kept at,
                                                       [file, channel, carried to, kept at], exactly as the
                                                       tool gives them (a changed base fails)
  "scale_bone_motion": [{"files", "clips", "bone", "by"[, "anchor"]}]
                                                       every clip that a config of the glob `files` lists
                                                       at `clips` (`states/fire/animations`; a config
                                                       without it is not read): `bone`'s translation and
                                                       rotation `by` times as far from the clip's first
                                                       frame (anchor "first", the default) or its last
                                                       (anchor "last"), that frame and all else
                                                       byte for byte; a clip that is not in the live
                                                       folder or has no such bone stops it with its
                                                       name. Declare the clips in _inputs
  "make_held_flower": [{"files": ["four model resources"], "sha256": {"path": "hash"},
                        "source": "models/...model/", "output": "models/...held.model/", "minimum_y": 0.425}],
  "make_pose_clip": [{"files": ["clip.b-spline", "clip.bones_names"], "source_sha256", "names_sha256",
                       "output", "frames", "start", "end"}]
                    new full-pose animation pair, from a hash-pinned stock rig. `output` is a new
                    animations/ path without an extension; start/end map bone names to local XYZ
                    rotations in radians on the shortest continuous branch. Other channels keep
                    the source's zero-time pose. The clamped cubic eases in/out with zero endpoint
                    velocity; no events, no edits to stock clips. Not shipped: the carry's pose
                    source (scripts/artefact-carry/pose.json) runs it to compile its curves.
  "remove_faces":   [{"files": ["<mesh>/vertices", "<mesh>/indices", "<mesh>/face_data"], "faces"}]
                    a collision mesh (a model's collision or walker_collision) without the triangles
                    whose corners are `faces` (each three points of the vertices file, in model space,
                    within 0.0005 and in the file's order): indices and face_data lose them, the
                    vertices stay; a face not exactly one triangle is refused
  "set_bind_pose":  [{"file", "bones": {"<bone>": {"from": [x, y, z], "to": [x, y, z]}}}]
                    a skinned model's `render/bind_pose` with the named bones' rest positions set in
                    place: `from` must match the live position (within 1e-4), rotation, scale, bone
                    order and every other byte stay identical
  "files_from_repo": [{"source", "output", "sha256"}]
                    a new animations/ resource from a file of this repo (`source`, relative to
                    the edit list), its bytes pinned by `sha256`; a `.b-spline` must parse as a
                    clip. The battery swing's clips: scripts/battery-hit/make_clips.py writes
                    them from its keys, and checks them (`--check`)
  "runtime_vegetation": [{"files" (glob)}]             remove only .veg editor chunks 0x4d/0x4e;
                                                       preserve runtime positions/normals byte for byte;
                                                       reject unknown, duplicate or malformed chunks
  "require_headwear_bind": [{"file"}]                 verify the character config’s body_parts/bind_pose
                                                       names one of this list’s append_headwear_bind files
  "append_headwear_bind": [{"file"}]                   append the render-only Head copy to a native bind
  "rigid_headwear": [{"file", "vertices"[,            bind a checked Head/Neck surface to that render bone;
                       "allow_bones", "why"]}]         geometry, UVs and indices stay byte for byte;
                                                       allow_bones: this surface's other native bones
                                                       (indices), which then follow the head too
A table (<table>.tsv, see STATS): its cells are written into its configs, then their card lines.
`--dump-stats <table> <folder>` prints the table of the configs there.
A key of `where` may be a path in the entry too (`path[1]`: a modifier's target key).
In `where` (and set_entry's `from`) a float, or a vector (a position: a list of numbers), matches
within 0.0005, as the editor's text (`client_project.lua`) prints them; ints and strings exactly.
A copy is read back against the file it was copied from: byte for byte when nothing edits it.
New records and arrays are appended (arrays at 8-byte boundaries, as the files keep them); a table
that grows gets a new array and the old one stays, unreferenced.

Every edited file is read back with an independent walk: only the intended values, names and order
may differ from the live file (the check prints each difference).
"""
import decimal
import fnmatch
import json
import hashlib
import math
import os
import re
import struct
import sys
import zlib
from pathlib import Path

T_BOOL, T_INT, T_FLOAT, T_NAMED, T_INDEXED, T_STR = 0, 1, 2, 3, 4, 5
REC = struct.Struct('<QQIHH')


def rec(buf, off):
    return REC.unpack_from(buf, off)


def name_at(buf, off):
    return bytes(buf[off:buf.index(b'\0', off)])


def children(buf, off):
    data, _, _, t, cnt = rec(buf, off)
    assert t in (T_NAMED, T_INDEXED), 'not a table'
    return [data + 24 * i for i in range(cnt)]


def find(buf, path, off=0):
    """Offset of the value at a/b/c; `name[i]` is item i of an indexed table (states[0]/take_time);
    from the value at `off` (the root by default)."""
    for part in path.split('/'):
        name, *indices = part.split('[')
        if name or not indices:
            for c in children(buf, off):
                if name_at(buf, rec(buf, c)[1]) == name.encode():
                    off = c
                    break
            else:
                raise KeyError(path)
        for i in indices:
            items, i = children(buf, off), int(i.rstrip(']'))
            if rec(buf, off)[3] != T_INDEXED or i >= len(items):
                raise KeyError(path)
            off = items[i]
    return off


def walk(buf, off=0, path=''):
    """Every value as (path, type, value) in file order, names resolved; floats as bits."""
    out = []
    _walk(buf, rec(buf, off), path, out)
    return out


def _walk(buf, record, path, out):
    """Decode each record once, appending directly to the top-level result."""
    data, _, _, t, cnt = record
    if t in (T_NAMED, T_INDEXED):
        out.append((path, t, cnt))
        previous_crc = 0
        for i in range(cnt):
            child = REC.unpack_from(buf, data + REC.size * i)
            if t == T_NAMED:
                nm = name_at(buf, child[1])
                crc = child[2]
                assert zlib.crc32(nm) & 0xffffffff == crc, (path, nm)
                assert previous_crc <= crc, 'children not sorted by CRC at ' + (path or '/')
                previous_crc = crc
                _walk(buf, child, path + '/' + nm.decode(), out)
            else:
                _walk(buf, child, '%s[%d]' % (path, i), out)
    elif t == T_STR:
        out.append((path, t, bytes(buf[data:data + cnt - 1])))
    elif t in (T_BOOL, T_INT, T_FLOAT):
        out.append((path, t, data & 0xffffffff))
    else:
        out.append((path, t, bytes(buf[data:data + 4 * (t - 4)]) if t > 5 else data))


def as_number(t, raw):
    if t == T_FLOAT:
        return struct.unpack('<f', struct.pack('<I', raw))[0]
    if t == T_INT:
        return struct.unpack('<i', struct.pack('<I', raw))[0]
    raise TypeError('not a number')


def set_number(buf, path, frm, to, as_float=False):
    """An int value keeps its type unless `as_float` (the edit's "as_float": true) makes it a float:
    the game's reader takes either for a number (the same key is an int in some configs, a float in
    others), but a fraction is never silently cut to an int."""
    off = find(buf, path)
    data, idoff, crc, t, cnt = rec(buf, off)
    old = as_number(t, data & 0xffffffff)
    if abs(old - frm) > 1e-6:
        raise ValueError('%s is %r, not %r: the base is not the live data' % (path, old, frm))
    if t == T_INT and as_float:
        t = T_FLOAT
    if t == T_INT and to != int(to):
        raise ValueError('%s is an int; %r needs "as_float": true' % (path, to))
    raw = struct.unpack('<I', struct.pack('<f' if t == T_FLOAT else '<i', to if t == T_FLOAT else int(to)))[0]
    REC.pack_into(buf, off, (data & ~0xffffffff) | raw, idoff, crc, t, cnt)


def set_vector(buf, path, frm, to):
    """A native float2, float3 or float4, preserving its type and dimensions."""
    at, _, _, t, _ = rec(buf, find(buf, path))
    dimensions = {6: 2, 7: 3, 8: 4}.get(t)
    if dimensions is None or len(frm) != dimensions or len(to) != dimensions:
        raise TypeError('%s: a float2/3/4 and matching numbers each' % path)
    fmt = '<%df' % dimensions
    old = struct.unpack_from(fmt, buf, at)
    if any(abs(a - b) > 1e-6 for a, b in zip(old, frm)):
        raise ValueError('%s is %r, not %r: the base is not the live data' % (path, old, frm))
    struct.pack_into(fmt, buf, at, *to)


def vertex_box(buf, mesh):
    """A skinned surface's export_properties `buf` takes the box of its converted_model `mesh` (chunk 3:
    u32 size, u32 count, then `count` vertices of (size - 4) / count bytes, each from its position).
    The live box must be that box turned half a turn about the up axis (-x, y, -z), as the 0.26g and
    0.69d exporters stored it. The game bounds the surface by its box as stored, under the model's
    matrix (0x157EF0: the frustum and shadow-map culling, the hi-Z sphere), where the mesh is drawn
    unturned: a gun's turned box lies behind its grip."""
    chunk, size, count = struct.unpack_from('<III', mesh)
    if chunk != 3 or not count or (size - 4) % count or (size - 4) // count not in (36, 40, 44, 48):
        raise ValueError('not a skinned surface vertex chunk')
    stride = (size - 4) // count
    points = [struct.unpack_from('<3f', mesh, 12 + i * stride) for i in range(count)]
    lo = [min(p[k] for p in points) for k in range(3)]
    hi = [max(p[k] for p in points) for k in range(3)]
    set_vector(buf, 'bounding_box/min', [-hi[0], lo[1], -hi[2]], lo)
    set_vector(buf, 'bounding_box/max', [-lo[0], hi[1], -lo[2]], hi)


def set_bool(buf, path, frm, to):
    """Set a native boolean without interpreting it as an integer or changing its type."""
    if type(frm) is not bool or type(to) is not bool:
        raise TypeError('set_bool requires JSON booleans for from and to')
    off = find(buf, path)
    data, name, crc, kind, count = rec(buf, off)
    if kind != T_BOOL:
        raise TypeError('%s is not a boolean' % path)
    old = data & 0xffffffff
    if old not in (0, 1) or old != int(frm):
        raise ValueError('%s is %r, not %r: the base is not the live data' % (path, old, frm))
    REC.pack_into(buf, off, (data & ~0xffffffff) | int(to), name, crc, kind, count)


def append(buf, blob):
    off = len(buf)
    buf.extend(blob)
    return off


def rename_key(buf, table, frm, to):
    try:
        toff = find(buf, table)
    except KeyError:
        return False
    kids = children(buf, toff)
    hit = [c for c in kids if name_at(buf, rec(buf, c)[1]) == frm.encode()]
    if not hit:
        return False
    assert not any(name_at(buf, rec(buf, c)[1]) == to.encode() for c in kids), 'both names in ' + table
    noff = append(buf, to.encode() + b'\0')
    d, _, _, t, n = rec(buf, hit[0])
    REC.pack_into(buf, hit[0], d, noff, zlib.crc32(to.encode()) & 0xffffffff, t, n)
    recs = sorted((bytes(buf[c:c + 24]) for c in kids), key=lambda r: REC.unpack(r)[2])
    for c, r in zip(kids, recs):
        buf[c:c + 24] = r
    return True


def remove_key(buf, path):
    """The key at `path` taken out of its named table: the later records move down one place in the
    table's own array (the CRC order holds), its count drops by one. False when there is no such key."""
    table, _, key = path.rpartition('/')
    try:
        toff = find(buf, table) if table else 0
    except KeyError:
        return False
    if rec(buf, toff)[3] != T_NAMED:
        return False
    kids = children(buf, toff)
    hit = [i for i, c in enumerate(kids) if name_at(buf, rec(buf, c)[1]) == key.encode()]
    if not hit:
        return False
    for dst, src in zip(kids[hit[0]:], kids[hit[0] + 1:]):
        buf[dst:dst + 24] = buf[src:src + 24]
    d, i, crc, t, cnt = rec(buf, toff)
    REC.pack_into(buf, toff, d, i, crc, t, cnt - 1)
    return True


def value_offsets(buf, off=0):
    """Every value's offset, the root first."""
    out = [off]
    t = rec(buf, off)[3]
    if t in (T_NAMED, T_INDEXED):
        for c in children(buf, off):
            out += value_offsets(buf, c)
    return out


def replace_string(buf, frm, to):
    n = 0
    noff = None
    for off in value_offsets(buf):
        d, i, c, t, cnt = rec(buf, off)
        if t == T_STR and bytes(buf[d:d + cnt - 1]) == frm.encode():
            if noff is None:
                noff = append(buf, to.encode() + b'\0')
            REC.pack_into(buf, off, noff, i, c, t, len(to.encode()) + 1)
            n += 1
    return n


def set_string(buf, path, frm, to):
    """The text at `path`: `frm`, the live value (a stale base is refused), becomes `to`, appended.
    Nothing else changes, other keys holding the same text neither."""
    off = find(buf, path)
    d, i, c, t, cnt = rec(buf, off)
    if t != T_STR:
        raise ValueError('%s is not a text' % path)
    old = bytes(buf[d:d + cnt - 1]).decode()
    if old != frm:
        raise ValueError('%s is %r, not %r: the base is not the live data' % (path, old, frm))
    REC.pack_into(buf, off, append(buf, to.encode() + b'\0'), i, c, t, len(to.encode()) + 1)


def edit_text(buf, path, frm, to):
    """A text (a description in a localization table): its one `frm` becomes `to`, the new text
    appended. A text without `frm`, or with it twice, is refused."""
    off = find(buf, path)
    d, i, c, t, cnt = rec(buf, off)
    if t != T_STR:
        raise ValueError('%s is not a text' % path)
    old = bytes(buf[d:d + cnt - 1])
    if old.count(frm.encode()) != 1:
        raise ValueError('%s has %r %d times, not once: the base is not the live data'
                         % (path, frm, old.count(frm.encode())))
    new = old.replace(frm.encode(), to.encode())
    REC.pack_into(buf, off, append(buf, new + b'\0'), i, c, t, len(new) + 1)


def append_array(buf, recs):
    """24-byte records appended at an 8-byte boundary, as the game's files keep their arrays."""
    buf.extend(bytes(-len(buf) % 8))
    return append(buf, b''.join(recs))


def child(buf, table_off, name):
    for c in children(buf, table_off):
        if name_at(buf, rec(buf, c)[1]) == name.encode():
            return c
    return None


def value_of(buf, off):
    d, _, _, t, cnt = rec(buf, off)
    if t == T_STR:
        return bytes(buf[d:d + cnt - 1]).decode()
    if t > T_STR:
        return list(struct.unpack('<%df' % (t - 4), bytes(buf[d:d + 4 * (t - 4)])))
    return as_number(t, d & 0xffffffff) if t != T_BOOL else d & 1


def same(got, want):
    """A float or a vector within 0.0005 of `want` (the editor prints three decimals); else equal."""
    if isinstance(got, list):
        return isinstance(want, list) and len(got) == len(want) and all(same(g, w) for g, w in zip(got, want))
    if isinstance(got, float) and isinstance(want, (int, float)) and not isinstance(want, bool):
        return abs(got - want) <= 5e-4
    return got == want


def entry_value(buf, entry, path):
    """A match key missing from an entry never matches."""
    try:
        off = find(buf, path, entry)
    except (KeyError, AssertionError):
        return None
    return value_of(buf, off)


def matches(buf, entry, want):
    """Whether each key of `want`, a path in the entry (`id`, `path[1]`), holds its value."""
    for k, v in want.items():
        got = entry_value(buf, entry, k)
        if got is None or not same(got, v):
            return False
    return True


def weight_text(v):
    """A weight as the cards write it: one decimal, half up, of the value to 3 decimals (0.25 -> 0.3)."""
    return str(decimal.Decimal(repr(round(v, 3))).quantize(decimal.Decimal('0.1'), decimal.ROUND_HALF_UP))


def number_text(v):
    """A number as the game's cards write it: 50, 0.45, 3.167."""
    return str(int(v)) if v == int(v) else '%g' % v


def filled(buf, text):
    """`{a/b}` in a value: that number of the same file, as the game's cards write numbers."""
    if not (isinstance(text, str) and text.startswith('{') and text.endswith('}')):
        return text
    return number_text(value_of(buf, find(buf, text[1:-1])))


def entry_rows(edit, single, batch):
    """A single entry or an explicit batch, never an implicit merge of adjacent edits."""
    if (single in edit) == (batch in edit):
        raise ValueError(f'{edit["list"]}: give exactly one of {single} and {batch}')
    if single in edit:
        if not isinstance(edit[single], dict):
            raise ValueError(f'{edit["list"]}: expected an object in {single}')
        return [edit[single]]
    rows = edit[batch]
    if not isinstance(rows, list) or not rows or not all(isinstance(row, dict) for row in rows):
        raise ValueError(f'{edit["list"]}: expected a nonempty list of objects in {batch}')
    return rows


def insert_records(buf, table, at, rows, record, check=None):
    """Grow one indexed array once. Write the first payload before its array to preserve
    the byte layout of single-entry edits. Publish each count only after its record is
    complete so substitutions can read the previous entries. Check the packed
    array before committing the change."""
    original = rec(buf, table)
    data, name, crc, kind, count = original
    if kind != T_INDEXED or not rows or count + len(rows) > 65535:
        raise ValueError(f'cannot insert {len(rows)} entries into table of type {kind}, count {count}')
    before = len(buf)
    try:
        first = record(rows[0])
        split = data + at * REC.size
        start = append_array(buf, [buf[data:split], first, bytes((len(rows) - 1) * REC.size),
                                   buf[split:data + count * REC.size]])
        REC.pack_into(buf, table, start, name, crc, kind, count + 1)
        for i, row in enumerate(rows[1:], 1):
            pos = start + (at + i) * REC.size
            buf[pos:pos + REC.size] = record(row)
            REC.pack_into(buf, table, start, name, crc, kind, count + i + 1)
        if check is not None:
            check()
    except Exception:
        # A bad later row must not leave the earlier ones reachable.
        del buf[before:]
        REC.pack_into(buf, table, *original)
        raise
    return at


def add_entry(buf, path, after, like, values):
    return add_entries(buf, path, after, like, [values])


def add_entries(buf, path, after, like, copies):
    """Copy the matching entry's keys, types and order. Return the first new index
    or None for a missing list, template or anchor. Only appends may be batched."""
    if after is not None and len(copies) != 1:
        raise ValueError(f'{path}: copies require at_end')
    try:
        lst = find(buf, path)
    except KeyError:
        return None
    kids = children(buf, lst)
    at = [len(kids) - 1] if after is None else [i for i, e in enumerate(kids) if matches(buf, e, after)]
    model = [e for e in kids if matches(buf, e, like)]
    if not at or not model:
        return None
    assert len(at) == 1 and len(model) == 1, (path, after, like)

    def clone(values):
        for key in values:
            try:
                find(buf, key, model[0])
            except KeyError:
                raise AssertionError(('a key the model entry lacks', path, key))
        _, i, crc, t, cnt = rec(buf, model[0])
        return REC.pack(copied_table(buf, model[0], values, path), i, crc, t, cnt)

    return insert_records(buf, lst, at[0] + 1, copies, clone)


def copied_table(buf, table, values, path):
    """A new array of the records of the table at `table`, the keys of `values` set; a key `a/b` (or
    `a[0]/b`) sets b in a copy of the table a. Every nested table gets its own records:
    the native loader (0xF6D00) relocates each reachable record in place, so sharing
    an unchanged subtree would relocate it twice. Strings/vector payloads may be
    shared: only their owning records are mutated. Returns the array's offset."""
    recs = []
    named = rec(buf, table)[3] == T_NAMED
    for k, c in enumerate(children(buf, table)):
        d, i, crc, t, cnt = rec(buf, c)
        name = name_at(buf, i).decode() if named else '[%d]' % k
        subs = {key[len(name):].lstrip('/'): v for key, v in values.items()
                if key.startswith(name + '/') or key.startswith(name + '[')}
        if subs:
            if name in values:
                raise ValueError('%s: %s is set and has keys set' % (path, name))
            recs.append(REC.pack(copied_table(buf, c, subs, path), i, crc, t, cnt))
            continue
        if name in values:
            v = filled(buf, values[name])
            if t == T_INDEXED:
                items = children(buf, c)
                if not items or not isinstance(v, list) or not all(isinstance(x, list) for x in v):
                    raise ValueError('%s: %s takes a list of vectors' % (path, name))
                _, ii, icrc, it, icnt = rec(buf, items[0])
                if it <= T_STR or any(len(x) != it - 4 for x in v):
                    raise ValueError('%s: %s holds vectors of %d numbers' % (path, name, it - 4))
                d = append_array(buf, [REC.pack(append(buf, struct.pack('<%df' % len(x), *x)), ii, icrc, it, icnt)
                                       for x in v])
                cnt = len(v)
            elif t > T_STR:
                if not isinstance(v, list) or len(v) != t - 4:
                    raise ValueError('%s: %s takes %d numbers' % (path, name, t - 4))
                d = append(buf, struct.pack('<%df' % len(v), *v))
            elif t == T_STR:
                v = v.encode()
                d, cnt = append(buf, v + b'\0'), len(v) + 1
            elif t == T_INT:
                if v != int(v):
                    raise ValueError('%s: %s is an int; %r is not' % (path, name, v))
                d = (d & ~0xffffffff) | (int(v) & 0xffffffff)
            elif t == T_FLOAT:
                d = (d & ~0xffffffff) | struct.unpack('<I', struct.pack('<f', v))[0]
            else:
                d = (d & ~0xffffffff) | (1 if v else 0)
        elif t in (T_NAMED, T_INDEXED):
            d = copied_table(buf, c, {}, path)
        recs.append(REC.pack(d, i, crc, t, cnt))
    return append_array(buf, recs)


def insert_values(buf, toff, values):
    """Keys of the named table at `toff`, each value_record's of its value, put in all at once in
    their places by name CRC (one new array)."""
    assert rec(buf, toff)[3] == T_NAMED, 'not a named table'
    kids = [bytes(buf[c:c + 24]) for c in children(buf, toff)]
    taken = {REC.unpack(r)[2] for r in kids}
    new = []
    for key, value in values:
        record = value_record(buf, append(buf, key.encode() + b'\0'), key, value)
        crc = REC.unpack(record)[2]
        if crc in taken:
            raise ValueError('%s: its CRC is taken' % key)
        taken.add(crc)
        new.append(record)
    d, i, c, ty, cnt = rec(buf, toff)
    REC.pack_into(buf, toff, append_array(buf, sorted(kids + new, key=lambda r: REC.unpack(r)[2])), i, c, ty,
                  cnt + len(new))


def retime_magazine(source, stem, bank, timing, files, clips):
    """Use a scratch config so the gun keeps its default animations.

    The drum's tactical and empty tracks have different speed ratios. Compile
    them once, with the seat events. All views share the same two hand tracks.
    """
    work = bytearray(source)
    for key in ('reload_time', 'reload_empty_time'):
        path = 'parameters/' + key
        set_number(work, path, number_at(work, path), timing[key], as_float=True)
    for key, names in [('user_animations', bank['hands']), ('animations', bank['item'])]:
        if len(names) != 2:
            raise ValueError(f'{stem}: expected a tactical and an empty clip for {key}')
        for i, off in enumerate(children(work, find(work, 'states/reload/' + key))):
            edit_text(work, f'states/reload/{key}[{i}]', value_of(work, off), 'resources/' + names[i % 2])
    assets, _ = retime_reload(work, stem, lambda p: Path(files[p]).read_bytes())
    for name, seat in reload_commit_seats(work, assets.__getitem__).items():
        assets[name] = bytearray(assets[name])
        commit_reload(assets[name], seat)
    folder = 'animations/single/weapons/srp_reload/' + stem
    for i in range(2, 8):
        for suffix in ('.bones_names', '.b-spline'):
            if assets.pop(f'{folder}/hands_{i}{suffix}') != assets[f'{folder}/hands_{i % 2}{suffix}']:
                raise ValueError(f'{stem}: views disagree about the drum reload')
    if set(assets) & (set(files) | set(clips)):
        raise ValueError('conflicting magazine clips for ' + stem)
    clips.update(assets)
    return {name: [f'{folder}/{name}_{i}' for i in range(2)] for name in ('hands', 'item')}


def part_modification(spec, slot, link, source, files, clips):
    """The dictionary's fit and the corresponding hidden global modification."""
    part, base = link['part'], spec['base']
    fit = {'part': part, 'id': link['id']}
    modifiers = [{'path': ['data'], 'type': 3, 'value': [f"srp_part_{slot['slot']}", part]}]
    if slot['slot'] == 7:
        capacity = number_at(source, 'parameters/magazine_capacity')
        size = link.get('capacity', capacity)
        if not 1 <= size <= 255:
            raise ValueError(f'{part}: invalid magazine capacity {size}')
        if size != capacity or 'reload_time' in link:
            tactical = number_at(source, 'parameters/reload_time')
            empty = number_at(source, 'parameters/reload_empty_time')
            if 'reload_time' in link:
                reload, reload_empty = link['reload_time'], link['reload_empty_time']
                factor = reload / tactical
            else:
                factor = 1 + spec['reload_by_size'] * (size / capacity - 1)
                reload, reload_empty = (round(t * factor, 6) for t in (tactical, empty or tactical))
            if not all(math.isfinite(x) and x > 0 for x in (reload, reload_empty, factor)):
                raise ValueError(f'{part}: invalid reload duration')
            fit.update(capacity=size, reload_time=float(reload), reload_empty_time=float(reload_empty))
            if size != capacity:
                modifiers.append({'path': ['parameters', 'magazine_capacity'], 'type': 0, 'value': size})
            # A multiplier on reload_time would add to rolls on that key.
            # The state applies this factor after the stock cook has applied the rolls.
            modifiers.append({'path': ['parameters'], 'type': 3, 'value': ['srp_reload_factor', factor]})
        if link.get('paired'):
            modifiers.append({'path': ['data'], 'type': 3, 'value': ['srp_paired_mag', 1]})
        bank = link.get('clips')
        if 'retime' in link:
            bank = retime_magazine(source, f'wpn_{base}_mag_{part}', link['retime'], fit, files, clips)
        if bank:
            for field, names in [('user_animations', bank['hands']), ('animations', bank['item'])]:
                count = len(children(source, find(source, 'states/reload/' + field)))
                if not names or count % len(names):
                    raise ValueError(f'{part}: {len(names)} reload clips for {count} places')
                for i in range(count):
                    name = names[i % len(names)]
                    modifiers.append({'path': ['states', 'reload', field, i], 'type': 0,
                                      'value': 'resources/' + name})
    elif link.keys() - {'part', 'id'}:
        raise ValueError(f'{part}: magazine settings on a non-magazine')
    # A non-rolling type of its own. The movie recognizes it by modification id.
    mask = '0' * 58 + '1'
    row = {'id': fit['id'], 'srp_part': part, 'srp_base': base, 'drop_weight': 0.0,
           'type_mask': mask, 'type_requirements_mask': mask, 'lobby_info': {},
           'ui_desc': {'name': slot['label'], 'icon': 0,
                       'props_list': [{'prop_id': 203, 'prop_value': str(part)}]},
           'modifiers': modifiers}
    return fit, row


def part_sets(edits, files, buf, bufs, added, grown, clips):
    """Compile the sets, base/part compatibility and stock modifications together."""
    sets = edits.get('part_sets', [])
    if not sets:
        return
    d = buf(DICTIONARY)
    mods = buf(MODIFICATIONS)
    items = {value_of(d, find(d, 'dict_id', r)): value_of(d, find(d, 'cfg_name', r))
             for r in children(d, find(d, 'items_dict'))}
    pairs = find(d, 'items_compatibility')
    have = {(value_of(d, find(d, 'first_item', r)), value_of(d, find(d, 'second_item', r)))
            for r in children(d, pairs)}
    new, tables = [], {}
    for spec in sets:
        key, base, slots = spec['key'], spec['base'], spec['slots']
        if spec['file'] != DICTIONARY or key in tables or not 1 <= len(slots) <= 5:
            raise ValueError(f'part_sets: invalid set {key}')
        source = bufs[items[base]] if items[base] in bufs else Path(files[items[base]]).read_bytes()
        places = {part: slot for slot in slots for part in slot['parts']}
        links = spec['modifications']
        if (len(places) != sum(len(s['parts']) for s in slots) or len(places) != len(links)
                or set(places) != {m['part'] for m in links} or set(places) - items.keys()
                or len({s['slot'] for s in slots}) != len(slots)):
            raise ValueError(f'part_sets: unmatched parts for {key}')
        for old in spec.get('legacy', []):
            if (old['id'] in items or not old['parts'] or set(old['parts']) - places.keys()
                    or len({places[p]['slot'] for p in old['parts']}) != len(old['parts'])):
                raise ValueError(f'part_sets: invalid retired id {old["id"]} for {key}')
        fits = []
        for link in links:
            part = link['part']
            fit, row = part_modification(spec, places[part], link, source, files, clips)
            at = append_entry(mods, 'modifications', None, 'id', row)
            added.setdefault(MODIFICATIONS, []).append(f'/modifications[{at}]')
            fits.append(fit)
            if (base, part) not in have and (part, base) not in have:
                new.append((f'compatibility_{part}{base:05d}', {'first_item': base, 'second_item': part}))
        tables[key] = {k: spec[k] for k in ('base', 'slots', 'legacy', 'bodies') if spec.get(k)}
        tables[key]['modifications'] = fits
    grown.setdefault(MODIFICATIONS, {})['/modifications'] = sum(len(t['modifications']) for t in tables.values())
    if new:
        insert_values(d, pairs, new)
        added.setdefault(DICTIONARY, []).extend('/items_compatibility/' + name for name, _ in new)
        grown.setdefault(DICTIONARY, {}).setdefault('/items_compatibility', 0)
        grown[DICTIONARY]['/items_compatibility'] += len(new)
    try:
        table = find(d, 'srp_module_sets')
    except KeyError:
        insert_value(d, 0, 'srp_module_sets', as_table(tables))
        added.setdefault(DICTIONARY, []).append('/srp_module_sets')
        grown.setdefault(DICTIONARY, {}).setdefault('', 0)
        grown[DICTIONARY][''] += 1
    else:
        insert_values(d, table, [(key, as_table(value)) for key, value in tables.items()])
        added.setdefault(DICTIONARY, []).extend('/srp_module_sets/' + key for key in tables)
        grown.setdefault(DICTIONARY, {})['/srp_module_sets'] = len(tables)
    print(f'part sets: {len(tables)} weapons, {len(new)} new compatibility pairs')


def add_key(buf, table, key, text):
    """A new text `key` of the named table `table`, in its place by name CRC."""
    toff = find(buf, table)
    kids = [bytes(buf[c:c + 24]) for c in children(buf, toff)]
    crc = zlib.crc32(key.encode()) & 0xffffffff
    assert all(REC.unpack(r)[2] != crc for r in kids), (table, key, 'its CRC is taken')
    name = append(buf, key.encode() + b'\0')
    t = text.encode()
    new = sorted(kids + [REC.pack(append(buf, t + b'\0'), name, crc, T_STR, len(t) + 1)],
                 key=lambda r: REC.unpack(r)[2])
    d, i, c, ty, cnt = rec(buf, toff)
    REC.pack_into(buf, toff, append_array(buf, new), i, c, ty, cnt + 1)


class EmptyList:
    """An empty indexed table (an empty dict is an empty named one)."""


def value_record(buf, name_off, key, value):
    """A 24-byte record of `value` named `key` (its name at `name_off`); a table's children and
    texts are appended."""
    crc = zlib.crc32(key.encode()) & 0xffffffff
    if isinstance(value, EmptyList):
        return REC.pack(0, name_off, crc, T_INDEXED, 0)
    if isinstance(value, dict) and value and all(isinstance(k, int) for k in value):
        if sorted(value) != list(range(len(value))):
            raise ValueError('%s: items %s, not 0 to %d' % (key, sorted(value), len(value) - 1))
        empty = append(buf, b'\0')
        kids = [value_record(buf, empty, '', value[k]) for k in range(len(value))]
        return REC.pack(append_array(buf, kids), name_off, crc, T_INDEXED, len(kids))
    if isinstance(value, dict):
        kids = sorted((value_record(buf, append(buf, k.encode() + b'\0'), k, v) for k, v in value.items()),
                      key=lambda r: REC.unpack(r)[2])
        return REC.pack(append_array(buf, kids) if kids else 0, name_off, crc, T_NAMED, len(kids))
    if isinstance(value, bool):
        return REC.pack(int(value), name_off, crc, T_BOOL, 4)
    if isinstance(value, int):
        return REC.pack(value & 0xffffffff, name_off, crc, T_INT, 4)
    if isinstance(value, float):
        return REC.pack(struct.unpack('<I', struct.pack('<f', value))[0], name_off, crc, T_FLOAT, 4)
    if isinstance(value, list):
        if not 2 <= len(value) <= 4 or not all(isinstance(x, (int, float)) and not isinstance(x, bool)
                                              for x in value):
            raise ValueError('%s: a vector is a list of 2 to 4 numbers, not %r' % (key, value))
        floats = struct.pack('<%df' % len(value), *value)
        return REC.pack(append(buf, floats), name_off, crc, T_INDEXED + len(value), len(floats))
    text = value.encode()
    return REC.pack(append(buf, text + b'\0'), name_off, crc, T_STR, len(text) + 1)


def subtree(buf, off):
    """The value at `off` as value_record takes it: an indexed table a dict of its items by index, a
    named one by name, a native vector a list, every number and text its type kept."""
    d, _, _, t, cnt = rec(buf, off)
    if t == T_INDEXED:
        return {i: subtree(buf, c) for i, c in enumerate(children(buf, off))} if cnt else EmptyList()
    if t == T_NAMED:
        return {name_at(buf, rec(buf, c)[1]).decode(): subtree(buf, c) for c in children(buf, off)}
    if t == T_BOOL:
        return bool(d & 1)
    return value_of(buf, off)


def number_at(buf, path):
    """The number at `path`, None when there is no such key."""
    try:
        return value_of(buf, find(buf, path))
    except KeyError:
        return None


def set_value(buf, path, value):
    """The value at `path` made `value` (add_value's JSON): the record in its place (its name, the
    table's order), what it holds appended."""
    off, name = find(buf, path), path.rpartition('/')[2]
    if '[' in name:
        raise ValueError('%s: set_value takes a named key' % path)
    buf[off:off + 24] = value_record(buf, rec(buf, off)[1], name, as_table(value))


def add_value(buf, table, key, value):
    """A new key of the named table `table` ('' the root), in its place by name CRC."""
    insert_value(buf, find(buf, table) if table else 0, key, value)


def insert_value(buf, toff, key, value):
    """A new key of the named table at `toff`, in its place by name CRC."""
    assert rec(buf, toff)[3] == T_NAMED, (key, 'not in a named table')
    kids = [bytes(buf[c:c + 24]) for c in children(buf, toff)]
    crc = zlib.crc32(key.encode()) & 0xffffffff
    assert all(REC.unpack(r)[2] != crc for r in kids), (key, 'its CRC is taken')
    record = value_record(buf, append(buf, key.encode() + b'\0'), key, value)
    new = sorted(kids + [record], key=lambda r: REC.unpack(r)[2])
    d, i, c, ty, cnt = rec(buf, toff)
    REC.pack_into(buf, toff, append_array(buf, new), i, c, ty, cnt + 1)


def as_table(value, vectors=False):
    """A JSON value for value_record: a list an indexed table; with `vectors`, a list of 2 to 4
    numbers a native vector and an empty list an empty indexed table."""
    if vectors and isinstance(value, list):
        if not value:
            return EmptyList()
        if 2 <= len(value) <= 4 and all(isinstance(x, (int, float)) and not isinstance(x, bool) for x in value):
            return value
    if isinstance(value, list):
        return {i: as_table(item, vectors) for i, item in enumerate(value)}
    if isinstance(value, dict):
        return {key: as_table(item, vectors) for key, item in value.items()}
    return value


def append_entry(buf, path, expected_count, unique_key, value, vectors=False):
    return append_entries(buf, path, expected_count, unique_key, [value], vectors)


def append_entries(buf, path, expected_count, unique_key, values, vectors=False):
    """Append new records, refusing duplicate identities and stale counts (`expected_count` None:
    any count, only with a `unique_key`).

    New JSON lists are indexed tables; with `vectors`, a list of 2 to 4 numbers is a native vector
    and an empty list an empty indexed table. This operation never replaces an existing value, so
    existing native vectors and scalar types stay intact.
    """
    off = find(buf, path)
    _, _, _, kind, count = rec(buf, off)
    if expected_count is None and unique_key is None:
        raise ValueError(f'{path}: a list known by index needs its expected_count')
    if kind != T_INDEXED or expected_count not in (None, count):
        raise ValueError(f'{path}: expected indexed table of {expected_count}, got {kind}/{count}')

    def encode(value):
        if not isinstance(value, dict):
            raise ValueError(f'{path}: a new entry is a table')
        if unique_key is not None and unique_key not in value:
            raise ValueError(f'{path}: new entry must have {unique_key}')
        return value_record(buf, 0, '', as_table(value, vectors))

    def check_keys():
        # Compare both sides as stored. Distinct JSON numbers can become
        # identical float32s. Most large batches have exact string keys.
        names, numbers = set(), []
        for i, entry in enumerate(children(buf, off)):
            key = entry_value(buf, entry, unique_key)
            if key is None:
                if i >= count:
                    raise ValueError(f'{path}: new entry must have {unique_key}')
                continue
            if isinstance(key, str):
                duplicate = i >= count and key in names
                names.add(key)
            else:
                duplicate = i >= count and any(same(old, key) for old in numbers)
                numbers.append(key)
            if duplicate:
                raise ValueError(f'{path}: duplicate {unique_key}={key}')

    return insert_records(buf, off, count, values, encode, check_keys if unique_key is not None else None)


def copy_entries(buf, source, path, where, expected_count, action):
    """Keep object indices stable when taking a group of records from another config."""
    def selected(data, off):
        if rec(data, off)[3] != T_INDEXED:
            raise ValueError(f'{path}: expected an indexed table')
        return [i for i, c in enumerate(children(data, off)) if matches(data, c, where)]

    if not where or expected_count <= 0 or action not in ('replace', 'append'):
        raise ValueError(f'{path}: need a filter, a positive count and replace or append')
    src, dst = find(source, path), find(buf, path)
    take, slots = selected(source, src), selected(buf, dst)
    want = expected_count if action == 'replace' else 0
    if len(take) != expected_count or len(slots) != want:
        raise ValueError(f'{path}: {where} matched {len(take)} source and {len(slots)} target entries, '
                         f'expected {expected_count} and {want}')
    source_items = children(source, src)
    entries = [source_items[i] for i in take]
    records = [value_record(buf, 0, '', subtree(source, c)) for c in entries]
    targets = children(buf, dst)
    if action == 'append':
        slots = range(len(targets), len(targets) + len(records))
        existing = [bytes(buf[c:c + 24]) for c in targets]
        _, name, crc, kind, count = rec(buf, dst)
        REC.pack_into(buf, dst, append_array(buf, existing + records), name, crc, kind, count + len(records))
        targets = children(buf, dst)
    else:
        for i, record in zip(slots, records):
            buf[targets[i]:targets[i] + 24] = record
    for i, c in zip(slots, entries):
        if walk(buf, targets[i]) != walk(source, c):
            raise ValueError(f'{path}[{i}]: copied record differs from its source')
    return slots


def items_of(buf, path):
    """The items of an indexed table of numbers or strings, as numbers and (UTF-8) strings."""
    off = find(buf, path)
    if rec(buf, off)[3] != T_INDEXED:
        raise ValueError('%s is not an indexed table' % path)
    items = []
    for c in children(buf, off):
        d, _, _, t, cnt = rec(buf, c)
        if t in (T_INT, T_FLOAT):
            items.append(as_number(t, d & 0xffffffff))
        elif t == T_STR:
            items.append(bytes(buf[d:d + cnt - 1]).decode())
        else:
            raise ValueError('%s holds an item that is neither a number nor a string' % path)
    return items


def remove_item(buf, path, value):
    """The one item equal to `value` of the indexed table of numbers or strings `path` taken out: the later
    items' records move down one place in the table's own array, its count drops by one (the last
    record stays, unreferenced). A value the table holds not exactly once is refused."""
    items = items_of(buf, path)
    if items.count(value) != 1:
        raise ValueError('%s holds %r %d times, not once: the base is not the live data'
                         % (path, value, items.count(value)))
    off = find(buf, path)
    kids = children(buf, off)
    at = items.index(value)
    for dst, src in zip(kids[at:], kids[at + 1:]):
        buf[dst:dst + 24] = buf[src:src + 24]
    d, i, crc, t, cnt = rec(buf, off)
    REC.pack_into(buf, off, d, i, crc, t, cnt - 1)


def append_item(buf, path, value):
    """`value` after the items of the indexed table of numbers or strings `path`, a record like its
    first item; the table's records move to a new array with it. A value the table holds already is
    refused (a stale base, or a second bonus of one modification)."""
    items = items_of(buf, path)
    if value in items:
        raise ValueError('%s holds %r already' % (path, value))
    off = find(buf, path)
    kids = children(buf, off)
    if not kids:
        raise ValueError('%s has no item to make the new one like' % path)
    _, ii, icrc, it, icnt = rec(buf, kids[0])
    if it == T_STR and isinstance(value, str):
        text = value.encode()
        new = REC.pack(append(buf, text + b'\0'), ii, icrc, it, len(text) + 1)
    elif it == T_INT and isinstance(value, int) and not isinstance(value, bool):
        new = REC.pack(value & 0xffffffff, ii, icrc, it, icnt)
    elif it == T_FLOAT and isinstance(value, (int, float)) and not isinstance(value, bool):
        new = REC.pack(struct.unpack('<I', struct.pack('<f', value))[0], ii, icrc, it, icnt)
    else:
        raise ValueError('%s holds items of type %d, not %r' % (path, it, value))
    old = [bytes(buf[c:c + 24]) for c in kids]
    d, i, crc, t, cnt = rec(buf, off)
    REC.pack_into(buf, off, append_array(buf, old + [new]), i, crc, t, cnt + 1)


DICTIONARY = 'gameplay/db_static_dictionaries'
MODIFICATIONS = 'gameplay/items/modifications/modifications.options'


def rolled_strengths(mods):
    """For each kind (type_mask's set character) that rolls, its rolling rows' ids by drop weight,
    commonest first (then by id), as the server's Modification::rolls and its order have them."""
    rows = {}
    for i, _ in enumerate(children(mods, find(mods, 'modifications'))):
        at = 'modifications[%d]' % i
        weight = value_of(mods, find(mods, at + '/drop_weight'))
        if weight > 0:
            kind = value_of(mods, find(mods, at + '/type_mask')).index('1')
            rows.setdefault(kind, []).append((-weight, value_of(mods, find(mods, at + '/id'))))
    return {kind: [i for _, i in sorted(r)] for kind, r in rows.items()}


def promoted_defaults(read, categories, from_top):
    """The `set` edits of promote_rolled_defaults: (file, path, from, to) for each default of a
    rolling kind of an item of `categories` weaker than that kind's `from_top`-th strongest row
    (it only raises: a default at that strength or stronger stays)."""
    mods = read(MODIFICATIONS)
    kinds = {}
    for i, _ in enumerate(children(mods, find(mods, 'modifications'))):
        at = 'modifications[%d]' % i
        kinds[value_of(mods, find(mods, at + '/id'))] = value_of(mods, find(mods, at + '/type_mask')).index('1')
    strengths = rolled_strengths(mods)
    dictionary = read(DICTIONARY)
    edits = []
    for i, _ in enumerate(children(dictionary, find(dictionary, 'items_dict'))):
        at = 'items_dict[%d]' % i
        if value_of(dictionary, find(dictionary, at + '/item_category')) not in categories:
            continue
        cfg = value_of(dictionary, find(dictionary, at + '/cfg_name'))
        item = read(cfg)
        try:
            defaults = items_of(item, 'default_modifications')
        except KeyError:
            continue
        for j, mid in enumerate(defaults):
            ranked = strengths.get(kinds.get(mid))
            if not ranked:
                continue
            at = max(0, len(ranked) - from_top)
            # Strength is the place in `ranked` (commonest first); a row of the kind that never
            # rolls has no place, and is set like a weaker one.
            if mid not in ranked or ranked.index(mid) < at:
                edits.append((cfg, 'default_modifications[%d]' % j, mid, ranked[at]))
    return edits


def prop_text(buf, prop_id):
    """The `ui_desc/props_list` text of line `prop_id`, None when the config has no such line."""
    try:
        lines = children(buf, find(buf, 'ui_desc/props_list'))
    except KeyError:
        return None
    for entry in lines:
        if value_of(buf, find(buf, 'prop_id', entry)) == prop_id:
            return value_of(buf, find(buf, 'prop_value', entry))
    return None


def shifted(path, lst, at):
    """A path of the file before an entry was put at `at` of the table `lst`, after it."""
    head = lst + '['
    if not path.startswith(head):
        return path
    k, rest = path[len(head):].split(']', 1)
    return '%s%d]%s' % (head, int(k) + (int(k) >= at), rest)


def set_prop(buf, prop_id, frm, to):
    """The lobby card's text of a stat: `ui_desc/props_list` entry `prop_id` (1 damage x100, 3 armour
    piercing x100, 4 rate of fire, ...), its `prop_value` string; the card shows this text, it does not
    compute it from `parameters`. Returns the changed value's path."""
    lst = find(buf, 'ui_desc/props_list')
    for i, entry in enumerate(children(buf, lst)):
        kids = {name_at(buf, rec(buf, c)[1]): c for c in children(buf, entry)}
        d, _, _, t, _ = rec(buf, kids[b'prop_id'])
        if as_number(t, d & 0xffffffff) != prop_id:
            continue
        off = kids[b'prop_value']
        d, i2, c, t, cnt = rec(buf, off)
        old = bytes(buf[d:d + cnt - 1]).decode()
        if old != frm:
            raise ValueError('prop %d says %r, not %r: the base is not the live data' % (prop_id, old, frm))
        noff = append(buf, to.encode() + bytes(1))
        REC.pack_into(buf, off, noff, i2, c, t, len(to.encode()) + 1)
        return '/ui_desc/props_list[%d]/prop_value' % i
    raise KeyError('prop %d' % prop_id)


# Weapon card lines (ui_desc/props_list) that show a config value: prop_id: (key path, factor).
WEAPON_CARD = {
    1: ('parameters/bullet_damage', 100), 2: ('dispersion/base_dispersion', 1),
    3: ('parameters/bullet_pierce', 100), 24: ('parameters/min_damage_distance', 1),
    105: ('parameters/movement_speed_modifier', 1), 132: ('parameters/stopping_power', 100),
    133: ('parameters/aim_time', 1), 134: ('parameters/magazine_capacity', 1),
    138: ('parameters/reload_time', 1), 139: ('parameters/max_damage_distance', 1),
    140: ('parameters/min_damage_distance', 1), 141: ('parameters/min_damage_amount', 1),
    142: ('parameters/show_time', 1), 143: ('parameters/hide_time', 1),
    144: ('parameters/aim_zoom_factor', 1), 145: ('parameters/stamina_damage', 1),
    146: ('recoil/min_top_recoil', 1), 147: ('recoil/max_top_recoil', 1),
    148: ('recoil/min_left_recoil', 1), 149: ('recoil/max_left_recoil', 1),
    150: ('recoil/min_right_recoil', 1), 151: ('recoil/max_right_recoil', 1),
    152: ('dispersion/from_the_hip_multiplier', 1), 153: ('dispersion/one_shoot_dispersion_amount', 1),
    154: ('dispersion/speed_of_aiming', 1), 155: ('dispersion/growth_speed', 1),
    156: ('breath_vibration/base_horizontal_amplitude', 1), 157: ('breath_vibration/base_vertical_amplitude', 1),
    158: ('breath_vibration/base_period', 1), 159: ('dispersion/max_dispersion', 1),
    160: ('parameters/chamber_a_round_time', 1), 161: ('ui_desc/combat_log_icon', 1),
}


# A weapon card's lines in their order (weapon-stats.tsv writes every one): the stock ones, the kill
# feed icon, the details from 160 down to 138, the tactical reload's ratio, the movement.
WEAPON_CARD_ORDER = (1, 3, 133, 132, 2, 24, 4, 134, 15, 161, *range(160, 137, -1), 162, 105)


def weapon_card(buf, read_clip=None):
    """{prop_id: text} of the weapon config `buf`'s card lines (WEAPON_CARD, 4 the rate of fire, 15 the
    weight), None for one whose key it lacks: the card has no such line. With `read_clip` (a game
    path's bytes) also 162, the empty reload's duration over the tactical one (reload_clip_ratio: a
    state-314 reload of two clips; the lobby scales 138 by it), else the card's own 162 stands."""
    def number(path):
        try:
            return value_of(buf, find(buf, path))
        except KeyError:
            return None
    out = {p: None if number(k) is None else number_text(number(k) * times)
           for p, (k, times) in WEAPON_CARD.items()}
    rpm, chamber = number('parameters/rounds_per_minute'), number('parameters/chamber_a_round_time')
    # the stock cards count a bolt or pump gun's chambering in its rate of fire
    out[4] = None if rpm is None else number_text(
        rpm if chamber is None else math.floor(60 / (chamber + 60 / rpm) + 1e-3))
    out[15] = None if number('parameters/weight') is None else weight_text(number('parameters/weight'))
    if read_clip is not None:
        ratio = reload_clip_ratio(buf, read_clip)
        out[162] = None if ratio is None or out[138] is None else format(ratio, '.9g')
    return out


def ammo_card(buf):
    """{prop_id: text} of an ammo card: 21 damage (every pellet) x100, 22 piercing x100, 16 rounds a clip,
    15 a clip's weight, 163 the muzzle speed, 164 the range x100, 165 the pellets a shot, 176 the
    minimum damage x100. A round with different range factors uses 204 and 205 instead of 164.
    Of exe patch 342's keys (round-bonuses.md) 192 the wall penetration share and
    191 the chambering speed, 1 / k - 1 (the gloves' 191: the time / (1 + it)). The lobby's Alt takes a
    weapon's stats with the kit's round from these lines (alt-weapon-stats.md), so a factor a round
    changes needs its line (ammo-cards-1.json): one that differs from none without it, or a line
    without its key, is refused, as are the factors no line carries (k_power, dispersion,
    k_stamina_damage) other than 1."""
    def number(path):
        return value_of(buf, find(buf, path))

    def optional(path):
        try:
            return number(path)
        except KeyError:
            return None
    lines = {21: number_text(number('data/k_damage') * number('data/buck_shot') * 100),
             22: number_text(number('data/k_arp') * 100), 16: number_text(number('parameters/clip_size')),
             15: weight_text(number('parameters/clip_weight')),
             163: number_text(number('data/muzzle_speed')),
             164: number_text(round(number('data/k_max_damage_distance') * 100, 4)),
             165: number_text(number('data/buck_shot')),
             176: number_text(round(number('data/k_min_damage_amount') * 100, 4))}
    wall, chamber = optional('data/srp_wall_pierce'), optional('data/srp_chamber_time_k')
    if wall is not None:
        lines[192] = number_text(round(wall, 6))
    if chamber is not None:
        lines[191] = number_text(round(1 / chamber - 1, 6))
    near, far = number('data/k_max_damage_distance'), number('data/k_min_damage_distance')
    separate = [prop_text(buf, prop_id) is not None for prop_id in (204, 205)]
    if any(separate):
        if not all(separate) or prop_text(buf, 164) is not None:
            raise ValueError('separate ammo ranges require both 204 and 205 and no shared range 164')
        lines[204] = lines.pop(164)
        lines[205] = number_text(round(far * 100, 4))
    elif near != far:
        raise ValueError('different ammo range factors require card lines 204 and 205')
    for path in ('data/k_power', 'data/dispersion', 'data/k_stamina_damage'):
        if optional(path) not in (None, 1):
            raise ValueError('%s %g: no card line carries it to the lobby' % (path, optional(path)))
    for prop_id, none in ((164, '100'), (176, '100'), (191, None), (192, None)):
        if prop_text(buf, prop_id) is None and lines.get(prop_id) not in (None, none):
            raise ValueError('card line %d (%s) missing: ammo-cards-1.json gives it' % (prop_id, lines[prop_id]))
        if prop_text(buf, prop_id) is not None and prop_id not in lines:
            raise ValueError('card line %d without its key' % prop_id)
    return lines


def throwable_card(buf):
    """{prop_id: text} of a grenade's or a trap's card (throwable-cards-1): 1 the damage x100 on each
    body it hits (a grenade's at the centre on each of its splash bodies, a trap's on the foot), 3 its
    piercing x100, 15 the weight; a grenade's 132 stopping power x100, 167 stamina damage, 23 radius,
    168 fuse (s) and 169 throw speed (m/s); a trap's 170 defuse time (s)."""
    def number(path):
        try:
            return value_of(buf, find(buf, path))
        except KeyError:
            return None

    def text(path, times=1):
        return number_text(round(number(path) * times, 4))
    out = {15: weight_text(number('parameters/weight'))}
    if number('data/splash_max_damage') is not None:
        out.update({1: text('data/splash_max_damage', 100), 3: text('data/splash_pierce', 100),
                    132: text('data/stopping_power', 100), 167: text('data/stamina_damage'),
                    23: text('data/splash_radius'), 168: text('data/ttl_ms', 0.001),
                    169: text('data/throw_power')})
    if number('data/damage_parameters[0]/amount') is not None:
        out.update({1: text('data/damage_parameters[0]/amount', 100),
                    3: text('data/damage_parameters[0]/armor_piercing', 100), 170: text('data/defuse_time')})
    return out


class Derived(str):
    """A column's key path whose cell code makes: `read(buf, value)` the cell of the value there,
    `write(buf, value, cell)` -> (walk paths under it written, its list items taken out)."""
    def __new__(cls, path, read, write):
        self = super().__new__(cls, path)
        self.read, self.write = read, write
        return self


BODY = ('body', 'back', 'front', 'head', 'brain', 'face', 'right_leg', 'left_leg', 'right_hip', 'left_hip',
        'right_foot', 'left_foot', 'right_arm', 'left_arm', 'right_forearm', 'left_forearm', 'right_hand', 'left_hand')
# A modification's kind: the keys its modifiers change. A kind of one key is its path.
MODIFIER_KINDS = {
    'damage_distance': ['parameters/min_damage_distance', 'parameters/max_damage_distance'],
    'recoil': ['recoil/%s_%s_recoil' % (m, side) for side in ('left', 'right', 'top') for m in ('max', 'min')],
    'armor': ['hit_params/%s/hit_types/%s/armor' % (p, t) for p in BODY + ('pain',)
              for t in ('ranged', 'explosive', 'slash', 'blunt')],
    'ano_armor': ['hit_params/%s/hit_types/%s/armor' % (p, t) for p, types in
                  [(p, ('radiation', 'shock', 'fire', 'toxic')) for p in BODY] +
                  [('pain', ('shock', 'fire')), ('infection', ('toxic', 'radiation'))] for t in types],
    'mask_ano_armor': ['hit_params/face/hit_types/%s/armor' % t for t in ('toxic', 'radiation', 'fire', 'shock')],
}


def modifier_paths(buf, modifiers):
    return ['/'.join(cell_text(buf, o) for _, o in resolve(buf, 'path[*]', m)) for m in children(buf, modifiers)]


def modifier_kind(buf, modifiers):
    paths = modifier_paths(buf, modifiers)
    if len(paths) == 1:
        return paths[0]
    kinds = [k for k, v in MODIFIER_KINDS.items() if sorted(v) == sorted(paths)]
    return kinds[0] if kinds else '(%d keys of no kind)' % len(paths)


def set_modifier_kind(buf, modifiers, kind):
    """The modifiers become one a key of the kind, in its order: the first ones kept in place, their path
    texts set where they differ, the rest taken out (later ones move down, the count drops)."""
    want = MODIFIER_KINDS.get(kind, [kind] if '/' in kind else None)
    items = children(buf, modifiers)
    if want is None or len(want) > len(items):
        raise ValueError('modifier kind %r: no such kind, or more keys than the %d modifiers' % (kind, len(items)))
    written = []
    for i, path in enumerate(want):
        parts = resolve(buf, 'path[*]', items[i])
        if len(parts) != len(path.split('/')):
            raise ValueError('modifier kind %r: %s is not as deep as modifier %d' % (kind, path, i))
        for (at, o), part in zip(parts, path.split('/')):
            if cell_text(buf, o) != part:
                write_cell(buf, o, part)
                written.append('[%d]%s' % (i, at))
    gone = ['[%d]' % i for i in range(len(want), len(items))]
    for _ in gone:
        kids = children(buf, modifiers)
        for dst, src in zip(kids[len(want):], kids[len(want) + 1:]):
            buf[dst:dst + 24] = buf[src:src + 24]
        d, i, crc, t, cnt = rec(buf, modifiers)
        REC.pack_into(buf, modifiers, d, i, crc, t, cnt - 1)
    return written, gone


def armour_values(group):
    """The armour values of one group of a hit_params table, in its order: `armor` the physical hit
    types (ranged, slash, explosive) of every part but the back and the forearms, `back` and `arms`
    theirs, `ano` the anomalous types of every part."""
    def values(buf, hit_params):
        for part in children(buf, hit_params):
            name = name_at(buf, rec(buf, part)[1]).decode()
            own = 'back' if name == 'back' else 'arms' if 'forearm' in name else 'armor'
            for kind in children(buf, find(buf, 'hit_types', part)):
                physical = name_at(buf, rec(buf, kind)[1]) in (b'ranged', b'slash', b'explosive')
                if (group == own) if physical else group == 'ano':
                    at = '/%s/hit_types/%s/armor' % (name, name_at(buf, rec(buf, kind)[1]).decode())
                    yield at, find(buf, 'armor', kind)

    def read(buf, hit_params):
        return '|'.join(sorted({cell_text(buf, o) for _, o in values(buf, hit_params)}))

    def write(buf, hit_params, cell):
        out = [at for at, o in values(buf, hit_params) if not same_cell(cell, cell_text(buf, o))]
        for at, o in list(values(buf, hit_params)):
            if not same_cell(cell, cell_text(buf, o)):
                write_cell(buf, o, cell)
        return out, []
    return Derived('hit_params', read, write)


# The card's armour zones (armour-zones-1): each one's card property and its hit boxes, as the
# character's hit_targets place them (docs/notes/hand-kill.md): the arms are the forearm boxes, the
# hands the arm boxes, the legs the hip boxes.
ARMOUR_ZONES = ((194, ('front',)), (195, ('back',)), (196, ('right_forearm', 'left_forearm')),
                (197, ('right_arm', 'left_arm')), (198, ('right_hip', 'left_hip')),
                (199, ('right_foot', 'left_foot')), (200, ('brain',)), (201, ('face',)))


def armour_zones(buf):
    """{zone property: bullet armour x100 text} of each zone the piece's hit_params cover."""
    out = {}
    for prop, boxes in ARMOUR_ZONES:
        values = {cell_text(buf, o) for box in boxes
                  for _, o in resolve(buf, 'hit_params/%s/hit_types/ranged/armor' % box)}
        if len(values) > 1:
            raise ValueError('armour zone %d: its boxes %s differ (%s)' % (prop, boxes, sorted(values)))
        if values:
            out[prop] = number_text(round(float(values.pop()) * 100, 4))
    return out


def armour_card(buf):
    """{prop_id: text} of an armour card: 6 armour x100, 8 anomalous armour x100, 15 the weight, 11 the
    oxygen seconds. A piece whose zones' bullet armour differs has a line a zone (armour_zones) in
    place of 6, which armour-zones-1.json gives it: a card that says otherwise is refused."""
    out = {15: weight_text(value_of(buf, find(buf, 'parameters/weight')))}
    zones = armour_zones(buf)
    if len(set(zones.values())) < 2:
        zones = {}
    armour = {6} | {p for p, _ in ARMOUR_ZONES}
    lines = armour & {value_of(buf, o) for _, o in resolve(buf, 'ui_desc/props_list[*]/prop_id')}
    if lines and lines != (set(zones) or {6}):
        raise ValueError('armour card lines %s, its zones %s (armour-zones-1.json: a line a zone where they '
                         'differ, 6 where not)' % (sorted(lines), zones))
    out.update(zones)
    for prop, group in ((6, 'armor'), (8, 'ano')):
        text = resolve(buf, 'hit_params') and armour_values(group).read(buf, find(buf, 'hit_params'))
        if text and '|' not in text and not (prop == 6 and zones):
            out[prop] = number_text(float(text) * 100)
    oxygen = resolve(buf, 'data/amount_time_sec')
    if oxygen:
        out[11] = number_text(value_of(buf, oxygen[0][1]))
    return out


def default_modification(decade):
    """The built-in modification of one kind (ids decade*10 .. decade*10+9) of an item's default list:
    its id, or nothing; writing sets it in place, takes it out (later ones move down) or appends it."""
    def mine(buf, items):
        return [(i, c) for i, c in enumerate(children(buf, items)) if as_number(T_INT, rec(buf, c)[0] & 0xffffffff) // 10 == decade]

    def read(buf, items):
        return '|'.join(cell_text(buf, c) for _, c in mine(buf, items))

    def write(buf, items, cell):
        have, kids = mine(buf, items), children(buf, items)
        if cell and have:
            write_cell(buf, have[0][1], cell)
            return ['[%d]' % have[0][0]], []
        if have:
            for dst, src in zip(kids[have[0][0]:], kids[have[0][0] + 1:]):
                buf[dst:dst + 24] = buf[src:src + 24]
            d, i, crc, t, cnt = rec(buf, items)
            REC.pack_into(buf, items, d, i, crc, t, cnt - 1)
            return ['[%d]' % k for k in range(have[0][0], cnt - 1)], ['[%d]' % (cnt - 1)]
        _, ii, icrc, it, icnt = rec(buf, kids[0]) if kids else (0, append(buf, b'\0'), 0, T_INT, 4)
        d, i, crc, t, cnt = rec(buf, items)
        new = REC.pack(int(cell) & 0xffffffff, ii, icrc, T_INT, icnt)
        REC.pack_into(buf, items, append_array(buf, [bytes(buf[c:c + 24]) for c in kids] + [new]), i, crc, t, cnt + 1)
        return ['[%d]' % cnt], []
    out = Derived('default_modifications', read, write)
    out.decade = decade
    return out


def built_in_order(columns):
    """The kinds (id decades) of a table's built-in bonus columns, in the columns' order."""
    return [key.decade for key in columns.values() if hasattr(key, 'decade')]


def built_in_kinds(buf, items):
    """The kind of each item of a default list."""
    return [as_number(T_INT, rec(buf, c)[0] & 0xffffffff) // 10 for c in children(buf, items)]


def sorted_built_ins(kinds, order):
    """The indexes of a default list's items by kind in `order`; kinds it lacks after them, as they were."""
    return sorted(range(len(kinds)), key=lambda k: order.index(kinds[k]) if kinds[k] in order else len(order))


def sort_built_ins(buf, items, order):
    """A default list's items put in `order` (sorted_built_ins), in place: the indexes that changed."""
    kids = children(buf, items)
    was = [bytes(buf[c:c + 24]) for c in kids]
    now = [was[k] for k in sorted_built_ins(built_in_kinds(buf, items), order)]
    for c, r in zip(kids, now):
        buf[c:c + 24] = r
    return [k for k in range(len(was)) if was[k] != now[k]]


def shown_value():
    """A modification's (or a defect's) value, one place for all it shows: every modifier's `value`
    (the cell; modifiers that differ read a|b), and, when it changes, what the lobby shows of it by the
    same ratio: each number of `lobby_info` and each card line's `ui_desc/props_list[*]/prop_value` (its
    text, with its decimals: 0.05 -> 0.20 for 0.05 -> 0.2; an armour line, x100 of its value, 8 for
    0.08), as the game's own rows have them (each kind one ratio of text to value)."""
    def read(buf, entry):
        return '|'.join(sorted({cell_text(buf, o) for _, o in resolve(buf, 'modifiers[*]/value', entry)}))

    def write(buf, entry, cell):
        values = resolve(buf, 'modifiers[*]/value', entry)
        olds = {value_of(buf, o) for _, o in values}
        if len(olds) != 1 or not NUMBER.fullmatch(cell):
            raise ValueError('a value of modifiers that differ (%s), or not a number (%r)' % (sorted(olds), cell))
        old, written = olds.pop(), []
        for at, o in values:
            if not same_cell(cell, cell_text(buf, o)):
                write_cell(buf, o, cell)
                written.append(at)
        if not old or same_cell(cell, '%.9g' % old):
            return written, []
        ratio = float(cell) / old
        info = child(buf, entry, 'lobby_info')
        for c in children(buf, info) if info is not None else ():
            write_cell(buf, c, '%.6g' % (value_of(buf, c) * ratio))
            written.append('/lobby_info/' + name_at(buf, rec(buf, c)[1]).decode())
        for at, o in resolve(buf, 'ui_desc/props_list[*]/prop_value', entry):
            text = cell_text(buf, o)
            if not NUMBER.fullmatch(text):
                raise ValueError('card line %s is %r, not a number to scale' % (at, text))
            decimals = len(text.partition('.')[2])
            write_cell(buf, o, '%.*f' % (decimals, float(text) * ratio))
            written.append(at)
        return written, []
    return Derived('', read, write)


# Pool maxima for medicine card percentages, from 0.26g's human_hit_params.
POOLS = {'limbs': 0.5, 'left_hand': 0.5, 'right_hand': 0.5, 'left_leg': 0.5,
         'right_leg': 0.5, 'body': 1, 'head': 0.4, 'pain': 1, 'infection': 1}


def medicine_card(buf):
    """{prop_id: text} of a medicine's card: 18 its active and 19 its delay seconds, 15 the weight, 135
    the limbs', 136 the body's and 137 the pain pool's share it heals over its active time (%), 13 its
    total infection cure x100. Config amounts are course totals; the native
    medkit constructor divides them by duration to obtain runtime rates."""
    def number(path):
        found = resolve(buf, path)
        return value_of(buf, found[0][1]) if found else None
    active = number('data/activity_time_sec')
    out = {18: '%.1f' % active, 19: '%.1f' % number('data/activation_delay_sec'),
           15: number_text(number('parameters/weight'))}
    for prop, column in ((135, 'limbs'), (136, 'body'), (137, 'pain')):
        amount = number(STATS['medicines']['columns'][column])
        if amount is not None:
            out[prop] = number_text(min(100, round(amount / POOLS[column] * 100)))
    infection = number(STATS['medicines']['columns']['infection'])
    if infection is not None:
        out[13] = number_text(round(infection * 100, 4))
    return out


# <table>.tsv, a row each of what `configs` names, a column a stat:
#   'dir/x_*.ext'      a row per name the first `*` takes (x_name); the rest of the glob may match several
#                      files, each the row's (a level's projects of every weather: a cell goes into those
#                      that have its key, and one at least must, but for `[field=cell]` entries none of
#                      them has yet: a later list adds them, and the stats check reads the result);
#                      a list of such globs or
#                      of files (a row each, by its name)
#   'file#list[key]'   a row per entry of the indexed table `list`, named by its `key`
#   'file'             no `columns`: a key/value table (`key  value`), a row a key path; the config is
#                      made anew when no archive has it
# `columns`: their key paths; `[*]` every item, `[field=cell]` the entries whose field reads so, `[i]`.
# A Derived key: code makes its cell from the value there (a modification's kind from its modifiers).
# A cell takes its key's type (an int, a float, true/false, a text); an empty cell: no such key. A cell
# of a key the config lacks is refused, but in an `add` column: added to its table (a number as a float).
# A key/value table never adds a key.
# `match`: the columns (of a key/value table: keys, or a table: every key in it) a match computes with:
# a change needs the `next` row of simulation_changes.tsv. `cards`: the lobby card lines a config's values make.
# `refuse`: a row's problems ({column: cell} -> [why]), any of them refusing the table.


def recoil_problems(row):
    """Why exe patch 274 cannot read a weapon-stats row's recoil keys: the rules of recoil::Tuning::parse
    (srp-026g/crates/recoil), which the game and the server's game data check read them by."""
    out = []
    def f32(value):
        return struct.unpack('<f', struct.pack('<f', value))[0]
    def number(column):
        # The writer adds a key as a number only in NUMBER's form (anything else would be text),
        # and the game reads it as an f32.
        if row[column] == '':
            return None
        if not NUMBER.fullmatch(row[column]):
            return out.append('%s is %s, not a number' % (column, row[column]))
        try:
            value = f32(float(row[column]))
        except OverflowError:
            return out.append('%s is %s, not a number' % (column, row[column]))
        return value
    for column in ('recoil_delay', 'kick_time', 'first_shot', 'first_shot_after', 'aimed_recoil', 'crouch_recoil'):
        value = number(column)
        if value is not None and value < 0:
            out.append('%s is %s, below 0' % (column, row[column]))
    # A limit: 0 for none, else more than zero once in the game's units (recoil::Tuning::parse, its
    # TOP_PER_UNIT and SIDE_PER_UNIT).
    for column, unit in (('recoil_limit', 63.735), ('side_limit', 21.48), ('shake_limit', 1.0)):
        value = number(column)
        if value is not None and value != 0 and not f32(value / f32(unit)) > 0:
            out.append('%s is %s, not 0 or more than 0' % (column, row[column]))
    for axis in ('top', 'left', 'right'):
        growth, limit = number(axis + '_growth'), number(axis + '_growth_limit')
        if limit is not None and not growth:
            out.append('%s_growth_limit without a %s_growth' % (axis, axis))
    return out


STATS = {
    'weapon-stats': {
        'configs': 'gameplay/items/weapons/wpn_*.options',
        'columns': {
            'damage': 'parameters/bullet_damage', 'pierce': 'parameters/bullet_pierce',
            'rpm': 'parameters/rounds_per_minute', 'magazine': 'parameters/magazine_capacity',
            'reload': 'parameters/reload_time', 'reload_empty': 'parameters/reload_empty_time',
            'reload_start': 'parameters/reload_start_time',
            'reload_end': 'parameters/reload_end_time', 'chamber': 'parameters/chamber_a_round_time',
            'aim_time': 'parameters/aim_time', 'show_time': 'parameters/show_time',
            'hide_time': 'parameters/hide_time', 'zoom': 'parameters/aim_zoom_factor',
            'weight': 'parameters/weight', 'movement': 'parameters/movement_speed_modifier',
            'stopping': 'parameters/stopping_power', 'stamina_damage': 'parameters/stamina_damage',
            'near_m': 'parameters/max_damage_distance', 'far_m': 'parameters/min_damage_distance',
            'far_damage': 'parameters/min_damage_amount',
            'level': 'parameters/item_level', 'mm_level': 'parameters/match_making_level',
            'spread': 'dispersion/base_dispersion', 'shot_spread': 'dispersion/one_shoot_dispersion_amount',
            'max_spread': 'dispersion/max_dispersion', 'spread_growth': 'dispersion/growth_speed',
            'aim_speed': 'dispersion/speed_of_aiming', 'hip_spread': 'dispersion/from_the_hip_multiplier',
            'aim_spread': 'dispersion/aim_multiplier', 'reload_spread': 'dispersion/reload_dispersion_amount',
            'recoil': 'recoil/recoil_power', 'top_min': 'recoil/min_top_recoil', 'top_max': 'recoil/max_top_recoil',
            'left_min': 'recoil/min_left_recoil', 'left_max': 'recoil/max_left_recoil',
            'right_min': 'recoil/min_right_recoil', 'right_max': 'recoil/max_right_recoil',
            'pid_p': 'recoil/compensation_proportional_gain', 'pid_i': 'recoil/compensation_integral_gain',
            'pid_d': 'recoil/compensation_derivational_gain',
            'shake_min': 'recoil/min_shake_recoil', 'shake_max': 'recoil/max_shake_recoil',
            'shake_time': 'recoil/shake_time_scale',
            # exe patch 274's keys (docs/notes/recoil.md): an empty cell is the rule's own value; a limit of 0: none
            'recoil_delay': 'recoil/compensation_delay', 'kick_time': 'recoil/kick_time',
            'recoil_limit': 'recoil/recoil_limit', 'side_limit': 'recoil/side_recoil_limit',
            'shake_limit': 'recoil/shake_recoil_limit', 'first_shot': 'recoil/first_shot_recoil_scale',
            'first_shot_after': 'recoil/first_shot_reset_time',
            # a run's growth of each kick from the first shot's scale (0 or empty: none) and where it stops
            'top_growth': 'recoil/top_recoil_growth', 'top_growth_limit': 'recoil/top_recoil_growth_limit',
            'left_growth': 'recoil/left_recoil_growth', 'left_growth_limit': 'recoil/left_recoil_growth_limit',
            'right_growth': 'recoil/right_recoil_growth', 'right_growth_limit': 'recoil/right_recoil_growth_limit',
            'aimed_recoil': 'recoil/aimed_recoil_scale',
            'crouch_recoil': 'recoil/crouch_recoil_scale',
            'sway_h': 'breath_vibration/base_horizontal_amplitude', 'sway_v': 'breath_vibration/base_vertical_amplitude',
            'sway_period': 'breath_vibration/base_period', 'melee': 'melee/data/k_damage',
            'rarity': 'parameters/base_rarity_level',
            # built-in bonuses, a column a kind: the modification's id
            'silver_bonus': default_modification(123), 'damage_bonus': default_modification(200),
            'spread_bonus': default_modification(202), 'rpm_bonus': default_modification(203),
            'reload_bonus': default_modification(204), 'chamber_bonus': default_modification(205),
            'weight_bonus': default_modification(206), 'aim_bonus': default_modification(207),
            'recoil_bonus': default_modification(208),
            'mods': 'parameters/available_modifications_mask',
        },
        # a bonus cell of a gun with no built-in list makes its default_modifications
        'add': {'reload_empty', 'silver_bonus', 'damage_bonus', 'spread_bonus', 'rpm_bonus', 'reload_bonus',
                'chamber_bonus', 'weight_bonus', 'aim_bonus', 'recoil_bonus',
                'recoil_delay', 'kick_time', 'recoil_limit', 'side_limit', 'shake_limit', 'first_shot',
                'first_shot_after', 'top_growth', 'top_growth_limit', 'left_growth', 'left_growth_limit', 'right_growth',
                'right_growth_limit', 'aimed_recoil', 'crouch_recoil', 'hip_spread'},
        'match': {'damage', 'pierce', 'rpm', 'magazine', 'reload', 'reload_empty', 'reload_start', 'reload_end', 'chamber',
                  'aim_time', 'show_time', 'hide_time', 'weight', 'movement', 'stopping', 'stamina_damage',
                  'near_m', 'far_m', 'far_damage', 'spread', 'shot_spread', 'max_spread', 'spread_growth',
                  'aim_speed', 'hip_spread', 'aim_spread', 'reload_spread', 'recoil', 'top_min', 'top_max',
                  'left_min', 'left_max', 'right_min', 'right_max', 'pid_p', 'pid_i', 'pid_d', 'shake_min',
                  'shake_max', 'shake_time', 'recoil_delay', 'kick_time', 'recoil_limit', 'side_limit', 'shake_limit',
                  'first_shot', 'first_shot_after', 'top_growth', 'top_growth_limit', 'left_growth', 'left_growth_limit',
                  'right_growth', 'right_growth_limit', 'aimed_recoil', 'crouch_recoil', 'sway_h', 'sway_v', 'sway_period',
                  'melee', 'damage_bonus',
                  'spread_bonus', 'rpm_bonus', 'reload_bonus', 'chamber_bonus', 'weight_bonus', 'aim_bonus',
                  'recoil_bonus'},
        'cards': weapon_card,
        'refuse': recoil_problems,
        # the card is this table's: every line weapon_card makes (and none it does not), in its order
        'card_order': WEAPON_CARD_ORDER,
        'edits': {
            # The detail lines' properties, after the stock ones (the medicines' 135-137): not comparable,
            # so no card shows them as a stat; the lobby's WeaponDetails reads them. 162 after the
            # regeneration booster's 172 and 171, which regeneration-booster-1 puts after 137 before this.
            'add_entry': [{'files': 'gameplay/static_game_parameters.options', 'list': 'ui_properties',
                           'after': {'prop_id': 171 if p == 162 else 137 if p == 138 else p - 1},
                           'like': {'prop_id': 133}, 'values': {'prop_id': p, 'comparable': False},
                           'expected_files': 1} for p in (*range(138, 162), 162)],
            # weapon_card's 162: the reload clips it compares
            '_inputs': [{'files': 'animations/single/weapons/*reload*.b-spline'}],
        },
    },
    'ammo': {
        'configs': 'gameplay/items/weapons/ammo/*.options',
        'columns': {
            'damage': 'data/k_damage', 'pierce': 'data/k_arp', 'near_k': 'data/k_max_damage_distance',
            'far_k': 'data/k_min_damage_distance', 'far_damage_k': 'data/k_min_damage_amount',
            'speed': 'data/muzzle_speed', 'mass': 'data/mass', 'pellets': 'data/buck_shot',
            'pellet_spread': 'data/buck_dispersion', 'ricochet': 'data/ricochet_chance',
            'ricochet_angle': 'data/ricochet_angle', 'ricochet_spread': 'data/ricochet_dispersion_angle',
            'pierce_spread': 'data/pierce_dispersion_angle', 'clip': 'parameters/clip_size',
            'clip_weight': 'parameters/clip_weight', 'bags': 'parameters/required_bags',
            'level': 'parameters/item_level', 'mm_level': 'parameters/match_making_level',
            'stamina': 'data/k_stamina_damage',
            # exe patch 342's keys (docs/notes/round-bonuses.md): an empty cell is none (0, 1)
            'wall_pierce': 'data/srp_wall_pierce', 'chamber_k': 'data/srp_chamber_time_k',
        },
        'add': {'wall_pierce', 'chamber_k'},
        'match': {'damage', 'pierce', 'near_k', 'far_k', 'far_damage_k', 'speed', 'mass', 'pellets', 'pellet_spread',
                  'ricochet', 'ricochet_angle', 'ricochet_spread', 'pierce_spread', 'clip', 'clip_weight', 'bags',
                  'stamina', 'wall_pierce', 'chamber_k'},
        'cards': ammo_card,
    },
    'throwables': {
        'configs': ['gameplay/items/weapons/rgd-5.options', 'gameplay/items/weapons/smoke_grenade.options',
                    'gameplay/items/devices/blackmarket_trap.options'],
        'columns': {
            'splash_damage': 'data/splash_max_damage', 'splash_min': 'data/splash_min_damage',
            'splash_pierce': 'data/splash_pierce', 'splash_radius': 'data/splash_radius',
            'stopping': 'data/stopping_power', 'stamina_damage': 'data/stamina_damage',
            'throw_power': 'data/throw_power', 'fuse_ms': 'data/ttl_ms', 'roll_ms': 'data/min_roll_time_ms',
            'safe_ms': 'data/safe_time', 'contact': 'data/explode_on_contact',
            'damage': 'data/damage_parameters[*]/amount', 'pierce': 'data/damage_parameters[*]/armor_piercing',
            'defuse_s': 'data/defuse_time', 'armed_life_s': 'data/armed_life_time',
            'disarmed_life_s': 'data/disarmed_life_time', 'fired_life_s': 'data/fired_life_time',
            'deploy_m': 'data/max_deploy_distance', 'slope_deg': 'data/max_slope_angle',
            'weight': 'parameters/weight', 'level': 'parameters/item_level',
            'mm_level': 'parameters/match_making_level',
            # srp's key: the units one takes of a pocket, 2 or none (srp-026g/docs/notes/one-pocket-a-type.md;
            # pocket-units-1 carries it to the lobby as card property 166)
            'pocket_units': 'parameters/pocket_units',
        },
        'add': {'pocket_units'},
        'match': {'splash_damage', 'splash_min', 'splash_pierce', 'splash_radius', 'stopping', 'stamina_damage',
                  'throw_power', 'fuse_ms', 'roll_ms', 'safe_ms', 'contact', 'damage', 'pierce', 'defuse_s',
                  'armed_life_s', 'disarmed_life_s', 'fired_life_s', 'deploy_m', 'slope_deg', 'weight'},
        'cards': throwable_card,
    },
    'artefacts': {
        'configs': 'gameplay/items/artefacts/*.options',
        'columns': {
            'cooldown_s': 'data/cooldown_sec', 'active_s': 'data/active/duration', 'spawn_s': 'data/spawn_sec',
            'weight': 'parameters/weight',
            'passive_speed': 'data/passive/movement_speed_mod', 'passive_aim': 'data/passive/aim_time_mod',
            'active_speed': 'data/active/movement_speed_mod', 'active_aim': 'data/active/aim_time_mod',
            'active_stopping': 'data/active/stopping_power_mod',
            'active_stamina_spend': 'data/active/stamina_spend_mod', 'active_stamina_regen': 'data/active/stamina_regen_mod',
            'passive_damage_mul': 'data/passive/damage_mul', 'passive_pierce_mul': 'data/passive/armor_piercing_mul',
            'passive_damage_add': 'data/passive/damage_add', 'passive_pierce_add': 'data/passive/armor_piercing_add',
            'active_damage_mul': 'data/active/damage_mul', 'active_pierce_mul': 'data/active/armor_piercing_mul',
            'active_damage_add': 'data/active/damage_add', 'active_pierce_add': 'data/active/armor_piercing_add',
            'absorb': 'data/active/absorb_total',
            'regen': 'data/passive/regeneration_modifiers[*]/regen_add',
            'regen_timeout': 'data/passive/regeneration_modifiers[*]/timeout_add',
            'regen_threshold': 'data/passive/regeneration_modifiers[*]/threshold_add',
        },
        'match': {'cooldown_s', 'active_s', 'spawn_s', 'weight', 'passive_speed', 'passive_aim', 'active_speed',
                  'active_aim', 'active_stopping', 'active_stamina_spend', 'active_stamina_regen', 'passive_damage_mul',
                  'passive_pierce_mul', 'passive_damage_add', 'passive_pierce_add', 'active_damage_mul',
                  'active_pierce_mul', 'active_damage_add', 'active_pierce_add', 'absorb', 'regen', 'regen_timeout',
                  'regen_threshold'},
        'add': {'passive_aim', 'active_aim', 'active_stopping'},  # Spring's, for client patch 54
    },
    'modes': {
        'configs': 'gameplay/game_modes/*.options',
        'columns': {
            'map_id': 'mode/match_making_params/map_id', 'weather': 'mode/match_making_params/map_weather_id',
            'mode': 'mode/mode', 'match_s': 'mode/parameters/match_time', 'countdown_s': 'mode/parameters/countdown_time',
            'respawn_s': 'mode/parameters/respawn_time', 'wait_s': 'mode/parameters/wait_time',
            'wait_players': 'mode/parameters/wait_player_percent', 'tickets': 'mode/parameters/tickets_count',
            'spawn_points': 'mode/parameters/spawn_points_count', 'batteries': 'mode/parameters/victory_items_count',
            'battery_spawn_s': 'mode/parameters/vi_spawn_time', 'battery_spawn_var_s': 'mode/parameters/vi_spawn_variation',
            'capture_award': 'mode/parameters/capture_award',
            'capture_reach': 'mode/parameters/capture_reach', 'capture_half_height': 'mode/parameters/capture_half_height',
            'resources': 'mode/parameters/resources_count',
            'restore_mul': 'mode/parameters/restore_multiplier',
            'loading_screen': 'mode/ui/loading_screen_id', 'icon': 'mode/ui/icon',
            # srp's key: the build lists show the map under, where its project's prefix does not say it
            # (v032, v042: the two Londons; survarium maps::Build)
            'build': 'mode/srp_build',
        },
        'add': {'build'},
        'match': {'match_s', 'countdown_s', 'respawn_s', 'wait_s', 'wait_players', 'tickets', 'spawn_points', 'batteries',
                  'battery_spawn_s', 'battery_spawn_var_s', 'capture_award', 'capture_reach',
                  'capture_half_height', 'resources', 'restore_mul'},
    },
    'modifications': {
        'configs': 'gameplay/items/modifications/modifications.options#modifications[id]',
        # stacks: `true` for a modification a roll gives beside a built-in one of its type (srp's
        # Modification::stacks_with_built_in; srp's own key, written into a row without it)
        'columns': {'kind': Derived('modifiers', modifier_kind, set_modifier_kind), 'value': shown_value(),
                    'op': 'modifiers[*]/type', 'drop_weight': 'drop_weight', 'stacks': 'srp_stacks_with_built_in'},
        'add': {'stacks'},
        'match': {'kind', 'value', 'op'},
    },
    'defects': {
        'configs': 'gameplay/items/modifications/modifications.options#defects[id]',
        'columns': {'kind': Derived('modifiers', modifier_kind, set_modifier_kind), 'value': shown_value(),
                    'op': 'modifiers[*]/type', 'drop_weight': 'drop_weight', 'fix_cost': 'fix_cost_general',
                    'fix_gold': 'fix_cost_gold', 'fix_time': 'fix_time_general'},
        'match': {'kind', 'value', 'op'},
    },
    'maps': {
        'configs': 'projects/*/*/client_project',
        'columns': {
            # the two teams' points; team 2's are Free for all's, with its own protection (ffa-1.json)
            'spawn_protection_s': 'server_objects/respawn_points[team=0|1]/invulnerability_time',
            'spawn_zone_ms': 'client_objects[game_object_type=effect_zone]/invulnerability_duration',
            'spawn_zone_fade_ms': 'client_objects[game_object_type=effect_zone]/invulnerability_attenuation',
            'resupply_ms': 'client_objects[game_object_type=resupply_zone]/resupply_time_in_ms',
            'artefact_search_s': 'client_objects[game_object_type=artefact_container]/artefacts_search_time_sec',
            'artefact_cooldown_s': 'client_objects[game_object_type=artefact_container]/artefacts_cooldown_time_sec',
        },
        'match': {'spawn_protection_s', 'spawn_zone_ms', 'spawn_zone_fade_ms', 'resupply_ms', 'artefact_search_s',
                  'artefact_cooldown_s'},
    },
    'armor': {
        'configs': 'gameplay/items/armour/(*/*).options',
        'columns': {
            'armor': armour_values('armor'), 'ano': armour_values('ano'), 'arms': armour_values('arms'),
            'back': armour_values('back'), 'weight': 'parameters/weight', 'oxygen_s': 'data/amount_time_sec',
            'level': 'parameters/item_level', 'mm_level': 'parameters/match_making_level',
            'rarity': 'parameters/base_rarity_level', 'mods': 'parameters/available_modifications_mask',
            # built-in bonuses, a column a kind: the modification's id; an item's default list is kept
            # in this order (sort_built_ins), the lobby card's one order of its lines (flash/lobby_menu/
            # tables/survarium/data/BonusOrder.tsv): what it carries (ammo bags first), then the body,
            # the gun, the rest
            'ammo_bags': default_modification(105),
            'pockets': default_modification(103),
            'slot_size': default_modification(117),
            'artefact_slots': default_modification(104),
            'max_weight': default_modification(112),
            'movement': default_modification(111),
            'aim_move': default_modification(137),
            'crouch': default_modification(138),
            'backpedal': default_modification(139),
            'quiet_steps': default_modification(141),
            'stamina_spend': default_modification(116),
            'stamina_regen': default_modification(110),
            'health_regen': default_modification(109),
            'hit_slow': default_modification(136),
            'blast': default_modification(140),
            'accuracy': default_modification(107),
            'aim': default_modification(108),
            'reload_speed': default_modification(114),
            'chamber_speed': default_modification(147),
            'recoil': default_modification(115),
            'artefact_search': default_modification(113),
            'experience': default_modification(124),
            'rep_scav': default_modification(125),
            'rep_bm': default_modification(126),
            # scope sway (breath vibration), the NVD's alone among the gear (the aiming booster has 1210)
            'sway': default_modification(121),
            'regen_delay': default_modification(129),
            # srp's own modifier srp_artefact_restore (exe patch 229; artefact-restore-1.json): the share
            # of full power its holder's worn artefacts get back per second (exe patch 109), the Pilgrim container's
            'artefact_restore': default_modification(146),
        },
        # a bonus cell of a piece with no built-in list makes its default_modifications (Renaissance
        # 12 boots, stock without one, move while aiming), as a gun's does
        'add': {'ammo_bags', 'pockets', 'slot_size', 'artefact_slots', 'max_weight', 'movement', 'aim_move',
                'crouch', 'backpedal', 'quiet_steps', 'stamina_spend', 'stamina_regen', 'health_regen', 'hit_slow',
                'blast', 'accuracy', 'aim', 'reload_speed', 'chamber_speed', 'recoil', 'artefact_search', 'experience',
                'rep_scav', 'rep_bm', 'sway', 'regen_delay', 'artefact_restore'},
        'match': {'armor', 'ano', 'arms', 'back', 'weight', 'oxygen_s', 'pockets', 'artefact_slots', 'ammo_bags',
                  'accuracy', 'aim', 'max_weight', 'health_regen', 'stamina_regen', 'movement', 'artefact_search',
                  'reload_speed', 'chamber_speed', 'recoil', 'stamina_spend', 'slot_size', 'sway', 'aim_move',
                  'crouch', 'backpedal', 'quiet_steps', 'hit_slow', 'blast', 'regen_delay', 'artefact_restore'},
        'cards': armour_card,
    },
    'medicines': {
        'configs': ['gameplay/items/medicines/*.options', 'gameplay/items/drugs/antitoxin.options',
                    'gameplay/items/drugs/painkiller.options'],
        'columns': {
            'use_s': 'data/activation_delay_sec', 'active_s': 'data/activity_time_sec',
            'limbs': 'data/influences[body_part=left_hand|right_hand|left_leg|right_leg]/amount',
            'body': 'data/influences[body_part=body]/amount', 'head': 'data/influences[body_part=head]/amount',
            'pain': 'data/influences[body_part=pain]/amount', 'infection': 'data/influences[body_part=infection]/amount',
            'weight': 'parameters/weight', 'level': 'parameters/item_level', 'mm_level': 'parameters/match_making_level',
        },
        'match': {'use_s', 'active_s', 'limbs', 'body', 'head', 'pain', 'infection', 'weight'},
        'cards': medicine_card,
    },
    # A booster works while in a pocket: survarium::booster (0x33F690) makes a player modifier of each
    # of its 68 `parameters/*_modifier` that is not 0, its built-in modifications' sums included.
    'boosters': {
        'configs': 'gameplay/items/boosters/*.options',
        'columns': {
            'weight': 'parameters/weight',
            # built-in bonuses, a column a kind: the modification's id; kept in this order, the armour's
            'max_weight': default_modification(112),
            'movement': default_modification(111),
            'stamina_regen': default_modification(110),
            'health_regen': default_modification(109),
            'artefact_search': default_modification(113),
            'sway': default_modification(121),
            'respawn': default_modification(122),
            # player modifier 38: the artefact's end of active (0x313530) starts cooldown x (1 + it)
            'artefact_cooldown': default_modification(131),
            # srp's player modifiers 10 and 9, which the exe never read (regeneration-booster-1.json):
            # body_part::regenerate (exe patch 94, 0x32A53F) adds them to a regenerating pool's delay
            # after a hit (seconds) and to its limit (a fraction of the maximum, at most all of it)
            'regen_delay': default_modification(129),
            'regen_limit': default_modification(130),
            # srp's own modifier srp_melee_knockback (exe patch 229; force-protein-knockback-1.json): the
            # ragdoll (patch 76, visual only) pushes a gun-stock kill's body 1 + it times as hard
            'knockback': default_modification(133),
            # srp's own modifier srp_artefact_wear (exe patch 229; artefact-master-wear-1.json): above 0,
            # its holder's artefacts keep 90 % per activation, not 80 % (exe patch 109)
            'artefact_wear': default_modification(135),
        },
        'match': {'weight', 'artefact_cooldown', 'regen_delay', 'regen_limit', 'health_regen', 'stamina_regen', 'movement', 'max_weight',
                  'artefact_search', 'sway', 'respawn', 'artefact_wear'},
    },
    'character': {'configs': 'gameplay/players/default.player', 'match': {'player'}},
    'battery': {'configs': 'gameplay/victory_items/default.options', 'match': {'parameters', 'states'}},
    # srp reads them from its game data (RoomRules, ShopRules): nothing a match computes.
    'rooms': {'configs': 'gameplay/srp/rooms.options', 'match': set()},
    'shop': {'configs': 'gameplay/srp/shop.options', 'match': set()},
    # srp reads it from its game data (survarium v026g::new_account): a new account's grant.
    'new-account': {'configs': 'gameplay/srp/new_account.options', 'match': set()},
    # srp reads it from its game data (survarium v026g::armour_sets): the armour sets and their bonuses.
    # What a whole set adds goes into its kit's modifier block, which a recording carries: no
    # match column.
    'sets': {'configs': 'gameplay/srp/sets.options', 'match': set()},
    # `form`: the item this one is another form of (its name, the lobby's switch); srp reads it from the
    # dictionary.
    'items': {
        'configs': DICTIONARY + '#items_dict[dict_id]',
        'columns': {'name': 'name', 'base_cost': 'base_cost', 'premium': 'is_premium', 'form': 'srp_form'},
        'add': {'form'},
        'match': set(),
    },
}


def stats_category(path):
    name = os.path.basename(path)
    if not name.endswith('.tsv') or name[:-len('.tsv')] not in STATS:
        raise ValueError('%s: not <name>.tsv of a table of STATS (%s)' % (name, ', '.join(STATS)))
    return STATS[name[:-len('.tsv')]]


def stats_globs(category):
    """The category's globs, each with its row's part in parentheses (the first `*` and the rest of its
    segment before it when the glob does not say)."""
    configs = category['configs']
    out = []
    for glob in configs if isinstance(configs, list) else [configs.split('#')[0]]:
        if '*' in glob and '(' not in glob:
            star = glob.index('*')
            head = glob[:star].rindex('/') + 1
            glob = glob[:head] + '(' + glob[head:star + 1] + ')' + glob[star + 1:]
        out.append(glob)
    return out


def stats_config(category, name):
    """The glob of a row's files (a path when the glob has one `*`, or names the file)."""
    for glob in stats_globs(category):
        if '(' in glob:
            return glob[:glob.index('(')] + name + glob[glob.index(')') + 1:]
        if os.path.basename(glob).split('.')[0] == name:
            return glob
    return name


def stats_paths(category, paths):
    """The game paths of `paths` a category reads."""
    return sorted({p for glob in stats_globs(category) for p in fnmatch.filter(paths, glob.replace('(', '').replace(')', ''))})


def stats_targets(category, files):
    """{row: [(path, offset)]}: the values each row's cells are under, of `files` ({path: buf})."""
    configs, out = category['configs'], {}
    if 'columns' not in category:
        return {'': [(configs, 0)]} if configs in files else {}
    if isinstance(configs, str) and '#' in configs:
        path, (lst, key) = configs.split('#')[0], configs.split('#')[1][:-1].split('[')
        for _, entry in resolve(files[path], lst + '[*]') if path in files else []:
            out.setdefault(cell_text(files[path], find(files[path], key, entry)), []).append((path, entry))
        return out
    for glob in stats_globs(category):
        if '(' not in glob:
            if glob in files:
                out.setdefault(os.path.basename(glob).split('.')[0], []).append((glob, 0))
            continue
        head, rest = glob.split('(')
        row, tail = rest.split(')')
        pattern = re.compile('.*'.join(map(re.escape, head.split('*'))) + '(' + '[^/]*'.join(map(re.escape, row.split('*'))) +
                             ')' + '.*'.join(map(re.escape, tail.split('*'))))
        for path in sorted(files):
            if pattern.fullmatch(path):
                out.setdefault(pattern.fullmatch(path)[1], []).append((path, 0))
    return out


def stats_label(category, row, path=None):
    """A row's config in messages: its file (one of a glob's), or the list entry."""
    configs = category['configs']
    if 'columns' not in category:
        return configs
    if isinstance(configs, str) and '#' in configs:
        return '%s=%s]' % (configs[:-1], row)
    return path or stats_config(category, row)


def read_stats(path):
    """(category, {column: key path}, {row: {column: cell}}) of a stats table; a key/value table
    (`key  value`) is one row '', a column a key."""
    category = stats_category(path)
    with open(path, encoding='utf-8') as f:
        lines = [l.split('\t') for l in f.read().splitlines() if l.strip() and not l.startswith('#')]
    head, body = lines[0], lines[1:]
    for fields in body:
        if len(fields) != len(head):
            raise ValueError('%s: %s: %d fields, not %d' % (path, fields[0], len(fields), len(head)))
    names = [fields[0] for fields in body]
    if len(set(names)) != len(names):
        raise ValueError('%s: %s is there twice' % (path, sorted(n for n in names if names.count(n) > 1)[0]))
    if 'columns' not in category:
        if head != ['key', 'value']:
            raise ValueError('%s: a key/value table: key, value' % path)
        return category, {k: k for k in names}, {'': {k: v for k, v in body}}
    columns, known = head[1:], category['columns']
    unknown, missing = [c for c in columns if c not in known], [c for c in known if c not in columns]
    if unknown or missing or len(set(columns)) != len(columns):
        raise ValueError('%s: unknown columns %s, missing %s' % (path, unknown, missing))
    rows = {fields[0]: dict(zip(columns, fields[1:])) for fields in body}
    for name, row in rows.items():
        problems = category.get('refuse', lambda row: [])(row)
        if problems:
            raise ValueError('%s: %s: %s' % (path, name, '; '.join(problems)))
    return category, known, rows


def resolve(buf, path, off=0):
    """[(walk path, offset)] of every value `path` selects under the value at `off`: `name` a key,
    `[i]` item i, `[*]` every item, `[field=cell]` every entry whose field reads as that cell (or one of
    `a|b`)."""
    out = [('', off)]
    for part in path.split('/'):
        name, *selectors = part.split('[')
        if name:
            out = [(at + '/' + name, c) for at, o in out if rec(buf, o)[3] == T_NAMED
                   for c in [child(buf, o, name)] if c is not None]
        for s in (s.rstrip(']') for s in selectors):
            field, _, cell = s.partition('=')
            out = [('%s[%d]' % (at, i), c) for at, o in out if rec(buf, o)[3] == T_INDEXED
                   for i, c in enumerate(children(buf, o))
                   if s in ('*', str(i)) or (cell and resolve(buf, field, c) and
                                             cell_text(buf, resolve(buf, field, c)[0][1]) in cell.split('|'))]
    return out


def cell_text(buf, off):
    """A value as a table's cell: an int, the shortest float text, true/false, the text."""
    d, _, _, t, cnt = rec(buf, off)
    if t == T_BOOL:
        return 'true' if d & 1 else 'false'
    if t == T_STR:
        return bytes(buf[d:d + cnt - 1]).decode()
    if t == T_INT:
        return str(as_number(t, d & 0xffffffff))
    if t == T_FLOAT:
        raw = d & 0xffffffff
        for digits in range(6, 10):
            text = '%.*g' % (digits, as_number(t, raw))
            if struct.unpack('<I', struct.pack('<f', float(text)))[0] == raw:
                return text
    return '(a table)'


NUMBER = re.compile(r'-?\d+(\.\d+)?(e-?\d+)?')
# A 0/1 mask (`available_modifications_mask`, 40 to 54 characters) is text: as a float its low
# characters are lost, and two masks one character apart would read the same.
MASK = re.compile(r'[01]{20,}')


def same_cell(cell, have):
    if cell == have or not (NUMBER.fullmatch(cell) and NUMBER.fullmatch(have)):
        return cell == have
    if MASK.fullmatch(cell) or MASK.fullmatch(have):
        return False
    try:
        return struct.pack('<f', float(cell)) == struct.pack('<f', float(have))
    except OverflowError:  # digits past a float's range: a 0/1 mask (54 characters), text
        return False


def write_cell(buf, off, cell):
    """The value at `off` becomes `cell`, its type kept (a fraction makes an int a float)."""
    d, i, crc, t, cnt = rec(buf, off)
    if t == T_STR:
        REC.pack_into(buf, off, append(buf, cell.encode() + b'\0'), i, crc, t, len(cell.encode()) + 1)
    elif t == T_BOOL and cell in ('true', 'false'):
        REC.pack_into(buf, off, (d & ~0xffffffff) | (cell == 'true'), i, crc, t, cnt)
    elif t in (T_INT, T_FLOAT) and NUMBER.fullmatch(cell):
        number = float(cell)
        t = T_INT if t == T_INT and number == int(number) else T_FLOAT
        raw = int(number) & 0xffffffff if t == T_INT else struct.unpack('<I', struct.pack('<f', number))[0]
        REC.pack_into(buf, off, (d & ~0xffffffff) | raw, i, crc, t, cnt)
    else:
        raise ValueError('%r does not fit a value of type %d' % (cell, t))


def stats_values(buf, off, columns, row):
    """{column: [cell of each value its key path selects under `off`, in order]}; `[*]` or `[i]` that
    selects nothing of a list the config has is refused (`[field=cell]` selects the entries there are)."""
    out = {}
    for c, key in columns.items():
        if isinstance(key, Derived):
            out[c] = [cell for cell in (key.read(buf, o) for _, o in resolve(buf, key, off)) if cell]
            continue
        out[c] = [cell_text(buf, o) for _, o in resolve(buf, key, off)]
        if not out[c] and re.search(r'\[(\*|\d+)\]', key) and resolve(buf, key[:key.index('[')], off):
            raise ValueError('row %s: %s matches nothing' % (row, key))
    return out


def stats_cells(buf, off, columns, row):
    """{column: cell} of the values under `off` ('' none; values that differ: a|b)."""
    return {c: '|'.join(sorted(set(v))) for c, v in stats_values(buf, off, columns, row).items()}


def stats_differences(buf, off, columns, cells, row, present=()):
    """[(column, key path, cell, config value)] where the values under `off` disagree with the row; a
    column of `present` (one another file of the row has) this file lacks is none."""
    have = stats_cells(buf, off, columns, row)
    return [(c, key, cells[c], have[c]) for c, key in columns.items()
            if not same_cell(cells[c], have[c]) and (have[c] or c not in present)]


def stats_present(files, places, columns, row):
    """The columns some file of a row has: a row of several files writes a key into those that have it."""
    return {c for p, off in places for c, v in stats_values(files[p], off, columns, row).items() if v}


def later_entries(columns, cells, present):
    """The columns a row gives a cell whose key is under `[field=cell]` entries none of its files has
    yet (a map's artefact containers that a later list adds): nothing to write now; the stats check of
    the made files holds them to the row."""
    return {c for c, key in columns.items()
            if cells[c] and c not in present and isinstance(key, str) and re.search(r'\[[^\]=]+=', key)}


def stats_unmatched(category, rows, targets, table):
    """A config without its row, a row without its config."""
    return (['%s: no row in %s' % (stats_label(category, row, p), table)
             for row, places in targets.items() if row not in rows for p, _ in places] +
            ['%s: a row of %s, no such config' % (stats_label(category, row), table) for row in rows if row not in targets])


def stats_problems(category, columns, rows, targets, files, table):
    """Why the configs are not the table: stats_unmatched, and each cell its values are not."""
    out = stats_unmatched(category, rows, targets, table)
    for row, places in targets.items():
        for p, off in places if row in rows else ():
            try:
                present = stats_present(files, places, columns, row)
                out += ['%s: %s (%s) is %s, its row says %s' % (stats_label(category, row, p), column, key,
                                                                have or 'absent', cell or 'nothing')
                        for column, key, cell, have in stats_differences(files[p], off, columns, rows[row], row,
                                                                         present)]
                out += ['%s: built-in bonuses %s, not in the order of the columns' % (stats_label(category, row, p), at)
                        for at, kinds in built_ins_unsorted(files[p], off, columns)]
            except ValueError as why:
                out.append('%s: %s' % (stats_label(category, row, p), why))
    return out


def built_ins_unsorted(buf, off, columns):
    """[(walk path, kinds)] of each default list under `off` not in the columns' order (built_in_order)."""
    order = built_in_order(columns)
    out = []
    for at, o in resolve(buf, 'default_modifications', off) if order else ():
        kinds = built_in_kinds(buf, o)
        if sorted_built_ins(kinds, order) != list(range(len(kinds))):
            out.append((at, kinds))
    return out


def stats_write(category, columns, rows, data, table, read=None, whole=True):
    """The rows' cells and the card lines they make written into `data` ({path: buf}; a key/value
    table's config made when it is not there; `read`: a game path's bytes, for a card that reads
    another file; not `whole`: `rows` are some of the table's, the configs of others left alone):
    ({path: [walk paths written]}, {paths made}, {path: {lists rewritten}})."""
    made = set()
    if 'columns' not in category and category['configs'] not in data:
        data[category['configs']] = new_config(rows[''])
        made.add(category['configs'])
    targets = stats_targets(category, data)
    if not whole:
        targets = {row: places for row, places in targets.items() if row in rows}
    unmatched = stats_unmatched(category, rows, targets, table)
    if unmatched:
        raise ValueError(unmatched[0])
    written, lists = {p: [] for p in made}, {}
    for row, places in sorted(targets.items()):
        present = stats_present(data, places, columns, row)
        later = later_entries(columns, rows[row], present)
        for column in sorted(later):
            print('%s %s: %s, no entries yet (a later list adds them)' % (stats_label(category, row), column,
                                                                          rows[row][column]))
        present |= later
        for p, off in places:
            b = data[p]
            root = dict(zip(value_offsets(b), (q for q, _, _ in walk(b))))[off]  # the entry's own path
            for column, key, cell, have in stats_differences(b, off, columns, rows[row], row, present):
                if isinstance(key, Derived):
                    if cell and not resolve(b, key, off) and column in category.get('add', ()):
                        # a built-in list the config lacks (an `add` bonus column): made with this one
                        insert_value(b, off, key, {0: int(cell)})
                        written.setdefault(p, []).extend([root + '/' + key, root + '/' + key + '[0]'])
                        print('%s %s: %s -> %s' % (stats_label(category, row, p), column, have, cell))
                        continue
                    for at, o in resolve(b, key, off):
                        changed, taken = key.write(b, o, cell)
                        written.setdefault(p, []).extend(root + at + q for q in changed)
                        if taken or rec(b, o)[3] == T_INDEXED:
                            lists.setdefault(p, set()).add(root + at)
                    print('%s %s: %s -> %s' % (stats_label(category, row, p), column, have, cell))
                    continue
                spots = resolve(b, key, off)
                parent, _, name = key.rpartition('/')
                tables = resolve(b, parent, off) if parent else [('', off)]
                if not cell or not spots and (column not in category.get('add', ()) or len(tables) != 1 or
                                              rec(b, tables[0][1])[3] != T_NAMED):
                    raise ValueError('%s %s (%s): the row says %r, the config %r (an empty cell: no such key)'
                                     % (stats_label(category, row, p), column, key, cell, have))
                if not spots:  # a key the config lacks, in its table: a float, true/false or a text
                    add_value(b, (root + tables[0][0])[1:], name, cell == 'true' if cell in ('true', 'false') else
                              float(cell) if NUMBER.fullmatch(cell) else cell)
                    written.setdefault(p, []).append(root + tables[0][0] + '/' + name)
                for at, o in spots:
                    if not same_cell(cell, cell_text(b, o)):
                        write_cell(b, o, cell)
                        written.setdefault(p, []).append(root + at)
                print('%s %s: %s -> %s' % (stats_label(category, row, p), column, have, cell))
            for at, o in resolve(b, 'default_modifications', off) if built_in_order(columns) else ():
                was = built_in_kinds(b, o)
                moved = sort_built_ins(b, o, built_in_order(columns))
                if moved:
                    written.setdefault(p, []).extend(root + at + '[%d]' % k for k in moved)
                    lists.setdefault(p, set()).add(root + at)
                    print('%s built-in order: %s -> %s' % (stats_label(category, row, p), was, built_in_kinds(b, o)))
            if stats_differences(b, off, columns, rows[row], row, present):
                raise ValueError('%s: does not read back as its row' % stats_label(category, row, p))
            if category.get('card_order'):  # its card is the table's: every line made, in its order
                try:
                    want = category['cards'](b, read)
                    was = {d[0]: d[1:] for d in card_differences(b, lambda _: want, category['card_order'])}
                    changed = write_card(b, want, category['card_order'])
                except ValueError as e:
                    raise ValueError('%s: %s' % (stats_label(category, row, p), e)) from None
                if changed is not None:
                    written.setdefault(p, []).extend(root + q for q in changed)
                    lists.setdefault(p, set()).add(root + '/ui_desc/props_list')
                for prop_id, (text, to) in sorted(was.items()):
                    print('card %s %d: %s -> %s' % (p, prop_id, 'none' if text is None else text,
                                                    'none' if to is None else to))
                continue
            try:
                cards = card_differences(b, category['cards']) if category.get('cards') else ()
            except ValueError as e:
                raise ValueError('%s: %s' % (stats_label(category, row, p), e)) from None
            for prop_id, text, want in cards:
                written.setdefault(p, []).append(set_prop(b, prop_id, text, want))
                print('card %s %d: %s -> %s' % (p, prop_id, text, want))
    for p in lists:
        written.setdefault(p, [])
    print('%s: %d rows, %d files written' % (table, len(rows), len(written)))
    return written, made, lists


def stats_moved(category, columns, players, now):
    """[label key] of each match column whose values (each selected one, in order) differ between
    players' configs and the new ones ({path: buf}; a config players lack has none)."""
    match = {c: key for c, key in columns.items()
             if any(c == m or c.startswith(m + '/') or c.startswith(m + '[') for m in category['match'])}

    def values(files):
        return {(row, p): stats_values(files[p], off, match, row)
                for row, places in stats_targets(category, files).items() for p, off in places}
    was, have = values(players), values(now)
    return ['%s %s' % (stats_label(category, row, p), key) for row, p in sorted(was.keys() | have.keys())
            for c, key in match.items() if was.get((row, p), {}).get(c, []) != have.get((row, p), {}).get(c, [])]


def card_differences(buf, card, order=None):
    """[(prop_id, card text, text from the config)] of the card lines that disagree with `card(buf)`, a
    text None where there is no line: one the config makes none of (its text None) is there, or, for a
    card of an `order` (its maker owns every line it names), one it makes is not."""
    try:
        lines = children(buf, find(buf, 'ui_desc/props_list'))
    except KeyError:
        return []
    want, have = card(buf), {}
    for entry in lines:
        prop_id, text = (value_of(buf, find(buf, k, entry)) for k in ('prop_id', 'prop_value'))
        have[prop_id] = text
    out = [(p, text, want[p]) for p, text in have.items() if p in want and want[p] != text]
    if order:
        out += [(p, None, text) for p, text in want.items() if text is not None and p not in have]
    return sorted(out, key=lambda d: d[0])


def write_card(buf, want, order):
    """The card (ui_desc/props_list) made `want`'s ({prop_id: text}, None: no line) in `order`: a line
    corrected, taken out, or made like the weight's (15); a line `want` does not name stays. Returns
    the walk paths of the places below both counts that now hold another line or text, None when the
    card was so already."""
    lst = find(buf, 'ui_desc/props_list')
    entries, old = {}, []
    for entry in children(buf, lst):
        prop_id, text = (value_of(buf, find(buf, k, entry)) for k in ('prop_id', 'prop_value'))
        if prop_id in entries or prop_id not in order:
            raise ValueError('card line %d: %s' % (prop_id, 'twice' if prop_id in entries
                                                   else 'of no place in its order'))
        entries[prop_id] = entry
        old.append((prop_id, text))
    had, new, records = dict(old), [], []
    for prop_id in order:
        text = want.get(prop_id, had.get(prop_id))
        if text is None:
            continue
        new.append((prop_id, text))
        entry = entries.get(prop_id)
        if entry is not None and had[prop_id] == text:
            records.append(bytes(buf[entry:entry + 24]))
            continue
        model = entry if entry is not None else entries[15]
        d, i, crc, t, cnt = rec(buf, model)
        values = {'prop_id': prop_id, 'prop_value': text}
        records.append(REC.pack(copied_table(buf, model, values, 'ui_desc/props_list'), i, crc, t, cnt))
    if new == old:
        return None
    d, i, crc, t, cnt = rec(buf, lst)
    REC.pack_into(buf, lst, append_array(buf, records), i, crc, t, len(records))
    return ['/ui_desc/props_list[%d]/%s' % (k, key) for k in range(min(len(old), len(new))) if old[k] != new[k]
            for key in ('prop_id', 'prop_value')]


def new_config(cells):
    """A config of key paths and cells: `/` a named table, `[i]` an indexed one (items from 0); a cell
    an int, a float (with a point), true/false or a text."""
    root = {}
    for key, cell in cells.items():
        steps = [int(i) if i else name for i, name in re.findall(r'\[(\d+)\]|([^/\[\]]+)', key)]
        node = root
        for step in steps[:-1]:
            node = node.setdefault(step, {})
        node[steps[-1]] = (cell == 'true' if cell in ('true', 'false') else int(cell) if re.fullmatch(r'-?\d+', cell)
                           else float(cell) if NUMBER.fullmatch(cell) else cell)
    buf = bytearray(24)
    buf[:24] = value_record(buf, append(buf, b'\0'), '', root)
    return buf


def live_files(live):
    """{game path: file} of a folder of files at their game paths or flattened (a__b)."""
    return {game_path(os.path.relpath(os.path.join(root, n), live).replace(os.sep, '/')): os.path.join(root, n)
            for root, _, names in os.walk(live) for n in names}


def dump_stats(name, live):
    category = STATS[name]
    files = live_files(live)
    data = {p: bytearray(open(files[p], 'rb').read()) for p in stats_paths(category, files)}
    if 'columns' not in category:
        buf = data.get(category['configs'], bytearray(24))
        print('key\tvalue')
        for q in sorted(q for q, t, _ in walk(buf) if t in (T_BOOL, T_INT, T_FLOAT)):
            print('%s\t%s' % (q[1:], cell_text(buf, find(buf, q[1:]))))
        return
    lines, mixed = ['\t'.join([name] + list(category['columns']))], []
    for row, places in sorted(stats_targets(category, data).items()):
        cells = {c: set() for c in category['columns']}
        for p, off in places:
            for c, v in stats_values(data[p], off, category['columns'], row).items():
                cells[c].update(v)
        mixed += ['row %s %s: %s' % (row, c, ' | '.join(sorted(v))) for c, v in cells.items() if len(v) > 1]
        lines.append('\t'.join([row] + [v.pop() if v else '' for v in cells.values()]))
    if mixed:
        sys.exit('values that differ within a row (a cell unifies them: pick one):\n' + '\n'.join(mixed))
    print('\n'.join(lines))


def prefix_strings(buf, key, prefix):
    """Every string value named `key` gets `prefix` in front (the new strings appended). Returns
    how many."""
    def named(off):
        """(offset, name) of every value under a table; an indexed table's items have no name."""
        t = rec(buf, off)[3]
        out = []
        if t in (T_NAMED, T_INDEXED):
            for c in children(buf, off):
                out.append((c, name_at(buf, rec(buf, c)[1]) if t == T_NAMED else None))
                out += named(c)
        return out
    n = 0
    for off, name in named(0):
        d, i, c, t, cnt = rec(buf, off)
        if t == T_STR and name == key.encode():
            new = prefix.encode() + bytes(buf[d:d + cnt - 1])
            REC.pack_into(buf, off, append(buf, new + b'\0'), i, c, t, len(new) + 1)
            n += 1
    return n


def set_entry(buf, path, where, frm, to, as_float=False):
    """The one entry of the indexed table `path` whose keys match `where`: each key of `frm` must
    hold that value; then each key of `to` takes its value (a number keeps its type but for
    `as_float`, see set_number; a string is appended). Returns the entry's index."""
    lst = find(buf, path)
    if rec(buf, lst)[3] != T_INDEXED:
        raise ValueError('%s is not an indexed table' % path)
    hit = [i for i, e in enumerate(children(buf, lst)) if matches(buf, e, where)]
    if len(hit) != 1:
        raise ValueError('%s: %d entries match %r, not 1' % (path, len(hit), where))
    at = hit[0]
    entry = children(buf, lst)[at]
    def at_key(k):
        try:
            return find(buf, k, entry)
        except KeyError:
            return None
    for k, v in frm.items():
        c = at_key(k)
        if c is None or not same(value_of(buf, c), v):
            raise ValueError('%s[%d]/%s is %r, not %r: the base is not the live data'
                             % (path, at, k, None if c is None else value_of(buf, c), v))
    for k, v in to.items():
        c = at_key(k)
        if c is None:
            raise KeyError('%s[%d]/%s' % (path, at, k))
        d, i, crc, t, cnt = rec(buf, c)
        if t == T_STR:
            new = v.encode()
            REC.pack_into(buf, c, append(buf, new + b'\0'), i, crc, t, len(new) + 1)
        elif t == T_INDEXED:
            if not isinstance(v, list):
                raise ValueError('%s[%d]/%s is an indexed table: its value is a list' % (path, at, k))
            d, _, _, _, cnt = REC.unpack(value_record(buf, 0, '', as_table(v)))
            REC.pack_into(buf, c, d, i, crc, t, cnt)
        elif t > T_STR:
            if not isinstance(v, list) or len(v) != t - 4:
                raise ValueError('%s[%d]/%s takes %d numbers' % (path, at, k, t - 4))
            REC.pack_into(buf, c, append(buf, struct.pack('<%df' % len(v), *v)), i, crc, t, cnt)
        else:
            set_number(buf, '%s[%d]/%s' % (path, at, k), value_of(buf, c), v, as_float)
    return at


def remove_entry(buf, path, where):
    """The one entry of the indexed table `path` whose keys match `where` taken out: the later entries'
    records move down one place in the table's own array, its count drops by one (the last record and
    the entry's own values stay, unreferenced). Returns the entry's index; an entry matched not exactly
    once is refused."""
    lst = find(buf, path)
    if rec(buf, lst)[3] != T_INDEXED:
        raise ValueError('%s is not an indexed table' % path)
    kids = children(buf, lst)
    hit = [i for i, e in enumerate(kids) if rec(buf, e)[3] == T_NAMED and matches(buf, e, where)]
    if len(hit) != 1:
        raise ValueError('%s: %d entries match %r, not 1: the base is not the live data' % (path, len(hit), where))
    at = hit[0]
    for dst, src in zip(kids[at:], kids[at + 1:]):
        buf[dst:dst + 24] = buf[src:src + 24]
    d, i, crc, t, cnt = rec(buf, lst)
    REC.pack_into(buf, lst, d, i, crc, t, cnt - 1)
    return at


def sort_entries(buf, path, key):
    """The entries of the indexed table `path` in ascending order of their number `key` (a stable
    sort), their records moved in place in the table's own array. Returns the new index of each
    entry by its old one; an entry without the key as a number is refused."""
    lst = find(buf, path)
    if rec(buf, lst)[3] != T_INDEXED:
        raise ValueError('%s is not an indexed table' % path)
    kids = children(buf, lst)
    keys = []
    for i, e in enumerate(kids):
        k = child(buf, e, key) if rec(buf, e)[3] == T_NAMED else None
        if k is None or rec(buf, k)[3] not in (T_INT, T_FLOAT):
            raise ValueError('%s[%d] has no number %s' % (path, i, key))
        keys.append(as_number(rec(buf, k)[3], rec(buf, k)[0] & 0xffffffff))
    order = sorted(range(len(kids)), key=keys.__getitem__)
    records = [bytes(buf[e:e + 24]) for e in kids]
    moved = [0] * len(kids)
    for dst, src in enumerate(order):
        buf[kids[dst]:kids[dst] + 24] = records[src]
        moved[src] = dst
    return moved


def remove_lines(source, lines):
    """A text file (startup.cfg: a console command a line, CRLF) without `lines`, each a whole line
    of it exactly once (its end not included); every other byte stays."""
    kept = source.splitlines(keepends=True)
    for line in lines:
        at = [i for i, have in enumerate(kept) if have.rstrip(b'\r\n') == line.encode()]
        if len(at) != 1:
            raise ValueError('%d lines are %r, not 1: the base is not the live data' % (len(at), line))
        del kept[at[0]]
    return bytearray(b''.join(kept))


def resorted(path, lst, moved):
    """A path of the file before the table `lst` was sorted (`moved`: sort_entries'), after it."""
    head = lst + '['
    if not path.startswith(head):
        return path
    k, rest = path[len(head):].split(']', 1)
    return '%s%d]%s' % (head, moved[int(k)], rest)


def add_item(buf, path, where, key, value):
    """`value` after the items of the indexed table `key` of the one entry of `path` whose keys match
    `where`, a record like its first item. Returns (the entry's index, the new item's index)."""
    lst = find(buf, path)
    hit = [i for i, e in enumerate(children(buf, lst)) if matches(buf, e, where)]
    if len(hit) != 1:
        raise ValueError('%s: %d entries match %r, not 1' % (path, len(hit), where))
    table = find(buf, key, children(buf, lst)[hit[0]])
    d, i, crc, t, cnt = rec(buf, table)
    items = children(buf, table)
    if t != T_INDEXED or not items:
        raise ValueError('%s[%d]/%s is not an indexed table with items' % (path, hit[0], key))
    _, ii, icrc, it, icnt = rec(buf, items[0])
    if it == T_STR and isinstance(value, str):
        text = value.encode()
        new = REC.pack(append(buf, text + b'\0'), ii, icrc, it, len(text) + 1)
    elif it == T_INT and isinstance(value, int) and not isinstance(value, bool):
        new = REC.pack(value & 0xffffffff, ii, icrc, it, icnt)
    elif it == T_FLOAT and isinstance(value, (int, float)) and not isinstance(value, bool):
        new = REC.pack(struct.unpack('<I', struct.pack('<f', value))[0], ii, icrc, it, icnt)
    else:
        raise ValueError('%s[%d]/%s holds items of type %d, not %r' % (path, hit[0], key, it, value))
    old = [bytes(buf[c:c + 24]) for c in items]
    REC.pack_into(buf, table, append_array(buf, old + [new]), i, crc, t, cnt + 1)
    return hit[0], cnt


def append_rows(buf, path, rows):
    """`rows` (lists of strings) after the items of the indexed table `path`, each an indexed table
    of strings made like its first item (a UI mapping's [ui key, dictionary key]). Returns the index
    of the first new item."""
    lst = find(buf, path)
    d, i, crc, t, cnt = rec(buf, lst)
    items = children(buf, lst)
    if t != T_INDEXED or not items or rec(buf, items[0])[3] != T_INDEXED:
        raise ValueError('%s is not an indexed table of indexed tables' % path)
    _, ri, rcrc, _, _ = rec(buf, items[0])
    first = children(buf, items[0])
    if not first or rec(buf, first[0])[3] != T_STR:
        raise ValueError('%s[0] holds no string' % path)
    _, si, scrc, _, _ = rec(buf, first[0])
    new = []
    for row in rows:
        texts = [REC.pack(append(buf, v.encode() + b'\0'), si, scrc, T_STR, len(v.encode()) + 1) for v in row]
        new.append(REC.pack(append_array(buf, texts), ri, rcrc, T_INDEXED, len(row)))
    old = [bytes(buf[c:c + 24]) for c in items]
    REC.pack_into(buf, lst, append_array(buf, old + new), i, crc, t, cnt + len(new))
    return cnt


def unshifted(path, lst, at):
    """A path of the file before entry `at` of the table `lst` was taken out, after it; None for a
    path of the entry itself."""
    head = lst + '['
    if not path.startswith(head):
        return path
    k, rest = path[len(head):].split(']', 1)
    if int(k) == at:
        return None
    return '%s%d]%s' % (head, int(k) - (int(k) > at), rest)


CLIP_HEAD = struct.Struct('<HBB')  # bones, event channels, animation type
CLIP_BONE, CLIP_EVENT = 0x48, 0x10
CLIP_NAME_MAX = 31  # the engine copies a channel's name into 32 bytes (0x3A84CA)


def clip_parse(b, *, event_header=CLIP_EVENT):
    """A `.b-spline` clip, the memory image the engine fixes up on load (vostok's
    create_baked_animation_in_place): u16 bones, u8 event channels, u8 type; per bone nine 8-byte
    track pointers, per event channel a 16-byte header (8-byte knots pointer, u16 knots, u8 domains,
    u8 type, 4 unused bytes); every bone's nine tracks (u32 n, n knot/value float pairs); then per
    event channel its knots (f32), its domains (u8) and its NUL-ended name, padded to 4. Every pointer
    is set on load from the counts, never read; the unused and padding bytes are whatever the cooker's
    memory held (kept as they are). Returns (the part up to the event headers, the headers, the
    tracks, the channels, their padding); clip_bytes makes the same bytes again."""
    bones, events, _ = CLIP_HEAD.unpack_from(b, 0)
    heads_at = CLIP_HEAD.size + bones * CLIP_BONE
    heads = [bytes(b[heads_at + event_header * i:heads_at + event_header * (i + 1)]) for i in range(events)]
    off = tracks_at = heads_at + event_header * events
    for _ in range(bones * 9):
        off += 4 + 8 * struct.unpack_from('<I', b, off)[0]
    tracks = bytes(b[tracks_at:off])
    channels, pads = [], []
    for head in heads:
        knots, domains, kind = struct.unpack_from('<HBB', head, 8)
        values = list(struct.unpack_from('<%df' % knots, b, off))
        off += 4 * knots
        end = b.index(b'\0', off + domains)
        name = bytes(b[off + domains:end]).decode()
        size = (domains + len(name) + 1 + 3) // 4 * 4
        channels.append({'name': name, 'type': kind, 'knots': values, 'domains': list(b[off:off + domains])})
        pads.append(bytes(b[end + 1:off + size]))
        off += size
    if off != len(b):
        raise ValueError('a clip ends at %d, its file at %d' % (off, len(b)))
    return bytes(b[:heads_at]), heads, tracks, channels, pads


def clip_bytes(start, heads, tracks, channels, pads):
    """A clip's bytes; a channel past `pads` is padded with zeros."""
    out = bytearray(start)
    out[2] = len(channels)
    for head in heads:
        out += head
    out += tracks
    for i, c in enumerate(channels):
        tail = struct.pack('<%df' % len(c['knots']), *c['knots']) + bytes(c['domains']) + c['name'].encode() + b'\0'
        out += tail + (pads[i] if i < len(pads) else bytes(-len(tail) % 4))
    return out


def clip_end(tracks):
    """The clip's length in frames: the last knot of its first track."""
    n = struct.unpack_from('<I', tracks, 0)[0]
    return struct.unpack_from('<f', tracks, 4 + 8 * (n - 1))[0]


def reload_clip_ratio(config, read_clip):
    """Empty/tactical duration for distinct state-314 clips; None otherwise.

    0x30FC50 normalizes the first hands clip to parameters/reload_time via
    0x30D750. 0x30FE90 selects the tactical/empty pair at that same speed.
    Refuse stance-dependent durations instead of publishing a misleading stat.
    """
    try:
        state = value_of(config, find(config, 'states/reload/state_type'))
    except KeyError:
        return None
    if state != 314:
        return None
    clips = children(config, find(config, 'states/reload/user_animations'))
    if len(clips) != 8:
        raise ValueError('two-clip reload must have eight hands animations')
    names = [value_of(config, off).removeprefix('resources/') for off in clips]
    # Jackhammer and SVU-A use state 314 with the same clip in both slots.
    # Equal durations alone do not imply this: Kedr/Kiparis have distinct clips.
    if all(names[i] == names[i + 1] for i in range(0, 8, 2)):
        return None
    durations = []
    for name in names:
        tracks = clip_parse(read_clip(name + '.b-spline'))[2]
        duration = clip_end(tracks) - struct.unpack_from('<f', tracks, 4)[0]
        if not math.isfinite(duration) or duration <= 0:
            raise ValueError(f'{name}: invalid reload duration {duration}')
        durations.append(duration)
    # Mechanism weapons (patch 420) reuse State 314's second posture bank (`[2..4]`, `[6..8]`)
    # for shorter pump/crank strokes while keeping 1P/3P identical (`[:4] == [4:]`).
    try:
        find(config, 'parameters/mechanism_kind')
        has_mech = True
    except KeyError:
        has_mech = False
    if has_mech:
        if any(not math.isclose(durations[i], durations[i + 4], rel_tol=1e-6) for i in range(4)):
            raise ValueError(f'mechanism reload/pump durations vary by view: {durations}')
    elif any(not math.isclose(d, durations[i % 2], rel_tol=1e-6) for i, d in enumerate(durations)):
        raise ValueError(f'reload durations vary by stance/view: {durations}')
    return durations[1] / durations[0]


def retime_clip(source, scale):
    """Scale the time axis of every bone curve and event; keep poses and event payloads exact."""
    if not math.isfinite(scale) or scale <= 0:
        raise ValueError('invalid animation time scale')
    start, heads, tracks, channels, pads = clip_parse(source)
    if clip_bytes(start, heads, tracks, channels, pads) != source:
        raise ValueError('reload clip does not roundtrip')
    changed = bytearray(tracks)
    off = 0
    while off < len(tracks):
        count = struct.unpack_from('<I', tracks, off)[0]
        for i in range(count):
            at = off + 4 + 8 * i
            time = struct.unpack_from('<f', tracks, at)[0] * scale
            if not math.isfinite(time):
                raise ValueError('invalid animation knot')
            struct.pack_into('<f', changed, at, time)
        off += 4 + count * 8
    events = [dict(c, knots=[k * scale for k in c['knots']]) for c in channels]
    if any(not math.isfinite(k) for c in events for k in c['knots']):
        raise ValueError('invalid animation event time')
    return clip_bytes(start, heads, changed, events, pads)


def retime_reload(config, weapon, read_asset):
    """Compile an explicit tactical/empty pair to private clips for the unmodified 0.26g engine.

    Returns generated assets and changed config paths. Item clips use the corresponding hands'
    scale, preserving their timing relative to the hands. All stances/views must agree.
    """
    try:
        empty = value_of(config, find(config, 'parameters/reload_empty_time'))
    except KeyError:
        return {}, []
    tactical = value_of(config, find(config, 'parameters/reload_time'))
    if any(not math.isfinite(t) or t <= 0 for t in (tactical, empty)):
        raise ValueError('reload times must be finite and positive')
    if reload_clip_ratio(config, read_asset) is None:
        raise ValueError('explicit empty time requires distinct state-314 reload clips')
    if not re.fullmatch(r'wpn_[a-z0-9_]+', weapon):
        raise ValueError('invalid reload weapon name')
    hands = [value_of(config, o) for o in children(config, find(config, 'states/reload/user_animations'))]
    scales = []
    for name, seconds in zip(hands[:2], (tactical, empty)):
        tracks = clip_parse(read_asset(name.removeprefix('resources/') + '.b-spline'))[2]
        frames = clip_end(tracks) - struct.unpack_from('<f', tracks, 4)[0]
        scales.append(30 * seconds / frames)
    assets, written = {}, []
    for key, count, label in [('user_animations', 8, 'hands'), ('animations', 2, 'item')]:
        path = 'states/reload/' + key
        names = [value_of(config, o) for o in children(config, find(config, path))]
        if len(names) != count:
            raise ValueError(f'reload {key} must have {count} clips')
        for i, name in enumerate(names):
            source = name.removeprefix('resources/')
            stem = f'animations/single/weapons/srp_reload/{weapon}/{label}_{i}'
            if source.startswith(f'animations/single/weapons/srp_reload/{weapon}/'):
                raise ValueError('reload retiming must start from the original clips')
            assets[stem + '.b-spline'] = retime_clip(read_asset(source + '.b-spline'), scales[i % 2])
            assets[stem + '.bones_names'] = read_asset(source + '.bones_names')
            edit_text(config, f'{path}[{i}]', name, 'resources/' + stem)
            written.append(f'/{path}[{i}]')
    written.append(reload_ratio_card(config, assets.__getitem__, empty / tactical))
    return assets, written


def reload_ratio_card(config, read, expected):
    actual = reload_clip_ratio(config, read)
    if actual is None or not math.isclose(actual, expected, rel_tol=1e-6):
        raise ValueError('retimed reload does not reproduce the explicit durations')
    # UI metadata was generated before the stat table and must follow the compiled pair.
    props = children(config, find(config, 'ui_desc/props_list'))
    for prop in props:
        if value_of(config, find(config, 'prop_id', prop)) == 162:
            old = value_of(config, find(config, 'prop_value', prop))
            return set_prop(config, 162, old, format(actual, '.9g'))
    raise ValueError('retimed reload lacks tactical UI metadata')


def borrow_reload_hands(config, donor, clips):
    """Use a compiled pair at the recipient's speed. Its own item animations and events stay intact."""
    tactical = value_of(config, find(config, 'parameters/reload_time'))
    empty = value_of(config, find(config, 'parameters/reload_empty_time'))
    if any(not math.isfinite(t) or t <= 0 for t in (tactical, empty)):
        raise ValueError('reload times must be finite and positive')
    path = 'states/reload/user_animations'
    hands = children(config, find(config, path))
    if len(hands) != 8:
        raise ValueError('shared reload needs all eight hand clips')
    written = []
    for i, off in enumerate(hands):
        key = f'{path}[{i}]'
        name = f'animations/single/weapons/srp_reload/{donor}/hands_{i}'
        if any(name + suffix not in clips for suffix in ('.b-spline', '.bones_names')):
            raise ValueError(f'missing compiled reload {name}')
        edit_text(config, key, value_of(config, off), 'resources/' + name)
        written.append('/' + key)
    written.append(reload_ratio_card(config, clips.__getitem__, empty / tactical))
    return written


RELOAD_COMMIT = 'reload_commit'  # the channel client patch 205 subscribes a magazine reload to
RELOAD_COMMIT_SEATED = 1         # its one domain value: the new ammunition is in the gun
RELOAD_COMMIT_TYPE = 2           # an event channel's type, as the clips' own (sound_events, shoot)
# The reload states whose end loads the magazine (weapon_core_reload_state_base::on_animation_end_impl
# 0x310E40): 303 one clip, 314 a tactical and an empty one, 311 a double barrel's two.
RELOAD_COMMIT_STATES = (303, 311, 314)
# A sound of the new ammunition going in: a magazine in or set (not its _ready or _start), a belt laid,
# a shell loaded, a revolver's shells or a stripper's rounds in.
SEAT_SOUND = re.compile(r'(mag_(in|set|slide_in|in_set|set_in|in_rnd|power_set)|belt_(set|on)|(^|_)load_\d'
                        r'|shells_in|bullets_in)(_\d+)?$')


def reload_sounds(config, aliases=None):
    """The reload state's first-view sounds (their last path part), in the list's order."""
    names = (value_of(config, children(config, sound)[1])
             for sound in children(config, find(config, 'states/reload/sounds/first_view')))
    aliases = aliases or {}
    return [aliases.get(name, name.rsplit('/', 1)[-1]) for name in names]


def reload_seat(channels, sounds):
    """The frame of a reload clip's seat: its last sound event whose sound is SEAT_SOUND's. A knot of
    domain 255 plays the list's next sound (weapon_sound_effect::on_sound_event 0x297D11: the index
    from 0FFh, a byte, then modulo the list), any other the sound of that index. None without one."""
    events = [c for c in channels if c['name'] == 'sound_events']
    if len(events) != 1 or not sounds:
        return None
    seat, index = None, 0xff
    for knot, domain in zip(events[0]['knots'], events[0]['domains']):
        index = ((index + 1) & 0xff) % len(sounds) if domain == 255 else domain
        if index < len(sounds) and SEAT_SOUND.search(sounds[index]):
            seat = knot
    return seat


def reload_commit_seats(config, read_clip, aliases=None, authored=None):
    """{item reload clip: its seat frame} of a magazine reload's config; {} for another reload."""
    try:
        state = value_of(config, find(config, 'states/reload/state_type'))
    except KeyError:
        return {}
    if state not in RELOAD_COMMIT_STATES:
        return {}
    sounds = reload_sounds(config, aliases)
    seats = {}
    for off in children(config, find(config, 'states/reload/animations')):
        clip = value_of(config, off).removeprefix('resources/') + '.b-spline'
        if authored and clip in authored:
            seats[clip] = authored[clip]
            continue
        _, _, tracks, channels, _ = clip_parse(read_clip(clip))
        seat = reload_seat(channels, sounds)
        if seat is None or not 0 <= seat < clip_end(tracks):
            raise ValueError(f'{clip}: no seat sound in {sounds}')
        seats[clip] = seat
    return seats


def f32(values):
    return [struct.unpack('<f', struct.pack('<f', v))[0] for v in values]


def check_authored_reload(buf, frame, path):
    """Preserve exactly the imported event, including its timing relative to the pose."""
    _, _, tracks, channels, _ = clip_parse(buf)
    events = [c for c in channels if c['name'] == RELOAD_COMMIT]
    expected = dict(name=RELOAD_COMMIT, type=RELOAD_COMMIT_TYPE,
                    knots=f32([frame]), domains=[RELOAD_COMMIT_SEATED])
    if events != [expected] or not 0 <= events[0]['knots'][0] < clip_end(tracks):
        raise ValueError(f'{path}: expected a single authored reload at frame {frame}, got {events}')


def commit_reload(buf, seat):
    """The item reload clip `buf` with the channel client patch 205 loads the magazine at, its knot at
    `seat` (reload_commit_seats')."""
    add_event_channel(buf, clip_parse(buf)[3], {'name': RELOAD_COMMIT, 'type': RELOAD_COMMIT_TYPE, 'knots': [seat],
                                               'domains': [RELOAD_COMMIT_SEATED]})


def add_event_channel(buf, frm, add):
    """`buf` with the event channel `add` after the channels `frm` (its live ones, checked)."""
    start, heads, tracks, channels, pads = clip_parse(buf)
    if clip_bytes(start, heads, tracks, channels, pads) != buf:
        sys.exit('add_event_channel: the clip does not read back byte for byte')
    want = [dict(c, knots=f32(c['knots'])) for c in frm]
    if channels != want:
        sys.exit('add_event_channel: the live channels are %s, not %s' % (channels, frm))
    new = dict(add, knots=f32(add['knots']))
    end = clip_end(tracks)
    if new['name'] in [c['name'] for c in channels] or len(new['name'].encode()) > CLIP_NAME_MAX \
            or not new['knots'] or len(new['knots']) != len(new['domains']) \
            or new['knots'] != sorted(new['knots']) or not 0 <= new['knots'][0] <= new['knots'][-1] < end \
            or not all(0 <= d < 255 for d in new['domains']) or not 0 <= new['type'] < 256:
        sys.exit('add_event_channel: %s does not fit a clip of %g frames with %s' % (add, end, channels))
    head = bytes(8) + struct.pack('<HBB', len(new['knots']), len(new['domains']), new['type']) + bytes(4)
    out = clip_bytes(start, heads + [head], tracks, channels + [new], pads)
    s2, h2, t2, c2, p2 = clip_parse(out)  # read back
    if s2[:2] + s2[3:] != start[:2] + start[3:] or s2[2] != len(heads) + 1 or h2 != heads + [head] \
            or t2 != tracks or c2 != channels + [new] or p2[:-1] != pads:
        sys.exit('add_event_channel: the edited clip reads back otherwise')
    buf[:] = out


def movement_sound_track(source, old, target):
    """Replace one audio channel, keeping the native bone tracks and other channels byte for byte.
    A `player_sound_events` target is the native track itself, as `old` (the clip as the base has
    it: a loop whose subscribed knots must stay where they are, room-acoustics.md)."""
    start, heads, tracks, channels, pads = clip_parse(source)
    index, = (i for i, c in enumerate(channels) if c['name'] == 'player_sound_events' and c['type'] == 2)
    if old != dict(frames=clip_end(tracks), knots=channels[index]['knots'], domains=channels[index]['domains']):
        raise ValueError(f'movement sound track differs from {old}')
    if target['channel'] == 'player_sound_events':
        if dict(target, channel=None) != dict(old, channel=None):
            raise ValueError(f'a native movement sound track stays as it is: {target} is not {old}')
        return bytes(source)
    frames, knots, domains = target['frames'], target['knots'], target['domains']
    if (not math.isfinite(frames) or frames <= 0 or not knots or len(knots) != len(domains)
            or not all(0 <= k < frames for k in knots) or sorted(set(knots)) != knots
            or not all(d in (3, 4, 5, 6) for d in domains) or len(knots) > 255):
        raise ValueError(f'invalid movement sound track {target}')
    if frames != old['frames']:
        raise ValueError('an audio edit cannot retime the body')
    if target['channel'] != 'srp_movement_audio' or any(d not in (0, 1) for d in old['domains']):
        raise ValueError('movement split needs a retail audio track and native left/right body contacts')
    # Preserve the body's contact knots. Distinct event domains let the shared
    # native callback recognize visual contacts even during animation blends.
    body = channels[index]
    body['name'] = 'srp_body_contacts'
    body['domains'] = [7 + side for side in body['domains']]
    pads[index] = bytes(-(len(body['domains']) + len(body['name']) + 1) % 4)
    separated = bytearray(clip_bytes(start, heads, tracks, channels, pads))
    add_event_channel(separated, channels, dict(name=target['channel'], type=2, knots=knots, domains=domains))
    return bytes(separated)


CLIP_INTERVALS = 'anim_intervals'  # the time-sync intervals (create_animation_intervals): kept where they are
CLIP_ROOT = 'object_movement'      # the root motion: its translation re-based across the old loop seam
# A rotated clip's event knots stay at the frames the clip had them (docs/notes/phase-aligned-runs.md):
# base_player::tick_animations ticks the tree to each next event, and in a blend the synchronised clips'
# time runs on from each split, so where a knot is changes how the player moves. Replays of rotated clips
# with their knots carried to new frames had a tick standing still or one tick's step backwards inside a
# blend (the strafes' knots 7 and 16 to 19 of 24, the sprints' 10, 11 and 16 of 18), as moved knots had
# before (17 and 17.9 of the sprint; one on an interval boundary drifted metres); with the knots at their
# own frames the rotated clips moved as main's do.


def _spline_tracks(tracks):
    """A clip's tracks as [(knots, points)] (each a list of floats), in file order."""
    out, off = [], 0
    while off < len(tracks):
        n = struct.unpack_from('<I', tracks, off)[0]
        pairs = struct.unpack_from('<%df' % (2 * n), tracks, off + 4)
        out.append((list(pairs[0::2]), list(pairs[1::2])))
        off += 4 + 8 * n
    return out


def _spline_bytes(track_list):
    out = bytearray()
    for knots, points in track_list:
        out += struct.pack('<I', len(knots))
        for k, p in zip(knots, points):
            out += struct.pack('<ff', k, p)
    return bytes(out)


def _bezier_segments(knots, points):
    """[(start, end, [P0..P3])] of a track in the clips' piecewise Bezier form (the first knot four times,
    each inner one three, the last once, a point a knot, the last point unused), or None otherwise."""
    n = (len(knots) - 2) // 3
    if n < 1 or len(knots) != 3 * n + 2 or len(points) != len(knots) or knots[:4] != [knots[0]] * 4:
        return None
    times = [knots[0]] + [knots[4 + 3 * i] for i in range(n - 1)] + [knots[-1]]
    for i in range(n - 1):
        if knots[4 + 3 * i:7 + 3 * i] != [times[i + 1]] * 3:
            return None
    if any(b <= a for a, b in zip(times, times[1:])):
        return None
    return [(times[i], times[i + 1], points[3 * i:3 * i + 4]) for i in range(n)]


def _general_segments(knots, points):
    """Any track's spans as Bezier segments (vostok's non-uniform cubic B-spline basis, the evaluation
    get_spline_params does; scripts/battery-hit/clips.py's Channel.coefficients)."""
    k = lambda i: knots[min(max(i, 0), len(knots) - 1)]
    p = lambda i: points[min(max(i, 0), len(points) - 1)]
    out = []
    for i in range(3, len(knots) - 1):
        if k(i + 1) - k(i) < 1e-7:
            continue
        dm1, d0, d1, d2, d3 = (k(i - 1) - k(i - 2), k(i) - k(i - 1), k(i + 1) - k(i), k(i + 2) - k(i + 1),
                               k(i + 3) - k(i + 2))
        k0 = 1 / (d1 * (d1 + d0) * (d1 + d0 + dm1))
        k11 = 1 / (d1 * (d1 + d0) * (d1 + d0 + d2))
        k12 = 1 / (d1 * (d1 + d2) * (d1 + d0 + d2))
        k22 = 1 / (d1 * (d1 + d2) * (d1 + d2 + d3))
        f = [[k22, -k11 - k12 - k22, k0 + k11 + k12, -k0],
             [0, k11 * (d1 - 2 * d0) + k12 * (d1 + d2 - d0) + k22 * (d1 + d2 + d3),
              k0 * (dm1 + d0 - 2 * d1) + k11 * (-2 * d1 - d2 + d0) + k12 * (-2 * (d1 + d2)), k0 * 3 * d1],
             [0, k11 * (2 * d0 * d1 - d0 * d0) + k12 * (d0 * (d1 + d2)),
              k0 * (d1 * d1 - 2 * d1 * (dm1 + d0)) + k11 * (-d0 * d1 + (d1 - d0) * (d1 + d2))
              + k12 * ((d1 + d2) * (d1 + d2)), -k0 * 3 * d1 * d1],
             [0, k11 * (d1 * d0 * d0), k0 * (d1 * d1 * (dm1 + d0)) + k11 * (d1 * d0 * (d1 + d2)),
              k0 * d1 * d1 * d1]]
        q = [p(i), p(i - 1), p(i - 2), p(i - 3)]
        c0, c1, c2, c3 = (sum(a * b for a, b in zip(f[r], q)) for r in (3, 2, 1, 0))
        out.append((k(i), k(i + 1), [c0, c0 + c1 * d1 / 3, c0 + 2 * c1 * d1 / 3 + c2 * d1 * d1 / 3,
                                     c0 + c1 * d1 + c2 * d1 * d1 + c3 * d1 ** 3]))
    return out


def _split_segments(segs, s):
    """Split a piecewise cubic at s, preserving both halves in the original time domain."""
    before, after = [], []
    for a, b, P in segs:
        if b <= s:
            before.append((a, b, P))
        elif a >= s:
            after.append((a, b, P))
        else:  # de Casteljau at s
            u = (s - a) / (b - a)
            lerp = lambda x, y: x + (y - x) * u
            p01, p12, p23 = lerp(P[0], P[1]), lerp(P[1], P[2]), lerp(P[2], P[3])
            p012, p123 = lerp(p01, p12), lerp(p12, p23)
            mid = lerp(p012, p123)
            before.append((a, s, [P[0], p01, p012, mid]))
            after.append((s, b, [mid, p123, p23, P[3]]))
    return before, after


def _bezier_track(segments, unused):
    """The game's knot and point arrays for contiguous cubic Bezier segments."""
    knots, points = [segments[0][0]] * 4, [segments[0][2][0]]
    for i, (_, end, P) in enumerate(segments):
        points += P[1:]
        knots += [end] * (3 if i < len(segments) - 1 else 1)
    return knots, points + [unused]


def _rotate_track(knots, points, s, length, root):
    """One track started at `s` (0 < s < length); `root`: a root translation, its value re-based so that
    the loop's travel is kept. Returns (knots, points, the old loop seam's mismatch)."""
    if len(knots) == 5 and len(set(points[:4])) == 1:
        return knots, points, 0.0  # a constant
    segs = _bezier_segments(knots, points) or _general_segments(knots, points)
    if not segs or segs[0][0] != 0 or segs[-1][1] != length:
        raise ValueError('rotate_clip: a track does not span the clip (0..%g)' % length)
    tail, head = _split_segments(segs, s)
    f0, fs, fl = segs[0][2][0], head[0][2][0], segs[-1][2][3]
    lift_head, lift_tail = (f0 - fs, fl - fs) if root else (0.0, 0.0)
    new = [(a - s, b - s, [p + lift_head for p in P]) for a, b, P in head] \
        + [(a + length - s, b + length - s, [p + lift_tail for p in P]) for a, b, P in tail]
    seam = abs((fl + lift_head) - (f0 + lift_tail))
    return (*_bezier_track(new, points[-1]), seam)


def tactical_clip(source, frames, cut, blend):
    """Keep the original motion either side of the cut and match both poses and velocities at the joins."""
    start, heads, tracks, channels, _ = clip_parse(source)
    leave, resume = cut
    skip = resume - leave - blend
    if not (0 < leave < resume < frames and 0 < blend < resume - leave):
        raise ValueError('invalid tactical reload cut')
    curves = []
    for knots, points in _spline_tracks(tracks):
        segs = _bezier_segments(knots, points) or _general_segments(knots, points)
        if not segs or segs[0][0] != 0 or segs[-1][1] != frames:
            raise ValueError('tactical reload: hands and item must span the same frames')
        before, rest = _split_segments(segs, leave)
        _, after = _split_segments(rest, resume)
        a, _, left = before[-1]
        _, b, right = after[0]
        # A cubic's end velocity is three times the last control edge divided by its duration.
        p = left[3] + (left[3] - left[2]) * blend / (leave - a)
        q = right[0] - (right[1] - right[0]) * blend / (b - resume)
        bridge = (leave, leave + blend, [left[3], p, q, right[0]])
        shifted = [(a - skip, b - skip, P) for a, b, P in after]
        curves.append(_bezier_track(before + [bridge] + shifted, points[-1]))

    for i, channel in enumerate(channels):
        knots = channel['knots']
        if channel['type'] != 2 or len(knots) != len(channel['domains']):
            raise ValueError('tactical reload: expected point events')
        if channel['name'] == 'sound_events':
            # Domain 255 plays the next sound. Only a suffix can be removed without reindexing.
            count = sum(t <= leave for t in knots)
            if not count or any(t >= resume for t in knots):
                raise ValueError('tactical reload: expected only trailing sounds in the cut')
            channel['knots'] = knots[:count]
            channel['domains'] = channel['domains'][:count]
            heads[i] = heads[i][:8] + struct.pack('<HB', count, count) + heads[i][11:]
        else:
            if any(leave < t < resume for t in knots):
                raise ValueError('tactical reload: cut would drop ' + channel['name'])
            channel['knots'] = [t - skip if t >= resume else t for t in knots]
    return clip_bytes(start, heads, _spline_bytes(curves), channels, [])


def derive_tactical_reload(config, spec, read_asset):
    """Give a state-303 reload a shorter option. State 314 normalizes both clips by the first
    hands clip, so scale just the new pair to the authored ratio and keep the empty assets intact."""
    tactical = value_of(config, find(config, 'parameters/reload_time'))
    empty = value_of(config, find(config, 'parameters/reload_empty_time'))
    if not 0 < tactical < empty or not math.isfinite(empty):
        raise ValueError('expected a shorter tactical reload and a finite empty reload')
    set_number(config, 'states/reload/state_type', 303, 314)
    written = ['/states/reload/state_type']
    assets = {}
    for key, count, digest in [('user_animations', 4, 'hands_sha256'), ('animations', 1, 'item_sha256')]:
        path = 'states/reload/' + key
        names = items_of(config, path)
        if len(names) != count or len(set(names)) != 1 or not names[0].startswith('resources/animations/'):
            raise ValueError(f'{path}: expected one common reload clip')
        source = names[0].removeprefix('resources/')
        target = source + '_tactic'
        original = read_asset(source + '.b-spline')
        if hashlib.sha256(original).hexdigest() != spec[digest]:
            raise ValueError('tactical reload: source changed at ' + source)
        clip = tactical_clip(original, spec['frames'], spec['cut'], spec['blend'])
        scale = (spec['frames'] * tactical / empty) / clip_end(clip_parse(clip)[2])
        assets[target + '.b-spline'] = retime_clip(clip, scale)
        assets[target + '.bones_names'] = read_asset(source + '.bones_names')
        off = find(config, path)
        _, name, crc, kind, _ = rec(config, off)
        pair = ['resources/' + target, names[0]]
        data, _, _, _, size = REC.unpack(value_record(config, 0, '', as_table(pair * count)))
        REC.pack_into(config, off, data, name, crc, kind, size)
        written.extend(f'/{path}[{i}]' for i in range(count))

    def read(path):
        return assets[path] if path in assets else read_asset(path)

    ratio = reload_clip_ratio(config, read)
    if not math.isclose(ratio, empty / tactical, rel_tol=1e-6):
        raise ValueError('tactical reload did not reproduce the explicit durations')
    reload_commit_seats(config, read)
    # The stats table saw a single clip. Add the ratio in its usual place on the card.
    written.extend(write_card(config, {162: format(ratio, '.9g')}, WEAPON_CARD_ORDER) or [])
    return assets, written


def _knots_kept(carried, frames, length):
    """The clip's own knot frames (sorted) given to the carried knots (sorted, as many): knot i takes frame
    (i + r) mod n for the r with the least total distance around the loop (earlier r on a tie), so every
    knot keeps its order and takes the nearest of the frames the clip had. Returns the frame of each knot."""
    n = len(frames)
    around = lambda a, b: min(abs(a - b), length - abs(a - b))
    r = min(range(n), key=lambda r: (sum(around(carried[i], frames[(i + r) % n]) for i in range(n)), r))
    return [frames[(i + r) % n] for i in range(n)]


def rotate_clip(source, names, frames):
    """A looping clip that starts `frames` later: every bone track rotated (its span split at the new
    start), the root (`object_movement`) translation re-based so that the travel over a loop is the
    same, and the time-sync intervals (`anim_intervals`) left where they are. Every other event channel
    keeps the frames it had: carried with the bones, each knot (its domain: a contact's foot) goes to the
    nearest of them, in order (_knots_kept). Returns (bytes, [(channel, carried to, kept at)], the largest
    mismatch of a non-root track across the old loop seam)."""
    start, heads, tracks, channels, pads = clip_parse(source)
    if clip_bytes(start, heads, tracks, channels, pads) != source:
        raise ValueError('rotate_clip: the clip does not read back byte for byte')
    length = clip_end(tracks)
    s = frames % length
    if s == 0:
        return bytes(source), [], 0.0
    bones = CLIP_HEAD.unpack_from(source, 0)[0]
    if len(names) != bones:
        raise ValueError('rotate_clip: %d bone names for %d bones' % (len(names), bones))
    new, worst = [], 0.0
    for i, (k, p) in enumerate(_spline_tracks(tracks)):
        bone, channel = divmod(i, 9)
        root = names[bone] == CLIP_ROOT and channel < 3
        k2, p2, seam = _rotate_track(k, p, s, length, root)
        if not root:
            worst = max(worst, seam)
        new.append((k2, p2))
    moved, out_channels = [], []
    for c in channels:
        if c['name'] == CLIP_INTERVALS:
            out_channels.append(c)
            continue
        pairs = sorted(((k - s) % length, d) for k, d in zip(c['knots'], c['domains']))
        kept = _knots_kept([k for k, _ in pairs], list(c['knots']), length)
        moved += [(c['name'], k, f) for (k, _), f in zip(pairs, kept) if k != f]
        pairs = sorted(zip(kept, [d for _, d in pairs]))
        knots = [k for k, _ in pairs]
        out_channels.append(dict(c, knots=knots, domains=[d for _, d in pairs]))
    out = clip_bytes(start, heads, _spline_bytes(new), out_channels, pads)
    s2, h2, t2, c2, _ = clip_parse(out)  # read back
    if s2 != start or h2 != heads or clip_end(t2) != length or [c['name'] for c in c2] != [c['name'] for c in channels]:
        raise ValueError('rotate_clip: the rotated clip reads back otherwise')
    return bytes(out), moved, worst


def scale_bone_motion(source, names, bone, by, anchor='first'):
    """Scale a bone's six translation and rotation curves about one endpoint.

    The spline weights sum to one, so scaling every control point about the
    same pose scales the curve's departure from that pose. The first four
    knots clamp the start. Vostok repeats the last knot implicitly, so the
    end is the last used control point, just before the unused trailer.
    """
    start, heads, tracks, channels, pads = clip_parse(source)
    if clip_bytes(start, heads, tracks, channels, pads) != source:
        raise ValueError('the clip does not read back byte for byte')
    if len(names) != CLIP_HEAD.unpack_from(source, 0)[0] or names.count(bone) != 1:
        raise ValueError('%d bone names for %d bones, %d named %s'
                         % (len(names), CLIP_HEAD.unpack_from(source, 0)[0], names.count(bone), bone))
    if not math.isfinite(by) or by < 0:
        raise ValueError('invalid motion scale %r' % by)
    if anchor not in ('first', 'last'):
        raise ValueError('invalid motion anchor %r' % anchor)
    endpoint = 0 if anchor == 'first' else -2
    track_list = _spline_tracks(tracks)
    first = 9 * names.index(bone)
    for i in range(first, first + 6):
        knots, points = track_list[i]
        if len(knots) < 5 or knots[:4] != [knots[0]] * 4:
            raise ValueError('%s channel %d does not start clamped: %s' % (bone, i - first, knots[:5]))
        if anchor == 'last' and knots[-1] - knots[-2] < 1e-7:
            raise ValueError('%s channel %d lacks a final span' % (bone, i - first))
        origin = points[endpoint]
        scaled = f32([origin + by * (p - origin) for p in points[:-1]]) + points[-1:]
        scaled[endpoint] = origin  # preserve the exact endpoint, including signed zero
        track_list[i] = (knots, scaled)
    out = bytes(clip_bytes(start, heads, _spline_bytes(track_list), channels, pads))
    s2, h2, t2, c2, pads2 = clip_parse(out)  # read back: only those points differ
    old, new = _spline_tracks(tracks), _spline_tracks(t2)
    if (s2, h2, c2, pads2) != (start, heads, channels, pads) or len(t2) != len(tracks) or any(
            k != k2 or (p != p2 and not (first <= i < first + 6 and p[endpoint] == p2[endpoint] and p[-1] == p2[-1]))
            for i, ((k, p), (k2, p2)) in enumerate(zip(old, new))):
        raise ValueError('the scaled clip reads back otherwise')
    return out


def game_path(name):
    return name.replace('__', '/')


def make_pose_clip(source, bone_names, spec):
    """Author a full pose clip from a pinned stock rig, with cubic ease in/out.

    Zero-time full-pose channels supply translations, scales and unedited
    bones. Four clamped controls (a,a,b,b), then the final unused control,
    give a + (b-a)*(3*t*t-2*t*t*t) in Vostok's cubic spline basis. Rotations
    are local XYZ radians, deliberately authored on one continuous branch.
    This emits animation assets only; it never edits a stock weapon clip.
    """
    if hashlib.sha256(source).hexdigest() != spec['source_sha256'] \
            or hashlib.sha256(bone_names).hexdigest() != spec['names_sha256']:
        raise ValueError('make_pose_clip: source animation/rig differs from the authored version')
    if source[3] != 0:
        raise ValueError('make_pose_clip: a full pose is required, not an additive clip')
    frames = spec['frames']
    if not isinstance(frames, (int, float)) or not math.isfinite(frames) or not 0 < frames <= 3600:
        raise ValueError('make_pose_clip: frames must be finite and in (0, 3600]')
    names = []
    for at in children(bone_names, find(bone_names, 'bones_names')):
        data, _, _, kind, count = rec(bone_names, at)
        if kind != T_STR:
            raise ValueError('make_pose_clip: bone name is not a string')
        names.append(bytes(bone_names[data:data + count - 1]).decode())
    if len(set(names)) != len(names) or len(names) != CLIP_HEAD.unpack_from(source)[0]:
        raise ValueError('make_pose_clip: bone names do not match the clip')
    for pose in (spec['start'], spec['end']):
        for name, angles in pose.items():
            if name not in names or len(angles) != 3 \
                    or any(not isinstance(a, (int, float)) or not math.isfinite(a) for a in angles):
                raise ValueError('make_pose_clip: unknown bone or invalid XYZ rotation: ' + name)
    tracks = clip_parse(source)[2]
    out = bytearray(CLIP_HEAD.pack(len(names), 0, 0) + bytes(len(names) * CLIP_BONE))
    offset = 0
    for name in names:
        for axis in range(9):
            count = struct.unpack_from('<I', tracks, offset)[0]
            pairs = [struct.unpack_from('<ff', tracks, offset + 4 + i * 8) for i in range(count)]
            offset += 4 + count * 8
            if count < 5 or any(k != 0 for k, _ in pairs[:4]) or pairs[4][0] <= 0:
                raise ValueError('make_pose_clip: source must have a clamped zero-time pose')
            start = end = pairs[0][1]
            if axis in (3, 4, 5):
                start = spec['start'].get(name, [start] * 3)[axis - 3]
                end = spec['end'].get(name, [end] * 3)[axis - 3]
                if abs(end - start) > math.pi:
                    raise ValueError('make_pose_clip: author rotations on the shortest branch: ' + name)
            if not math.isfinite(start) or not math.isfinite(end):
                raise ValueError('make_pose_clip: nonfinite source channel')
            out += struct.pack('<I10f', 5, 0, start, 0, start, 0, end, 0, end, frames, -1e9)
    clip_parse(out)
    return out


def make_held_flower(sources, spec):
    """A separate, pinned static model: discard the stem and centre the flower.

    0.26g static meshes have chunks 3 (u32 count, 32-byte vertices) and
    4 (u32 count, u16 indices). Packed bases, UVs and colours stay byte exact.
    The source model is never overwritten; only the held renderer uses this.
    """
    prefix, output = spec['source'], spec['output']
    if (not output.startswith('models/') or not output.endswith('.model/')
            or '..' in output.split('/') or output == prefix):
        raise ValueError('held flower: expected a distinct model resource path')
    if set(sources) != set(spec['sha256']):
        raise ValueError('held flower: source file set changed')
    for path, data in sources.items():
        if hashlib.sha256(data).hexdigest() != spec['sha256'][path]:
            raise ValueError('held flower: source changed: ' + path)
    mesh_path = next(p for p in sources if p.endswith('/converted_model'))
    mesh = sources[mesh_path]
    kind, size, count = struct.unpack_from('<III', mesh)
    end = 8 + size
    ikind, isize, icount = struct.unpack_from('<III', mesh, end)
    if (kind != 3 or size != 4 + count * 32 or ikind != 4
            or isize != 4 + icount * 2 or end + 8 + isize != len(mesh) or icount % 3):
        raise ValueError('held flower: unexpected static mesh layout')
    positions = [struct.unpack_from('<3f', mesh, 12 + i * 32) for i in range(count)]
    indices = struct.unpack_from('<%dH' % icount, mesh, end + 12)
    if any(i >= count for i in indices) or any(not math.isfinite(x) for p in positions for x in p):
        raise ValueError('held flower: invalid geometry')
    floor = spec['minimum_y']
    kept = [indices[i:i+3] for i in range(0, icount, 3)
            if all(positions[j][1] >= floor for j in indices[i:i+3])]
    used = sorted({j for tri in kept for j in tri})
    if not used or len(used) == count:
        raise ValueError('held flower: crop must remove stem and retain flower')
    lo = [min(positions[j][i] for j in used) for i in range(3)]
    hi = [max(positions[j][i] for j in used) for i in range(3)]
    centre = [(a+b)/2 for a,b in zip(lo,hi)]
    vertices = bytearray()
    for j in used:
        v = bytearray(mesh[12+j*32:12+(j+1)*32])
        struct.pack_into('<3f', v, 0, *(x-c for x,c in zip(positions[j],centre)))
        vertices.extend(v)
    mapping = {old:new for new,old in enumerate(used)}
    ix = [mapping[j] for tri in kept for j in tri]
    result = {output + p[len(prefix):]: bytearray(data) for p,data in sources.items()}
    result[output + mesh_path[len(prefix):]] = (struct.pack('<III',3,4+len(vertices),len(used)) + vertices
        + struct.pack('<III',4,4+len(ix)*2,len(ix)) + struct.pack('<%dH'%len(ix),*ix))
    # Update both aggregate and surface bounds, and the surface mesh counts.
    for path, data in result.items():
        if not path.endswith('/export_properties'): continue
        for name, values in [('bounding_box/min',[a-c for a,c in zip(lo,centre)]),
                             ('bounding_box/max',[a-c for a,c in zip(hi,centre)])]:
            at,_,_,kind,_ = rec(data,find(data,name))
            if kind != 7: raise ValueError('held flower: expected float3 bounds')
            struct.pack_into('<3f',data,at,*values)
        if '/render/export_properties' in path: continue
        at,_,_,kind,_ = rec(data,find(data,'bounding_sphere/center'))
        if kind != 7: raise ValueError('held flower: expected float3 centre')
        struct.pack_into('<3f',data,at,0,0,0)
        radius = max(math.sqrt(sum((x-c)**2 for x,c in zip(positions[j],centre))) for j in used)
        for name, value in [('bounding_sphere/radius',radius),('source/vertices',len(used)),
                            ('source/indices',len(ix)),('source/primitives',len(kept))]:
            raw,_,_,kind,_=rec(data,find(data,name))
            set_number(data,name,as_number(kind,raw & 0xffffffff),value)
    return result


def vegetation_chunks(data):
    """The 0.26g sequential chunk format; validate before dropping editor data."""
    chunks = {}
    offset = 0
    while offset < len(data):
        if len(data) - offset < 8:
            raise ValueError('vegetation: truncated chunk header')
        kind, size = struct.unpack_from('<II', data, offset)
        end = offset + 8 + size
        if kind not in (0x4d, 0x4e, 0x58, 0x59):
            raise ValueError('vegetation: unknown chunk %#x' % kind)
        if kind in chunks or end > len(data):
            raise ValueError('vegetation: duplicate or truncated chunk %#x' % kind)
        chunks[kind] = data[offset:end]
        offset = end
    if 0x58 not in chunks or 0x59 not in chunks:
        raise ValueError('vegetation: missing positions or normals')
    positions, normals = chunks[0x58][8:], chunks[0x59][8:]
    if len(positions) != len(normals) or len(positions) % 12:
        raise ValueError('vegetation: positions/normals must be matching float3 arrays')
    for payload in (positions, normals):
        if any(not math.isfinite(v) for (v,) in struct.iter_unpack('<f', payload)):
            raise ValueError('vegetation: non-finite position or normal')
    return chunks


def mesh_chunks(data):
    """{id: body} of a collision mesh file's sequential chunks (u32 id, u32 size)."""
    chunks, at = {}, 0
    while at < len(data):
        if at + 8 > len(data):
            raise ValueError('mesh: truncated chunk header')
        kind, size = struct.unpack_from('<II', data, at)
        if kind in chunks or at + 8 + size > len(data):
            raise ValueError('mesh: duplicate or truncated chunk %#x' % kind)
        chunks[kind] = data[at + 8:at + 8 + size]
        at += 8 + size
    return chunks


def remove_faces(vertices, indices, face_data, faces):
    """(indices, face_data) of a collision mesh (chunks 0x19 vertices, 0x1a indices, 0x1b face names,
    0x1c a u16 per triangle) without the triangles whose corners are `faces`."""
    v, i, f = mesh_chunks(vertices), mesh_chunks(indices), mesh_chunks(face_data)
    if set(v) != {0x19} or set(i) != {0x1a} or set(f) != {0x1b, 0x1c}:
        raise ValueError('mesh: unexpected chunks')
    points = [p for p in struct.iter_unpack('<3f', v[0x19])]
    tris = [t for t in struct.iter_unpack('<3I', i[0x1a])]
    if len(f[0x1c]) != 2 * len(tris) or any(k >= len(points) for t in tris for k in t):
        raise ValueError('mesh: %d triangles, %d face entries' % (len(tris), len(f[0x1c]) // 2))
    near = lambda a, b: all(abs(x - y) <= 5e-4 for x, y in zip(a, b))
    drop = set()
    for face in faces:
        hit = [n for n, t in enumerate(tris) if all(near(points[k], c) for k, c in zip(t, face))]
        if len(hit) != 1:
            raise ValueError('remove_faces: %d triangles at %r, not 1: the base is not the live data' % (len(hit), face))
        drop |= set(hit)
    keep = [n for n in range(len(tris)) if n not in drop]
    body = b''.join(struct.pack('<3I', *tris[n]) for n in keep)
    faces_body = b''.join(f[0x1c][2 * n:2 * n + 2] for n in keep)
    return (struct.pack('<II', 0x1a, len(body)) + body,
            struct.pack('<II', 0x1b, len(f[0x1b])) + f[0x1b] + struct.pack('<II', 0x1c, len(faces_body)) + faces_body)


def set_bind_pose(data, bones):
    """`render/bind_pose` (`<H` count, then `name\\0` + `<9f` pos/rot/scale per bone) with the named
    bones' rest positions updated in place after checking `from` against the live bytes."""
    if len(data) < 2:
        raise ValueError('bind_pose: truncated header')
    count, = struct.unpack_from('<H', data)
    out = bytearray(data)
    at = 2
    seen = set()
    for _ in range(count):
        end = data.index(0, at)
        name = data[at:end].decode()
        pos_off = end + 1
        if pos_off + 36 > len(data):
            raise ValueError('bind_pose: truncated bone %r' % (name,))
        if name in bones:
            cur = struct.unpack_from('<3f', data, pos_off)
            spec = bones[name]
            if len(spec['from']) != 3 or len(spec['to']) != 3:
                raise ValueError('bind_pose: %s position must have 3 floats' % name)
            if any(abs(a - b) > 1e-4 for a, b in zip(cur, spec['from'])):
                raise ValueError('bind_pose: %s is %r, expected %r' % (name, cur, tuple(spec['from'])))
            struct.pack_into('<3f', out, pos_off, *(float(v) for v in spec['to']))
            seen.add(name)
        at = pos_off + 36
    if at != len(data):
        raise ValueError('bind_pose: %d trailing bytes' % (len(data) - at))
    missing = sorted(set(bones) - seen)
    if missing:
        raise ValueError('bind_pose: missing bone(s): %s' % ', '.join(missing))
    return bytes(out)


def runtime_vegetation(data):
    """Keep complete runtime chunks in original order, including their headers."""
    original = vegetation_chunks(data)
    expected = {kind: chunk for kind, chunk in original.items() if kind in (0x58, 0x59)}
    result = b''.join(expected.values())
    if vegetation_chunks(result) != expected:
        raise ValueError('vegetation: runtime chunks changed on read-back')
    return result


def require_headwear_bind(config, paths):
    """The character cook must use one of the render binds this edit extends."""
    data, _, _, kind, count = rec(config, find(config, 'body_parts/bind_pose'))
    if kind != T_STR:
        raise TypeError('body_parts/bind_pose must be a resource path string')
    reference = bytes(config[data:data + count - 1]).decode('utf-8')
    prefix = 'resources/'
    if not reference.startswith(prefix) or reference[len(prefix):] not in paths:
        raise ValueError('character bind is not extended by append_headwear_bind: ' + reference)


# The movie that names a map by its configs' own text (`ui.map_name`: the rooms, the Matches window,
# Player vs Bots; its table Maps, srp-lobby-tables): those keys are mapped to themselves in its UI mapping.
MAP_NAMES_MOVIE = 'lobby_menu'


def map_names(files):
    """The keys the game mode configs of `files` name their maps by (`mode/ui/map_name`)."""
    names = set()
    for p, f in files.items():
        if p.startswith('gameplay/game_modes/') and p.endswith('.options'):
            b = bytearray(open(f, 'rb').read())
            try:
                off = find(b, 'mode/ui/map_name')
            except (KeyError, AssertionError):
                continue
            names.add(value_of(b, off))
    return names


def config_numbers(files):
    """numbers(key, path) for the texts' numbers of the game data (localization_026g.VALUE): {config:
    its number at `path`} of each gameplay config of `files` holding the text `key` (the live folder
    of a localization list has every one: players_data.py edit_paths)."""
    configs = sorted((p, f) for p, f in files.items() if p.startswith('gameplay/') and p.endswith('.options'))
    naming = {}

    def named(key):
        if key not in naming:
            raw = key.encode()
            naming[key] = {}
            for p, f in configs:
                data = open(f, 'rb').read()
                if raw + b'\0' in data:
                    b = bytearray(data)
                    if any(t == T_STR and v == raw for _, t, v in walk(b)):
                        naming[key][p] = b
        return naming[key]

    def numbers(key, path):
        out = {}
        for p, b in named(key).items():
            try:
                off = find(b, path)
            except (KeyError, AssertionError):
                raise ValueError('%s names %s and has no %s' % (p, key, path))
            if rec(b, off)[3] not in (T_INT, T_FLOAT):
                raise ValueError('%s %s: not a number' % (p, path))
            out[p] = value_of(b, off)
        return out
    return numbers


def _init_readback(compare):
    # Each forked worker inherits the same read-only edits and buffers.
    global _compare_file
    _compare_file = compare


def _read_back(path):
    return _compare_file(path)


def verify_edited(bufs, compare):
    """Read large batches of edited configs back in parallel. Only paths and
    diagnostics cross the pipe, in the same order as the serial comparison."""
    paths = sorted(bufs)
    workers = min(4, os.cpu_count() or 1, len(paths))
    if sys.platform != 'linux' or workers < 2 or sum(map(len, bufs.values())) < 4 * 1024 * 1024:
        yield from map(compare, paths)
        return
    from concurrent.futures import ProcessPoolExecutor
    import multiprocessing
    with ProcessPoolExecutor(workers, mp_context=multiprocessing.get_context('fork'),
                             initializer=_init_readback, initargs=(compare,)) as pool:
        yield from pool.map(_read_back, paths)


def main():
    if sys.argv[1:2] == ['--dump-stats']:
        return dump_stats(*sys.argv[2:4])
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    check = '--check' in sys.argv
    if len(args) != 3:
        sys.exit(__doc__)
    edits_file, live, out = args
    stats = read_stats(edits_file) if edits_file.endswith('.tsv') else None
    edits = json.load(open(edits_file, encoding='utf-8')) if stats is None else stats[0].get('edits', {})
    if not check and os.path.exists(out):
        sys.exit('%s: already there' % out)
    files = live_files(live)
    bufs, made = {}, set()

    def buf(p):
        if p not in bufs:
            if p not in files:
                sys.exit('%s: not in the live folder' % p)
            bufs[p] = bytearray(open(files[p], 'rb').read())
        return bufs[p]

    allowed = {}
    copies = {}
    for e in edits.get('copy', []):
        n = 0
        for p in sorted(fnmatch.filter(files, e['files'])):
            if not p.startswith(e['from']):
                sys.exit('copy: %s does not start with %s' % (p, e['from']))
            q = e['to'] + p[len(e['from']):]
            if q in files or q in copies:
                sys.exit('copy: %s is already there' % q)
            copies[q] = p
            bufs[q] = bytearray(open(files[p], 'rb').read())
            n += 1
        print('copy %s -> %s: %d files' % (e['files'], e['to'], n))
    shifts, added, grown, gone = {}, {}, {}, {}
    for e in edits.get('copy_entries', []):
        source = Path(files[e['source']]).read_bytes()
        table = '/' + e['list']
        for p in e['files']:
            slots = copy_entries(buf(p), source, e['list'], e['where'], e['expected_count'], e['action'])
            paths = [f'{table}[{i}]' for i in slots]
            added.setdefault(p, []).extend(paths)
            if e['action'] == 'replace':
                gone.setdefault(p, []).extend(paths)
            else:
                grown.setdefault(p, {}).setdefault(table, 0)
                grown[p][table] += len(paths)
            print(f'copy_entries {p}{table}: {e["action"]} {len(paths)} from {e["source"]}')
    for e in edits.get('set_value', []):
        for p in e['files']:
            set_value(buf(p), e['path'], e['value'])
            added.setdefault(p, []).append('/' + e['path'])
            gone.setdefault(p, []).append('/' + e['path'])
            print(f'set_value {p} {e["path"]}')
    prefixed = {}
    for e in edits.get('scale', []):
        n = 0
        for p in sorted(fnmatch.filter(list(files) + list(copies), e['files'])):
            b = buf(p)
            off = find(b, e['path'])
            d, _, _, t, _ = rec(b, off)
            old = as_number(t, d & 0xffffffff)
            set_number(b, e['path'], old, round(old * e['by'], 6), as_float=True)
            allowed.setdefault(p, set()).add('/' + e['path'])
            n += 1
        print('scale %s x %g: %d files' % (e['path'], e['by'], n))
    for e in edits.get('prefix_string', []):
        n = 0
        for p in sorted(fnmatch.filter(list(files) + list(copies), e['files'])):
            k = prefix_strings(buf(p), e['key'], e['prefix'])
            if k:
                prefixed.setdefault(p, []).append((e['key'].encode(), e['prefix'].encode()))
                n += k
        print('prefix %s with %s: %d values' % (e['key'], e['prefix'], n))
    for e in edits.get('promote_rolled_defaults', []):
        changed = promoted_defaults(buf, set(e['categories']), e['from_top'])
        for cfg, path, frm, to in changed:
            set_number(buf(cfg), path, frm, to)
            allowed.setdefault(cfg, set()).add('/' + path)
            print('built-in %s %s: %s -> %s' % (cfg, path, frm, to))
        print('promote_rolled_defaults: %d defaults' % len(changed))
    for e in edits.get('set', []):
        set_number(buf(e['file']), e['path'], e['from'], e['to'], e.get('as_float', False))
        allowed.setdefault(e['file'], set()).add('/' + e['path'])
    for e in edits.get('set_vector', []):
        set_vector(buf(e['file']), e['path'], e['from'], e['to'])
        allowed.setdefault(e['file'], set()).add('/' + e['path'])
    for e in edits.get('vertex_boxes', []):
        surfaces = sorted(fnmatch.filter(files, e['files']))
        if not surfaces:
            sys.exit('vertex_boxes %s: no file' % e['files'])
        for p in surfaces:
            mesh = p.rsplit('/', 1)[0] + '/converted_model'
            if mesh not in files:
                sys.exit('%s: not in the live folder' % mesh)
            vertex_box(buf(p), open(files[mesh], 'rb').read())
            allowed.setdefault(p, set()).update({'/bounding_box/min', '/bounding_box/max'})
        print('vertex_boxes %s: %d surfaces' % (e['files'], len(surfaces)))
    for e in edits.get('set_bool', []):
        set_bool(buf(e['file']), e['path'], e['from'], e['to'])
        allowed.setdefault(e['file'], set()).add('/' + e['path'])
    remade = {}  # file -> the indexed tables set_entry made again: anything under them may differ
    for e in edits.get('set_entry', []):
        at = set_entry(buf(e['file']), e['list'], e['where'], e['from'], e['to'], e.get('as_float', False))
        paths = ['/%s[%d]/%s' % (e['list'], at, k) for k in e['to']]
        allowed.setdefault(e['file'], set()).update(paths)
        remade.setdefault(e['file'], set()).update(
            q for q in paths if rec(buf(e['file']), find(buf(e['file']), q[1:]))[3] == T_INDEXED)
    if stats is not None:
        category, columns, rows = stats
        listing = next((a.removeprefix('--rows=') for a in sys.argv if a.startswith('--rows=')), None)
        if listing:
            with open(listing, encoding='utf-8') as named:
                rows = {row: rows[row] for row in named.read().splitlines()}
        data = {p: bytearray(open(files[p], 'rb').read()) for p in stats_paths(category, files)}
        written, made, lists = stats_write(category, columns, rows, data, os.path.basename(edits_file),
                                           lambda path: open(files[path], 'rb').read(), whole=not listing)
        bufs.update({p: data[p] for p in written})
        for p, paths in written.items():
            had = {} if p in made else {q: v for q, _, v in walk(bytearray(open(files[p], 'rb').read()))}
            for lst in lists.get(p, ()):
                # A second bonus can extend a list the first just created. Its whole path is
                # added below. Only a pre-existing list has an old count to compare.
                if lst not in had:
                    continue
                was, now = had[lst], rec(data[p], find(data[p], lst[1:]))[4]
                grown.setdefault(p, {})[lst] = now - was
                added.setdefault(p, []).extend('%s[%d]' % (lst, k) for k in range(was, now))
                gone.setdefault(p, []).extend('%s[%d]' % (lst, k) for k in range(now, was))
            allowed.setdefault(p, set()).update(q for q in paths if q in had or p in made)
            for q in (q for q in paths if q not in had and p not in made and
                      not any(q.startswith(lst + '[') for lst in lists.get(p, ()))):
                table = q[:q.rindex('[')] if q.endswith(']') else q.rpartition('/')[0]
                added.setdefault(p, []).append(q)
                grown.setdefault(p, {}).setdefault(table, 0)
                grown[p][table] += 1
    for e in edits.get('edit_text', []):
        edit_text(buf(e['file']), e['path'], e['from'], e['to'])
        allowed.setdefault(e['file'], set()).add('/' + e['path'])
    for e in edits.get('set_string', []):
        set_string(buf(e['file']), e['path'], e['from'], e['to'])
        allowed.setdefault(e['file'], set()).add('/' + e['path'])
    for e in edits.get('rename_key', []):
        n = 0
        for p in sorted(fnmatch.filter(list(files) + list(copies), e['files'])):
            b = bytearray(open(files[p], 'rb').read()) if p not in bufs else bufs[p]
            if rename_key(b, e['table'], e['from'], e['to']):
                bufs[p] = b
                n += 1
        print('rename %s -> %s: %d files' % (e['from'], e['to'], n))
    for e in edits.get('replace_string', []):
        n = 0
        for p in sorted(fnmatch.filter(list(files) + list(copies), e['files'])):
            b = bytearray(open(files[p], 'rb').read()) if p not in bufs else bufs[p]
            k = replace_string(b, e['from'], e['to'])
            if k:
                bufs[p] = b
                n += k
        print('string %s -> %s: %d values' % (e['from'], e['to'], n))
    for e in edits.get('remove_key', []):
        for key in e['keys']:
            n = 0
            for p in sorted(fnmatch.filter(list(files) + list(copies), e['files'])):
                b = bytearray(open(files[p], 'rb').read()) if p not in bufs else bufs[p]
                if remove_key(b, key):
                    bufs[p] = b
                    gone.setdefault(p, []).append('/' + key)
                    table = '/' + key.rpartition('/')[0] if '/' in key else ''
                    grown.setdefault(p, {}).setdefault(table, 0)
                    grown[p][table] -= 1
                    n += 1
            if not n:
                sys.exit('remove_key: no file of %s has %s' % (e['files'], key))
            print('remove %s: %d files' % (key, n))
    if 'localization' in edits:
        sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'client-patches'))
        from build_localization_026g import compile_catalog
        from localization_026g import FLASH_MOVIES, LANGUAGES, flash_rows, read_config, read_translations
        directory = Path(edits_file).resolve().parent / edits['localization']
        languages = [language for language, *_ in LANGUAGES] + ['original']
        # New languages inherit opaque support files (EULA/profanity data) from
        # English. Every dictionary, old or new, is compiled from its own TSV.
        for language in languages:
            p = f'localization/{language}/localization'
            if p not in files:
                for source in sorted(fnmatch.filter(files, 'localization/english/*')):
                    target = source.replace('localization/english/', f'localization/{language}/', 1)
                    if target not in files:
                        copies[target] = source
                        bufs[target] = bytearray(open(files[source], 'rb').read())
        sources = {language: bytes(buf(f'localization/{language}/localization'))
                   for language in languages}
        compiled = compile_catalog(directory, sources, config_numbers(files))
        mapping = 'localization/flash_movies_localizations.options'
        if mapping in files:
            config, errors = read_config(bytes(buf(mapping)))
            if errors:
                raise ValueError('UI mapping contains invalid UTF-8')
            keys = read_translations(directory / 'english.tsv').keys()
            # (the test maps' configs name theirs by a path no dictionary has)
            names = map_names(files) & set(keys)
            for movie, prefix in FLASH_MOVIES.items():
                table = movie + '_strings'
                have = {row[0]: row[1] for row in config[table]}
                own = flash_rows(keys, prefix) + ([[key, key] for key in sorted(names)] if movie == MAP_NAMES_MOVIE else [])
                if any(have.get(key, ui) != ui for ui, key in own):
                    raise ValueError(f'{table}: an srp text key mapped to another text')
                rows = [row for row in own if row[0] not in have]
                if rows:
                    at = append_rows(buf(mapping), table, rows)
                    for k in range(at, at + len(rows)):
                        added.setdefault(mapping, []).extend(
                            ['/%s[%d]' % (table, k), '/%s[%d][0]' % (table, k), '/%s[%d][1]' % (table, k)])
                    grown.setdefault(mapping, {}).setdefault('/' + table, 0)
                    grown[mapping]['/' + table] += len(rows)
                    config[table] += rows
                print('UI mapping %s: %d texts of srp (and the maps\' names) mapped to themselves' % (table, len(rows)))
            referenced = {row[1] for rows in config.values() for row in rows}
            missing = referenced - keys
            if missing:
                raise ValueError(f'UI mapping keys missing from TSV: {sorted(missing)}')
        for language, result in compiled.items():
            p = f'localization/{language}/localization'
            source = sources[language]
            bufs[p] = bytearray(result)
            old_keys = {q for q, t, _ in walk(source) if t == T_STR}
            new_keys = {q for q, t, _ in walk(result) if t == T_STR}
            allowed.setdefault(p, set()).update(old_keys)
            added.setdefault(p, []).extend(sorted(new_keys - old_keys))
            grown.setdefault(p, {})['/strings'] = len(new_keys) - len(old_keys)
            print('localization %s: %d keys, no fallback' % (p, len(new_keys)))
    for e in edits.get('add_entry', []):
        rows = entry_rows(e, 'values', 'copies')
        if 'copies' in e and (e.get('at_end') is not True or 'after' in e):
            raise ValueError(f'add_entry {e["list"]}: copies require at_end')
        n = 0
        paths = sorted(fnmatch.filter(list(files) + list(copies), e['files']))
        for p in paths:
            b = bytearray(open(files[p], 'rb').read()) if p not in bufs else bufs[p]
            if e.get('only_if'):
                try:
                    find(b, e['only_if'])
                except KeyError:
                    continue
            entries = rows
            if e.get('reload_clip_ratio'):
                # The edit list declares the clips as read-only _inputs so
                # release/build supplies the same composed files players get.
                ratio = reload_clip_ratio(b, lambda path: open(files[path], 'rb').read())
                if ratio is None:
                    continue
                entries = [dict(row, prop_value=format(ratio, '.9g')) for row in rows]
            if ('after' in e) == bool(e.get('at_end')):
                raise ValueError('add_entry %s of %s: "after" or "at_end", one of them' % (e['list'], e['files']))
            at = add_entries(b, e['list'], None if e.get('at_end') else e['after'], e['like'], entries)
            if at is None:
                continue
            bufs[p] = b
            n += 1
            lst = '/' + e['list']
            if 'after' in e:
                shifts.setdefault(p, []).append((lst, at))
                allowed[p] = {shifted(q, lst, at) for q in allowed.get(p, ())}
                added[p] = [shifted(q, lst, at) for q in added.get(p, ())]
            added.setdefault(p, []).extend('%s[%d]' % (lst, i) for i in range(at, at + len(rows)))
            grown.setdefault(p, {}).setdefault(lst, 0)
            grown[p][lst] += len(rows)
        if 'expected_files' in e and n != e['expected_files']:
            raise ValueError('add_entry %s of %s after %s: %d files took it, not %d'
                             % (e['list'], e['files'], e.get('after', 'its end'), n, e['expected_files']))
        label = 'entry' if len(rows) == 1 else f'{len(rows)} entries'
        print('%s %s after %s: %d files' % (label, e['list'], e.get('after', 'its end'), n))
    for e in edits.get('append_entry', []):
        rows = entry_rows(e, 'value', 'values')
        if 'files' in e:
            counts = e.get('expected_counts', [None] * len(e['files']))
            if len(e['files']) != len(counts):
                raise ValueError('append_entry: %d files, %d expected counts' % (len(e['files']), len(counts)))
            targets = list(zip(e['files'], counts))
        else:
            targets = [(e['file'], e.get('expected_count'))]
        for p, expected in targets:
            at = append_entries(buf(p), e['list'], expected, e['unique_key'], rows, e.get('vectors', False))
            table = '/' + e['list']
            grown.setdefault(p, {}).setdefault(table, 0)
            grown[p][table] += len(rows)
            for i in range(at, at + len(rows)):
                added.setdefault(p, []).append('%s[%d]' % (table, i))
                print('append %s %s[%d]' % (p, e['list'], i))
    for e in edits.get('add_key', []):
        add_key(buf(e['file']), e['table'], e['key'], e['text'])
        added.setdefault(e['file'], []).append('/%s/%s' % (e['table'], e['key']))
        grown.setdefault(e['file'], {}).setdefault('/' + e['table'], 0)
        grown[e['file']]['/' + e['table']] += 1
    for e in edits.get('add_value', []):
        # "vectors": the value as append_entry's (a list an indexed table, a list of 2 to 4
        # numbers a native vector): a table holding a list of tables. "copy_of": another
        # config's value, as the rows above leave it.
        if 'copy_of' in e:
            # read, not edited: the source is no file of this list's output unless an edit changes it
            q = e['copy_of']['file']
            if q not in bufs and q not in files:
                sys.exit('%s: not in the live folder' % q)
            source = bufs[q] if q in bufs else bytearray(open(files[q], 'rb').read())
            value = subtree(source, find(source, e['copy_of']['path']))
        else:
            value = e['value']
            if e.get('vectors') or e.get('indexed'):
                value = as_table(value, vectors=e.get('vectors', False))
        for p in e['files']:
            add_value(buf(p), e['table'], e['key'], value)
            table = '/' + e['table'] if e['table'] else ''
            added.setdefault(p, []).append('%s/%s' % (table, e['key']))
            grown.setdefault(p, {}).setdefault(table, 0)
            grown[p][table] += 1
        print('value %s/%s: %d files' % (e['table'], e['key'], len(e['files'])))
    for e in edits.get('append_rows', []):
        k = append_rows(buf(e['file']), e['path'], e['rows'])
        table = '/' + e['path']
        added.setdefault(e['file'], []).extend('%s[%d]' % (table, i) for i in range(k, k + len(e['rows'])))
        grown.setdefault(e['file'], {}).setdefault(table, 0)
        grown[e['file']][table] += len(e['rows'])
    for e in edits.get('add_item', []):
        at, k = add_item(buf(e['file']), e['list'], e['where'], e['key'], e['value'])
        table = '/%s[%d]/%s' % (e['list'], at, e['key'])
        added.setdefault(e['file'], []).append('%s[%d]' % (table, k))
        grown.setdefault(e['file'], {}).setdefault(table, 0)
        grown[e['file']][table] += 1
        print('item %s += %s' % (table, json.dumps(e['value'], ensure_ascii=False)))
    removed = {}
    before_removals = {}  # includes newly copied tables and appended items
    for e in edits.get('remove_item', []):
        before_removals.setdefault(e['file'], {}).setdefault(
            e['path'], items_of(buf(e['file']), e['path']))
        remove_item(buf(e['file']), e['path'], e['value'])
        removed.setdefault(e['file'], {}).setdefault(e['path'], []).append(e['value'])
    for e in edits.get('append_item', []):
        k = len(items_of(buf(e['file']), e['path']))
        append_item(buf(e['file']), e['path'], e['value'])
        # The check below expects the new item and the table's count one more.
        table = '/' + e['path']
        added.setdefault(e['file'], []).append('%s[%d]' % (table, k))
        grown.setdefault(e['file'], {}).setdefault(table, 0)
        grown[e['file']][table] += 1
        print('item %s += %s' % (e['path'], json.dumps(e['value'], ensure_ascii=False)))
    dropped = {}
    for e in edits.get('remove_entry', []):
        at = remove_entry(buf(e['file']), e['list'], e['where'])
        lst = '/' + e['list']
        print('remove %s[%d] %s' % (e['list'], at, json.dumps(e['where'], ensure_ascii=False)))
        dropped.setdefault(e['file'], []).append((lst, at))
        grown[e['file']] = {(unshifted(q, lst, at) or q): n for q, n in grown.get(e['file'], {}).items()}
        grown[e['file']].setdefault(lst, 0)
        grown[e['file']][lst] -= 1
        allowed[e['file']] = {q for q in (unshifted(q, lst, at) for q in allowed.get(e['file'], ())) if q is not None}
        remade[e['file']] = {q for q in (unshifted(q, lst, at) for q in remade.get(e['file'], ())) if q is not None}
        if any(unshifted(a, lst, at) is None for a in added.get(e['file'], ())):
            sys.exit('remove_entry: %s[%d] is an entry this list adds' % (lst, at))
        added[e['file']] = [unshifted(a, lst, at) for a in added.get(e['file'], ())]
    resorts = {}
    for e in edits.get('sort_entries', []):
        lst = '/' + e['list']
        touched = [q for q in list(allowed.get(e['file'], ())) + list(remade.get(e['file'], ()))
                   + list(added.get(e['file'], ())) + list(grown.get(e['file'], {}))
                   + [lst2 for lst2, _ in dropped.get(e['file'], ())] + [lst2 for lst2, _ in shifts.get(e['file'], ())]
                   + ['/' + q2 for q2 in removed.get(e['file'], {})]
                   if q == lst or q.startswith(lst + '[')]
        if touched:
            sys.exit('sort_entries: %s of %s is edited too (%s): sort a list nothing else edits'
                     % (lst, e['file'], touched[0]))
        moved = sort_entries(buf(e['file']), e['list'], e['key'])
        resorts.setdefault(e['file'], []).append((lst, moved))
        print('sort %s by %s: %d of %d entries moved' % (e['list'], e['key'],
                                                          sum(new != old for old, new in enumerate(moved)), len(moved)))
    clips = {}  # animation clips: not configs, so add_event_channel reads them back itself
    part_sets(edits, files, buf, bufs, added, grown, clips)
    derive = {e['file']: e for e in edits.get('derive_tactical_reload', [])}
    for e in edits.get('retime_reload', []):
        shared = dict(e.get('shared_hands', {}))
        paths = sorted(fnmatch.filter(files, e['files']), key=lambda p: (p in shared, p))
        if not paths:
            raise ValueError('retime_reload: no matching weapons')
        for p in paths:
            b = bytearray(open(files[p], 'rb').read())
            read_asset = lambda path: Path(files[path]).read_bytes()
            if p in shared:
                if p in bufs:
                    raise ValueError('shared reload: conflicting output for ' + p)
                written = borrow_reload_hands(b, shared.pop(p), clips)
                bufs[p] = b
                allowed.setdefault(p, set()).update(written)
                continue
            if p in derive:
                assets, written = derive_tactical_reload(b, derive.pop(p), read_asset)
                for lst, count in (('states/reload/user_animations', 4), ('states/reload/animations', 1),
                                   ('ui_desc/props_list', 1)):
                    end = len(children(b, find(b, lst)))
                    grown.setdefault(p, {})['/' + lst] = count
                    added.setdefault(p, []).extend(f'/{lst}[{i}]' for i in range(end - count, end))
            else:
                assets, written = retime_reload(b, os.path.basename(p).removesuffix('.options'), read_asset)
            if not assets:
                continue
            if p in bufs or set(assets) & (set(files) | set(clips)):
                raise ValueError('retime_reload: conflicting output for ' + p)
            bufs[p] = b
            allowed.setdefault(p, set()).update(written)
            clips.update(assets)
            print('retimed reload %s: %d private animation resources' % (p, len(assets)))
        if shared:
            raise ValueError('shared reload missing weapons: ' + ', '.join(shared))
    if derive:
        raise ValueError('derive_tactical_reload outside retime_reload: ' + ', '.join(derive))
    for e in edits.get('reload_commit', []):
        paths = sorted(fnmatch.filter(files, e['files']))
        if not paths:
            raise ValueError('reload_commit: no matching weapons')
        live_clip = lambda path: bytes(clips[path]) if path in clips else open(files[path], 'rb').read()
        seats = {}  # clip: (its seat, the first config that reads it)
        authored = e.get('authored', {})
        for p in paths:
            config = bufs[p] if p in bufs else bytearray(open(files[p], 'rb').read())
            for clip, seat in reload_commit_seats(config, live_clip, e.get('seat_aliases'), authored).items():
                first = seats.setdefault(clip, (seat, p))
                if first[0] != seat:
                    raise ValueError('reload_commit: %s seats at %g for %s, %g for %s' % (clip, first[0], first[1], seat, p))
        if not seats:
            raise ValueError('reload_commit: no magazine reload')
        if missing := authored.keys() - seats.keys():
            raise ValueError('unused authored reloads: ' + ', '.join(sorted(missing)))
        for clip, (seat, _) in sorted(seats.items()):
            buf = bytearray(live_clip(clip))
            if clip in authored:
                check_authored_reload(buf, authored[clip], clip)
                continue
            commit_reload(buf, seat)
            clips[clip] = buf
        print('reload commit: %d clips of %d configs' % (len(seats), len(paths)))
    for e in edits.get('make_held_flower', []):
        made = make_held_flower({p: open(files[p], 'rb').read() for p in e['files']}, e)
        for p, data in made.items():
            if p in files or p in bufs or p in clips:
                raise ValueError('held flower: destination exists: ' + p)
            clips[p] = data
        print('held flower: %d separate model resources' % len(made))
    for e in edits.get('make_pose_clip', []):
        source, names = e['files']
        stem = e['output']
        if not stem.startswith('animations/') or '..' in stem.split('/') or '\\' in stem:
            raise ValueError('make_pose_clip: output must be a new animations/ resource path')
        for suffix in ('.b-spline', '.bones_names'):
            if stem + suffix in files or stem + suffix in bufs or stem + suffix in clips:
                raise ValueError('make_pose_clip: output already exists: ' + stem + suffix)
        source_bytes = open(files[source], 'rb').read()
        names_bytes = open(files[names], 'rb').read()
        clips[stem + '.b-spline'] = make_pose_clip(source_bytes, names_bytes, e)
        clips[stem + '.bones_names'] = names_bytes
        print('pose clip %s: %g frames, %d authored bones' % (stem, e['frames'], len(e['end'])))
    for e in edits.get('files_from_repo', []):
        stem = e['output']
        if not stem.startswith('animations/') or '..' in stem.split('/') or '\\' in stem:
            raise ValueError('files_from_repo: output must be a new animations/ resource path')
        if stem in files or stem in bufs or stem in clips:
            raise ValueError('files_from_repo: output already exists: ' + stem)
        source = Path(edits_file).resolve().parent / e['source']
        data = source.read_bytes()
        if hashlib.sha256(data).hexdigest() != e['sha256']:
            raise ValueError('files_from_repo: %s differs from its pinned sha256' % e['source'])
        if stem.endswith('.b-spline'):
            clip_parse(data)
        clips[stem] = data
        print('file from the repo %s: %d bytes' % (stem, len(data)))
    for e in edits.get('add_event_channel', []):
        p = e['file']
        if p in bufs:
            sys.exit('add_event_channel: %s is edited as a config too' % p)
        if p not in clips:
            if p not in files:
                sys.exit('%s: not in the live folder' % p)
            clips[p] = bytearray(open(files[p], 'rb').read())
        add_event_channel(clips[p], e['from'], e['add'])
        print('event channel %s: %s knots %s domains %s' % (p, e['add']['name'], e['add']['knots'], e['add']['domains']))

    for entry in edits.get('movement_sound_track', []):
        path = entry['file']
        if path in clips or path in bufs:
            raise ValueError(f'conflicting movement sound track edit: {path}')
        clips[path] = movement_sound_track(Path(files[path]).read_bytes(), entry['from'], entry['to'])
        print(f'movement sound track {path}: {entry["to"]}')

    for entry in edits.get('rotate_clip', []):
        globs = [entry['files']] if isinstance(entry['files'], str) else entry['files']
        paths = sorted({p for g in globs for p in fnmatch.filter(files, g) if p.endswith('.b-spline')})
        if not paths:
            sys.exit('rotate_clip: no clip matches %s' % (entry['files'],))
        moved = []
        for path in paths:
            if path in clips or path in bufs:
                raise ValueError(f'rotate_clip: {path} is edited otherwise in this list')
            names = Path(files[path.removesuffix('.b-spline') + '.bones_names']).read_bytes()
            names = [name_at(names, rec(names, at)[0]).decode() for at in children(names, find(names, 'bones_names'))]
            clips[path], knots, seam = rotate_clip(Path(files[path]).read_bytes(), names, entry['frames'])
            moved += [[path, *k] for k in knots]
            print(f'rotate {path} by {entry["frames"]} frames: knots moved {knots}, loop seam {seam:.2g}')
        if moved != entry.get('moved', []):
            sys.exit('rotate_clip: %s moved %s, the list says %s' % (entry['files'], moved, entry.get('moved', [])))

    for entry in edits.get('scale_bone_motion', []):
        users = {}  # clip: the configs that list it
        for p in sorted(fnmatch.filter(files, entry['files'])):
            config = bufs[p] if p in bufs else open(files[p], 'rb').read()
            try:
                listed = children(config, find(config, entry['clips']))
            except KeyError:
                continue
            if not listed:
                sys.exit('scale_bone_motion: %s has no clip at %s' % (p, entry['clips']))
            for off in listed:
                users.setdefault(value_of(config, off).removeprefix('resources/'), []).append(p)
        if not users:
            sys.exit('scale_bone_motion: no config of %s lists clips at %s' % (entry['files'], entry['clips']))
        for stem, configs in sorted(users.items()):
            path, names_path = stem + '.b-spline', stem + '.bones_names'
            if path not in files or names_path not in files:
                sys.exit('scale_bone_motion: %s (of %s) is not in the live folder: declare it in _inputs'
                         % (path, configs[0]))
            if path in clips or path in bufs:
                sys.exit('scale_bone_motion: %s is edited otherwise in this list' % path)
            names = Path(files[names_path]).read_bytes()
            names = [name_at(names, rec(names, at)[0]).decode() for at in children(names, find(names, 'bones_names'))]
            try:
                clips[path] = scale_bone_motion(Path(files[path]).read_bytes(), names, entry['bone'], entry['by'],
                                                entry.get('anchor', 'first'))
            except ValueError as why:
                sys.exit('scale_bone_motion: %s (of %s): %s' % (path, configs[0], why))
            print('scale %s of %s by %g (%s)' % (entry['bone'], path, entry['by'],
                                                 ', '.join(os.path.basename(c) for c in configs)))
        print('scale_bone_motion: %d clips of %d configs' % (len(users), len({c for v in users.values() for c in v})))

    vegetation = {}
    for e in edits.get('runtime_vegetation', []):
        paths = sorted(fnmatch.filter(files, e['files']))
        if not paths:
            sys.exit('runtime_vegetation: no files match ' + e['files'])
        for p in paths:
            if not p.endswith('.veg') or p in bufs or p in clips:
                sys.exit('runtime_vegetation: invalid or conflicting edit of ' + p)
            source = open(files[p], 'rb').read()
            try:
                vegetation[p] = runtime_vegetation(source)
            except ValueError as why:
                sys.exit('%s: %s' % (p, why))
            print('runtime vegetation %s: %d -> %d bytes; positions/normals unchanged' %
                  (p, len(source), len(vegetation[p])))
    for e in edits.get('remove_lines', []):
        p = e['file']
        if p in bufs or p in clips or p in vegetation:
            sys.exit('remove_lines: %s is edited otherwise too' % p)
        if p not in files:
            sys.exit('%s: not in the live folder' % p)
        source = open(files[p], 'rb').read()
        try:
            clips[p] = remove_lines(source, e['lines'])
        except ValueError as why:
            sys.exit('%s: %s' % (p, why))
        print('lines out of %s: %s' % (p, ', '.join(e['lines'])))

    for e in edits.get('require_headwear_bind', []):
        source = open(files[e['file']], 'rb').read()
        require_headwear_bind(source, {b['file'] for b in edits.get('append_headwear_bind', [])})
        print('character bind reference verified: ' + e['file'])

    for e in edits.get('remove_faces', []):
        vertices, indices, face_data = e['files']
        for p in (indices, face_data):
            if p in bufs or p in clips:
                sys.exit('remove_faces: %s already edited' % p)
        read = lambda p: open(files[p], 'rb').read()
        clips[indices], clips[face_data] = remove_faces(read(vertices), read(indices), read(face_data), e['faces'])
        print('remove_faces %s: %d triangles out' % (indices.rpartition('/')[0], len(e['faces'])))

    for e in edits.get('set_bind_pose', []):
        p = e['file']
        if p in bufs or p in clips:
            sys.exit('set_bind_pose: %s already edited' % p)
        if p not in files:
            sys.exit('set_bind_pose: %s not in the live folder' % p)
        clips[p] = set_bind_pose(open(files[p], 'rb').read(), e['bones'])
        print('set_bind_pose %s: %d bone(s)' % (p, len(e['bones'])))

    # Binary render assets: each operation checks its format and unchanged bytes.
    if edits.get('append_headwear_bind') or edits.get('rigid_headwear'):
        import importlib.util
        spec = importlib.util.spec_from_file_location('headwear', os.path.join(os.path.dirname(__file__), 'headwear.py'))
        headwear = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(headwear)
        for operation, transform in (
            ('append_headwear_bind', lambda b, e: headwear.append_headwear_bind(b)),
            ('rigid_headwear', lambda b, e: headwear.rigid_headwear(b, e['vertices'], e.get('allow_bones', ()))),
        ):
            for e in edits.get(operation, []):
                p = e['file']
                if p in bufs or p in clips:
                    sys.exit('%s: %s already edited' % (operation, p))
                if p not in files:
                    sys.exit('%s: not in the live folder' % p)
                source = open(files[p], 'rb').read()
                clips[p] = transform(source, e)
                print('%s %s: %d -> %d bytes' % (operation, p, len(source), len(clips[p])))

    # read back: compare every value with the live file, by path
    renames = [('/%s/%s' % (e['table'], e['from']), '/%s/%s' % (e['table'], e['to']), e['from'], e['to'])
               for e in edits.get('rename_key', [])]
    strings = [(e['from'].encode(), e['to'].encode()) for e in edits.get('replace_string', [])]

    def compare(p):
        b = bufs[p]
        bad, lines = 0, []
        if p in made:
            return 0, 0, ['%s: a new config, %d values' % (p, len(walk(b)))]
        source = Path(files[copies.get(p, p)]).read_bytes()
        if p in copies and b == source:
            return 0, 1, []
        old = {q: (t, v) for q, t, v in walk(source)}
        new = {q: (t, v) for q, t, v in walk(b)}
        for ro, rn, _, _ in renames:
            if ro in old and rn in new and rn not in old:
                old[rn] = old.pop(ro)
        for lst, at in shifts.get(p, ()):
            old = {shifted(q, lst, at): v for q, v in old.items()}
        for lst, at in dropped.get(p, ()):
            old = {dest: v for q, v in old.items() if (dest := unshifted(q, lst, at)) is not None}
        for lst, moved in resorts.get(p, ()):
            old = {resorted(q, lst, moved): v for q, v in old.items()}
        for lst, values in removed.get(p, {}).items():
            # A copied entry has no path in the original file. Compare with its
            # table just before removals, then follow any removed parent entries.
            end = '/' + lst
            for l2, at in dropped.get(p, ()):
                end = unshifted(end, l2, at)
                if end is None:
                    break
            if end is None:
                continue
            was, now = before_removals[p][lst], items_of(b, end[1:])
            want = list(was)
            for v in values:
                want.remove(v)
            ok = now == want
            bad += not ok
            lines.append('%s%s %s: %s -> %s' % ('' if ok else 'UNEXPECTED ', p, end, was, now))
            for d in (old, new):
                for q in [q for q in d if q == end or q.startswith(end + '[')]:
                    del d[q]
        # A map may have tens of thousands of unchanged values. Compare
        # all of them, but sort only the paths we need to report.
        changed = [q for q, value in old.items() if new.get(q) != value]
        changed.extend(q for q in new if q not in old)
        for q in sorted(changed):
            o, n = old.get(q), new.get(q)
            ok = (q in allowed.get(p, ()) and o and n and n[0] in (o[0], T_FLOAT)) or \
                any(q.startswith(t + '[') for t in remade.get(p, ())) or \
                (o and n and o[0] == n[0] == T_STR and (o[1], n[1]) in strings) or \
                (o and n and o[0] == n[0] == T_STR and any(q.endswith('/' + k.decode()) and n[1] == x + o[1]
                                                           for k, x in prefixed.get(p, ()))) or \
                (o is None and any(q == a or q.startswith(a + '/') or q.startswith(a + '[') for a in added.get(p, ()))) or \
                (n is None and any(q == g or q.startswith(g + '/') or q.startswith(g + '[') for g in gone.get(p, ()))) or \
                any((q == g or q.startswith(g + '/') or q.startswith(g + '[')) and g in added.get(p, ())
                    for g in gone.get(p, ())) or \
                (o and n and o[0] == n[0] and n[1] - o[1] == grown.get(p, {}).get(q, 0) != 0)
            bad += not ok
            lines.append('%s%s %s: %s -> %s' % ('' if ok else 'UNEXPECTED ', p, q, show(o), show(n)))
        return bad, 0, lines

    bad = same_copies = 0
    for errors, identical, lines in verify_edited(bufs, compare):
        bad += errors
        same_copies += identical
        for line in lines:
            print(line)
    if copies:
        print('%d new files (copies), %d of them byte for byte' % (len(copies), same_copies))
    print('%d files edited, %d unexpected differences' % (len(bufs) + len(clips) + len(vegetation), bad))
    if bad:
        sys.exit(1)
    if check:
        return
    for p, b in list(bufs.items()) + list(clips.items()) + list(vegetation.items()):
        dst = os.path.join(out, *p.split('/'))
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        with open(dst, 'wb') as f:
            f.write(b)
    print('written to', out)


def show(v):
    if v is None:
        return None
    return round(as_number(v[0], v[1]), 6) if v[0] in (T_INT, T_FLOAT) else v[1]


if __name__ == '__main__':
    main()
