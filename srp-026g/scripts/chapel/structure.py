"""Shared dimensions and materials in the lobby camera frame, in metres."""

from math import cos, sin

OAK = 'tiled/wood/wood_cut_01'
BOARDS = 'tiled/wood/wood_planks_02'
STONE = 'level/chapel/stone'
SOIL = 'tiled/trash/trash_dirt_moss'
LEAD = 'tiled/wood/wood_burned'
GLASS = {
    'level/chapel/' + name: color
    for name, color in [
        ('cobalt', (0.04, 0.13, 0.80)),
        ('amber', (1.0, 0.52, 0.064)),
        ('ruby', (0.89, 0.04, 0.084)),
        ('opal', (0.8, 0.83, 1.0)),
        ('jade', (0.04, 0.65, 0.48)),
        ('violet', (0.4, 0.11, 0.68)),
    ]
}

GLASS.update({name + '_dim': tuple(0.30 * c for c in tint) for name, tint in GLASS.items()})

# The side facing the barricade receives less daylight. Use a smaller
# range of brightness across the individual cuts in the old glass.
WEST_GLASS = {
    'level/chapel/' + name: tint
    for name, tint in [
        ('indigo', (0.055, 0.112, 0.47)),
        ('smoke', (0.185, 0.289, 0.51)),
        ('garnet', (0.57, 0.033, 0.043)),
        ('ochre', (0.78, 0.33, 0.059)),
        ('honey', (0.93, 0.73, 0.432)),
    ]
}
WEST_GLASS.update({name + '_dim': tuple(0.51 * c for c in tint) for name, tint in WEST_GLASS.items()})

# The starting eye is 1.96 m behind the origin. Look down the nave slightly
# across its axis so that a standing player doesn't hide the rose window.
YAW = 0.277
END = 12.9
WALL = 3.7
EAVE = 3.85
PEAK = 6.35


def blade_uv(center, side, v):
    # The fern borders the right and bottom of the tree atlas.
    # Leave a gutter so bilinear filtering cannot fetch the next branch.
    return max(0.902, min(0.998, center + 0.05 * side)), min(0.998, v)


def at(u, y, d):
    return u * cos(YAW) + d * sin(YAW), y, d * cos(YAW) - u * sin(YAW) - 1.96


def timber(model, rng, a, b, w, h=None, wood=OAK):
    model.beam(wood, at(*a), at(*b), w, h, offset=(rng.random(), rng.randrange(5) * 0.123))
