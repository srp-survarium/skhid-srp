#!/usr/bin/env python3
"""Run patch 279 (Arms Race, mode 20: arms_race.rs over srp_validate::arms_race_rule) and patch
142's part of it in the default build on made-up games (docs/notes/arms-race.md), on
check_free_for_all_026g.py's harness:

    python check_arms_race_026g.py <original survarium.exe>

- the options read (process_static_match_info 0x27B92D) with srp's block's Arms Race entry
  `{11, 91, the ladder}`: patch 142 takes the match as one of own sides with no kill target. Its
  spawn history follows the respawn rule's bytes as a free-for-all's (the respawn rule's
  serialize, 0x3197F0's site), where a match of the two teams (no block) has none, and an entry
  that does not parse (a cut ladder, a gun twice on one item) is no Arms Race;
- the kd rule's death handler (0x3237E0) counts every kill of such a match while nobody has won
  (patch 142's freeze waits for patch 279's outcome);
- Catch the Artifact's `{10, 1, 1}` read after it is mode 19's again: its history too, the kills
  counted.

What patch 270's slots do for mode 19 is check_catch_battery_026g.py's, run unchanged.
"""
import struct
import sys

import check_blackout_026g as blackout
import check_free_for_all_026g as ffa
import patch_026g as base

GUNS = 15


def ladder(shared=False):
    """The entry's bytes: version 1, then for each gun its dict id, its ammunition's, the gun's
    item and the ammunition's (gun n item n, the ammunitions after the guns)."""
    out = bytearray([1])
    for n in range(GUNS):
        item = 0 if shared and n == 1 else n
        out += struct.pack("<HHBB", 1000 + n, 2000 + n % 4, item, GUNS + n % 4)
    return bytes(out)


def options(*entries):
    return blackout.empty_options(blackout.srpx(*entries))


ARMS_RACE = options((11, ladder()))
CUT = options((11, ladder()[:-6]))
SHARED = options((11, ladder(shared=True)))
CATCH = options((10, b"\x01"))
TEAMS = blackout.empty_options()


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    r, stock = ffa.Run(bytes(patched)), ffa.Run(original)
    results = []

    def check(what, ok, detail=""):
        results.append(ok)
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    points = [((x, 0, 0), 30) for x in (100, 200, 300, 400, 500, 600)]
    for run in (r, stock):
        for place in range(4):
            run.make_player(place, 4 + place, place, (0, 0, 0))
        run.make_player(20, 30, 10, (0, 0, 0))

    def history(payload):
        """The respawn rule's bytes after a few spawns of a match read with `payload`, and the
        original's."""
        read, _ = r.static_info(payload)
        for event in range(3):
            r.select(points, [0, 1, 2, 3], [20], event * 5_000, fresh=False)
        r.rule(points)
        stock.rule(points)
        return read, r.serialize(), stock.serialize()

    read, world, native = history(ARMS_RACE)
    check("an Arms Race match's options read (the ladder entry): own sides, the spawn history after the "
          "respawn rule's own bytes, as a free-for-all's", read and world[:len(native)] == native
          and len(world) == len(native) + ffa.HISTORY, f"{len(world)} against {len(native)}")
    for name, payload in (("a cut ladder", CUT), ("a gun twice on one item", SHARED)):
        read, world, native = history(payload)
        check(f"{name}: no Arms Race (no own sides: the respawn rule's bytes as the original's)",
              world == native, f"{len(world)} against {len(native)}")
    read, world, native = history(TEAMS)
    check("a match of the two teams after it: the respawn rule's bytes as the original's", world == native)

    def kills(payload):
        """Place 0's kills (the kd rule's records, +110h, 8 bytes a place) after each of three kills, from
        29 (past Free for all's target, which a match without one has not)."""
        r.static_info(payload)
        r.emu.mem_write(ffa.KD_RULE + 0x1B0, bytes([20]))
        records = bytearray(160)
        struct.pack_into("<HH", records, 0, 29, 0)
        r.emu.mem_write(ffa.KD_RULE + 0x110, bytes(records))
        r.hud_state(0, [29], 0, 400)
        counted = []
        for victim in range(1, 4):
            r.kill(0, victim)
            counted.append(struct.unpack("<H", r.emu.mem_read(ffa.KD_RULE + 0x110, 2))[0])
        return counted

    counted = kills(ARMS_RACE)
    check("the kd rule counts every kill of an Arms Race match nobody has won (no kill target: 29 to 32)",
          counted == [30, 31, 32], str(counted))
    read, world, native = history(CATCH)
    check("Catch the Artifact's entry after it: own sides, its history as before",
          len(world) == len(native) + ffa.HISTORY)
    print(f"{sum(results)}/{len(results)} checks passed")
    sys.exit(0 if all(results) else 1)


if __name__ == "__main__":
    main()
