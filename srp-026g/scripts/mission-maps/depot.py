"""What a mission's Rudnya adds to the depot: the wall and the door of the courier's room, seats by the camp's fire
and the lanterns (those outside the depot with them).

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
GROUND_FLOOR = 0.0  # depot ground floor (y = 22.325 m, ceiling 24.69 m)

DOOR = 'props/courier_door/'  # pack courier-door
SHEET, STRIP = 'props/cover/plywood_01', 'props/cover/plywood_04'
WALL = 11.0  # front partition wall along the depot (1.5 m foyer clear of concrete stairs at along = 9.8)
DIVIDER_ACROSS = -6.20  # north-south divider splitting dog room (west) and courier room (east)
WALL_BACK = 15.9  # concrete back wall of the north ground-floor bay is at along = 15.81 m
SHEET_HIGH = 1.22  # a sheet has 2 m; reaches the 2.36 m ceiling slab cleanly
# The sheet's model, in its own metres: its two side edges, and the width of the corner broken off at the bottom of
# first edge. Whatever stands there must hide that corner, or one looks through the wall.
SHEET_EDGES, SHEET_CORNER = (-0.503, 0.498), 0.124
DOOR_HIGH = 1.00  # 2.20 m tall, fits under the 2.36 m ground-floor ceiling slab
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
DOG_ACROSS = -7.25  # middle of the west dog-room doorway
FRAME_ACROSS = -5.15  # middle of the east courier-room doorway
AJAR = 0.12  # radians that the open leaf lacks to a right angle with the wall
ROOM_SPAN = (-9.20, -3.50)  # west outer wall to east pillar on the ground floor

STEEL_BOX = 'props/box/steel_box'
LANTERN = 'props/light/stand_group_batlamp'  # the frame's model; the lit glass is one of its own
# The glass of a lantern that is switched off (pack mission-lantern): the lit glass's model without its glow.
UNLIT_GLASS = 'props/light/srp_stand_group_batlamp_glass_dark'
ELECTRIC_INTACT = 'props/light/green_lamp_with_wire'
ELECTRIC_BROKEN = 'props/light/green_lamp_with_wire_not_lamp'
WALL_SCONCE_BODY = 'props/light/plafon_lamp'
WALL_SCONCE_GLASS = 'props/light/plafon_lamp_on'
WALL_SCONCE_BROKEN = 'props/light/srp_plafon_lamp_broken'
ELECTRIC_COLOR = (0.973, 0.765, 0.522)
# Offset from green_lamp_with_wire wire anchor (ceiling/lintel) down to bulb centre (mesh spans y=-0.640..+0.010).
PENDANT_BULB_DROP = 0.56
# Offset from plafon_lamp flange (vertical wall) out along wall normal to glass globe centre (y=-0.502..-0.160).
SCONCE_BULB_OUT = 0.38

# Four mounted electric depot lamps wired to camp_switch (Item 5).
# Each is (mount_pos, kind, wall_rotation_rad_or_None, bulb_pos, range_m):
# - 'pendant': green_lamp_with_wire anchored flush into raycasted concrete ceiling/lintel.
# - 'sconce': plafon_lamp + plafon_lamp_on bolted horizontally flush onto vertical exterior wall.
ELECTRIC_LAMPS = {
    'hall_bay_lamp': ((-36.710, 27.672, -94.670), 'pendant', None, (-36.710, 27.112, -94.670), 10.0),
    'north_mouth_lamp': ((-49.856, 26.500, -71.767), 'pendant', None, (-49.856, 25.940, -71.767), 10.0),
    'switch_bay_lamp': ((-31.149, 27.672, -97.341), 'pendant', None, (-31.149, 27.112, -97.341), 10.0),
    'yard_lorry_lamp': ((-39.226, 26.200, -80.608), 'sconce', (ASKEW, 0.0, -math.pi / 2), (-38.900, 26.200, -80.413), 12.0),
}


def in_the_world(across, up, along):
    c, s = math.cos(ASKEW), math.sin(ASKEW)
    x, y, z = ORIGIN
    return x + across * c - along * s, y + up, z + across * s + along * c


# Where a lantern stands, by its name in the project.
LANTERNS = {
    'lantern_hall': (-38.15, 23.28, -95.5),  # on the hall's workbench, at the end away from the case
    'lantern_courier': in_the_world(-4.2, GROUND_FLOOR, 12.1),  # inside the ground-floor east courier room
    'lantern_gate': (-23.2, 22.54, -76.4),  # on the ground by the broken fence, beside the way into the yard
    # on the box by the wreck where the squad meets its guide (outside.wreck_box)
    'lantern_car': (57.0, 19.098, 18.8),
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
    """The leaf of the ground-floor east courier room: shut in its frame, open into the room."""
    pivot = in_the_world(FRAME_ACROSS - PIVOT_IN, GROUND_FLOOR + SILL, WALL)
    return Leaf(DOOR + 'leaf', pivot, ASKEW + ACROSS, ASKEW - AJAR, (1.0, DOOR_HIGH, 1.0), LEAF_ARM)


def dog_leaf():
    """The leaf of the ground-floor west blind-dog room: shut in its frame, open into the room."""
    pivot = in_the_world(DOG_ACROSS - PIVOT_IN, GROUND_FLOOR + SILL, WALL)
    return Leaf(DOOR + 'leaf', pivot, ASKEW + ACROSS, ASKEW - AJAR, (1.0, DOOR_HIGH, 1.0), LEAF_ARM)


def wall():
    """Side-by-side ground-floor north-bay partition with the west dog door and east courier door, plus N-S divider."""
    def piece(model, across, along, turn=0.0, up=0.0, scale=(1.0, 1.0, 1.0)):
        return Piece(model, in_the_world(across, GROUND_FLOOR + up, along), ASKEW + turn, scale)

    def sheet(left, wide, along=WALL, turn=0.0):
        """A sheet from `left` across the depot, `wide` times its model's width; turned round, it changes its edges."""
        edge = SHEET_EDGES[0] if not turn else -SHEET_EDGES[1]
        return piece(SHEET, left - edge * wide, along, turn, scale=(wide, SHEET_HIGH, 1.0))

    # Front E-W wall sheets overlap both door jambs cleanly (no gaps, broken corners hidden inside jambs/walls).
    front_sheets = [
        sheet(-9.40, 1.54, turn=0.0),      # broken corner buried in west outer wall (<= -9.20); intact edge inside dog jamb
        sheet(-6.71, 0.97, turn=0.0),      # broken corner inside dog frame (-6.71..-6.59 <= -6.58); right edge inside courier frame
        sheet(-4.54, 1.25, turn=math.pi),  # broken corner buried in east pillar (>= -3.50); intact left edge inside courier frame
    ]
    # N-S divider along `across = DIVIDER_ACROSS` from `WALL` (11.0) into the concrete back wall (15.81 m).
    divider = [
        piece(SHEET, DIVIDER_ACROSS, 11.65, -math.pi / 2, scale=(1.35, SHEET_HIGH, 1.0)),
        piece(SHEET, DIVIDER_ACROSS + 0.03, 12.75, -math.pi / 2, scale=(1.35, SHEET_HIGH, 1.0)),
        piece(SHEET, DIVIDER_ACROSS, 13.85, -math.pi / 2, scale=(1.35, SHEET_HIGH, 1.0)),
        piece(SHEET, DIVIDER_ACROSS + 0.03, 14.95, -math.pi / 2, scale=(1.35, SHEET_HIGH, 1.0)),
        piece(SHEET, DIVIDER_ACROSS, 15.40, -math.pi / 2, scale=(1.35, SHEET_HIGH, 1.0)),
    ]
    return [
        piece(DOOR + 'frame', FRAME_ACROSS, WALL, ACROSS, scale=(1.0, DOOR_HIGH, 1.0)),
        piece(DOOR + 'frame', DOG_ACROSS, WALL, ACROSS, scale=(1.0, DOOR_HIGH, 1.0)),
        *front_sheets,
        *divider,
    ]


class ElectricLamp(NamedTuple):
    """A mounted depot electric lamp (fixture + intact bulb/glass + broken twin + unlit switched-off visual + light)."""
    seen: list
    intact_count: int
    light: dict
    row: dict
    unlit: dict


def _seen_rotated(model, position, rot):
    return {
        'position': [round(p, 3) for p in position],
        'rotation': [round(a, 4) for a in rot],
        'scale': [1.0, 1.0, 1.0],
        'lib_name': model,
        'visual_name': model,
    }


def electric_lamp(source, name, spec):
    """Builds a ceiling pendant (`green_lamp_with_wire`) or wall sconce (`plafon_lamp` + `plafon_lamp_on`)
    from CHEMICAL_PLANT's light template, with its hitbox and light centred on the glowing bulb."""
    mount, kind, rot, bulb, reach_m = spec
    if kind == 'pendant':
        seen = [Piece(ELECTRIC_INTACT, mount, 0.0).seen(), Piece(ELECTRIC_BROKEN, mount, 0.0).seen()]
        intact_count = 1
        unlit = Piece(ELECTRIC_BROKEN, mount, 0.0).seen()
    elif kind == 'sconce':
        seen = [
            _seen_rotated(WALL_SCONCE_BODY, mount, rot),
            _seen_rotated(WALL_SCONCE_GLASS, mount, rot),
            _seen_rotated(WALL_SCONCE_BROKEN, mount, rot),
        ]
        intact_count = 2
        unlit = _seen_rotated(WALL_SCONCE_BODY, mount, rot)
    else:
        raise ValueError(f'unknown depot lamp kind: {kind}')
    template = next(o for o in source['client_objects'] if o.get('game_object_type') == 'light')
    full_name = f'srp/mission/{name}/light0'
    bx, by, bz = bulb
    light = dict(template, full_name=full_name, name=name, position=list(bulb),
                 color=list(ELECTRIC_COLOR), intensity=1.5, range=float(reach_m),
                 is_cast_shadow=0, light_type=0)
    row = {
        'min_x': bx - 0.30, 'max_x': bx + 0.30,
        'min_y': by - 0.25, 'max_y': by + 0.25,
        'min_z': bz - 0.30, 'max_z': bz + 0.30,
        'glass_from_x': bx, 'glass_from_y': by - 0.14, 'glass_from_z': bz,
        'glass_to_x': bx, 'glass_to_y': by + 0.14, 'glass_to_z': bz,
        'break_material': source['srp_lamps']['break_material'],
        'effect_material': source['srp_lamps']['effect_material'],
        'leftover': 'glass',
        'lights': {'light0': {'name': full_name, 'x': bx, 'y': by, 'z': bz}},
    }
    return ElectricLamp(seen, intact_count, light, row, unlit)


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
