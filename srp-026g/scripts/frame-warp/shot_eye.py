#!/usr/bin/env python3
"""Which eye a shot reads: the turns of the shooter's inputs against the direction of the bullets
real games fired (../../docs/notes/weapon_fire.md, "Which eye a shot reads").

    python3 shot_eye.py <srp-rec-table output folder>...

Each folder is `srp-rec-table`'s tables of one match recording (`rec_inputs.csv`, `rec_worlds.csv`,
`rec_bullets.csv`, each perhaps gzipped), or a folder of such folders (`tools/checks/shot_eye.sh`
makes them). A player's yaw (player+490h) is changed only by his inputs, each adding its first half
as an f32 (`apply_rotation` 0x2D8AD0), so between two saved worlds of one life it is known exactly
at every input: the world before, plus the inputs after it in order. A shot is used only where its
interval's sum gives the later world's saved yaw bit for bit.

A bullet still on its first segment keeps the direction it left with (its saved start velocity).
Its heading against two yaws of its shooter at its born time:

- before: after every input older than the shot;
- after: after the input at the shot's own time too.

The cone and the eye's bone add noise; the input's turn moves only the second. So the residual
(heading - "before"), fitted on the turn of the input at the shot, has slope 0 when the bullet
reads the eye before that input's turn, and +1 when after. Fitted on the turn of the input before
the shot (the "earlier" rows) it has slope 0 when the eye moved with that input, and -1 when it
did not. A bullet off both models by more than OUTLIER (a hip shot's cone, a bloom) is left out of
the fit, whichever model it is nearer: the bound takes no side.

Exit 1 when a class with a measurable spread of turns (a slope known to MEASURABLE) is nearer the
other model than the one the note states (the press's own turn not in the eye, every earlier
input's turn in it), or when no press's own turn or no earlier input's is measured at all.
"""
import bisect
import collections
import csv
import gzip
import math
import os
import struct
import sys

FIRE = 0x20
TICK = 50
STRONG = 0.01          # radians: a turn this big moves the heading past the cone's usual size
OUTLIER = 0.03         # radians off both models: left out of the fits
MEASURABLE = 0.2       # a slope's standard error under this tells 0 from 1


F32 = struct.Struct("<f")


def f32(value):
    return F32.unpack(F32.pack(value))[0]


def wrap(angle):
    return (angle + math.pi) % (2 * math.pi) - math.pi


class Shooter:
    """One place's inputs, in time order: times, actions, the yaw halves as f32."""

    def __init__(self):
        self.times, self.actions, self.turns = [], [], []

    def add(self, time, actions, turn):
        self.times.append(time)
        self.actions.append(actions)
        self.turns.append(turn)

    def yaw(self, start_time, start_yaw, upto, inclusive):
        """The yaw after the inputs in (start_time, upto] (or upto excluded), added in order as the game does."""
        yaw = start_yaw
        first = bisect.bisect_right(self.times, start_time)
        last = bisect.bisect_right(self.times, upto) if inclusive else bisect.bisect_left(self.times, upto)
        for k in range(first, last):
            yaw = f32(yaw + self.turns[k])
        return yaw

    def at(self, time):
        k = bisect.bisect_left(self.times, time)
        return k if k < len(self.times) and self.times[k] == time else None

    def before(self, time):
        k = bisect.bisect_left(self.times, time) - 1
        return k if k >= 0 else None


def table(folder, name):
    path = os.path.join(folder, name)
    return csv.DictReader(open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt"))


def recording(folder):
    return any(os.path.exists(os.path.join(folder, "rec_bullets.csv" + gz)) for gz in ("", ".gz"))


def load(folder):
    shooters = collections.defaultdict(Shooter)
    rows = sorted((int(r["time"]), int(r["place"]), int(r["actions"], 16), f32(float(r["rot_a"])))
                  for r in table(folder, "rec_inputs.csv"))
    for time, place, actions, turn in rows:
        shooters[place].add(time, actions, turn)
    worlds = collections.defaultdict(dict)
    for r in table(folder, "rec_worlds.csv"):
        if r["upload"] == "0" and r["same"] == "1":
            worlds[int(r["place"])][int(r["time"])] = (r["alive"] == "1", int(r["inserted"]), f32(float(r["yaw"])))
    bullets, seen = [], set()
    for r in table(folder, "rec_bullets.csv"):
        key = (r["shooter"], r["id"], r["pellet"])
        if r["upload"] != "0" or r["changes"] != "0" or key in seen:
            continue
        seen.add(key)
        bullets.append((int(r["shooter"]), int(r["born"]), float(r["vx"]), float(r["vz"])))
    return shooters, worlds, bullets


class Fit:
    """Least squares of a residual on a turn, with its standard error."""

    def __init__(self):
        self.points, self.seen = [], 0

    def add(self, turn, residual, other):
        """`residual` against the model fitted, `other` against the other one: a point off both is left out."""
        self.seen += 1
        if min(abs(residual), abs(other)) < OUTLIER:
            self.points.append((turn, residual))

    def slope(self):
        n = len(self.points)
        if n < 3:
            return None
        mx = sum(x for x, _ in self.points) / n
        my = sum(y for _, y in self.points) / n
        sxx = sum((x - mx) ** 2 for x, _ in self.points)
        if sxx == 0:
            return None
        b = sum((x - mx) * (y - my) for x, y in self.points) / sxx
        rss = sum((y - my - b * (x - mx)) ** 2 for x, y in self.points)
        return b, math.sqrt(rss / (n - 2) / sxx)


def main():
    folders = []
    for arg in sys.argv[1:]:
        if recording(arg):
            folders.append(arg)
        else:
            folders += sorted(os.path.join(arg, d) for d in os.listdir(arg) if recording(os.path.join(arg, d)))
    if not folders:
        sys.exit(__doc__)
    exact = intervals = 0
    # class -> (fit of the residual "before" on the turn, count of strong turns, closer to "before")
    fits = collections.defaultdict(lambda: [Fit(), 0, 0])
    for folder in folders:
        shooters, worlds, bullets = load(folder)
        ordered = {place: sorted(saved) for place, saved in worlds.items()}
        checked = {}                                 # (place, the later world) -> its interval rebuilt exactly
        for place, born, vx, vz in bullets:
            saved, shooter, times = worlds.get(place, {}), shooters[place], ordered.get(place, [])
            k = bisect.bisect_left(times, born)              # the first world at or after the shot
            if k == 0 or k == len(times):
                continue
            t0, t1 = times[k - 1], times[k]
            (alive0, life0, yaw0), (alive1, life1, yaw1) = saved[t0], saved[t1]
            if not (alive0 and alive1 and life0 == life1):
                continue
            if (place, t1) not in checked:
                checked[place, t1] = shooter.yaw(t0, yaw0, t1, True) == yaw1
                intervals += 1
                exact += checked[place, t1]
            if not checked[place, t1]:
                continue
            heading = math.atan2(-vx, vz)
            before = shooter.yaw(t0, yaw0, born, False)
            own, earlier = shooter.at(born), shooter.before(born)
            fire_then = own is not None and shooter.actions[own] & FIRE
            fire_before = earlier is not None and shooter.actions[earlier] & FIRE
            grid = "grid" if born % TICK == 0 else "off the grid"
            if own is not None:
                kind = "press" if fire_then and not fire_before else "held" if fire_then else "release"
                turn = shooter.turns[own]
                fit = fits[f"the {kind}'s own turn, {grid}"]
                after = f32(before + turn)
                fit[0].add(turn, wrap(heading - before), wrap(heading - after))
                if abs(turn) > STRONG:
                    fit[1] += 1
                    fit[2] += abs(wrap(heading - before)) < abs(wrap(heading - after))
            if earlier is not None and shooter.times[earlier] > t0:
                then = shooter.times[earlier]
                where = ("on the grid" if then % TICK == 0 else
                         "same tick, off the grid" if then > (born - 1) // TICK * TICK else "an earlier tick, off the grid")
                kind = "press" if own is not None and fire_then and not fire_before else "shot"
                turn = shooter.turns[earlier]
                fit = fits[f"a {kind}'s earlier input ({where})"]
                older = f32(before - turn)
                fit[0].add(turn, wrap(heading - before), wrap(heading - older))
                if abs(turn) > STRONG:
                    fit[1] += 1
                    fit[2] += abs(wrap(heading - before)) < abs(wrap(heading - older))
    print(f"{len(folders)} recordings; the yaw rebuilt from the inputs is the saved one on {exact} of {intervals} "
          f"intervals between two worlds of one life that hold a shot (only those are used)")
    print("residual = bullet heading - the shooter's yaw after every input older than the shot ('before'); "
          f"bullets off both models by over {OUTLIER} rad left out")
    print("  own turn: slope 0 = the bullet read the eye before that input's turn, +1 = after it")
    print("  earlier input: slope 0 = that input's turn is in the eye the bullet read, -1 = it is not")
    wrong, measured = 0, set()
    for name, (fit, strong, closer) in sorted(fits.items()):
        found = fit.slope()
        head = f"  {name}: {fit.seen} bullets, {len(fit.points)} fitted"
        if found is None:
            print(f"{head}, no spread of turns")
            continue
        slope, error = found
        other = 1.0 if "own turn" in name else -1.0
        print(f"{head}, slope {slope:+.3f} +- {error:.3f}; turns over {STRONG} rad: {strong}, "
              f"nearer 'before' in {closer}" + ("" if error >= MEASURABLE else
                                               "  -> 0" if abs(slope) < abs(slope - other) else f"  -> {other:+.0f}"))
        if error < MEASURABLE and abs(slope - other) < abs(slope):
            wrong += 1
        if error < MEASURABLE:
            measured.add("press" if name.startswith("the press's") else "earlier" if "earlier" in name else "other")
    if not {"press", "earlier"} <= measured:
        print("not measured: " + ", ".join(sorted({"a press's own turn", "an earlier input's turn"} - {
            {"press": "a press's own turn", "earlier": "an earlier input's turn"}[m] for m in measured if m != "other"})))
        wrong += 1
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
