"""What the calm rifle is: its clips, where they stand in its clip list, and how fast they walk."""
from typing import NamedTuple


class Clip(NamedTuple):
    slot: int       # its entry of the lists `stand` and `stand_hud`; the next entry is the same move with the sights up
    replaces: str   # the rifles' clip there
    seconds: float  # as it plays with the calm rifle
    metres: float   # how far forward it takes the body


# The game picks the clip by the keys of the way he walks. Two ways a calm man never takes, forward to the right and
# forward to the left, carry his start and his stop.
CLIPS = {
    'stand': Clip(0, 'on_site/on_site_idle', 26.6, 0.0),
    'walk': Clip(6, 'run/forward', 1.2333, 1.8513),
    'start': Clip(12, 'run/forward_right', 2.6111, 3.2534),
    'turn_right': Clip(18, 'run/right', 3.1667, 0.0),
    'turn_left': Clip(42, 'run/left', 3.1667, 0.0),
    'stop': Clip(48, 'run/forward_left', 3.9889, 2.4614),
}
# Standing has one entry: with the sights up he stands as any man does.
SIGHTS_UP_TOO = {'walk', 'start', 'stop', 'turn_right', 'turn_left'}

CLIP_FOLDER = 'animations/single/weapons/srp_calm/player/'

FRAMES_A_SECOND = 30
# The game plays a moving clip at the way's own rate times the body's speed: default speeds of the forward ways and
# of the ways to the side over the speeds their clips were made for, m/s.
FORWARD_RATE, SIDE_RATE = 3.71 / 3.5, 2.65 / 2.25
# The body's speed with the calm rifle in the hands: the walk's 16 frames then take 37 thirtieths of a second.
SPEED = 16 / 37 / FORWARD_RATE


def rate(name):
    """How fast a clip plays: frames of its own a frame of the game."""
    if name == 'stand':
        return 1.0
    return (SIDE_RATE if name.startswith('turn') else FORWARD_RATE) * SPEED
