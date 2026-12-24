#!/usr/bin/env python3
"""Build a format-2 `bot-routes.json` from `srp-rec-table` output directories.

Usage:
    python3 -I extract_routes.py <rec_dir>... --out bot-routes.json
        [--min-lives 3] [--cluster-m 18.0] [--map-level 181=level_09]

Each `<rec_dir>` is a folder produced by:
    SRP_GAME_DATA=<server-game-data.db> srp-rec-table <match.srprec> <rec_dir>

containing `rec_head.txt`, `rec_levels.csv`, and `rec_worlds.csv`. The script segments
alive player lives, projects trajectories onto the team-to-team base axis at checkpoints
15%..90%, clusters lives with similar lateral paths, and emits a format-2 JSON table
matching `servers/match-server/src/v026g/bots/routes.rs`.
"""

from __future__ import annotations

import argparse
import collections
import csv
import json
import math
import pathlib
import re
import statistics
import sys
from typing import Any

# Offered stock PvB day maps (lobby-server/src/v026g/pvb.rs MAPS).
DEFAULT_MAP_LEVELS: dict[int, str] = {
    61: "level_01",
    67: "level_02",
    73: "level_03",
    79: "level_04",
    85: "level_05",
    91: "level_06",
    97: "level_07",
    103: "level_08",
    117: "level_01",
    120: "level_02",
    123: "level_03",
    126: "level_04",
    129: "level_05",
    132: "level_06",
    135: "level_07",
    138: "level_08",
}

CHECKPOINTS = (0.15, 0.30, 0.45, 0.60, 0.75, 0.90)
HEADER_RE = re.compile(r"^header:\s+match\s+(\S+)\s+map\s+(\S+)\s+mode\s+(\d+)\s+places\s+(\d+)")
LEVEL_RE = re.compile(r"(level_\d+)")
TELEPORT_M = 15.0
GAP_MS = 12_000
MIN_TRAVEL_M = 15.0
MISSION_MODE = 200  # its bodies walk where the story sends them


def parse_header(head_path: pathlib.Path, map_levels: dict[int, str]) -> tuple[str, str, int] | None:
    """Return `(match_id, level, mode)` from `rec_head.txt`, or None if unmapped or of a mission."""
    first_line = head_path.read_text(encoding="utf-8", errors="replace").splitlines()[0].strip()
    m = HEADER_RE.match(first_line)
    if not m:
        return None
    match_id = m.group(1).strip('"')
    raw_map = m.group(2).strip('"')
    mode = int(m.group(3))
    if mode == MISSION_MODE:
        return None
    ml = LEVEL_RE.search(raw_map)
    if ml:
        level = ml.group(1)
    elif raw_map.isdigit() and int(raw_map) in map_levels:
        level = map_levels[int(raw_map)]
    else:
        return None
    return match_id, level, mode


def read_teams(levels_path: pathlib.Path) -> dict[int, int]:
    """Read `{place: team}` from `rec_levels.csv`."""
    teams: dict[int, int] = {}
    if not levels_path.is_file():
        return teams
    with levels_path.open(newline="", encoding="utf-8", errors="replace") as fh:
        for row in csv.DictReader(fh):
            try:
                place = int(row["place"])
                team = int(row["team"])
            except (KeyError, ValueError):
                continue
            teams[place] = team
    return teams


def read_lives(
    worlds_path: pathlib.Path, teams: dict[int, int]
) -> list[dict[str, Any]]:
    """Segment alive player samples from `rec_worlds.csv` into individual lives."""
    by_place: dict[int, list[tuple[int, bool, float, float, float, bool]]] = collections.defaultdict(list)
    seen_time_place: set[tuple[int, int]] = set()
    with worlds_path.open(newline="", encoding="utf-8", errors="replace") as fh:
        for row in csv.DictReader(fh):
            try:
                t = int(row["time"])
                place = int(row["place"])
                upload = int(row.get("upload", "0") or "0")
                alive = row["alive"] == "1"
                fx = float(row["fx"])
                fy = float(row["fy"])
                fz = float(row["fz"])
                carrying = row.get("carrying", "") == "1"
            except (KeyError, ValueError):
                continue
            if upload != 0 or (t, place) in seen_time_place:
                continue
            if not (math.isfinite(fx) and math.isfinite(fy) and math.isfinite(fz)):
                continue
            seen_time_place.add((t, place))
            by_place[place].append((t, alive, fx, fy, fz, carrying))

    lives: list[dict[str, Any]] = []
    for place, samples in sorted(by_place.items()):
        team = teams.get(place)
        if team is None:
            continue
        samples.sort(key=lambda s: s[0])
        current: list[tuple[int, float, float, float]] = []
        carried = False
        died = False

        def flush(ended_dead: bool) -> None:
            nonlocal current, carried
            if len(current) >= 2:
                dist = sum(
                    math.hypot(current[i + 1][1] - current[i][1], current[i + 1][3] - current[i][3])
                    for i in range(len(current) - 1)
                )
                if dist >= MIN_TRAVEL_M:
                    lives.append(
                        {
                            "team": team,
                            "points": current,
                            "died": ended_dead,
                            "carried": carried,
                        }
                    )
            current = []
            carried = False

        for t, alive, fx, fy, fz, is_carrying in samples:
            if not alive:
                if current:
                    flush(True)
                continue
            if current:
                pt, px, _py, pz = current[-1]
                if t - pt > GAP_MS or math.hypot(fx - px, fz - pz) > TELEPORT_M:
                    flush(False)
            current.append((t, fx, fy, fz))
            if is_carrying:
                carried = True
        if current:
            flush(died)
    return lives


def _checkpoint_profile(
    life_pts: list[tuple[int, float, float, float]],
    own_base: tuple[float, float],
    enemy_base: tuple[float, float],
) -> list[tuple[float, float, float, float] | None] | None:
    """Sample `(x, y, z, lateral_m)` nearest each base-to-base checkpoint fraction."""
    dx = enemy_base[0] - own_base[0]
    dz = enemy_base[1] - own_base[1]
    span = math.hypot(dx, dz)
    if span < 20.0:
        return None
    ux, uz = dx / span, dz / span
    rx, rz = -uz, ux  # right perpendicular

    projected: list[tuple[float, float, float, float, float]] = []
    for _t, x, y, z in life_pts:
        ox, oz = x - own_base[0], z - own_base[1]
        along = (ox * ux + oz * uz) / span
        lat = ox * rx + oz * rz
        projected.append((along, x, y, z, lat))

    max_along = max(p[0] for p in projected)
    if max_along < CHECKPOINTS[1]:
        return None

    out: list[tuple[float, float, float, float] | None] = []
    for frac in CHECKPOINTS:
        best = min(projected, key=lambda p: abs(p[0] - frac))
        if abs(best[0] - frac) <= 0.12:
            out.append((best[1], best[2], best[3], best[4]))
        else:
            out.append(None)
    if sum(1 for item in out if item is not None) < 2:
        return None
    return out


def _profile_distance(
    a: list[tuple[float, float, float, float] | None],
    b: list[tuple[float, float, float, float] | None],
) -> float:
    diffs = [abs(x[3] - y[3]) for x, y in zip(a, b) if x is not None and y is not None]
    if not diffs:
        return math.inf
    return sum(diffs) / len(diffs)


def build_routes(
    rec_dirs: list[pathlib.Path],
    *,
    min_lives: int = 3,
    cluster_m: float = 18.0,
    map_levels: dict[int, str] | None = None,
) -> dict[str, Any]:
    """Extract format-2 `bot-routes.json` dict from `srp-rec-table` folders."""
    levels_map = dict(DEFAULT_MAP_LEVELS)
    if map_levels:
        levels_map.update(map_levels)

    grouped_lives: dict[tuple[str, int], list[dict[str, Any]]] = collections.defaultdict(list)
    base_samples: dict[tuple[str, int], list[tuple[float, float]]] = collections.defaultdict(list)

    for folder in sorted(rec_dirs):
        head = folder / "rec_head.txt"
        worlds = folder / "rec_worlds.csv"
        levels = folder / "rec_levels.csv"
        if not (head.is_file() and worlds.is_file()):
            continue
        parsed = parse_header(head, levels_map)
        if not parsed:
            continue
        _match_id, level, mode = parsed
        teams = read_teams(levels)
        lives = read_lives(worlds, teams)
        for life in lives:
            grouped_lives[(level, mode)].append(life)
            first = life["points"][0]
            base_samples[(level, life["team"])].append((first[1], first[3]))

    # Compute base centroids per (level, team).
    bases: dict[tuple[str, int], tuple[float, float]] = {}
    for key, pts in base_samples.items():
        bases[key] = (
            statistics.median(p[0] for p in pts),
            statistics.median(p[1] for p in pts),
        )

    routes: list[dict[str, Any]] = []
    for (level, mode), lives in sorted(grouped_lives.items()):
        teams_present = sorted({life["team"] for life in lives})
        if len(teams_present) < 2:
            continue
        for team in teams_present:
            other_teams = [t for t in teams_present if t != team]
            own_base = bases.get((level, team))
            enemy_base = bases.get((level, other_teams[0]))
            if own_base is None or enemy_base is None:
                continue

            profiles: list[tuple[list[tuple[float, float, float, float] | None], dict[str, Any]]] = []
            for life in lives:
                if life["team"] != team:
                    continue
                prof = _checkpoint_profile(life["points"], own_base, enemy_base)
                if prof is not None:
                    profiles.append((prof, life))

            # Greedy medoid clustering by mean lateral distance.
            clusters: list[list[tuple[list[tuple[float, float, float, float] | None], dict[str, Any]]]] = []
            for item in profiles:
                best_idx = -1
                best_dist = cluster_m
                for i, cl in enumerate(clusters):
                    d = _profile_distance(item[0], cl[0][0])
                    if d < best_dist:
                        best_dist = d
                        best_idx = i
                if best_idx >= 0:
                    clusters[best_idx].append(item)
                else:
                    clusters.append([item])

            for cl in sorted(clusters, key=lambda c: -len(c)):
                if len(cl) < min_lives:
                    continue
                pts_2d: list[list[float]] = []
                heights: list[float | None] = []
                for idx in range(len(CHECKPOINTS)):
                    vals = [p[idx] for p, _ in cl if p[idx] is not None]
                    if len(vals) < max(1, len(cl) // 3):
                        continue
                    pts_2d.append(
                        [
                            round(statistics.median(v[0] for v in vals), 1),
                            round(statistics.median(v[2] for v in vals), 1),
                        ]
                    )
                    heights.append(round(statistics.median(v[1] for v in vals), 1))
                if len(pts_2d) < 2:
                    continue
                n_lives = len(cl)
                died_share = round(sum(1 for _, lf in cl if lf["died"]) / n_lives, 3)
                battery = round(sum(1 for _, lf in cl if lf["carried"]) / n_lives, 3) if mode in (2, 3) else 0.0
                fight = round(max(0.1, 1.0 - 0.5 * died_share), 3)
                reward = round(fight + 2.0 * battery, 3)
                routes.append(
                    {
                        "level": level,
                        "mode": mode,
                        "team": team,
                        "lives": n_lives,
                        "reward": reward,
                        "fight": fight,
                        "battery": battery,
                        "kd": round(1.0 / max(0.25, died_share), 2),
                        "died": died_share,
                        "points": pts_2d,
                        "heights": heights,
                    }
                )

    return {"format": 2, "routes": routes}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Build a format-2 bot-routes.json from srp-rec-table output folders."
    )
    parser.add_argument("rec_dirs", nargs="+", help="srp-rec-table output folders")
    parser.add_argument("--out", required=True, help="Output JSON file path")
    parser.add_argument("--min-lives", type=int, default=3, help="Minimum lives per route cluster (default: 3)")
    parser.add_argument("--cluster-m", type=float, default=18.0, help="Lateral clustering radius in m (default: 18)")
    parser.add_argument(
        "--map-level",
        action="append",
        default=[],
        metavar="ID=LEVEL",
        help="Extra numeric maps_dict id to level_XX mapping (repeatable)",
    )
    args = parser.parse_args(argv)

    extra_maps: dict[int, str] = {}
    for entry in args.map_level:
        if "=" not in entry:
            parser.error(f"--map-level expects ID=LEVEL, got {entry!r}")
        k, v = entry.split("=", 1)
        extra_maps[int(k)] = v

    table = build_routes(
        [pathlib.Path(d) for d in args.rec_dirs],
        min_lives=args.min_lives,
        cluster_m=args.cluster_m,
        map_levels=extra_maps,
    )
    out_path = pathlib.Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(table, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {len(table['routes'])} route(s) to {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
