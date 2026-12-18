"""Survey of the chamfered concrete supports in the two London parking models."""
from dataclasses import dataclass

BEARING = -.393
HALF = .343


@dataclass(frozen=True)
class Pillar:
    x: float
    z: float
    face: int       # side facing the clear aisle
    bottom: float   # sand or asphalt height at the foot
    width: float    # breadth of the mineral at the waist
    exposed: bool   # use a shallow footing directly on the asphalt


COLONIES = {
    'west': (
        Pillar(-21.762, 8.345, 2, 0.85, 0.123, False),
        Pillar(-19.078, 14.765, 0, 0.74, 0.082, False),
        Pillar(-12.97, 12.262, 2, 0.584, 0.076, True),
        Pillar(-15.653, 5.842, 0, 0.585, 0.113, True),
        Pillar(-18.659, -1.404, 1, 1.28, 0.088, False),
    ),
    'south': (
        Pillar(-12.563, -3.897, 0, 0.729, 0.095, True),
        Pillar(-15.44, -11.02, 0, 1.48, 0.06, False),
        Pillar(-9.352, -13.536, 0, 0.626, 0.082, True),
        Pillar(-3.244, -16.038, 1, 0.611, 0.088, True),
        Pillar(2.859, -18.525, 1, 1.42, 0.052, False),
        Pillar(8.968, -21.027, 1, 2.15, 0.043, False),
        Pillar(-12.357, -20.902, 1, 3.08, 0.045, False),
    ),
    'north': (
        Pillar(-3.973, 16.933, 3, 0.92, 0.075, False),
        Pillar(2.135, 14.431, 2, 1.24, 0.056, False),
        Pillar(8.171, 11.916, 3, 1.39, 0.082, False),
        Pillar(5.334, 4.745, 3, 0.581, 0.096, True),
        Pillar(11.436, 2.245, 2, 0.58, 0.115, True),
        Pillar(-10.088, 19.411, 3, 1.64, 0.088, False),
    ),
    'east': (
        Pillar(5.749, -11.403, 2, 0.578, 0.114, True),
        Pillar(8.769, -4.162, 3, 0.579, 0.074, True),
        Pillar(11.857, -13.906, 1, 0.577, 0.082, True),
        Pillar(14.884, -6.66, 0, 0.579, 0.108, True),
        Pillar(17.548, -0.253, 2, 0.8, 0.089, False),
        Pillar(14.333, 9.414, 3, 2.34, 0.051, False),
        Pillar(20.434, 6.9, 3, 3.27, 0.046, False),
    ),
}


# Position, outward direction and radius of the visible pockets in the stone.
GLINTS = {
    'west': (
        ((-22.031844, 2.223727, 8.746658), (-0.881374, 0.472419), 0.069),
    ),
    'south': (),
    'north': (
        ((-4.423691, 3.331057, 16.883456), (-0.923764, 0.382961), 0.082),
        ((7.704944, 2.57234, 11.80429), (-0.980159, 0.198212), 0.074),
    ),
    'east': (
        ((15.333557, 1.663007, -6.623037), (0.923764, -0.382961), 0.057),
    ),
}
