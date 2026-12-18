"""Positions in the two ports' common parking model, in metres (Y up)."""
from dataclasses import dataclass
from math import cos, sin

SCHOOL = 'projects/level_02/day_4/client_project'
ROOT = 'anomaly/stalactite/'


@dataclass(frozen=True)
class Bay:
    name: str
    x: float
    z: float
    radius: float
    floor: float


# The three radiation peaks are fixed to the major ceiling leaks. The
# six searches have their own anchors on physical objects (reliquary.py).
BAYS = (
    Bay('crossing', 5.70, -8.80, 3.55, .578),
    Bay('pillar', 10.75, 1.00, 2.85, .580),
    Bay('elbow', -16.00, 4.30, 3.35, .606),
)


SLAB, DUCT, LOW_DUCT = 4.726, 4.121, 3.537
# The ventilation runs at 20.4 degrees to the map axes. Coordinates below
# are along and across the duct, relative to each bay's damage centre.
C, S = cos(.356), sin(.356)


def world(u, v):
    return u*C + v*S, v*C - u*S


@dataclass(frozen=True)
class Growth:
    root: tuple[float, float, float]
    length: float                      # positive down, negative up
    radius: float
    aspect: float
    bearing: float
    seed: float
    bend: tuple[float, float] = (0., 0.)
    reach: tuple[float, float] = (0., 0.)
