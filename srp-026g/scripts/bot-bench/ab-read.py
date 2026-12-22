#!/usr/bin/env python3
"""Score a paired A/B bot bench folder (or two separate log folders).

Usage:
    python3 ab-read.py <ab_dir> [--arm B] [--clean-cpu <dir>] [--json <out.json>] [--strict]
    python3 ab-read.py --pair-dirs <dir_a> <dir_b> [--clean-cpu <dir>] [--json <out.json>] [--strict]
    python3 ab-read.py <dir of lone cells> [--change pace,piling] [--offline-peak-mb <n>] ...

In single-folder mode, compares A-*.log against <ARM>-*.log in <ab_dir> (read-only; creates
no symlinks or temporary files). In --pair-dirs mode, compares matching *.log filenames across
two folders.

Computes:
  - Paired A vs B totals, relative change, paired z-score, and PASS/WARN/FAIL verdict
    (common random numbers across (mode, map, size, seed))
  - Rate rows (linearised ratio of sums)
  - Dead-link tally
  - Thread-CPU and wall-clock mean ms/s and poll p99/max tripwires (50 ms/s target,
    40 ms/s stretch, 30,000 us thread-CPU spike limit)
  - Stuck-spot and no-way analysis (SPREAD vs LOCKOUT / LOOP / CONCENTRATED)
  - Tactical / camper / held-lane / raid / steal summary
  - Optional clean uncontended JOBS=4 16-map CPU summary (auto-detected at <ab_dir>/clean-cpu-j4
    or passed via --clean-cpu)
  - For a folder of lone cells (Free for All, its twists, Catch the Battery, Arms Race): each version against the
    limits of lone play (lone_read.py; baseline.md, "Lone play"). Those decide, and the paired table is only shown
"""

from __future__ import annotations

import argparse
import bisect
import glob
import json
import math
import os
import pathlib
import re
import sys
from collections import defaultdict
from typing import Any, Callable, Iterable

import lone_read

NOTICE = re.compile(r"test \S+ has been running for over \d+ seconds\n?")
DECISIONS = re.compile(r"^\s*(\S+) (\d+(?:v\d+|ffa)): decisions ([0-9a-f]+)", re.M)
SUMS = lone_read.SUMS
STUCKEP = re.compile(
    r"STUCKEP place=(\d+) team=(\d+) t0=([\d.]+) t1=([\d.]+) at=(-?[\d.]+),(-?[\d.]+),(-?[\d.]+)"
)
GOAL_REFUSED = re.compile(
    r"^nav: goal refused: no way.*\(goal at \((-?[\d.]+), (-?[\d.]+), (-?[\d.]+)\)\)"
)
OWN_TRAP = re.compile(r"^trap: own trap: a route of [\d.]+ m refused")
NO_WAY_RE = re.compile(r"routes: .*?\bno_way (\d+)")
DEAD_LINK_RE = re.compile(r"dead_link_failures (\d+) dead_links_shut (\d+)")
WALL_CPU_RE = re.compile(r"of play: bots ([0-9.]+) ms")
THREAD_CPU_RE = re.compile(r"^\s*thread CPU: bots ([0-9.]+) ms", re.M)
WALL_POLL_RE = re.compile(r"^\s*poll [µu]s\b.*?\bp99 (\d+),.*?\bmax (\d+)", re.M)
THREAD_POLL_RE = re.compile(r"^\s*thread CPU poll [µu]s\b.*?\bp99 (\d+),.*?\bmax (\d+)", re.M)
HELD_LINE_RE = re.compile(
    r"entries into a held line (\d+) fatal (\d+), in the killed lane (\d+) fatal (\d+)"
)
RAIDS_RE = re.compile(
    r"raids: (\d+) raids;.*?came within 5 m (\d+), 2 m (\d+); used (\d+); stole (\d+); died on one (\d+)"
)
STANDIN_RE = re.compile(r"the stand-in camper: alive ([0-9.]+) min, deaths (\d+).*?crowded (\d+)")

SPOT_M = (4.0, 2.0)
LOCK_SHARE = 0.8
LOCK_S = 30.0
HALF = 0.5
CPU_TARGET_MS = 50.0
CPU_STRETCH_MS = 40.0
SPIKE_LIMIT_US = 30_000
CPU_PROXY = "floors expanded"


def _int(m: re.Match[str] | None, group: int = 1) -> int | None:
    return int(m.group(group)) if m else None


def _num(v: Any) -> float | int:
    if v is None:
        return 0
    if isinstance(v, (int, float)):
        return v
    if isinstance(v, list):
        return sum(_num(x) for x in v)
    return 0


def _routes(key: str) -> Callable[[str], int | None]:
    pat = re.compile(r"routes: .*?\b" + key + r" (\d+)")
    return lambda block: _int(pat.search(block))


def _sums(key: str) -> Callable[[str], Any]:
    def read(block: str) -> Any:
        m = SUMS.search(block)
        if not m:
            return None
        v = json.loads(m.group(1)).get(key)
        if isinstance(v, list):
            return sum(v)
        return v

    return read


def _owner(key: str) -> Callable[[str], Any]:
    parts = key.split(".")

    def read(block: str) -> Any:
        m = SUMS.search(block)
        if not m:
            return None
        v: Any = json.loads(m.group(1)).get("owner", {})
        for part in parts:
            if isinstance(v, list) and part.isdigit():
                idx = int(part)
                v = v[idx] if idx < len(v) else None
            elif isinstance(v, dict):
                v = v.get(part)
            else:
                v = None
        if isinstance(v, list):
            return sum(v)
        if isinstance(v, dict):
            return sum(x for x in v.values() if isinstance(x, (int, float)))
        return v

    return read


def _jumps_line(group: int) -> Callable[[str], int | None]:
    pat = re.compile(r"owner-test jumps: presses (\d+) .*?; wrong \d+ failed (\d+);")
    return lambda block: _int(pat.search(block), group)


def _forecast(key: str) -> Callable[[str], int | None]:
    pat = re.compile(r"\b" + key + r" (\d+)")

    def read(block: str) -> int | None:
        lines = re.findall(r"^press forecasts so far: (.*)$", block, re.M)
        if not lines:
            return None
        return _int(pat.search(lines[-1]))

    return read


def _play_takes(block: str) -> int | None:
    m = re.search(r"quick_ends \d+ flips \d+ of takes (\d+)", block)
    if m:
        return int(m.group(1))
    lines = re.findall(r"^\s*notes: (.*)$", block, re.M)
    if not lines:
        return None
    total = sum(int(n) for _, n in re.findall(r'\("(takes [^"]*)", (\d+)\)', lines[-1]))
    return total or None


def _switches(block: str) -> int | None:
    worth = _owner("switches_for_worth")(block)
    other = _owner("switches_other")(block)
    if worth is None or other is None:
        return None
    return worth + other


def _rate(part: Callable[[str], Any], whole: Callable[[str], Any]) -> Callable[[str], float | None]:
    def read(block: str) -> float | None:
        p, w = part(block), whole(block)
        if p is None or not w:
            return None
        return round(100.0 * p / w, 1)

    return read


METRICS: dict[str, tuple[Callable[[str], Any], int]] = {
    "kills": (_sums("kills"), 0),
    "delivered": (_sums("delivered"), -1),
    "carriers killed": (_sums("carriers_killed"), +1),
    "zone deaths": (_sums("zone_deaths"), +1),
    "team kills": (lambda b: _int(re.search(r"team kills (\d+)", b)), +1),
    "quick ends": (lambda b: _int(re.search(r"quick_ends (\d+)", b)), 0),
    "play takes": (_play_takes, 0),
    "flips": (lambda b: _int(re.search(r"quick_ends \d+ flips (\d+)", b)), +1),
    "stood, no route (ticks)": (
        lambda b: _int(re.search(r"stood with a goal and no route: (\d+)", b)),
        +1,
    ),
    "idle": (_routes("idle"), +1),
    "idle s": (_routes("idle_s"), +1),
    "stuck": (_routes("stuck"), +1),
    "reversals": (_routes("reversals"), +1),
    "falls off": (_routes("falls_off"), +1),
    "no way": (_routes("no_way"), +1),
    "lost": (_routes("lost"), +1),
    "zone entries": (_routes("zone_entries"), +1),
    "failed searches": (lambda b: _int(re.search(r"grid searches \d+ .*?, (\d+) failed", b)), +1),
    "floors expanded": (lambda b: _int(re.search(r"floors expanded: (\d+) in all", b)), +1),
    "dry s": (_owner("dry_s"), +1),
    "deaths dry": (_owner("deaths_dry"), +1),
    "reloads": (_owner("reloads"), 0),
    "deaths reloading": (_owner("deaths_reloading"), 0),
    "reloads in a line": (_owner("reloads_in_line"), 0),
    "shotgun/SMG fire >=35 m %": (_owner("fire_far_close_class_pct"), +1),
    "turned on shooter 3 s %": (_owner("turned_3s_pct"), -1),
    "died unturned": (_owner("died_unturned"), +1),
    "fire at a hidden target %": (_owner("fire_hidden_pct"), +1),
    "switches off the hurter": (_owner("switches_off_hurter"), 0),
    "target switches": (_switches, 0),
    "fire ticks sprinting": (_owner("fire_by_move.sprint"), +1),
    "fire ticks in the air (all)": (_owner("fire_by_move.air"), 0),
    "fire ticks in a jump": (_owner("fire_air_by_flight.jump"), +1),
    "fire ticks in an unplanned fall": (_owner("fire_air_by_flight.unplanned_fall"), +1),
    "fire ticks in a planned drop": (_owner("fire_air_by_flight.planned_drop"), 0),
    "fire ticks on a step down <1 m": (_owner("fire_air_by_flight.short_step"), 0),
    "jumps wrong": (_owner("jumps_wrong"), 0),
    "jumps failed": (_owner("jumps_failed"), 0),
    "jump too low": (_owner("jump_flags.TOO_LOW"), +1),
    "jump no sprint": (_owner("jump_flags.NO_SPRINT"), 0),
    "jump pressed low": (_owner("jump_flags.PRESSED_LOW"), +1),
    "jump stand-turn": (_owner("jump_flags.STAND_TURN"), +1),
    "jump forward let go": (_owner("jump_flags.FWD_RELEASED"), +1),
    "jump back/side": (_owner("jump_flags.BACK_SIDE"), +1),
    "jump repeat": (_owner("jump_flags.REPEAT"), +1),
    "jump not up": (_owner("jump_flags.NOT_UP"), +1),
    "jump not freed": (_owner("jump_flags.NOT_FREED"), +1),
    "missed jumps": (_owner("missed_jump"), +1),
    "stalls at a step": (_owner("stall_at_step"), +1),
    "jump presses": (_jumps_line(1), 0),
    "jump press failure %": (_rate(_jumps_line(2), _jumps_line(1)), 0),
    "gap takes": (_owner("gaps.gap_takes"), 0),
    "gap takes failed": (_owner("gaps.gap_failed"), 0),
    "gap take failure %": (_rate(_owner("gaps.gap_failed"), _owner("gaps.gap_takes")), 0),
    "forecast presses up": (_forecast("WatchedUp"), -1),
    "forecast presses not up": (_forecast("WatchedNotUp"), +1),
    "forecast not-up %": (
        _rate(
            _forecast("WatchedNotUp"),
            lambda b: (_forecast("WatchedUp")(b) or 0) + (_forecast("WatchedNotUp")(b) or 0),
        ),
        +1,
    ),
    "stuck cases": (_owner("stuck"), +1),
    "stuck s": (_owner("stuck_s"), +1),
    "stuck blips": (_owner("stuck_blips"), +1),
    "stuck spots 2+": (_owner("stuck_spots_2"), +1),
    "calm sprint %": (_owner("calm_sprint_pct"), -1),
    "idle 5 s+ (s)": (_owner("idle_s"), +1),
    "drops >=4 m": (_owner("drops_4m"), +1),
    "moving takes": (_owner("takes_moving"), 0),
    "U-turns": (_owner("uturns"), 0),
    "close pairs": (_owner("close_pairs"), +1),
    "one body": (_owner("one_body"), +1),
    "grenade self damage": (_owner("grenade_self_dmg"), +1),
    "grenade mate damage": (_owner("grenade_mate_dmg"), +1),
    "mates walked into a blast": (_owner("grenade_walk_ins.1"), +1),
    "team hits": (_owner("team_hits"), +1),
    "deaths in a row 3+": (_owner("deaths_in_row_3"), +1),
    "held-line entries": (_owner("reentries"), 0),
    "held-line entries fatal": (_owner("reentries_fatal"), 0),
    "held-line entries in the lane": (_owner("reentries_lane"), 0),
    "trades died to the killer": (_owner("trades_died_to_killer"), +1),
    "trades that killed him": (_owner("trade_kills"), -1),
    "counter runs on a holder": (_owner("counter_runs"), -1),
    "holders killed off their lane": (_owner("camper_kills_off_lane"), -1),
}

RATES: dict[str, tuple[str, str, int]] = {
    "deaths reloading per 100 reloads": ("deaths reloading", "reloads", +1),
    "deaths reloading per 100 kills": ("deaths reloading", "kills", +1),
    "reloads in a line per 100 reloads": ("reloads in a line", "reloads", +1),
    "U-turns per 100 moving takes": ("U-turns", "moving takes", +1),
    "held-line entries fatal per 100": ("held-line entries fatal", "held-line entries", +1),
    "held-line entries in the lane per 100": ("held-line entries in the lane", "held-line entries", +1),
    "held-line entries per 100 kills": ("held-line entries", "kills", +1),
    "quick ends per 100 takes": ("quick ends", "play takes", +1),
    "switches off the hurter per 100 switches": ("switches off the hurter", "target switches", +1),
    "jumps wrong per 100 presses": ("jumps wrong", "jump presses", +1),
    "jumps failed per 100 presses": ("jumps failed", "jump presses", +1),
    "jump no sprint per 100 presses": ("jump no sprint", "jump presses", +1),
    "gap takes failed per 100 gap takes": ("gap takes failed", "gap takes", +1),
}


def discover_logs(folder: pathlib.Path, arm: str) -> dict[str, pathlib.Path]:
    """Return {cell_name: path} for `<arm>-*.log` inside `folder`."""
    prefix = f"{arm}-"
    out: dict[str, pathlib.Path] = {}
    for p in sorted(folder.glob(f"{prefix}*.log")):
        out[p.name[len(prefix) : -4]] = p
    return out


def discover_dir_logs(folder: pathlib.Path) -> dict[str, pathlib.Path]:
    """Return {stem: path} for every `*.log` inside `folder`."""
    return {p.stem: p for p in sorted(folder.glob("*.log"))}


def parse_logs(
    cell_files: dict[str, pathlib.Path],
) -> tuple[dict[tuple[Any, ...], dict[str, Any]], list[str]]:
    """Parse match blocks from `{cell: path}` into paired rows + list of bad logs."""
    out: dict[tuple[Any, ...], dict[str, Any]] = {}
    bad: list[str] = []
    for cell, path in sorted(cell_files.items()):
        text = NOTICE.sub("", path.read_text(encoding="utf-8", errors="replace"))
        if "test result: ok" not in text or "os error 12" in text or "memory allocation of" in text:
            bad.append(path.name)
            continue
        m_cell = re.search(r"^(.*)-s(\d+)$", cell)
        run, seed = (m_cell.group(1), int(m_cell.group(2))) if m_cell else (cell, 0)
        start = 0
        for m in DECISIONS.finditer(text):
            after = text[m.end() :]
            nxt = re.search(r"by stage|test result", after)
            end = m.end() + (nxt.start() if nxt else len(after))
            block = text[start : m.start()] + text[m.end() : end]
            start = end
            row: dict[str, Any] = {"digest": m.group(3)}
            for metric, (read, _) in METRICS.items():
                row[metric] = read(block)
            key: tuple[Any, ...] = (run, m.group(1), m.group(2), seed)
            while key in out:
                key = key + ("again",)
            out[key] = row
    return out, bad


def compute_core_comparison(
    rows_a: dict[tuple[Any, ...], dict[str, Any]],
    rows_b: dict[tuple[Any, ...], dict[str, Any]],
    bad_a: list[str],
    bad_b: list[str],
) -> dict[str, Any]:
    """Compute paired A vs B metrics, rates, and PASS/WARN/FAIL verdict."""
    keys = sorted(set(rows_a) & set(rows_b))
    a_only = len(set(rows_a) - set(rows_b))
    b_only = len(set(rows_b) - set(rows_a))
    same = sum(rows_a[k]["digest"] == rows_b[k]["digest"] for k in keys)
    verdict = "PASS"
    if bad_a or bad_b or not keys:
        verdict = "FAIL"

    metric_rows: list[dict[str, Any]] = []
    for metric, (_, worse) in METRICS.items():
        pairs = [
            (rows_a[k][metric], rows_b[k][metric])
            for k in keys
            if rows_a[k][metric] is not None and rows_b[k][metric] is not None
        ]
        if not pairs:
            metric_rows.append({"name": metric, "a": None, "b": None, "rel": None, "z": None, "flag": ""})
            continue
        n = len(pairs)
        sa = sum(p[0] for p in pairs)
        sb = sum(p[1] for p in pairs)
        diffs = [y - x for x, y in pairs]
        mean = sum(diffs) / n
        var = sum((d - mean) ** 2 for d in diffs) / (n - 1) if n > 1 else 0.0
        se = math.sqrt(var / n)
        z = mean / se if se > 0 else (0.0 if mean == 0 else math.copysign(math.inf, mean))
        rel = (sb - sa) / sa if sa else (0.0 if sb == 0 else math.inf)
        bad_z = z * worse if worse else -abs(z)
        flag = ""
        if worse == 0:
            flag = "moved" if abs(z) > 3 and abs(rel) >= 0.10 else ""
        elif (bad_z > 3 and rel * worse >= 0.10) or (bad_z > 2 and rel * worse >= 0.25):
            flag = "FAIL"
        elif bad_z > 2:
            flag = "warn"
        if metric == CPU_PROXY:
            flag = "FAIL" if rel >= 0.25 else ("warn" if bad_z > 2 else "")
        if flag == "FAIL":
            verdict = "FAIL"
        elif flag == "warn" and verdict == "PASS":
            verdict = "WARN"
        metric_rows.append({"name": metric, "a": sa, "b": sb, "rel": rel, "z": z, "flag": flag})

    rate_rows: list[dict[str, Any]] = []
    for name, (part, whole, worse) in RATES.items():
        cells = [
            k
            for k in keys
            if None not in (rows_a[k][part], rows_a[k][whole], rows_b[k][part], rows_b[k][whole])
        ]
        wa = sum(rows_a[k][whole] for k in cells)
        wb = sum(rows_b[k][whole] for k in cells)
        if not cells or not wa or not wb:
            rate_rows.append({"name": name, "a": None, "b": None, "rel": None, "z": None, "flag": ""})
            continue
        n = len(cells)
        ra = sum(rows_a[k][part] for k in cells) / wa
        rb = sum(rows_b[k][part] for k in cells) / wb
        diffs = [
            (rows_b[k][part] - rb * rows_b[k][whole]) / (wb / n)
            - (rows_a[k][part] - ra * rows_a[k][whole]) / (wa / n)
            for k in cells
        ]
        mean = sum(diffs) / n
        var = sum((d - mean) ** 2 for d in diffs) / (n - 1) if n > 1 else 0.0
        se = math.sqrt(var / n)
        z = (rb - ra) / se if se > 0 else 0.0
        rel = (rb - ra) / ra if ra else 0.0
        flag = ""
        if (z * worse > 3 and rel * worse >= 0.10) or (z * worse > 2 and rel * worse >= 0.25):
            flag = "FAIL"
        elif z * worse > 2:
            flag = "warn"
        if flag == "FAIL":
            verdict = "FAIL"
        elif flag == "warn" and verdict == "PASS":
            verdict = "WARN"
        rate_rows.append(
            {"name": name, "a": 100.0 * ra, "b": 100.0 * rb, "rel": rel, "z": z, "flag": flag}
        )

    return {
        "pairs": len(keys),
        "a_only": a_only,
        "b_only": b_only,
        "identical_decisions": same,
        "bad_a": bad_a,
        "bad_b": bad_b,
        "metrics": metric_rows,
        "rates": rate_rows,
        "verdict": verdict,
    }


def _arm_cpu_stats(cell_files: dict[str, pathlib.Path]) -> dict[str, Any]:
    wall_ms: list[float] = []
    thread_ms: list[float] = []
    wall_p99: list[int] = []
    wall_max = 0
    thread_p99: list[int] = []
    thread_max = 0
    per_cell: dict[str, float] = {}
    dead_failures = 0
    dead_shut = 0

    for cell, path in sorted(cell_files.items()):
        text = path.read_text(encoding="utf-8", errors="replace")
        w_vals = [float(x) for x in WALL_CPU_RE.findall(text)]
        t_vals = [float(x) for x in THREAD_CPU_RE.findall(text)]
        wall_ms.extend(w_vals)
        thread_ms.extend(t_vals)
        if t_vals:
            per_cell[cell] = sum(t_vals) / len(t_vals)
        elif w_vals:
            per_cell[cell] = sum(w_vals) / len(w_vals)
        for p99_s, max_s in WALL_POLL_RE.findall(text):
            wall_p99.append(int(p99_s))
            wall_max = max(wall_max, int(max_s))
        for p99_s, max_s in THREAD_POLL_RE.findall(text):
            thread_p99.append(int(p99_s))
            thread_max = max(thread_max, int(max_s))
        for f_s, s_s in DEAD_LINK_RE.findall(text):
            dead_failures += int(f_s)
            dead_shut += int(s_s)

    wall_mean = sum(wall_ms) / len(wall_ms) if wall_ms else 0.0
    thread_mean = sum(thread_ms) / len(thread_ms) if thread_ms else 0.0
    mean_used = thread_mean if thread_ms else wall_mean
    return {
        "matches_wall": len(wall_ms),
        "wall_mean": wall_mean,
        "matches_thread": len(thread_ms),
        "thread_mean": thread_mean,
        "mean": mean_used,
        "wall_p99": round(sum(wall_p99) / len(wall_p99)) if wall_p99 else 0,
        "wall_max": wall_max,
        "thread_p99": round(sum(thread_p99) / len(thread_p99)) if thread_p99 else 0,
        "thread_max": thread_max,
        "per_cell": per_cell,
        "dead_failures": dead_failures,
        "dead_shut": dead_shut,
    }


def compute_cpu_tripwire(
    a_files: dict[str, pathlib.Path], b_files: dict[str, pathlib.Path]
) -> dict[str, Any]:
    ca = _arm_cpu_stats(a_files)
    cb = _arm_cpu_stats(b_files)
    ma, mb, kind = ca["thread_max"], cb["thread_max"], "thread CPU"
    if ma == 0 and mb == 0:
        ma, mb, kind = ca["wall_max"], cb["wall_max"], "wall"
    change_pct = ((cb["mean"] - ca["mean"]) / ca["mean"] * 100.0) if ca["mean"] > 0 else 0.0
    verdict = "CPU-OK"
    if change_pct > 3.0:
        verdict = f"CPU-WARN ({change_pct:+.1f}%: must be explained)"
    if mb > SPIKE_LIMIT_US and mb > ma * 1.10:
        verdict += (
            f" CPU-SPIKE ({kind} worst poll {mb} us, over {SPIKE_LIMIT_US} and >10% over A)"
        )
    return {
        "a": ca,
        "b": cb,
        "kind": kind,
        "max_a_us": ma,
        "max_b_us": mb,
        "change_pct": change_pct,
        "target_met": cb["mean"] <= CPU_TARGET_MS,
        "stretch_met": cb["mean"] <= CPU_STRETCH_MS,
        "spike_exceeded": ma > SPIKE_LIMIT_US or mb > SPIKE_LIMIT_US,
        "verdict": verdict,
    }


def _spot_cell(x: float, y: float, z: float) -> tuple[int, int, int]:
    return (math.floor(x / SPOT_M[0]), math.floor(z / SPOT_M[0]), math.floor(y / SPOT_M[1]))


def _spot_centre(s: tuple[int, int, int]) -> str:
    return (
        f"({(s[0] + 0.5) * SPOT_M[0]:.0f}, "
        f"{(s[2] + 0.5) * SPOT_M[1]:.0f}, "
        f"{(s[1] + 0.5) * SPOT_M[0]:.0f})"
    )


def _stuck_of(path: pathlib.Path) -> dict[tuple[int, int, int], dict[str, Any]]:
    spots: dict[tuple[int, int, int], dict[str, Any]] = defaultdict(
        lambda: {"eps": 0, "s": 0.0, "bots": defaultdict(float)}
    )
    with path.open(encoding="utf-8", errors="replace") as fh:
        for line in fh:
            m = STUCKEP.search(line)
            if not m:
                continue
            place, t0, t1 = int(m.group(1)), float(m.group(3)), float(m.group(4))
            x, y, z = float(m.group(5)), float(m.group(6)), float(m.group(7))
            st = spots[_spot_cell(x, y, z)]
            st["eps"] += 1
            st["s"] += t1 - t0
            st["bots"][place] += t1 - t0
    return spots


def _is_locked(st: dict[str, Any]) -> bool:
    top = sorted(st["bots"].values(), reverse=True)[:2]
    return st["s"] > 0 and sum(top) >= LOCK_SHARE * st["s"]


def _no_way_of(path: pathlib.Path) -> int:
    matches = NO_WAY_RE.findall(path.read_text(encoding="utf-8", errors="replace"))
    return int(matches[-1]) if matches else 0


def _notes_of(events_dir: pathlib.Path) -> tuple[dict[tuple[str, int, Any], int], bool]:
    out: dict[tuple[str, int, Any], int] = defaultdict(int)
    if not events_dir.is_dir():
        return out, False
    worlds: list[tuple[float, dict[int, list[Any]]]] = []
    pending: list[tuple[float, int]] = []
    for f in sorted(events_dir.glob("level_*.jsonl")):
        with f.open(encoding="utf-8", errors="replace") as fh:
            for line in fh:
                if '"w"' not in line and "no way" not in line and "own trap" not in line:
                    continue
                try:
                    e = json.loads(line)
                except Exception:
                    continue
                if "w" in e:
                    worlds.append((e["t"], {r[0]: r for r in e["w"]}))
                    continue
                note = e.get("note") or ""
                m = GOAL_REFUSED.match(note)
                if m:
                    x, y, z = float(m.group(1)), float(m.group(2)), float(m.group(3))
                    out[("goal", e["bot"], _spot_cell(x, y, z))] += 1
                elif OWN_TRAP.match(note):
                    pending.append((e["t"], e["bot"]))
    worlds.sort(key=lambda w: w[0])
    times = [w[0] for w in worlds]
    for t, bot in pending:
        idx = bisect.bisect_right(times, t) - 1
        row = worlds[idx][1].get(bot) if idx >= 0 else None
        where = _spot_cell(row[3], row[11] if len(row) > 11 else 0.0, row[4]) if row else None
        out[("own_trap", bot, where)] += 1
    return out, True


def compute_stuck_spots(
    a_files: dict[str, pathlib.Path],
    b_files: dict[str, pathlib.Path],
    events_root: pathlib.Path | None,
    arm: str,
) -> dict[str, Any]:
    common = sorted(set(a_files) & set(b_files))
    per_cell = sorted(
        ((_no_way_of(b_files[c]) - _no_way_of(a_files[c]), c) for c in common),
        key=lambda r: -r[0],
    )
    nw_a = sum(_no_way_of(a_files[c]) for c in common)
    nw_b = sum(_no_way_of(b_files[c]) for c in common)
    nw_total = sum(d for d, _ in per_cell)
    nw_rise = sum(d for d, _ in per_cell if d > 0)
    top_cells = [c for d, c in per_cell[:3] if d > 0]
    top_share = (sum(d for d, _ in per_cell[:3] if d > 0) / nw_rise) if nw_rise > 0 else 0.0

    loops: set[tuple[str, int, Any]] = set()
    no_way_verdict = "NO_EVENTS"
    no_way_detail = "no events folders (EVENTS=1 not set)"
    top_notes: list[str] = []

    if events_root is not None:
        pairs: dict[tuple[str, str, int, Any], list[int]] = defaultdict(lambda: [0, 0])
        have_events = 0
        for cell in common:
            for i, name in enumerate(("A", arm)):
                notes, ok = _notes_of(events_root / f"events-{name}-{cell}")
                if ok and name == arm:
                    have_events += 1
                for (kind, bot, where), cnt in notes.items():
                    pairs[(cell, kind, bot, where)][i] += cnt
        if have_events:
            ranked = sorted(
                ((v[1] - v[0], k, v) for k, v in pairs.items()),
                key=lambda r: -r[0],
            )
            for d, (cell, kind, bot, where), v in ranked[:6]:
                if d <= 0:
                    break
                top_notes.append(
                    f"+{d} {cell} {kind} bot {bot} spot {_spot_centre(where) if where else '?'} (A {v[0]}, {arm} {v[1]})"
                )
            if not (nw_rise > 0 and top_share > HALF):
                no_way_verdict = "SPREAD"
                no_way_detail = f"top 3 cells hold {top_share:.0%} of the rise"
            else:
                inside = [r for r in ranked if r[1][0] in top_cells and r[0] > 0]
                in_rise = sum(r[0] for r in inside)
                top3 = inside[:3]
                share = (sum(r[0] for r in top3) / in_rise) if in_rise else 0.0
                if in_rise and share > HALF:
                    no_way_verdict = "LOOP"
                    names = "; ".join(
                        f"{k[0]} {k[1]} bot {k[2]} {_spot_centre(k[3]) if k[3] else '?'} +{d}"
                        for d, k, _ in top3
                    )
                    no_way_detail = (
                        f"{top_share:.0%} of no_way rise in {len(top_cells)} cell(s); "
                        f"{share:.0%} of notes rise from <=3 pairs: {names}"
                    )
                    loops = {(k[0], k[2], k[3]) for _, k, _ in top3}
                else:
                    no_way_verdict = "CONCENTRATED"
                    no_way_detail = (
                        f"{top_share:.0%} of rise in {', '.join(top_cells)}, "
                        f"no (bot, spot) loop ({share:.0%})"
                    )

    totals = {"A": defaultdict(float), arm: defaultdict(float)}
    rises: list[tuple[float, str, tuple[int, int, int], dict[str, Any]]] = []
    delta_total = 0.0
    for cell in common:
        sa, sb = _stuck_of(a_files[cell]), _stuck_of(b_files[cell])
        for name, sp in (("A", sa), (arm, sb)):
            for st in sp.values():
                totals[name]["stuck s"] += st["s"]
                if st["eps"] >= 2:
                    key_name = "stuck spots 2+ locked" if _is_locked(st) else "stuck spots 2+ spread"
                    totals[name][key_name] += 1
                if _is_locked(st):
                    totals[name]["stuck s at locked spots"] += st["s"]
        d_cell = sum(x["s"] for x in sb.values()) - sum(x["s"] for x in sa.values())
        delta_total += max(d_cell, 0.0)
        for spot_key, st in sb.items():
            d = st["s"] - (sa[spot_key]["s"] if spot_key in sa else 0.0)
            if d > 0:
                rises.append((d, cell, spot_key, st))

    rises.sort(key=lambda r: -r[0])
    lockouts = [r for r in rises if r[0] >= LOCK_S and _is_locked(r[3])]
    share = (sum(r[0] for r in lockouts) / delta_total) if delta_total > 0 else 0.0
    linked = [r for r in lockouts if any((r[1], p, r[2]) in loops for p in r[3]["bots"])]

    def fmt_rise(r: tuple[float, str, tuple[int, int, int], dict[str, Any]]) -> str:
        return f"{r[1]} {_spot_centre(r[2])} bots {sorted(r[3]['bots'])} +{r[0]:.0f} s"

    if linked:
        stuck_verdict = "LOCKOUT"
        stuck_detail = "no-way LOOP bots locked at spots: " + "; ".join(fmt_rise(r) for r in linked)
    elif share > HALF:
        stuck_verdict = "LOCKOUT"
        stuck_detail = (
            f"{share:.0%} of rise at {len(lockouts)} locked spot(s) of {LOCK_S:.0f} s+: "
            + "; ".join(fmt_rise(r) for r in lockouts[:4])
        )
    else:
        stuck_verdict = "SPREAD"
        stuck_detail = (
            f"locked spots of {LOCK_S:.0f} s+ over A hold {share:.0%} of the rise "
            f"({len(lockouts)} such spots)"
        )

    return {
        "common": len(common),
        "no_way_a": nw_a,
        "no_way_b": nw_b,
        "no_way_delta": nw_total,
        "no_way_rise": nw_rise,
        "no_way_top_cells": per_cell[:3],
        "no_way_top_notes": top_notes,
        "no_way_verdict": no_way_verdict,
        "no_way_detail": no_way_detail,
        "totals": {k: dict(v) for k, v in totals.items()},
        "delta_total": delta_total,
        "top_rises": rises[:6],
        "loops": loops,
        "stuck_verdict": stuck_verdict,
        "stuck_detail": stuck_detail,
    }


def _parse_tactical_arm(cell_files: dict[str, pathlib.Path]) -> dict[str, Any]:
    out: dict[str, Any] = {
        "n": 0,
        "delivered": 0,
        "steals_owner": 0,
        "kills": 0,
        "deaths": 0,
        "camper_runs_3": 0,
        "camper_run_kills": 0,
        "hold_runs_2": 0,
        "hold_runs_3": 0,
        "holders_killed_after_2": 0,
        "holders_killed_flank": 0,
        "held_entries": 0,
        "held_entries_fatal": 0,
        "killed_lane_entries": 0,
        "killed_lane_fatal": 0,
        "collect_deaths": 0,
        "collect_in_killer_lane": 0,
        "collect_in_team_lane": 0,
        "collect_by_standin": 0,
        "collect_by_standin_lane": 0,
        "raids": 0,
        "raid_5m": 0,
        "raid_2m": 0,
        "raid_used": 0,
        "raid_stole": 0,
        "raid_died": 0,
        "steal_chance_s": 0.0,
        "steal_tried_s": 0.0,
        "standin_alive_min": 0.0,
        "standin_kills": 0,
        "standin_deaths": 0,
        "standin_runs_3": 0,
        "standin_run_kills": 0,
        "standin_reentries": 0,
        "standin_reentries_fatal": 0,
        "standin_reentries_lane": 0,
        "standin_killed_off_lane": 0,
        "per_pair": {},
    }
    for cell, path in sorted(cell_files.items()):
        t = path.read_text(encoding="utf-8", errors="replace")
        m_sum = SUMS.search(t)
        if not m_sum:
            continue
        out["n"] += 1
        d = json.loads(m_sum.group(1))
        ow = d.get("owner") or {}
        deliv = int(_num(d.get("delivered")))
        kills = int(_num(d.get("kills")))
        deaths = int(_num(d.get("deaths")))
        out["delivered"] += deliv
        out["kills"] += kills
        out["deaths"] += deaths
        out["camper_runs_3"] += int(_num(ow.get("camper_runs_3")))
        out["camper_run_kills"] += int(_num(ow.get("camper_run_kills")))
        out["hold_runs_2"] += int(_num(ow.get("hold_runs_2")))
        out["hold_runs_3"] += int(_num(ow.get("hold_runs_3")))
        out["holders_killed_after_2"] += int(_num(ow.get("holders_killed_after_2")))
        out["holders_killed_flank"] += int(_num(ow.get("holders_killed_flank")))

        hef = 0
        mh = HELD_LINE_RE.search(t)
        if mh:
            out["held_entries"] += int(mh.group(1))
            hef = int(mh.group(2))
            out["held_entries_fatal"] += hef
            out["killed_lane_entries"] += int(mh.group(3))
            out["killed_lane_fatal"] += int(mh.group(4))

        ca = ow.get("collect_at") or {}
        out["collect_deaths"] += int(_num(ca.get("deaths")))
        out["collect_in_killer_lane"] += int(_num(ca.get("in_killer_lane")))
        out["collect_in_team_lane"] += int(_num(ca.get("in_team_lane")))
        out["collect_by_standin"] += int(_num(ca.get("by_stand_in")))
        out["collect_by_standin_lane"] += int(_num(ca.get("by_stand_in_in_his_lane")))

        r_stole = 0
        mr = RAIDS_RE.search(t)
        if mr:
            out["raids"] += int(mr.group(1))
            out["raid_5m"] += int(mr.group(2))
            out["raid_2m"] += int(mr.group(3))
            out["raid_used"] += int(mr.group(4))
            r_stole = int(mr.group(5))
            out["raid_stole"] += r_stole
            out["raid_died"] += int(mr.group(6))

        st = (ow.get("steals") or {}).get("by_team") or {}
        st_tot = 0
        for tv in st.values():
            st_tot += int(_num(tv.get("steals")))
            out["steal_chance_s"] += float(_num(tv.get("chance_s")))
            out["steal_tried_s"] += float(_num(tv.get("chance_tried_s")))
        out["steals_owner"] += st_tot

        osc = ow.get("stand_in_camper")
        sc_kills, sc_deaths, sc_re_f = 0, 0, 0
        if isinstance(osc, dict):
            sc_kills = int(_num(osc.get("kills")))
            sc_deaths = int(_num(osc.get("deaths")))
            sc_re_f = int(_num(osc.get("reentries_fatal")))
            out["standin_kills"] += sc_kills
            out["standin_deaths"] += sc_deaths
            out["standin_runs_3"] += int(_num(osc.get("runs_3")))
            out["standin_run_kills"] += int(_num(osc.get("run_kills")))
            out["standin_reentries"] += int(_num(osc.get("reentries")))
            out["standin_reentries_fatal"] += sc_re_f
            out["standin_reentries_lane"] += int(_num(osc.get("reentries_lane")))
            out["standin_killed_off_lane"] += int(_num(osc.get("killed_off_lane")))
        ms = STANDIN_RE.search(t)
        if ms:
            out["standin_alive_min"] += float(ms.group(1))

        out["per_pair"][cell] = {
            "delivered": deliv,
            "stolen": st_tot,
            "kills": kills,
            "deaths": deaths,
            "held_entries_fatal": hef,
            "collect_in_killer_lane": int(_num(ca.get("in_killer_lane"))),
            "hold_runs_3": int(_num(ow.get("hold_runs_3"))),
            "raid_stole": r_stole,
            "standin_kills": sc_kills,
            "standin_deaths": sc_deaths,
            "standin_reentries_fatal": sc_re_f,
            "collect_by_standin_lane": int(_num(ca.get("by_stand_in_in_his_lane"))),
        }
    return out


def _paired_z(a_map: dict[str, dict[str, Any]], b_map: dict[str, dict[str, Any]], field: str) -> float:
    keys = sorted(set(a_map) & set(b_map))
    if not keys:
        return 0.0
    diffs = [b_map[k][field] - a_map[k][field] for k in keys]
    n = len(diffs)
    mean = sum(diffs) / n
    var = sum((x - mean) ** 2 for x in diffs) / max(1, n - 1)
    se = math.sqrt(var / n) if var > 0 else 0.0
    return mean / se if se > 0 else 0.0


def clean_cpu_cells(cells: Iterable[str]) -> set[str]:
    """The cells the clean CPU run plays of a run's: each mode and map once, and no lone cell to the rule's end."""
    short = (name for name in cells if not ((lone := lone_read.Cell.parse(name)) and lone.end))
    return {name.rsplit("-s", 1)[0] for name in short}


def parse_clean_cpu_dir(folder: pathlib.Path, cells: Iterable[str] = ()) -> dict[str, Any] | None:
    """The clean CPU run. `untold`: the cells of the run (`cells`) with no log there, and the logs without a whole match's cost;
    one that stopped may be the dearest."""
    if not folder.is_dir():
        return None
    rows: list[dict[str, Any]] = []
    untold = []
    for p in sorted(folder.glob("*.log")):
        text = p.read_text(encoding="utf-8", errors="replace")
        mc = THREAD_CPU_RE.search(text) or WALL_CPU_RE.search(text)
        mp = THREAD_POLL_RE.search(text) or WALL_POLL_RE.search(text)
        if not mc or not mp or "test result: FAILED" in text:
            untold.append(p.stem)
            continue
        rows.append(
            {
                "name": p.name,
                "ms_per_s": float(mc.group(1)),
                "p99_us": int(mp.group(1)),
                "max_us": int(mp.group(2)),
            }
        )
    untold += sorted(clean_cpu_cells(cells) - clean_cpu_cells(p.stem for p in folder.glob("*.log")))
    if not rows:
        return {"count": 0, "rows": rows, "untold": untold, "target_met": False} if untold else None
    mean_ms = sum(r["ms_per_s"] for r in rows) / len(rows)
    max_map = max(rows, key=lambda r: r["ms_per_s"])
    max_poll = max(rows, key=lambda r: r["max_us"])
    return {
        "count": len(rows),
        "mean_ms": mean_ms,
        "max_map_ms": max_map["ms_per_s"],
        "max_map_name": max_map["name"],
        "max_poll_us": max_poll["max_us"],
        "max_poll_name": max_poll["name"],
        "target_met": mean_ms <= CPU_TARGET_MS and not untold,
        "rows": rows,
        "untold": untold,
    }


def lone_clean_cpu(folder: pathlib.Path) -> dict[lone_read.Cell, lone_read.CleanMatch | None]:
    """Every lone log of the clean CPU run with its thread's cost, or None when it does not tell both the mean and the worst poll."""
    matches: dict[lone_read.Cell, lone_read.CleanMatch | None] = {}
    for path in folder.glob("*.log"):
        if cell := lone_read.Cell.parse(path.stem):
            text = path.read_text(encoding="utf-8", errors="replace")
            cost, poll = THREAD_CPU_RE.search(text), THREAD_POLL_RE.search(text)
            whole = cost and poll and "test result: ok" in text
            matches[cell] = lone_read.CleanMatch(float(cost[1]), int(poll[2])) if whole else None
    return matches


def own_stuck_spots(arms: list[dict[str, pathlib.Path]]) -> tuple[lone_read.StuckSpot, ...]:
    """Where the bots of these arms were stuck, a map's matches together, the worst spot first."""
    spots: dict[tuple[int, tuple[int, int, int]], list[dict[str, Any]]] = defaultdict(list)
    for files in arms:
        for name, path in files.items():
            cell = lone_read.Cell.parse(name)
            for spot, stuck in _stuck_of(path).items():
                spots[cell.level, spot].append(stuck)
    told = [
        lone_read.StuckSpot(
            level, _spot_centre(spot), sum(m["s"] for m in matches), len(matches), sum(len(m["bots"]) for m in matches)
        )
        for (level, spot), matches in spots.items()
    ]
    return tuple(sorted(told, key=lambda spot: -spot.seconds))


def lone_evidence(
    events_root: pathlib.Path | None,
    arm: str,
    clean_cpu_dir: pathlib.Path | None,
    offline_peak_mb: float | None,
    changes: tuple[str, ...],
) -> Callable[..., lone_read.Evidence]:
    """What this reader finds in a version's logs for the lone gates."""
    clean = lone_clean_cpu(clean_cpu_dir) if clean_cpu_dir and clean_cpu_dir.is_dir() else None

    def evidence(
        version: str, a_files: dict[str, pathlib.Path], b_files: dict[str, pathlib.Path]
    ) -> lone_read.Evidence:
        stuck = compute_stuck_spots(a_files, b_files, events_root, arm)
        return lone_read.Evidence(
            stuck_verdict=stuck["stuck_verdict"],
            no_way_verdict=stuck["no_way_verdict"],
            stuck_spots=own_stuck_spots([a_files, b_files] if "aa" in changes else [b_files]),
            clean_cpu=None if clean is None else {cell: match for cell, match in clean.items() if cell.version == version},
            offline_peak_mb=offline_peak_mb,
        )

    return evidence


def analyze(
    a_files: dict[str, pathlib.Path],
    b_files: dict[str, pathlib.Path],
    arm: str = "B",
    events_root: pathlib.Path | None = None,
    clean_cpu_dir: pathlib.Path | None = None,
    changes: tuple[str, ...] = (),
    offline_peak_mb: float | None = None,
) -> dict[str, Any]:
    rows_a, bad_a = parse_logs(a_files)
    rows_b, bad_b = parse_logs(b_files)
    core = compute_core_comparison(rows_a, rows_b, bad_a, bad_b)
    cpu = compute_cpu_tripwire(a_files, b_files)
    stuck = compute_stuck_spots(a_files, b_files, events_root, arm)
    tac_a = _parse_tactical_arm(a_files)
    tac_b = _parse_tactical_arm(b_files)
    clean_cpu = parse_clean_cpu_dir(clean_cpu_dir, b_files) if clean_cpu_dir else None

    lone = None
    if lone_read.is_lone(a_files.keys() | b_files.keys()):
        lone = lone_read.read_run(
            a_files, b_files, changes, lone_evidence(events_root, arm, clean_cpu_dir, offline_peak_mb, changes)
        )

    by_metric = {m["name"]: m for m in core["metrics"]}
    deaths_dry_b = by_metric["deaths dry"]["b"]
    zone_deaths_b = by_metric["zone deaths"]["b"]

    return {
        "arm": arm,
        "core": core,
        "cpu": cpu,
        "stuck": stuck,
        "tactical": {"A": tac_a, arm: tac_b},
        "clean_cpu": clean_cpu,
        "lone": lone,
        "gate": {
            "verdict": core["verdict"],
            "deaths_dry_b": deaths_dry_b,
            "zone_deaths_b": zone_deaths_b,
            "cpu_verdict": cpu["verdict"],
            "stuck_verdict": stuck["stuck_verdict"],
            "no_way_verdict": stuck["no_way_verdict"],
        },
    }


def _fmt_num(v: Any) -> str:
    if isinstance(v, float):
        return f"{v:.1f}" if abs(v) >= 1 or v == 0 else f"{v:.3f}"
    return str(v)


def _print_pairs(core: dict[str, Any], arm: str, out: Any) -> None:
    print(
        f"pairs {core['pairs']} (A only {core['a_only']}, {arm} only {core['b_only']})",
        file=out,
    )
    print(f"identical decisions: {core['identical_decisions']} of {core['pairs']}", file=out)
    for label, bad in (("A", core["bad_a"]), (arm, core["bad_b"])):
        if bad:
            print(f"FAIL: {label} logs not ok (rerun them): {', '.join(bad)}", file=out)


def _print_paired_table(core: dict[str, Any], arm: str, out: Any) -> None:
    print(f"{'metric':34} {'A':>10} {arm:>10} {'change':>8} {'z':>6}  flag", file=out)
    for row in core["metrics"]:
        if row["a"] is None:
            print(f"{row['name']:34} {'-':>10} {'-':>10}", file=out)
        else:
            print(
                f"{row['name']:34} {_fmt_num(row['a']):>10} {_fmt_num(row['b']):>10} "
                f"{row['rel']:>+8.1%} {row['z']:>+6.1f}  {row['flag']}",
                file=out,
            )
    for row in core["rates"]:
        if row["a"] is None:
            print(f"{row['name']:34} {'-':>10} {'-':>10}", file=out)
        else:
            print(
                f"{row['name']:34} {row['a']:>10.2f} {row['b']:>10.2f} "
                f"{row['rel']:>+8.1%} {row['z']:>+6.1f}  {row['flag']}",
                file=out,
            )


def _print_cpu(cpu: dict[str, Any], arm: str, out: Any) -> None:
    ca, cb = cpu["a"], cpu["b"]
    print(
        f"-- dead links ({arm}): failures {cb['dead_failures']} (A {ca['dead_failures']}), "
        f"shut {cb['dead_shut']} (A {ca['dead_shut']})",
        file=out,
    )
    print(
        "-- CPU tripwire (target: 16-map mean <= 50 ms/s; thread-CPU tick spike limit 30000 us)",
        file=out,
    )
    print(
        f"A: mean {ca['mean']:.3f} ms/s, thread poll p99 {ca['thread_p99']} us max {ca['thread_max']} us "
        f"(wall p99 {ca['wall_p99']} us max {ca['wall_max']} us)",
        file=out,
    )
    print(
        f"{arm}: mean {cb['mean']:.3f} ms/s, thread poll p99 {cb['thread_p99']} us max {cb['thread_max']} us "
        f"(wall p99 {cb['wall_p99']} us max {cb['wall_max']} us)",
        file=out,
    )
    if cpu["spike_exceeded"]:
        print(
            f"spike limit {SPIKE_LIMIT_US} us ({cpu['kind']}): exceeded already "
            f"(A max {cpu['max_a_us']}, {arm} max {cpu['max_b_us']})",
            file=out,
        )
    print(
        f"CPU change {cpu['change_pct']:+.1f}%; target 50 ms/s: "
        f"{'met' if cpu['target_met'] else 'not met'} "
        f"(stretch 40: {'met' if cpu['stretch_met'] else 'not met'}); verdict: {cpu['verdict']}",
        file=out,
    )


def _print_stuck(stuck: dict[str, Any], arm: str, out: Any) -> None:
    print("== no way & stuck spots", file=out)
    print(
        f"no_way A {stuck['no_way_a']} {arm} {stuck['no_way_b']} "
        f"({arm} - A {stuck['no_way_delta']:+d}; rose {stuck['no_way_rise']:+d})",
        file=out,
    )
    for d, cell in stuck["no_way_top_cells"]:
        share_s = f" ({d / stuck['no_way_rise']:.0%} of rise)" if stuck["no_way_rise"] > 0 else ""
        print(f"  top cell {cell}: {arm} - A {d:+d}{share_s}", file=out)
    for note in stuck["no_way_top_notes"]:
        print(f"  {note}", file=out)
    print(f"verdict no way: {stuck['no_way_verdict']} ({stuck['no_way_detail']})", file=out)
    for k in ("stuck s", "stuck s at locked spots", "stuck spots 2+ locked", "stuck spots 2+ spread"):
        va = stuck["totals"]["A"].get(k, 0.0)
        vb = stuck["totals"][arm].get(k, 0.0)
        print(f"  {k:28s} {va:8.0f} -> {vb:8.0f}", file=out)
    for d, cell, spot_key, st in stuck["top_rises"]:
        bots = ", ".join(
            f"bot {p} {v:.0f} s" for p, v in sorted(st["bots"].items(), key=lambda kv: -kv[1])
        )
        loop_s = " = no-way LOOP" if any((cell, p, spot_key) in stuck["loops"] for p in st["bots"]) else ""
        kind_s = "LOCKED" if _is_locked(st) else "spread"
        print(
            f"  +{d:.0f} s {cell} spot {_spot_centre(spot_key)}: {st['eps']} episodes, {kind_s} [{bots}]{loop_s}",
            file=out,
        )
    print(f"verdict stuck: {stuck['stuck_verdict']} ({stuck['stuck_detail']})", file=out)


def _print_tactical(tac_a: dict[str, Any], tac_b: dict[str, Any], arm: str, out: Any) -> None:
    if tac_a["n"] or tac_b["n"]:
        print(f"== tactical summary (A={tac_a['n']}, {arm}={tac_b['n']})", file=out)

        def tac_row(label: str, ka: Any, kb: Any, z_field: str | None = None, fmt: str = "d") -> None:
            da = kb - ka
            pct = (100.0 * da / ka) if ka else 0.0
            zs = f"  z={_paired_z(tac_a['per_pair'], tac_b['per_pair'], z_field):+.2f}" if z_field else ""
            if fmt == "d":
                print(f"  {label:30s}: {ka:7d} -> {kb:7d}  ({da:+6d}, {pct:+6.1f}%){zs}", file=out)
            else:
                print(f"  {label:30s}: {ka:7.1f} -> {kb:7.1f}  ({da:+6.1f}, {pct:+6.1f}%){zs}", file=out)

        tac_row("delivered", tac_a["delivered"], tac_b["delivered"], "delivered")
        tac_row("steals (owner tally)", tac_a["steals_owner"], tac_b["steals_owner"], "stolen")
        tac_row("kills", tac_a["kills"], tac_b["kills"], "kills")
        tac_row("deaths", tac_a["deaths"], tac_b["deaths"], "deaths")
        tac_row("camper_runs_3", tac_a["camper_runs_3"], tac_b["camper_runs_3"])
        tac_row("hold_runs_3", tac_a["hold_runs_3"], tac_b["hold_runs_3"], "hold_runs_3")
        tac_row("holders_killed_after_2", tac_a["holders_killed_after_2"], tac_b["holders_killed_after_2"])
        tac_row("holders_killed_flank", tac_a["holders_killed_flank"], tac_b["holders_killed_flank"])
        tac_row("held_entries_fatal", tac_a["held_entries_fatal"], tac_b["held_entries_fatal"], "held_entries_fatal")
        tac_row("collect deaths", tac_a["collect_deaths"], tac_b["collect_deaths"])
        tac_row("collect in_killer_lane", tac_a["collect_in_killer_lane"], tac_b["collect_in_killer_lane"], "collect_in_killer_lane")
        if tac_a["raids"] or tac_b["raids"]:
            tac_row("raids started", tac_a["raids"], tac_b["raids"])
            tac_row("raid stole", tac_a["raid_stole"], tac_b["raid_stole"], "raid_stole")
            tac_row("steal chance_s", tac_a["steal_chance_s"], tac_b["steal_chance_s"], fmt="f")
            tac_row("steal tried_s", tac_a["steal_tried_s"], tac_b["steal_tried_s"], fmt="f")
        if tac_a["standin_alive_min"] > 0 or tac_b["standin_alive_min"] > 0:
            tac_row("standin alive min", tac_a["standin_alive_min"], tac_b["standin_alive_min"], fmt="f")
            tac_row("standin kills", tac_a["standin_kills"], tac_b["standin_kills"], "standin_kills")
            tac_row("standin deaths", tac_a["standin_deaths"], tac_b["standin_deaths"], "standin_deaths")
            tac_row(
                "standin reentries_fatal",
                tac_a["standin_reentries_fatal"],
                tac_b["standin_reentries_fatal"],
                "standin_reentries_fatal",
            )


def _print_clean_cpu(clean: dict[str, Any] | None, out: Any) -> None:
    if clean:
        print(f"== clean uncontended CPU ({clean['count']} maps)", file=out)
        for r in clean["rows"]:
            print(
                f"  {r['name']:18s}: {r['ms_per_s']:5.1f} ms/s  "
                f"(p99 {r['p99_us'] / 1000.0:4.1f} ms, max {r['max_us'] / 1000.0:4.1f} ms)",
                file=out,
            )
        if clean["untold"]:
            print(f"FAIL: the clean CPU run does not tell {', '.join(clean['untold'])} (rerun it)", file=out)
        if not clean["rows"]:
            return
        print(
            f"Clean mean: {clean['mean_ms']:.2f} ms/s "
            f"(max map {clean['max_map_ms']:.1f} ms/s [{clean['max_map_name']}], "
            f"max poll {clean['max_poll_us'] / 1000.0:.1f} ms [{clean['max_poll_name']}]); "
            f"target <= 50 ms/s: {'met' if clean['target_met'] else 'not met'}",
            file=out,
        )


def _print_gate(gate: dict[str, Any], out: Any) -> None:
    dry_ok = gate["deaths_dry_b"] in (None, 0)
    zone_ok = gate["zone_deaths_b"] in (None, 0)
    print("== release gate summary", file=out)
    print(
        f"  verdict={gate['verdict']}  deaths_dry={gate['deaths_dry_b']} ({'OK' if dry_ok else 'FAIL'})  "
        f"zone_deaths={gate['zone_deaths_b']} ({'OK' if zone_ok else 'FAIL'})  "
        f"cpu={gate['cpu_verdict']}  stuck={gate['stuck_verdict']}",
        file=out,
    )


def print_lone_report(result: dict[str, Any], out: Any = sys.stdout) -> None:
    """A folder of lone cells: rooms' paired numbers to look at, then each version against its limits, which decide."""
    arm, core = result["arm"], result["core"]
    _print_pairs(core, arm, out)
    if any(verdict.run.kind is lone_read.Kind.ROOMS for verdict in result["lone"]) and core["pairs"]:
        _print_paired_table(core, arm, out)
        print("(the table above is to look at: lone play has no limit on it)", file=out)
        _print_cpu(result["cpu"], arm, out)
        _print_stuck(result["stuck"], arm, out)
    _print_clean_cpu(result["clean_cpu"], out)
    for verdict in result["lone"]:
        lone_read.print_verdict(verdict, out)


def print_report(result: dict[str, Any], out: Any = sys.stdout) -> None:
    if result["lone"] is not None:
        print_lone_report(result, out)
        return
    arm, core = result["arm"], result["core"]
    _print_pairs(core, arm, out)
    if core["pairs"] == 0:
        print("FAIL: nothing to compare", file=out)
        print("verdict: FAIL", file=out)
        return
    _print_paired_table(core, arm, out)
    print(f"verdict: {core['verdict']}", file=out)
    _print_cpu(result["cpu"], arm, out)
    _print_stuck(result["stuck"], arm, out)
    _print_tactical(result["tactical"]["A"], result["tactical"][arm], arm, out)
    _print_clean_cpu(result["clean_cpu"], out)
    _print_gate(result["gate"], out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Score paired A/B bot bench logs.")
    parser.add_argument("folder", nargs="?", help="Single A/B folder holding A-*.log and <ARM>-*.log")
    parser.add_argument("--pair-dirs", nargs=2, metavar=("DIR_A", "DIR_B"), help="Compare two log folders")
    parser.add_argument("--arm", default="B", help="Candidate arm prefix in single-folder mode (default: B)")
    parser.add_argument("--clean-cpu", help="Optional folder of uncontended JOBS=4 16-map CPU logs")
    parser.add_argument("--json", help="Optional path to write machine-readable summary JSON")
    parser.add_argument("--strict", action="store_true", help="Exit 1 if verdict is FAIL or release gates fail")
    parser.add_argument(
        "--change",
        default="",
        help="Lone cells: what the ON arm changes, `,`-joined: "
        + "; ".join(f"{name} ({what})" for name, what in lone_read.CHANGES.items()),
    )
    parser.add_argument("--offline-peak-mb", type=float, help="Lone cells: the offline program's peak memory, as measured")
    args = parser.parse_args(argv)
    changes = tuple(change for change in args.change.split(",") if change)
    if unknown := [change for change in changes if change not in lone_read.CHANGES]:
        parser.error(f"--change: {unknown[0]!r} is none of {', '.join(lone_read.CHANGES)}")

    if args.pair_dirs and args.folder:
        parser.error("pass either <folder> or --pair-dirs DIR_A DIR_B, not both")
    if not args.pair_dirs and not args.folder:
        parser.error("pass <folder> or --pair-dirs DIR_A DIR_B")

    if args.pair_dirs:
        dir_a, dir_b = pathlib.Path(args.pair_dirs[0]), pathlib.Path(args.pair_dirs[1])
        a_files, b_files = discover_dir_logs(dir_a), discover_dir_logs(dir_b)
        events_root = None
        clean_cpu_dir = pathlib.Path(args.clean_cpu) if args.clean_cpu else None
    else:
        root = pathlib.Path(args.folder)
        a_files = discover_logs(root, "A")
        b_files = discover_logs(root, args.arm)
        events_root = root
        clean_cpu_dir = pathlib.Path(args.clean_cpu) if args.clean_cpu else (root / "clean-cpu-j4")

    result = analyze(
        a_files,
        b_files,
        arm=args.arm,
        events_root=events_root,
        clean_cpu_dir=clean_cpu_dir,
        changes=changes,
        offline_peak_mb=args.offline_peak_mb,
    )
    if result["lone"] is None and (changes or args.offline_peak_mb is not None):
        parser.error("--change and --offline-peak-mb are for lone cells")
    print_report(result, sys.stdout)

    if args.json:
        serializable = {
            "arm": result["arm"],
            "gate": result["gate"],
            "core": result["core"],
            "cpu": {k: v for k, v in result["cpu"].items() if k not in ("a", "b")}
            | {
                "a": {k: v for k, v in result["cpu"]["a"].items() if k != "per_cell"},
                "b": {k: v for k, v in result["cpu"]["b"].items() if k != "per_cell"},
            },
            "clean_cpu": result["clean_cpu"],
        }
        if result["lone"] is not None:
            serializable["lone"] = lone_read.summary(result["lone"])
        pathlib.Path(args.json).write_text(json.dumps(serializable, indent=2) + "\n", encoding="utf-8")

    if args.strict and result["lone"] is not None:
        return int(any(verdict.word != "PASS" for verdict in result["lone"]))
    if args.strict:
        gate = result["gate"]
        if (
            gate["verdict"] == "FAIL"
            or (gate["deaths_dry_b"] not in (None, 0))
            or (gate["zone_deaths_b"] not in (None, 0))
            or gate["stuck_verdict"] == "LOCKOUT"
            or gate["no_way_verdict"] == "LOOP"
            or (result["clean_cpu"] and result["clean_cpu"]["untold"])
        ):
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
