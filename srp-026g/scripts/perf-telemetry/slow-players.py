#!/usr/bin/env python3
"""The players of a perf.log (the server's logs/perf.log: client patch 286's match summaries) whose
median frame rate is under a bound: how many they are, their renderer, and what limits their frames
by the summaries' own fields. For the frame warp (docs/notes/frame-warp.md): who plays at 30 fps,
and whether the render thread, the game (logic) thread or the GPU and Present hold them there.

  srp-026g/scripts/perf-telemetry/slow-players.py <perf.log> [--under FPS] [--min-seconds S]

  --under FPS        the bound on a player's median frame rate (45)
  --min-seconds S    players with fewer played seconds in all are left out (60)

A player is an account: its summaries' played seconds together, its frame rate the median of its
summaries' medians weighted by their seconds, its renderer the one of most of its seconds. The
limit of a second is the readout's (perf-readout.md, "The limit"): `cap` a frame rate limit or
vsync (the Settings', the driver's, an overlay's), `gpu` the wait for the GPU (under Vulkan/DXVK
also the time in Present, where the GPU and vsync are one), `game` the game's (logic) thread,
`render` the render thread, `memory` video memory full, `none` none found. The output is the
aggregate only: no name, no account (the file's accounts stay where it is). The parse is
release/perf-table's. Python 3, stdlib only.
"""

import argparse
import importlib.machinery
import importlib.util
from collections import Counter
from pathlib import Path

LIMITS = ["game", "render", "gpu", "cap", "memory", "none"]
NAMES = {"game": "game (logic) thread", "render": "render thread", "gpu": "GPU (Vulkan: or Present)",
         "cap": "frame limit or vsync", "memory": "video memory", "none": "none found"}


def perf_table():
    path = Path(__file__).resolve().parents[3] / "release" / "perf-table"
    loader = importlib.machinery.SourceFileLoader("perf_table", str(path))
    spec = importlib.util.spec_from_loader("perf_table", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


def players(rows, table):
    by_account = {}
    for row in rows:
        by_account.setdefault(row["account"], []).append(row)
    for summaries in by_account.values():
        played = [(r["played_s"] or 0, r) for r in summaries]
        seconds = sum(s for s, _ in played)
        renderers = Counter()
        limits = Counter()
        for s, r in played:
            renderers[r["renderer"]] += s
            for limit in LIMITS:
                limits[limit] += r["limit_" + limit] or 0
        yield {
            "seconds": seconds,
            "fps": table.weighted_median([(s, r["fps_median"]) for s, r in played]),
            "renderer": renderers.most_common(1)[0][0] if renderers else None,
            "limits": limits,
            "game_ms": table.mean([(s, r["game_ms_median"]) for s, r in played]),
            "waits_for_game": table.mean([(s, r["waits_for_game_mean"]) for s, r in played]),
        }


def share(counter, total):
    return ", ".join(f"{NAMES[k]} {round(100 * counter[k] / total)} %" for k in LIMITS) if total else "-"


def describe(title, group):
    print(f"\n{title}: {len(group)} players, {sum(p['seconds'] for p in group)} s played")
    if not group:
        return
    renderers = Counter(p["renderer"] for p in group)
    print("  renderer: " + ", ".join(f"{'DirectX 11' if r == 'dx11' else 'Vulkan (DXVK)'} {n}"
                                      for r, n in renderers.most_common()))
    fps = sorted(p["fps"] for p in group)
    print(f"  median fps by player: lowest {fps[0]}, median {fps[len(fps) // 2]}, highest {fps[-1]}")
    limits = sum((p["limits"] for p in group), Counter())
    print("  their seconds by limit: " + share(limits, sum(limits.values())))
    most = Counter(max(LIMITS, key=lambda k: p["limits"][k]) for p in group if sum(p["limits"].values()))
    print("  players by the limit of most of their seconds: "
          + ", ".join(f"{NAMES[k]} {most[k]}" for k in LIMITS if most[k]))
    for key, what, unit in (("game_ms", "the game thread's CPU time a frame", " ms"),
                            ("waits_for_game", "the render thread waiting for the game thread", " %")):
        known = sorted(p[key] for p in group if p[key] is not None)
        if known:
            print(f"  {what} (summaries of revision 92 on): median {known[len(known) // 2]}{unit}, "
                  f"highest {known[-1]}{unit}, of {len(known)} players")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("log")
    parser.add_argument("--under", type=int, default=45)
    parser.add_argument("--min-seconds", type=int, default=60)
    args = parser.parse_args()
    table = perf_table()
    with open(args.log, encoding="utf-8", errors="replace") as f:
        rows = [row for row in map(table.parse_perf, f) if row]
    everyone = [p for p in players(rows, table) if p["seconds"] >= args.min_seconds and p["fps"] is not None]
    revisions = sorted({r["revision"] for r in rows if r["revision"] is not None})
    print(f"{len(rows)} summaries (revisions {revisions[0]} to {revisions[-1]}), {len(everyone)} players with "
          f"{args.min_seconds} s played or more")
    describe(f"Median under {args.under} fps", [p for p in everyone if p["fps"] < args.under])
    describe(f"Median {args.under} fps or more", [p for p in everyone if p["fps"] >= args.under])


if __name__ == "__main__":
    main()
