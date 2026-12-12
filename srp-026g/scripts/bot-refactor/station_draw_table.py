"""The table of real Timed batteries matches that `crates/mapdata/tests/station_draw_recordings.rs` checks the stations'
draw against (`data/station-draws.tsv`).

    python3 station_draw_table.py <srp-station-draw output .jsonl> <dir of *.server_objects.txt> > station-draws.tsv

The second argument: the projects' `server_objects` as the re-kit dumps them (`tools/re-kit/v026g/data/projects`, kept
beside the private game data, not in the repository): each station's `spawners_weight` and the full names of its
`attached_objects.spawners`, each spawner's `spawned_item.position`. A battery's place is the spawner nearest its first
free position, kept only when that is the world of its spawn (the first world with it placed, or within 1.5 s of it) and
within 2.5 m of a spawner: one seen later may have rolled to a neighbour or been carried and dropped. A match whose first
world already has a battery placed is left out of the generator's column check (its row keeps an empty generator)."""
import json
import math
import re
import sys
from pathlib import Path


def parse_dump(path):
    root = {"_children": []}
    stack = [(-1, root)]
    for line in Path(path).read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.strip():
            continue
        indent = len(line) - len(line.lstrip(" "))
        text = line.strip()
        while stack and stack[-1][0] >= indent:
            stack.pop()
        parent = stack[-1][1]
        m = re.match(r'^([^:\[]+)\[(\d+)\]$', text)
        if m:
            node = {"_key": m.group(1), "_children": []}
            parent["_children"].append(node)
            stack.append((indent, node))
            continue
        key, _, value = text.partition(": ")
        parent[key] = value.strip().strip('"')
    return root


def child(node, key):
    for c in node["_children"]:
        if c.get("_key") == key:
            return c
    return None


def vec(s):
    return tuple(float(v) for v in s.split("|"))


def stations_of(path):
    server = child(parse_dump(path), "server_objects")
    spawners = {}
    for sp in child(server, "victory_item_spawners")["_children"]:
        item = child(sp, "spawned_item")
        spawners[sp["full_name"]] = vec(item["position"]) if item and "position" in item else vec(sp["position"])
    out = []
    for st in child(server, "victory_item_spawn_points")["_children"]:
        names = [c["name"] for c in child(child(st, "attached_objects"), "spawners")["_children"]]
        out.append((int(float(st["spawners_weight"])), [spawners[n] for n in names]))
    return out


def main():
    rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
    dumps = Path(sys.argv[2])
    cache = {}
    out = sys.stdout
    out.write("# project\tweights\tspawners\tcount\tmatch_id\tgenerator\tlay_at\tbatteries\n")
    for rec in sorted(rows, key=lambda r: (r["project"], r["match_id"])):
        key = rec["project"].replace("/", "_")
        if key not in cache:
            path = dumps / f"{key}.server_objects.txt"
            cache[key] = stations_of(path) if path.exists() else None
        stations = cache[key]
        if stations is None:
            continue
        gens = rec["gens"]
        generator = f"{gens[0][1]:#010x}" if gens and gens[0][2] == 0 else ""
        lay = [0] * len(stations)
        seen = []
        placed_at = {}
        for time, _gen, placed in gens:
            for k in range(placed):
                placed_at.setdefault(k, time)
        for battery, time, x, y, z in rec["first_seen"]:
            if battery not in placed_at or time - placed_at[battery] > 1500:
                continue
            best = min(((math.dist(p, (x, y, z)), s, k) for s, (_, ps) in enumerate(stations) for k, p in enumerate(ps)))
            if best[0] > 2.5:
                continue
            lay[best[1]] = 1
            seen.append(f"{battery}:{best[1]}.{best[2]}")
        out.write("\t".join([
            rec["project"],
            ",".join(str(w) for w, _ in stations),
            ",".join(str(len(ps)) for _, ps in stations),
            str(rec["stations"]),
            f"{rec['match_id'] % 2**32:#010x}",
            generator,
            ",".join(str(v) for v in lay),
            ",".join(seen),
        ]) + "\n")


if __name__ == "__main__":
    main()
