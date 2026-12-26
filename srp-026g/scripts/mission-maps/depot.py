"""What a mission's Rudnya adds to the depot: the wall and the door of the courier's room, seats by the camp's fire,
the table of the hall and the lanterns (those outside the depot with them).

The courier's room lies over the depot's north end and is open on two sides. The wall stands under the concrete beam
that crosses it and shuts both. The depot stands askew in the world, so the wall's places are in the depot's own axes.
"""
import math
from typing import NamedTuple

# A solid part of a model and its group and mask: what stops bullets and looks, and what stops bodies.
SOLID = {'collision': (8, 16), 'walker_collision': (2, 4)}

# The depot's axes: across it, up, and along it to the north, from the middle of its upper building.
ORIGIN = (-45.895, 22.325, -88.109)
ASKEW = 0.54  # radians, from the world's x towards its z
UPPER_FLOOR = 2.67

DOOR = 'props/courier_door/'  # pack courier-door
SHEET, STRIP = 'props/cover/plywood_01', 'props/cover/plywood_04'
WALL = 9.45  # the beam's middle, along the depot
SHEET_HIGH = 1.29  # a sheet has 2 m; so high its notched top ends in the beam, 2.49 m over the floor
# The sheet's model, in its own metres: its two side edges, and the width of the corner broken off at the bottom of the
# first edge. Whatever stands there must hide that corner, or one looks through the wall.
SHEET_EDGES, SHEET_CORNER = (-0.503, 0.498), 0.124
DOOR_HIGH = 1.05  # the frame ends at the beam, and the leaf grows with it
SILL = 0.042 * DOOR_HIGH
LEAF_HALF_WIDE, LEAF_HALF_THICK = 0.55, 0.036  # the leaf's model, whose middle is its origin
# From the frame's middle to the pivot: half a thickness in from the shut leaf's edge, so that the leaf turns past the
# jamb and not through it.
PIVOT_IN = LEAF_HALF_WIDE - LEAF_HALF_THICK
# From the pivot to the origin of the leaf's model: half the width of the door's row in the mission's points, where the
# game draws it from. The row is as wide as the church's, so that one motion of a man reaches the handle of each leaf
# (../door-handle/handle.py).
LEAF_ARM = 1.067 / 2
# By which the leaf stands back along its model's own z (../courier-door), so that shut it fills the frame's middle.
LEAF_SET_BACK = LEAF_ARM - PIVOT_IN
LEAF_POSES = 5  # mission_rule's Door::POSES: from shut to open in even turns
ACROSS = -math.pi / 2  # a door's width is along its own z
FRAME_ACROSS = -4.27  # the middle of the doorway, across the depot
AJAR = 0.12  # radians that the open leaf lacks to a right angle with the wall
SOUTH_STRIP = (-9.06, -6.08)  # what comes from the south stairs, between the outer wall and the pillar

STEEL_BOX = 'props/box/steel_box'
LANTERN = 'props/light/stand_group_batlamp'  # the frame's model; the lit glass is one of its own
# The glass of a lantern that is switched off (pack mission-lantern): the lit glass's model without its glow.
UNLIT_GLASS = 'props/light/srp_stand_group_batlamp_glass_dark'


def in_the_world(across, up, along):
    c, s = math.cos(ASKEW), math.sin(ASKEW)
    x, y, z = ORIGIN
    return x + across * c - along * s, y + up, z + across * s + along * c


# The table where the squad is given its night vision: in the north end of the hall, its long side across the
# doorway, which looks towards the church. A wooden one, 1.34 by 0.53 m and 0.79 m high.
TABLE = 'props/furniture/table_wood'
TABLE_AT = (-48.78, 22.34, -72.99)
TABLE_TOP = 0.79

def table():
    return Piece(TABLE, TABLE_AT, ASKEW)


# The bag on the table from which the squad is given its night vision (pack mission-goggles), its front the way the man
# who gives them faces. It is only seen: what stops a body or a bullet there is the table.
def bag():
    return Piece('props/mission/goggles_bag', (-49.21, TABLE_AT[1] + TABLE_TOP, -73.12), -math.radians(210))


def on_table(along, across, up=0.0):
    """A place on the table's top: `along` metres from its middle towards its east end, `across` towards the doorway."""
    c, s = math.cos(ASKEW), math.sin(ASKEW)
    x, y, z = TABLE_AT
    return x + along * c - across * s, y + TABLE_TOP + up, z + along * s + across * c


# Where a lantern stands, by its name in the project.
LANTERNS = {
    'lantern_hall': (-38.15, 23.28, -95.5),  # on the hall's workbench, at the end away from the case
    'lantern_courier': in_the_world(-7.3, UPPER_FLOOR, WALL + 1.3),  # behind the wall, clear of the way in
    'lantern_gate': (-23.2, 22.54, -76.4),  # on the ground by the broken fence, beside the way into the yard
    # on the box by the wreck where the squad meets its guide (outside.wreck_box)
    'lantern_car': (57.0, 19.098, 18.8),
    # by the middle of the table's near edge, off the line between the cameras of the scene at it and the case
    'lantern_table': tuple(round(at, 3) for at in on_table(0.04, -0.115, up=-0.003)),
}


def rotation(x, y, z):
    """The engine's rotation of an object's three angles (`math::create_rotation`): Rx · Ry · Rz for row vectors."""
    (sx, cx), (sy, cy), (sz, cz) = ((math.sin(a), math.cos(a)) for a in (x, y, z))
    return [[cy * cz, -cy * sz, sy],
            [sz * cx + sy * cz * sx, cz * cx - sy * sz * sx, -cy * sx],
            [sz * sx - sy * cz * cx, sy * sz * cx + cz * sx, cx * cy]]


def after(first, then):
    """One rotation and then another, for row vectors."""
    return [[sum(row[k] * then[k][column] for k in range(3)) for column in range(3)] for row in first]


def angles(turn, tilt):
    """An object's three angles for a `turn` about the upright and then a `tilt` about the world's x and then its z."""
    if not any(tilt):
        return 0.0, turn, 0.0
    m = after(after(rotation(0, turn, 0), rotation(tilt[0], 0, 0)), rotation(0, 0, tilt[1]))
    return math.atan2(-m[1][2], m[2][2]), math.asin(m[0][2]), math.atan2(-m[0][1], m[0][0])


class Piece(NamedTuple):
    model: str
    position: tuple
    turn: float  # radians, from the world's x towards its z
    scale: tuple = (1.0, 1.0, 1.0)
    # Degrees about the world's x and then z, so that the foot lies on ground that is not level.
    tilt: tuple = (0, 0)

    def _placed(self):
        turned = angles(self.turn, [math.radians(a) for a in self.tilt])
        return {'position': [round(p, 3) for p in self.position], 'rotation': [round(a, 4) for a in turned],
                'scale': list(self.scale)}

    def seen(self):
        return dict(self._placed(), lib_name=self.model, visual_name=self.model)

    def solid(self):
        # The engine makes a scaled shape by its name, which has the scale to two digits.
        scaled = ''.join(f'[{s:.2f}]' for s in self.scale)
        name = f'#{scaled}' if self.scale != (1.0, 1.0, 1.0) else ''
        return [dict(self._placed(), lib_name=f'resources/models/{self.model}.model/{part}{name}', cgroup=group, cmask=mask)
                for part, (group, mask) in SOLID.items()]


class Leaf(NamedTuple):
    """A door's leaf, which turns about its pivot: its turn shut and open, as a Piece's. The map has it solid once in
    each pose, each marked as a door's (`srp_door`): the game lets one of them answer and draws the leaf itself, and the
    server's map data leaves them all out, for the server knows its doors by their rows."""
    model: str
    pivot: tuple
    shut: float
    open: float
    scale: tuple
    arm: float  # from the pivot to the origin of the leaf's model, which lies along its own z

    def pose(self, number):
        turn = self.shut + (self.open - self.shut) * number / (LEAF_POSES - 1)
        x, y, z = self.pivot
        middle = x - self.arm * math.sin(turn), y, z + self.arm * math.cos(turn)
        return Piece(self.model, middle, turn, self.scale)

    def solid(self):
        return [dict(part, srp_door=True) for number in range(LEAF_POSES) for part in self.pose(number).solid()]


def courier_leaf():
    """The leaf of the courier's room: hinged on the side of the pillar, shut in its frame, open into the room."""
    pivot = in_the_world(FRAME_ACROSS - PIVOT_IN, UPPER_FLOOR + SILL, WALL)
    return Leaf(DOOR + 'leaf', pivot, ASKEW + ACROSS, ASKEW - AJAR, (1.0, DOOR_HIGH, 1.0), LEAF_ARM)


def wall():
    """The wall of the courier's room and its doorway.

    By the pillar the rubble is too high for a leaf to swing over it, and by the outer wall a bracket of the beam comes
    down. So the door stands between the two, with a cut sheet on the pillar's side and a strip on the other."""
    def piece(model, across, along, turn=0.0, up=0.0, scale=(1.0, 1.0, 1.0)):
        return Piece(model, in_the_world(across, UPPER_FLOOR + up, along), ASKEW + turn, scale)

    def sheet(left, wide, along=WALL, turn=0.0):
        """A sheet from `left` across the depot, `wide` times its model's width; turned round, it changes its edges."""
        edge = SHEET_EDGES[0] if not turn else -SHEET_EDGES[1]
        return piece(SHEET, left - edge * wide, along, turn, scale=(wide, SHEET_HIGH, 1.0))

    # Three sheets, each hiding the broken corner of the next; the first one's goes into the outer wall.
    first, last = SOUTH_STRIP
    left, right, wide = first - 0.15, last + 0.04, 1.17
    step = (right - left - wide * (SHEET_EDGES[1] - SHEET_EDGES[0])) / 2
    sheets = [sheet(left + step * k, wide, WALL + lap) for k, lap in enumerate((0.0, 0.03, 0.0))]
    return [
        piece(DOOR + 'frame', FRAME_ACROSS, WALL, ACROSS, scale=(1.0, DOOR_HIGH, 1.0)),
        sheet(-5.69, 0.86, turn=math.pi),  # its broken corner inside the frame's jamb
        piece(STRIP, -3.465, WALL, scale=(1.0, SHEET_HIGH, 1.0)),
        *sheets,
    ]


def seats():
    """Steel boxes, 0.39 m high, in the yard by the fire: two in a row west of it, for two men, and one on the mound
    south-east of it. The ground there is not level, and each leans with it."""
    return [Piece(STEEL_BOX, (-28.6, 22.403, -87.42), math.pi / 2 + 0.06, tilt=(-3, -2)),
            Piece(STEEL_BOX, (-28.64, 22.42, -88.4), math.pi / 2 - 0.09, tilt=(-2, 0)),
            Piece(STEEL_BOX, (-24.5, 22.95, -89.5), math.pi / 4, tilt=(0, -1))]


class Lantern(NamedTuple):
    """A lit kerosene lantern of the game, whole: its frame and glass, their solid parts, its flame, its row in the
    table of what a bullet breaks (docs/notes/breakable_lamps.md), and the unlit glass that is drawn in the lit one's
    place while a mission has it switched off."""
    seen: list
    solid: list
    flame: dict
    row: dict
    unlit: dict


def lantern(source, name, place):
    """The lantern of `source`, a project that has one, at `place`. The row's `visuals` are the caller's to fill."""
    seen = [v for v in source['render_visuals'] if v['lib_name'].startswith(LANTERN)]
    solid = [c for c in source['collision_objects'] if f'/{LANTERN}' in c['lib_name']]
    flames = [o for o in source['client_objects'] if o['lib_name'] == 'fx/lights/oil_lamp']
    table = source['srp_lamps']
    rows = [r for r in table['lamps'].values() if 'particles' in r]
    if [len(found) for found in (seen, solid, flames, rows)] != [2, 2, 1, 1]:
        raise ValueError('the source has not exactly one lantern')
    moved = [to - at for to, at in zip(place, seen[0]['position'])]

    def there(entry):
        return dict(entry, position=[p + m for p, m in zip(entry['position'], moved)])

    flame = there(flames[0]) | {'name': 'oil_lamp', 'full_name': f'srp/mission/{name}/oil_lamp'}
    row = {key: value + moved['xyz'.index(key[-1])] for key, value in rows[0].items() if key[-2:] in ('_x', '_y', '_z')}
    row |= {'break_material': table['break_material'], 'effect_material': table['effect_material'], 'leftover': 'glass',
            'lights': {}, 'particles': {'particle0': dict(zip('xyz', flame['position']), name=flame['full_name'])}}
    glass = there(one_glass(seen))
    unlit = glass | {'lib_name': UNLIT_GLASS, 'visual_name': UNLIT_GLASS}
    return Lantern([there(v) for v in seen], [there(c) for c in solid], flame, row, unlit)


def one_glass(seen):
    """Of a lantern's two visuals the lit glass."""
    glass, = [v for v in seen if v['lib_name'] != LANTERN]
    return glass
