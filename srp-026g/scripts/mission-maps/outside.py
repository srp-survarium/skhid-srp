"""What a mission's Rudnya adds outside the depot: the box of the lantern at the wreck by the players' start, and the
middle camp where the road passes between the houses, round its one fire, and the stack of crates on the west bank.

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
# Beside the guide of the meeting, off the ways that the players walk to their places.
WRECK_BOX = (57.0, 18.708, 18.8)
WRECK_BOX_TOP = 0.39  # the steel box's height

BARREL = 'props/barrel/barrel_metal02'  # 0.9 m high, the fire in its mouth
CRATE = 'props/box/low_cover_rect'  # several crates as one piece; its tallest is 0.66 m high
BLOCK = 'props/cover/cover_concrete_block_03'
LOG = 'props/cover/log_01'
CART = 'props/machines/loading_cart'  # 0.94 by 2.5 m and 1.75 m high, its long side along its own z
# A long flat wooden ammunition crate. Its box of collision is turned within the model, and the game scales such a box
# along its own axes, so it is scaled alike on every axis.
AMMO_CRATE = 'props/box/military_woodbox'  # 1.23 by 0.54 m and 0.27 m high, its long side along its own x
AMMO_CRATE_SCALE = 1.11
AMMO_CRATE_HIGH = 0.27 * AMMO_CRATE_SCALE
# Three of them on one another on the west bank, under the camp's sight: the top is what a thing is put down on, 1.37 by
# 0.6 m, its long side along x, and the foot is sunk into the slope.
BANK_STACK = (-36.3, -41.59)
BANK_STACK_TOP = 16.27
BANK_STACK_CRATES = 3
# Hearth light position: +0.16 m above the barrel rim (20.74 + 0.896 = 21.636 m), matching camp_fire above bonefire_01 logs.
FIRE = (32.0, 21.8, -69.0)
# The top of the crate under the note and of the one under the radio is on the middle of each one's tallest part, which
# is this far from the model's origin, along x and z.
CRATE_TOP = (-0.2, -0.22)


def on_crate(x, ground, z, east=0.0):
    """A crate under a thing at x, z: the middle of its tallest part is `east` metres of there."""
    return Piece(CRATE, (x - CRATE_TOP[0] + east, ground, z - CRATE_TOP[1]), 0.0)


def wreck_box():
    return Piece(STEEL_BOX, WRECK_BOX, 0.0)


def bank_stack():
    """The crates of the west bank, the lowest first."""
    x, z = BANK_STACK
    return [Piece(AMMO_CRATE, (x, BANK_STACK_TOP - AMMO_CRATE_HIGH * from_top, z), 0.0, (AMMO_CRATE_SCALE,) * 3)
            for from_top in range(BANK_STACK_CRATES, 0, -1)]


def middle_camp():
    """The barrel with the fire, the log by the radio man, the block the guard watches from behind, a crate under the
    bandits' note and one under their radio, and a cart that half hides the radio."""
    return [
        Piece(BARREL, (32.0, 20.74, -69.0), 0.0),
        Piece(LOG, (34.0, 20.92, -72.1), 0.0),
        Piece(BLOCK, (34.2, 20.937, -62.55), math.pi, tilt=(4, 0)),
        on_crate(25.7, 20.922, -71.8),
        # The radio stands towards the crate's east end, which leaves the man who calls room west of it. A trunk of the
        # day stands north of here; the crate leans with the ground.
        on_crate(35.9, 20.821, -71.7, east=0.15)._replace(tilt=(0, 4)),
        Piece(CART, (34.1, 20.879, -70.6), math.pi / 2, tilt=(-3, 0)),
    ]
