"""Unit tests for extract_routes.py on synthetic srp-rec-table folders."""

from __future__ import annotations

import json
import pathlib
import tempfile
import unittest

import extract_routes


def write_synthetic_match(
    folder: pathlib.Path,
    *,
    match_id: str = "abcd1234",
    map_token: str = "61",
    mode: int = 2,
    mission: bool = False,
) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "rec_head.txt").write_text(
        f"header: match {match_id} map {map_token} mode {mode} places 6{' mission' if mission else ''}\n",
        encoding="utf-8",
    )
    # Places 0, 1, 2 on team 1 (base around x=0, z=0); places 3, 4, 5 on team 2 (base around x=0, z=100).
    levels_lines = ["match,roster,place,team,kit,level_none,weight,weapons"]
    for place, team in ((0, 1), (1, 1), (2, 1), (3, 2), (4, 2), (5, 2)):
        levels_lines.append(f"{match_id},0,{place},{team},0,1.0,10.0,0:1.0")
    (folder / "rec_levels.csv").write_text("\n".join(levels_lines) + "\n", encoding="utf-8")

    worlds_lines = [
        "match,time,upload,uploads,same,place,alive,cx,cy,cz,fx,fy,fz,yaw,pitch,keys,speed,inserted,kit,hands,carrying,speeds,reload_ms"
    ]
    # Team 1: places 0, 1, 2 run 2 lives each along left flank (x=-30, y=5.0) and right flank (x=+30, y=10.0).
    # Team 2: places 3, 4, 5 run 2 lives each from z=100 to z=10 along centre (x=0, y=2.0).
    def add_life(place: int, t0: int, xs: list[float], y: float, zs: list[float], carrying: int = 0) -> None:
        for i, (x, z) in enumerate(zip(xs, zs)):
            t = t0 + i * 2000
            worlds_lines.append(
                f"{match_id},{t},0,1,1,{place},1,{x:.3f},{y + 0.9:.3f},{z:.3f},{x:.3f},{y:.3f},{z:.3f},"
                f"0.0,0.0,0x0,4.0,{t0},0,0,{carrying},1.0,2000"
            )
        # Death sample to terminate life cleanly.
        t_end = t0 + len(xs) * 2000
        worlds_lines.append(
            f"{match_id},{t_end},0,1,1,{place},0,0,0,0,0,0,0,0.0,0.0,0x0,0.0,{t0},0,0,0,1.0,2000"
        )

    zs_fwd = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0]
    zs_rev = list(reversed(zs_fwd))
    xs_left = [0.0, -8.0, -18.0, -28.0, -30.0, -30.0, -30.0, -28.0, -25.0, -20.0]
    xs_right = [0.0, 8.0, 18.0, 28.0, 30.0, 30.0, 30.0, 28.0, 25.0, 20.0]
    xs_mid = [0.0] * len(zs_fwd)

    for life_idx in range(2):
        base_t = life_idx * 40_000
        for p in (0, 1):
            add_life(p, base_t, xs_left, 5.0, zs_fwd, carrying=1)
        add_life(2, base_t, xs_right, 10.0, zs_fwd, carrying=0)
        for p in (3, 4, 5):
            add_life(p, base_t, xs_mid, 2.0, zs_rev, carrying=0)

    (folder / "rec_worlds.csv").write_text("\n".join(worlds_lines) + "\n", encoding="utf-8")


class ExtractRoutesTests(unittest.TestCase):
    def test_extracts_format2_routes_with_heights(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            rec = root / "match1"
            write_synthetic_match(rec, map_token="61", mode=2)
            out_file = root / "bot-routes.json"

            rc = extract_routes.main([str(rec), "--out", str(out_file), "--min-lives", "2"])
            self.assertEqual(rc, 0)
            data = json.loads(out_file.read_text(encoding="utf-8"))
            self.assertEqual(data["format"], 2)
            routes = data["routes"]
            self.assertGreaterEqual(len(routes), 3)

            # Check team 1 has two separated flank clusters (left x~-30 y=5, right x~+30 y=10).
            t1 = [r for r in routes if r["team"] == 1]
            self.assertEqual(len(t1), 2)
            for row in routes:
                self.assertEqual(row["level"], "level_01")
                self.assertEqual(row["mode"], 2)
                self.assertEqual(len(row["points"]), len(row["heights"]))
                self.assertGreaterEqual(len(row["points"]), 2)
                self.assertAlmostEqual(row["reward"], row["fight"] + 2.0 * row["battery"], places=2)

            left = [r for r in t1 if r["points"][2][0] < 0][0]
            right = [r for r in t1 if r["points"][2][0] > 0][0]
            self.assertEqual(left["lives"], 4)
            self.assertEqual(right["lives"], 2)
            self.assertEqual(left["heights"][2], 5.0)
            self.assertEqual(right["heights"][2], 10.0)
            self.assertGreater(left["battery"], 0.5)

    def test_custom_map_level_and_string_header(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            rec_str = root / "match_str"
            write_synthetic_match(rec_str, map_token='"level_04/day_4"', mode=4)
            rec_num = root / "match_num"
            write_synthetic_match(rec_num, map_token="181", mode=2)

            table = extract_routes.build_routes(
                [rec_str, rec_num],
                min_lives=2,
                map_levels={181: "level_09"},
            )
            levels_found = {(r["level"], r["mode"]) for r in table["routes"]}
            self.assertIn(("level_04", 4), levels_found)
            self.assertIn(("level_09", 2), levels_found)
            for r in table["routes"]:
                if r["mode"] == 4:
                    self.assertEqual(r["battery"], 0.0)

    def test_a_missions_lives_are_no_routes_of_team_deathmatch(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            match, mission = root / "match", root / "mission"
            write_synthetic_match(match, mode=4)
            write_synthetic_match(mission, mode=4, mission=True)
            alone = extract_routes.build_routes([match], min_lives=2)
            self.assertTrue(alone["routes"])
            self.assertEqual(extract_routes.build_routes([match, mission], min_lives=2), alone)
            self.assertEqual(extract_routes.build_routes([mission], min_lives=2)["routes"], [])


if __name__ == "__main__":
    unittest.main()
