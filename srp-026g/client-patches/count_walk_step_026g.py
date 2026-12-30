#!/usr/bin/env python3
"""What a player's walk step costs, counted: bullet_character_controller::updateAction 0x7B730 of the original exe and
of a built one, on a real map, of bodies at recorded places, under Valgrind's callgrind. Instructions, not time: a count
is the same however busy the machine is.

    python count_walk_step_026g.py <original survarium.exe> [--patched <built exe>] --shapes <shapes.txt>
        --flat <map.mdf> --worlds <rec_worlds.csv> --motion <rec_motion.csv> --valgrind <a 32-bit valgrind>
        [--perf <perf>] [--bodies <n>] [--cache] [--top <n>] [--most <instructions a step>] [--only built|original]

The inputs are the game's content and a match's recording, and stay out of the repository:
  shapes.txt, map.mdf            `mapdata-shapes` and `mapdata-flat` of the map's .mapdata file
  rec_worlds.csv, rec_motion.csv `srp-rec-table` of a recording made on that map

The world is the map's own, as the game makes it: every placement a walking body's sweeps meet (group 2, mask 4), each
a mesh, a primitive or a compound of them, made by the functions of the exe that is asked (made_shapes_026g.py), each
face walked as the map says. The original asks a Bullet world laid by hand (a tree of the objects' boxes, split at the
median: the game's own tree hangs on its past); the built exe its own, the objects put in in the map's order.

A body is a player of a recorded world: where it stood, its fall and the ground under it, crouched or not, and its walk
by the keys, the heading and the speed it had. It lives 32 whole ticks of 50 ms with that walk, through check_walk_step's
program (the game's own constructor, the original with the changes its players had).

Counted: the instructions between a call of updateAction and its return, all bodies, by the steps made; and where they
go: each function's own instructions and what it took with all it called (--top of them, 0 for none), by the names of
the arena's link (the built exe, when it is this tree's) or of the re-kit (the original). --cache counts the first-level
data misses too (twice as slow).

Valgrind computes floats in its own way (no 24-bit x87, no flushed denormals), so a body's steps under it need not be
its steps on the processor to the bit: the count says how many of the bodies end where they do on the processor. It
counts a repeated instruction (`rep movs`) once for each round. --perf counts on the processor itself, with `perf stat`
(instructions:u): a run, less the same run with an updateAction that returns at once.

--most fails the run when the built exe takes more of Valgrind's instructions a step: the number of tools/checks.tsv's
row `walk-step-count`."""
import argparse
import bisect
import csv
import math
import os
import re
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

import check_closest_points_026g as shapes
import check_object_queries_026g as queries
import check_walk_step_026g as walk
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_object_queries_026g import DATA

#: where the game's image begins in a check's memory (native_run_026g.c)
IMAGE_BASE = 0x10000
#: where the exe's code has its stack under Valgrind, which stands at native_run's usual place itself
STACK = 0x56000000
#: the walking body's group, and the group its sweeps ask for (walk_step.rs)
WALKER, STANDING = 4, 2
#: a face's or a child's way of being walked, by the tables of its object's user: after check_walk_step's program
USER = 0x3000
CODE_ROOM = 0x4000
#: what the built exe allocates for a whole map's world
ROOM_SIZE = 0x800000
#: a player's capsule in the world: its group and what it meets (the constructor, 0x7B4B7..0x7B4C8). No walker's sweep
#: asks for it. check_walk_step's body is of the group that sweeps ask for, so that it is told from the others
OWN_GROUP, OWN_MASK = 0x824, 3
JOINS = ("    push 0xFFFF                         ; the built exe's world has it as any other\n"
         "    mov dword [body + 0x138], 0\n    push 2\n")
assert laid.code(walk.ROOM, walk.ROOM_SIZE) in walk.CODE and JOINS in walk.CODE
CODE = walk.CODE.replace(laid.code(walk.ROOM, walk.ROOM_SIZE), laid.code(walk.ROOM, ROOM_SIZE)).replace(
    JOINS, f"    push {OWN_MASK}\n    mov dword [body + 0x138], 0\n    push {OWN_GROUP}\n") + f"""
times {USER} - ($ - $$) db 0xCC
by_table: times 4 dd 0                  ; an object of the map: (the class, its faces' walks, its children's)
    dd material, .walked
.walked:                                ; (number, whether a child's)
    mov eax, [esp + 4]
    mov edx, [ecx + 4]
    cmp byte [esp + 8], 0
    je .listed
    mov edx, [ecx + 8]
.listed:
    movzx eax, byte [edx + eax]
    ret 8
"""
#: a standing and a crouching body: width, height (m)
STANDS, CROUCHES = (0.76, 1.8), (0.76, 1.1)
TICK = queries.f32(0.05)
#: the keys of a recorded input: forward, back, left, right
FORWARD, BACK, LEFT, RIGHT = 1, 2, 4, 8


def number(word):
    return struct.unpack("<f", struct.pack("<I", word))[0]


# --- the map

def read_shapes(path):
    """`mapdata-shapes`' objects: (group, mask, library, place, shape); a shape is ("mesh", faces), ("convex", type, up,
    scaling, dims, margin, walker) or ("compound", [(place, shape)])."""
    lines, at, out = Path(path).read_text().split("\n"), 0, []
    floats = lambda fields: [number(int(x, 16)) for x in fields]
    place = lambda fields: (tuple(tuple(floats(fields[3 * r:3 * r + 3])) for r in range(3)), tuple(floats(fields[9:12])))

    def part(f):
        if f[0] == "mesh":
            return ("mesh", (int(f[4]), int(f[5])))
        assert f[0] == "convex", f
        return ("convex", int(f[1]), 1 if f[2] == "-" else int(f[2]), floats(f[3:6]), floats(f[6:9]), floats(f[9:10])[0],
                int(f[10]))

    while at < len(lines) and lines[at]:
        f, g = lines[at].split(), lines[at + 1].split()
        at += 2
        if g[0] == "compound":
            children = []
            for _ in range(int(g[4])):
                children.append((place(lines[at].split()[1:13]), part(lines[at + 1].split())))
                at += 2
            shape = ("compound", children)
        else:
            shape = None if g[0] == "empty" else part(g)
        out.append((int(f[3]), int(f[4]), int(f[2]), place(f[5:17]), shape))
    return out


def read_flat(path):
    """`mapdata-flat`'s libraries: (vertices, faces, each face's walk)."""
    data, at, out = Path(path).read_bytes(), 8, []
    assert data[:8] == b"SRPMDF1\n", path

    def u32():
        nonlocal at
        at += 4
        return struct.unpack_from("<I", data, at - 4)[0]

    def rows(kind, count, width):
        nonlocal at
        flat = struct.unpack_from(f"<{count * width}{kind}", data, at)
        at += count * width * struct.calcsize(kind)
        return [flat[n:n + width] for n in range(0, count * width, width)]

    def skip():
        nonlocal at
        size = u32()
        at += size

    skip()
    for _ in range(u32()):
        skip()
        u32()
        vertices = rows("f", u32(), 3)
        count = u32()
        out.append((vertices, rows("I", count, 3), [w for w, in rows("B", count, 1)]))
    return out


def reach_of(place, low, high):
    """The box around a box that stands at `place`."""
    basis, origin = place
    middle, half = [(a + b) / 2 for a, b in zip(low, high)], [(b - a) / 2 for a, b in zip(low, high)]
    at = queries.placed(place, middle)
    reach = [sum(abs(row[k]) * half[k] for k in range(3)) for row in basis]
    return [a - r for a, r in zip(at, reach)], [a + r for a, r in zip(at, reach)]


class Map:
    """The map's shapes in a check's memory, one of each library, and the box around each in its own frame."""

    def __init__(self, memory, libraries):
        self.memory, self.libraries, self.made = memory, libraries, {}

    def mesh(self, library, faces):
        vertices, corners, _ = self.libraries[library]
        # the game scales a mesh by (x, y, -z): the corners as its cast takes them
        triangles = [[(x, y, -z) for x, y, z in (vertices[c] for c in corners[face])] for face in range(*faces)]
        points = [corner for triangle in triangles for corner in triangle]
        low, high = ([pick(p[k] for p in points) for k in range(3)] for pick in (min, max))
        return queries.mesh(self.memory, triangles, 1.0, 0.0).at, (low, high)

    def part(self, library, shape):
        """(the shape's address, its box)."""
        if shape[0] == "mesh":
            return self.mesh(library, shape[1])
        _, kind, up, scaling, dims, margin, _ = shape
        made = shapes.Shape(kind, dims, margin, up, scaling)
        if kind == shapes.SPHERE:
            half = [made.own_margin()] * 3
        elif kind == shapes.CAPSULE:
            half = [dims[(up + 2) % 3]] * 3
            half[up] += dims[up]
        else:
            half = [d + margin for d in dims]
        return self.memory.put(made.bytes()), ([-h for h in half], half)

    def shape(self, library, shape):
        """(the shape's address, its box, the object's user) of a library, made once."""
        if library not in self.made:
            faces, children = b"", b""
            if shape[0] == "compound":
                parts = [(place, *self.part(library, child)) for place, child in shape[1]]
                boxes = [reach_of(place, *box) for place, _, box in parts]
                box = tuple([pick(b[side][k] for b in boxes) for k in range(3)] if boxes else [0.0] * 3
                            for side, pick in ((0, min), (1, max)))
                at = queries.compound(self.memory, [(place, child) for place, child, _ in parts], 1.0).at
                children = bytes(child[6] if child[0] == "convex" else 0 for _, child in shape[1])
                meshes = [child[1] for _, child in shape[1] if child[0] == "mesh"]
                faces = bytes(self.libraries[library][2][slice(*meshes[-1])]) if meshes else b""
            else:
                at, box = self.part(library, shape)
                if shape[0] == "mesh":
                    faces = bytes(self.libraries[library][2][slice(*shape[1])])
            user = self.memory.put(struct.pack("<3I", DATA + USER, self.memory.put(faces + b"\0"),
                                               self.memory.put(children + b"\0")))
            self.made[library] = at, box, user
        return self.made[library]


def halved(boxes, among):
    """A tree of the boxes `among`, split at the median along the widest side of their middles."""
    if len(among) == 1:
        return among[0]
    middles = {n: [(a + b) / 2 for a, b in zip(*boxes[n])] for n in among}
    wide = max(range(3), key=lambda k: max(m[k] for m in middles.values()) - min(m[k] for m in middles.values()))
    among = sorted(among, key=lambda n: middles[n][wide])
    return halved(boxes, among[:len(among) // 2]), halved(boxes, among[len(among) // 2:])


def world(memory, objects, libraries):
    """The map's world: its address, the proxy of the body's own object, how many objects and triangles it has."""
    the_map, boxes, proxies, made, triangles = Map(memory, libraries), [], [], [], 0
    for group, mask, library, place, shape in objects:
        if shape is None or not (group & STANDING and mask & WALKER):
            continue
        at, box, user = the_map.shape(library, shape)
        low, high = reach_of(place, *box)
        proxy = memory.put(b"", 0x10)
        made.append(memory.put(queries.object_of(place, proxy, at, user)))
        memory.data[proxy - DATA:proxy - DATA + 8] = struct.pack("<I2H", made[-1], group, mask)
        proxies.append(proxy)
        boxes.append(laid.box([a - laid.AROUND_M for a in low], [a + laid.AROUND_M for a in high]))
    triangles = sum(shape.triangles for shape in memory.shapes if hasattr(shape, "triangles"))
    for box, one in zip(boxes, made):
        struct.pack_into("<I", memory.data, one + laid.SEAT - DATA, memory.put(laid.seat(*box)))
    own = memory.put(struct.pack("<I2H", walk.CONTROLLER + 0x70, OWN_GROUP, OWN_MASK), 0x10)
    everywhere = laid.box(*([pick(b[side][k] for b in boxes) for k in range(3)] for side, pick in ((0, min), (1, max))))
    standing = queries.linked(memory, halved(boxes, list(range(len(boxes)))), boxes, proxies)
    moving = queries.linked(memory, 0, [everywhere], [own])
    at = memory.put(b"", queries.WORLD_SIZE)
    listed = memory.put(struct.pack(f"<{1 + len(made)}I", len(made), *made))
    memory.data[at - DATA:at - DATA + queries.WORLD_SIZE] = queries.world_of(at, moving, standing, listed)
    return at, own, len(made), triangles


# --- the bodies

def recorded(worlds, motion, count):
    """`count` of the recording's living players, evenly through it: a row of both tables each."""
    moved = {(row["time"], row["upload"], row["place"]): row for row in csv.DictReader(open(motion))}
    rows = [(row, moved[row["time"], row["upload"], row["place"]]) for row in csv.DictReader(open(worlds))
            if row["alive"] == "1" and moved.get((row["time"], row["upload"], row["place"]), {}).get("normal_x")]
    return [rows[n * len(rows) // count] for n in range(min(count, len(rows)))]


def body(at, own, where, how):
    """A recorded player as check_walk_step's program takes a body (the map's frame has z the other way)."""
    f32, pokes = queries.f32, {}

    def poke(to, *values):
        for n, value in enumerate(values):
            pokes[to + 4 * n] = struct.unpack("<I", struct.pack("<f", value))[0]

    of = lambda table, name: tuple(float(table[name + axis]) * sign for axis, sign in (("x", 1), ("y", 1), ("z", -1)))
    poke(0xB0, *of(where, "c"))
    poke(0x2C710, *of(how, "normal_"))
    poke(0x2C720, *of(how, "ceil_"))
    poke(0x2C730, *of(how, "slide_"))
    poke(0x2C770, *of(how, "fall_"))
    crouched = how["capsule_crouch"] == "1"
    if crouched:
        width, height = map(f32, CROUCHES)
        poke(0x1D0, width * 0.5, f32(height - width) * 0.5, width * 0.5)
        pokes[0x200] = 1 << 24
    pokes[0x2C748] = DATA + walk.LANDED
    poke(0x2C740, 3.0)
    head = (struct.pack("<IfII", at, 9.8, 0, own) + struct.pack("<4f", *STANDS, *CROUCHES)
            + b"".join(struct.pack("<2I", *p) for p in pokes.items()))
    head += bytes(walk.STEP - len(head))
    yaw, keys, speed = float(where["yaw"]), int(where["keys"], 16), float(where["speed"])
    ahead, aside = bool(keys & FORWARD) - bool(keys & BACK), bool(keys & RIGHT) - bool(keys & LEFT)
    if not (ahead or aside):
        ahead = 1
    # forward in the map's frame is (-sin yaw, cos yaw): a body's way from one recorded world to the next
    x, z = -math.sin(yaw) * ahead + math.cos(yaw) * aside, math.cos(yaw) * ahead + math.sin(yaw) * aside
    size = math.hypot(x, z)
    step_by = (speed * TICK * x / size, 0.0, -speed * TICK * z / size)
    crouches, asks, sprints = how["logic_crouch"] == "1", how["input_crouch"] == "1", how["sprinting"] == "1"
    step = struct.pack("<f4f4f4BI", TICK, *step_by, 0.0, 0.0, 0.0, 0.0, 0.0, crouches, asks, sprints, 0, 0)
    step += bytes(walk.STEP_SIZE - len(step))
    made = head + step * walk.STEPS + bytes(walk.STEPS * walk.LEFT_SIZE)
    assert len(made) == walk.FRAME_SIZE
    return made


# --- the count

def counted(valgrind, folder, runner, exe, job, cache):
    """A run of the job under callgrind: its answers, and the profile's text."""
    image, request, answers, profile = (folder / name for name in ("exe", "job", "answers", "callgrind.out"))
    image.write_bytes(exe)
    request.write_bytes(job.bytes(0))
    done = subprocess.run([valgrind, "--tool=callgrind", "--aspace-minaddr=0x20000000", "--dump-instr=yes",
                           f"--toggle-collect={walk.UPDATE_ACTION:#010x}", f"--cache-sim={'yes' if cache else 'no'}",
                           f"--callgrind-out-file={profile}",
                           runner.program, image, request, runner.own, answers], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"callgrind ended with {done.returncode}:\n{done.stderr[-2000:]}")
    return answers.read_bytes(), profile.read_text()


def returns_at_once(exe):
    """The exe with a walk step that does nothing: what a run takes beside its steps."""
    at = patch.file_offset(walk.UPDATE_ACTION)
    return exe[:at] + bytes.fromhex("c20800") + exe[at + 3:]


def on_the_processor(perf, folder, runner, exe, job):
    """The instructions of the job's steps on this machine's processor: a run's, less those of the same run without its
    steps."""
    image, request, answers = (folder / name for name in ("exe", "job", "answers"))
    request.write_bytes(job.bytes(0))
    taken = []
    for one in (exe, returns_at_once(exe)):
        image.write_bytes(one)
        done = subprocess.run([perf, "stat", "-x", ",", "-e", "instructions:u", "--", runner.program, image, request,
                               runner.own, answers], capture_output=True, text=True)
        row = [line for line in done.stderr.splitlines() if "instructions" in line]
        if done.returncode or not row:
            sys.exit(f"perf ended with {done.returncode}:\n{done.stderr[-2000:]}")
        taken.append(int(row[0].split(",")[0]))
    return taken[0] - taken[1]


class Profile:
    """A callgrind profile of code without names: every block is a function of its own there, named by its address, and
    by that name the count is of the walk step alone. `own`: the events at each instruction; `calls`: of each address
    that was called, how often and the events until it came back; `whole`: the events of all the steps."""

    def __init__(self, text):
        self.events, self.own, self.calls, self.whole = [], {}, {}, []
        names, at, called, target = {}, 0, None, 0

        def place(word):
            nonlocal at
            if word[0] in "+-":
                at += int(word, 0)
            elif word != "*":
                at = int(word, 16)
            return at

        for line in text.splitlines():
            if not line:
                continue
            first = line[0]
            if first in "0123456789+-*":
                fields = line.split()
                where, costs = place(fields[0]), [int(v) for v in fields[2:]]
                costs += [0] * (len(self.events) - len(costs))
                into = self.calls.setdefault(target, [0] * (1 + len(costs))) if called else self.own.setdefault(
                    where, [0] * len(costs))
                if called:
                    into[0] += called
                    for n, cost in enumerate(costs):
                        into[1 + n] += cost
                    called = None
                else:
                    for n, cost in enumerate(costs):
                        into[n] += cost
            elif line.startswith("events:"):
                self.events = line.split()[1:]
            elif line.startswith("totals:"):
                self.whole = [int(v) for v in line.split()[1:]]
            elif line.startswith("fn="):
                key, _, name = line[3:].partition(" ")
                names[key] = name or names[key]
            elif line.startswith("cfn="):
                key, _, name = line[4:].partition(" ")
                names[key] = name or names[key]
                target = int(names[key].split()[0].partition("'")[0], 16)
            elif line.startswith("calls="):
                called = int(line[6:].split()[0])

    def of(self, name):
        return self.events.index(name)


def arena_names(built):
    """The names of the arena's code in the built exe, as this tree links it: [(address, name)], or None when the exe's
    arena is another tree's."""
    linked = patch.arena()
    pe = struct.unpack_from("<I", built, 60)[0]
    sections = pe + 24 + struct.unpack_from("<H", built, pe + 20)[0]
    for n in range(struct.unpack_from("<H", built, pe + 6)[0]):
        _, rva, size, raw = struct.unpack_from("<4I", built, sections + 40 * n + 8)
        if IMAGE_BASE + rva == linked.va:
            code = linked.data_va - linked.va
            if built[raw:raw + min(size, code)] == linked.image[:min(size, code)]:
                break
    else:
        return None
    return sorted((va, name) for name, va, home, _ in linked.every if linked.blocks[home].kind == "code")


def kit_names():
    """The re-kit's names of the original's functions."""
    kit, out = Path(__file__).resolve().parents[2] / "tools/re-kit/v026g", {}
    for table in ("inferred.tsv", "functions.tsv"):
        for row in csv.DictReader(open(kit / table), delimiter="\t"):
            out[int(row["va"], 16)] = row["name"]
    return sorted(out.items())


def plain(names):
    """Rust's names as written, without the crates' hashes."""
    try:
        done = subprocess.run(["c++filt"], input="\n".join(name for _, name in names), capture_output=True, text=True)
    except OSError:
        return names
    told = [re.sub(r"\[[0-9a-f]{16}\]", "", name) for name in done.stdout.split("\n")]
    return [(va, name) for (va, _), name in zip(names, told)] if len(told) >= len(names) else names


def table(profile, names, steps, top, own_only=(0, 1 << 32)):
    """The functions that take the most, as lines: own and with all they call, a step."""
    starts = [va for va, _ in names]

    def named(where):
        n = bisect.bisect_right(starts, where) - 1
        return names[n] if n >= 0 else (where, f"{where:#x}")

    own = Counter()
    for where, costs in profile.own.items():
        if own_only[0] <= where < own_only[1]:
            own[named(where)] += costs[0]
    whole, calls = Counter(), Counter()
    for where, costs in profile.calls.items():
        start, name = named(where)
        if start == where:
            whole[start, name] += costs[1]
            calls[start, name] += costs[0]
    lines = [f"  {'own':>9} {'with calls':>10} {'calls':>8}  a step"]
    for key in sorted(set(own) | set(whole), key=lambda key: -max(own[key], whole[key]))[:top]:
        lines.append(f"  {own[key] / steps:9.0f} {whole[key] / steps:10.0f} {calls[key] / steps:8.2f}  {key[1]}")
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    for name in ("shapes", "flat", "worlds", "motion", "valgrind"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--perf", type=Path)
    parser.add_argument("--bodies", type=int, default=320)
    parser.add_argument("--cache", action="store_true")
    parser.add_argument("--top", type=int, default=40)
    parser.add_argument("--most", type=float)
    parser.add_argument("--only", choices=("built", "original"))
    args = parser.parse_args()
    original = args.original.read_bytes()
    os.environ.setdefault("SRP_026G_EXE", str(args.original.resolve()))
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])

    memory = queries.Memory(CODE, CODE_ROOM)
    assert (memory.put(b"", walk.CONTROLLER_SIZE), memory.put(b"", walk.HEAP_SIZE), memory.put(b"", ROOM_SIZE)) == (
        walk.CONTROLLER, walk.HEAP, walk.ROOM)
    at, own, objects, triangles = world(memory, read_shapes(args.shapes), read_flat(args.flat))
    frames = [body(at, own, where, how) for where, how in recorded(args.worlds, args.motion, args.bodies)]
    steps = len(frames) * walk.STEPS
    print(f"the map: {objects} objects of {triangles} triangles; {len(frames)} recorded bodies, {steps} steps")

    job = lambda exe: native.Job(DATA, (), DATA, memory.made(exe), queries.FRAME, frames)
    runs = [("the original", walk.reference(original), job(original), kit_names),
            ("the built exe", built, job(built), lambda: arena_names(built))]
    here, ends, taken, counted_by_valgrind = native.Runner(), {}, {}, {}
    size = walk.FRAME_SIZE + native.LEFT.size
    same = lambda one, other: sum(walk.first_difference(a, b) is None for a, b in zip(one, other))
    with tempfile.TemporaryDirectory(prefix="count-walk-", dir="/dev/shm") as folder:
        there = native.Runner(stack=STACK)
        for name, exe, made, names in runs:
            ends[name] = [frame for frame, _ in here.run(exe, made)]
            if args.only and args.only not in name:
                continue
            if args.perf:
                taken[name] = on_the_processor(args.perf, Path(folder), here, exe, made) / steps
                print(f"\n{name}: {taken[name]:.0f} instructions a step on the processor")
            answers, text = counted(args.valgrind, Path(folder), there, exe, made, args.cache)
            profile = Profile(text)
            whole = profile.whole + [0] * (len(profile.events) - len(profile.whole))
            counted_by_valgrind[name] = whole[0] / steps
            taken.setdefault(name, whole[0] / steps)
            alike = same(ends[name], [answers[n * size:n * size + walk.FRAME_SIZE] for n in range(len(frames))])
            print(f"{name}: {whole[0] / steps:.0f} instructions a step under Valgrind; "
                  f"{alike} of {len(frames)} bodies live there as on the processor")
            if args.cache:
                print("  a step's first-level data misses: "
                      f"{(whole[profile.of('D1mr')] + whole[profile.of('D1mw')]) / steps:.1f} of "
                      f"{(whole[profile.of('Dr')] + whole[profile.of('Dw')]) / steps:.0f} reads and writes; "
                      f"last-level {(whole[profile.of('DLmr')] + whole[profile.of('DLmw')]) / steps:.2f}")
            if args.top:
                listed = names()
                if listed is None:
                    print("  (the exe's arena is not this tree's: no names)")
                    listed = []
                print("\n".join(table(profile, plain(listed), steps, args.top)))
    print(f"\non the processor {same(ends['the original'], ends['the built exe'])} of {len(frames)} bodies live in the built exe as in the original, bit for bit")
    if "the original" in taken and "the built exe" in taken:
        print(f"the built exe takes {taken['the built exe'] / taken['the original']:.2f} of the original's instructions")
    if args.most and counted_by_valgrind.get("the built exe", 0) > args.most:
        sys.exit(f"FAIL: {counted_by_valgrind['the built exe']:.0f} instructions a step, over {args.most:.0f}")


if __name__ == "__main__":
    main()
