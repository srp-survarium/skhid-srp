"""The church's porch doorway on the missions' Rudnya, and the two old wooden leaves that shut it.

The church stands in the world as its model is drawn. A place in its doorway is told in the doorway's own frame: `along`
it from the middle towards the second jamb, `up` from the porch's floor and `out` into the porch. The frame is wooden,
square-topped and crooked: its jambs lean and its lintel falls to one side, and the leaves are cut to it (pack
church-door).
"""
import math
from typing import NamedTuple

import depot

CHURCH = 'level/01/church'  # the game's church, whose model has an old open leaf in the porch
OPEN_CHURCH = 'props/church_door/church'  # pack church-door: the same church without that leaf
SIZE_HIGH = 2.56  # of a leaf, as the game measures it (mission_rule's LeafModel)
THICK = 0.07  # mission_rule's Door::LEAF_THICK_M

# The doorway's middle (x, z), the porch floor's height and the way along the doorway.
MIDDLE, FLOOR = (-39.9, 12.295), 22.25
ALONG = (0.7987, 0.6017)
OUT = (ALONG[1], -ALONG[0])
PLANE = -0.19  # out: the middle of a shut leaf, just within the inner face of the frame
CLEAR = 0.008  # between a leaf and the wood round it
MEET = -0.047  # along: where the two shut leaves meet
MEET_GAP = 0.008
FOOT = -0.03  # up: the models' origins

# The frame's wood in the leaves' plane, each side as (where, height or along) points of a broken line.
LINTEL = ((-1.2, 2.604), (1.1, 2.395))  # up, by along


class Jamb(NamedTuple):
    name: str  # of the leaf that hangs on it
    pivot: float  # along: the leaf turns about it, half its thickness in from where the jamb stands furthest back
    side: int  # along which the leaf lies from its pivot: 1 or -1
    face: tuple  # along, by up
    sill: tuple  # up, by along: the straight line at the floor that its leaf's foot keeps, as a door's foot is straight

    @property
    def width(self):
        """From the pivot to the shut leaf's free edge."""
        return (MEET - self.pivot) * self.side


JAMBS = (
    # The second jamb is broken low down and has a hole in it, so its leaf goes into the wood there and covers both.
    Jamb('left', -1.114, 1, ((0.0, -1.149), (2.6, -1.003)), ((-1.2, -0.035), (0.0, -0.035))),
    Jamb('right', 1.02, -1, ((0.0, 1.035), (2.6, 1.066)), ((-0.047, -0.045), (0.9, -0.165))),
)


def broken(line, at):
    """The broken line's value at `at`, going on straight past its ends."""
    k = max(0, min(len(line) - 2, sum(1 for x, _ in line[1:] if at > x)))
    (x0, y0), (x1, y1) = line[k], line[k + 1]
    return y0 + (y1 - y0) * (at - x0) / (x1 - x0)


def in_the_world(along, up, out):
    return (MIDDLE[0] + ALONG[0] * along + OUT[0] * out, FLOOR + up,
            MIDDLE[1] + ALONG[1] * along + OUT[1] * out)


def model(jamb):
    return f'props/church_door/{jamb.name}'  # pack church-door


def turn(way):
    """The turn of a model whose width, its own z, leads along `way` (x, z)."""
    return math.atan2(-way[0], way[1])


def leaf(jamb):
    """The jamb's leaf: shut across the doorway, open a right angle into the church."""
    shut = turn((ALONG[0] * jamb.side, ALONG[1] * jamb.side))
    opened = shut + math.remainder(turn((-OUT[0], -OUT[1])) - shut, 2 * math.pi)
    return depot.Leaf(model(jamb), in_the_world(jamb.pivot, FOOT, PLANE), shut, opened, (1.0, 1.0, 1.0),
                      jamb.width / 2)


def leaves():
    return [leaf(jamb) for jamb in JAMBS]
