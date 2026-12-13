"""pickup.py: the static proof that Catch the Artifact's artefact (mode 19) can be taken where it lies,
against a map's floors and collision (`mapdata-dump`'s file, read by artefact-hunt/floors.py).

The artefact lies still at its place, its origin there, upright (exe patch 270 as Artifact Hunt's patch
171 draws it); a player takes it with Use when his view ray enters its use sphere (`item.usable_radius`,
0.3 m about the origin) within REACH of his eye and the level's collision meets the ray no nearer
(artefact_hunt_rule `Params::takes`). A place is kept when all of these hold, else refused with the
first that fails:

- ON THE MAP: within PLAY_M (plan) of one of Free for All's own spawn points (team 2): the area Free for
  All plays (the projects' levelmap bounds are no help: the ported maps have none);
- NOT IN A KILLING ZONE: in no damage zone whose hit is KILLING_HIT or more (acid, fire, electric
  cores: half a body's health a hit); radiation and toxic clouds of 0.1 a hit, which Artifact Hunt's
  own places stand in, are taken through;
- LYING: a surface (walker ground, or what a bullet meets) at most LIE_DROP under the origin and none
  just over it (floors.World.stand, as make_pack's lying_fit);
- NOT EMBEDDED: no face within EMBED_M of the artefact's ball (BALL_M over the origin): not inside or
  under a prop or a wall;
- IN REACH: some floor within STAND_M of it where a body stands free (floors' body: 0.38 m round, room
  over the floor for the pose: 1.8 m standing, CROUCHED_ROOM crouched, no wall within its radius) from
  whose eye, at BOTH eye heights of the pose (mapdata stands.rs: EYE_STANDING, EYE_CROUCHED, the
  measured head matrix's spread), a view ray aimed at the artefact (its origin or AIM_UP over it)
  within the view's pitch (VIEW_UP_DEG up, VIEW_DOWN_DEG down) enters the use sphere within REACH,
  and the segment from the eye to that entry meets no face of the level (walker or bullet set: the
  take's ray filter 24h/2 is the level's collision).

Why not the battery search spawners (Artifact Hunt took them on the ported maps in artefact-hunt-maps@1
and @2, revision 72; the owner, 2026-11-23: "not where batteries are"): see make.py's docstring and
`battery_report`.
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'artefact-hunt'))
import floors  # noqa: E402

REACH = 2.0                         # artefact_hunt_rule::REACH, the take's reach from the eye, m
EYE_STANDING = (1.40, 1.52)         # mapdata stands.rs: the head matrix over the feet, m
EYE_CROUCHED = (0.97, 1.25)
CROUCHED_ROOM = 1.1                 # the crouched capsule (gameplay/players/default.player)
VIEW_UP_DEG, VIEW_DOWN_DEG = 60.0, 67.48    # stands.rs: the view's pitch range
AIM_UP = 0.15                       # a second aim, over the origin, m
BALL_M = 0.13                       # the artefact's ball's middle over its origin (0.46c2's shape)
EMBED_M = 0.10                      # no face nearer the ball's middle than this, m
LIE_DROP = 0.5                      # a surface at most this far under the origin, m
STAND_M = 2.3                       # floors looked at for a stand, plan distance, m
PLAY_M = 40.0                       # at most this far (plan) from a Free for All spawn point, m
DAMAGE_ZONE = 1                     # mapdata ZoneKind::Damage
KILLING_HIT = 0.5                   # a damage zone's max_hit at or over this kills quickly


def shape_distance(shape, point):
    """crates/mapdata `Shape::distance`: 0 inside."""
    kind, centre, rows, half = shape
    d = [point[i] - centre[i] for i in range(3)]
    if kind == 0:
        return max(math.sqrt(sum(v * v for v in d)) - half[0], 0.0)
    local = [sum(rows[k][i] * d[i] for i in range(3)) for k in range(3)]
    if kind == 1:
        return math.sqrt(sum(max(abs(local[k]) - half[k], 0.0) ** 2 for k in range(3)))
    radial = max(math.hypot(local[0], local[2]) - half[0], 0.0)
    vertical = max(abs(local[1]) - half[1], 0.0)
    return math.hypot(radial, vertical)


def segment_hits(world, a, b):
    """Whether the segment a-b meets a face of the world (Moller-Trumbore, both sides)."""
    x0, x1 = min(a[0], b[0]), max(a[0], b[0])
    z0, z1 = min(a[2], b[2]), max(a[2], b[2])
    y0, y1 = min(a[1], b[1]), max(a[1], b[1])
    d = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
    seen = set()
    for i in range(int(x0 // floors.CELL), int(x1 // floors.CELL) + 1):
        for j in range(int(z0 // floors.CELL), int(z1 // floors.CELL) + 1):
            for index in world.cells.get((i, j), ()):
                if index in seen:
                    continue
                seen.add(index)
                p, q, r, _, _, ty0, ty1 = world.triangles[index]
                if ty1 < y0 or ty0 > y1:
                    continue
                e1 = (q[0] - p[0], q[1] - p[1], q[2] - p[2])
                e2 = (r[0] - p[0], r[1] - p[1], r[2] - p[2])
                h = (d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0])
                det = e1[0] * h[0] + e1[1] * h[1] + e1[2] * h[2]
                if abs(det) < 1e-12:
                    continue
                f = 1.0 / det
                s = (a[0] - p[0], a[1] - p[1], a[2] - p[2])
                u = f * (s[0] * h[0] + s[1] * h[1] + s[2] * h[2])
                if u < 0.0 or u > 1.0:
                    continue
                qv = (s[1] * e1[2] - s[2] * e1[1], s[2] * e1[0] - s[0] * e1[2], s[0] * e1[1] - s[1] * e1[0])
                v = f * (d[0] * qv[0] + d[1] * qv[1] + d[2] * qv[2])
                if v < 0.0 or u + v > 1.0:
                    continue
                t = f * (e2[0] * qv[0] + e2[1] * qv[1] + e2[2] * qv[2])
                if 0.0 <= t <= 1.0:
                    return True
    return False


def nearest_face(world, point, reach):
    """The distance from `point` to the nearest face of the world, up to `reach`."""
    best = reach
    x, y, z = point
    seen = set()
    for i in range(int((x - reach) // floors.CELL), int((x + reach) // floors.CELL) + 1):
        for j in range(int((z - reach) // floors.CELL), int((z + reach) // floors.CELL) + 1):
            for index in world.cells.get((i, j), ()):
                if index in seen:
                    continue
                seen.add(index)
                a, b, c, _, _, y0, y1 = world.triangles[index]
                if y1 < y - best or y0 > y + best:
                    continue
                best = min(best, floors.point_triangle(point, a, b, c))
    return best


def entry(eye, aim, centre, radius):
    """Where a ray from `eye` towards `aim` enters the sphere: (distance along it, point), or None."""
    d = [aim[i] - eye[i] for i in range(3)]
    length = math.sqrt(sum(v * v for v in d))
    if length < 1e-6:
        return 0.0, eye
    d = [v / length for v in d]
    o = [eye[i] - centre[i] for i in range(3)]
    b = sum(o[i] * d[i] for i in range(3))
    c = sum(v * v for v in o) - radius * radius
    if c <= 0:
        return 0.0, eye
    disc = b * b - c
    if disc < 0:
        return None
    t = -b - math.sqrt(disc)
    if t < 0:
        return None
    return t, tuple(eye[i] + t * d[i] for i in range(3))


def view_takes(world, eye, centre, radius):
    """Some aim of the view from `eye` takes the artefact (within the pitch, the reach, a clear line)."""
    for aim in (centre, (centre[0], centre[1] + AIM_UP, centre[2])):
        dy = aim[1] - eye[1]
        plan = math.hypot(aim[0] - eye[0], aim[2] - eye[2])
        pitch = math.degrees(math.atan2(dy, plan))
        if pitch > VIEW_UP_DEG or pitch < -VIEW_DOWN_DEG:
            continue
        hit = entry(eye, aim, centre, radius)
        if hit is None or hit[0] > REACH:
            continue
        if not segment_hits(world, eye, hit[1]):
            return True
    return False


def stand_of(world, point, radius):
    """A floor near `point` a body takes the artefact from: (feet, pose), or None. Nearest first."""
    rings = [0.45 + 0.15 * n for n in range(int((STAND_M - 0.45) / 0.15) + 1)]
    for ring in rings:
        for n in range(16):
            angle = n * math.pi / 8
            x, z = point[0] + ring * math.cos(angle), point[2] + ring * math.sin(angle)
            faces = world.column(x, z)
            for h, ground, walker in faces:
                if not (ground and walker) or not point[1] - 2.6 <= h <= point[1] + 0.6:
                    continue
                for pose, room, eyes in (('standing', floors.HEIGHT, EYE_STANDING),
                                         ('crouched', CROUCHED_ROOM, EYE_CROUCHED)):
                    if any(w and h + 0.3 < other < h + room for other, _, w in faces):
                        continue
                    if world.nearest(x, z, h + floors.STEP, h + room - 0.1, floors.RADIUS + 0.01) <= floors.RADIUS:
                        continue
                    if all(view_takes(world, (x, h + eye, z), point, radius) for eye in eyes):
                        return (x, h, z), pose
    return None


class Map:
    """A map's floors and Free for All's points, for the proof of its places."""

    def __init__(self, mapdata, places):
        self.data = mapdata
        self.spawns = [s[0] for s in mapdata['spawns'] if s[2] == 2]
        self.world = floors.World(mapdata, list(places) + self.spawns)

    def refusal(self, point, radius):
        """Why the artefact cannot be taken at `point`, or None (and the stand it is taken from)."""
        x, y, z = point
        if not self.spawns or min(math.hypot(x - s[0], z - s[2]) for s in self.spawns) > PLAY_M:
            return f'OFF THE MAP: more than {PLAY_M:.0f} m from every Free for All spawn point', None
        for kind, name, damage, shapes in self.data['zones']:
            if (kind == DAMAGE_ZONE and damage and damage[0] >= KILLING_HIT
                    and any(shape_distance(s, point) <= 0 for s in shapes)):
                return f'IN A KILLING ZONE: inside {name} (a hit of {damage[0]:.1f})', None
        at = self.world.stand(point, lying=True)
        if at['below'] is None and at['above'] is None:
            return 'OFF THE MAP: nothing in its column', None
        if at['below'] is None or (at['drop'] > LIE_DROP and at['above'] is not None and at['rise'] < min(at['drop'], 1.0)):
            return f"UNDER THE FLOOR: a surface is {at['rise']:.2f} m over it", None
        if at['drop'] > LIE_DROP:
            return f"IN THE AIR: the surface is {at['drop']:.2f} m under it", None
        ball = (x, y + BALL_M, z)
        near = nearest_face(self.world, ball, EMBED_M)
        if near < EMBED_M:
            return f'EMBEDDED: a face {near:.2f} m from its ball', None
        stand = stand_of(self.world, point, radius)
        if stand is None:
            return (f'OUT OF REACH: no floor within {STAND_M} m where a body stands free and its eye takes it '
                    f'(view ray into the {radius:.2f} m sphere within {REACH} m, the line clear, at both eye heights)'), None
        return None, stand

    def nearest_spawn(self, point):
        return min((math.dist(point, s) for s in self.spawns), default=math.inf)
