#!/usr/bin/env python3
"""Compile local 0.69d fire motions for a balance build. No source artwork in Git.

Inputs are the game.options leaf dump and folders containing the donor volumes.
The generated Rust holds the local motion relative to each bone's first frame.
Its clock is the phase of the existing game's fire clip, including during replay.
"""
from functools import lru_cache
import json
import math
import os
from pathlib import Path
import re
import struct
import sys


class Volume:
    """Read just the requested paths. Unrelated deleted 0.69 nodes are normal."""

    def __init__(self, path):
        self.file = path.open("rb")
        size = struct.unpack_from("<I", self.file.read(24), 20)[0]
        if not 1024 <= size <= path.stat().st_size:
            raise ValueError(f"{path}: invalid table size")
        self.table = self.file.read(size)
        self.root = self.pointer(64) or 952

    def pointer(self, at):
        return struct.unpack_from("<Q", self.table, at)[0]

    @lru_cache(maxsize=None)
    def child(self, parent, component):
        link = self.pointer(parent - 16)
        seen = set()
        while link:
            if link in seen or link < 24 or link + 51 >= len(self.table):
                raise ValueError("invalid resource directory")
            seen.add(link)
            start = link + 51
            if self.table[start:self.table.index(0, start)] == component:
                flags = struct.unpack_from("<H", self.table, link + 48)[0]
                if flags & 0x800:
                    return None
                return self.pointer(link - 8) if flags & 0x200 else link
            link = self.pointer(link + 24)
        return None

    def read(self, path):
        base = self.root
        for part in path.encode().split(b"/"):
            base = self.child(base, part)
            if base is None:
                return None
        flags = struct.unpack_from("<H", self.table, base + 48)[0]
        length, offset = struct.unpack_from("<I4xQ", self.table, base - 24)
        if flags != 4 or length > 16_000_000:
            raise ValueError(f"{path}: unexpected flags {flags:#x} or length {length}")
        self.file.seek(offset)
        data = self.file.read(length)
        if len(data) != length:
            raise ValueError(f"{path}: truncated resource")
        return data


def bones(data):
    # The donor uses 16-byte config records and 12-byte event headers.
    start = struct.unpack_from("<I", data, 16)[0]
    count = struct.unpack_from("<H", data, 22)[0]
    for i in range(count):
        pos = struct.unpack_from("<I", data, start + 16 * i)[0]
        yield data[pos:data.index(0, pos)].decode("ascii")


def tracks(data, names):
    count, events, _ = struct.unpack_from("<HBB", data)
    if count != len(names) or len(set(names)) != count:
        raise ValueError("inconsistent bone list")
    at = 4 + count * 72 + events * 12
    for name in names:
        channels = []
        for _ in range(9):
            n = struct.unpack_from("<I", data, at)[0]
            if not 5 <= n <= 4096:
                raise ValueError(f"{name}: invalid control point count {n}")
            at += 4
            channels.append(list(struct.iter_unpack("<ff", data[at:at + 8*n])))
            at += 8*n
        yield name, channels[:6]


def sample(points, i, t):
    """de Boor at a known span. Retail repeats the last knot implicitly."""
    vals = [p for _, p in points[i-3:i+1]]
    for degree in (1, 2, 3):
        for j in range(3, degree - 1, -1):
            lo = points[i - 3 + j][0]
            hi = points[min(i + 1 + j - degree, len(points)-1)][0]
            f = (t - lo) / (hi - lo)
            vals[j] = vals[j-1] + f * (vals[j] - vals[j-1])
    return vals[3]


def spans(points):
    """Express each cubic in normalized phase, preserving repeated knots."""
    length = points[-1][0]
    rows = []
    for i in range(3, len(points)-1):
        a, b = points[i][0], points[i+1][0]
        if b - a < 1e-7:
            continue
        p, q, r, s = [sample(points, i, a+(b-a)*k/3) for k in range(4)]
        c3 = 4.5 * (s - 3*r + 3*q - p)
        c2 = 4.5 * (r - 2*q + p) - c3
        c1 = s - p - c2 - c3
        rows.append([a/length, b/length, p, c1, c2, c3])
    if not rows or not all(math.isfinite(x) for span in rows for x in span):
        raise ValueError("missing or non-finite motion")
    first = rows[0][2]
    for span in rows:
        span[2] -= first
    return rows if any(abs(x) > 1e-7 for row in rows for x in row[2:]) else []


def literal(value):
    return f"f32::from_bits(0x{struct.pack('>f', value).hex()})"


def emit(track):
    return "&[" + ",".join("[" + ",".join(literal(x) for x in span) + "]" for span in track) + "]"


def compile_motion(template, leaves, folders, output):
    aliases = dict(line.split("\t")[:2] for line in
                   (Path(__file__).resolve().parents[2] / "scripts/weapon-balance/roles.tsv").read_text().splitlines()[1:])
    guns = re.findall(r"^\[(wpn_\w+)\]", template.read_text(), re.M)
    refs = {}
    for line in leaves.read_text().splitlines():
        m = re.fullmatch(r'weapons\.([^.]+)\.states\.fire\.(user_animations|animations)\[(\d+)\]\tstring:(.*)', line)
        if m:
            refs.setdefault((m[1], m[2]), {})[int(m[3])] = json.loads(m[4]).removeprefix("resources/")
    volumes = []
    for slot in (65, 47, 0):
        name = f"resources.{slot:02d}.db"
        volume = next((p / name for p in folders if (p / name).is_file()), None)
        if not volume:
            raise ValueError(f"missing 0.69d volume {name} in SRP_LAB_CLIP_VOLUMES")
        volumes.append(Volume(volume))

    def read(path):
        for volume in volumes:
            data = volume.read(path)
            if data is not None:
                return data
        raise ValueError(f"missing 0.69d clip resource {path}")

    used = {}
    rows = []
    count = 0
    with output.open("w") as out:
        for gun in guns:
            donor = aliases.get(gun, gun[4:])
            sets = []
            for part in ("user_animations", "animations"):
                paths = refs[donor, part]
                clips = []
                for i in range(len(paths)):
                    path = paths[i]
                    if path not in used:
                        clip = used[path] = f"CLIP_{len(used)}"
                        print(f"static {clip}: &[Track] = &[", file=out)
                        names = list(bones(read(path + ".bones_names")))
                        anchor = "Item" if part == "user_animations" else "offset"
                        if anchor not in names:
                            raise ValueError(f"{path}: no {anchor}")
                        for name, channels in tracks(read(path + ".b-spline"), names):
                            curves = [spans(points) for points in channels]
                            if any(curves) or name == anchor:
                                count += 1
                                print("Track { bone: b" + json.dumps(name) + ", axes: [" +
                                      ",".join(map(emit, curves)) + "] },", file=out)
                        print("];", file=out)
                    clips.append(used[path])
                sets.append("&[" + ",".join(clips) + "]")
            rows.append(f'("{gun}", Clips {{ hands: {sets[0]}, body: {sets[1]} }})')
        print("static DONORS: &[(&str, Clips)] = &[" + ",\n".join(rows) + "];", file=out)
    print(f"0.69d motion: {len(guns)} weapons, {len(used)} clips, {count} bone tracks", file=sys.stderr)


if __name__ == "__main__":
    compile_motion(Path(sys.argv[1]), Path(os.environ["SRP_LAB_RECOIL_LEAVES"]),
                   [Path(p) for p in os.environ["SRP_LAB_CLIP_VOLUMES"].split(os.pathsep)], Path(sys.argv[2]))
