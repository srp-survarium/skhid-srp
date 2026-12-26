"""What a mission's Rudnya adds outside the depot: the box of the lantern at the wreck by the players' start, and the
middle camp where the road passes between the houses, round its one fire.

Turns are radians from the world's x towards its z, as a depot.Piece takes them. Heights are the ground's at each
place, or the height of what a thing stands on.
"""
import math

from depot import STEEL_BOX, Piece

# The sitting skeleton in the wreck by the players' start: it is in every picture of the meeting there, so a mission's
# map has the wreck without it.
SKELETON = 'character/human/static/remains/skeleton_sitting2'
SKELETON_AT = (54.96, 19.3, 16.32)

# The knee-high box beside the wreck on which the lantern of the meeting stands.
WRECK_BOX = (56.6, 18.75, 18.3)
WRECK_BOX_TOP = 0.39  # the steel box's height

BARREL = 'props/barrel/barrel_metal02'  # 0.9 m high, the fire in its mouth
CRATE = 'props/box/low_cover_rect'  # several crates as one piece; its tallest is 0.66 m high
BLOCK = 'props/cover/cover_concrete_block_03'
LOG = 'props/cover/log_01'
CART = 'props/machines/loading_cart'  # 0.94 by 2.5 m and 1.75 m high, its long side along its own z
# The top of the barrel's mouth, where the fire and its light are.
FIRE = (32.0, 21.6, -69.0)
# The top of the crate under the note and of the one under the radio is on the middle of each one's tallest part, which
# is this far from the model's origin, along x and z.
CRATE_TOP = (-0.2, -0.22)


def on_crate(x, ground, z, east=0.0):
    """A crate under a thing at x, z: the middle of its tallest part is `east` metres of there."""
    return Piece(CRATE, (x - CRATE_TOP[0] + east, ground, z - CRATE_TOP[1]), 0.0)


def wreck_box():
    return Piece(STEEL_BOX, WRECK_BOX, 0.0)


def middle_camp():
    """The barrel with the fire, the log by the radio man, the block the guard watches from behind, a crate under the
    bandits' note and one under their radio, and a cart that half hides the radio."""
    return [
        Piece(BARREL, (32.0, 20.74, -69.0), 0.0),
        Piece(LOG, (34.0, 20.93, -73.0), 0.0),
        Piece(BLOCK, (34.6, 20.93, -62.45), math.pi),
        on_crate(26.4, 20.93, -71.1),
        # The radio stands towards the crate's east end, which leaves the man who calls room west of it.
        on_crate(35.8, 20.83, -72.2, east=0.15),
        Piece(CART, (36.5, 20.79, -70.5), math.pi / 2),
    ]
