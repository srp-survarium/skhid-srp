"""The seven clips of a calm man: where they stand in his clip list, how long they are and how far they take him."""
from typing import NamedTuple


class Clip(NamedTuple):
    slot: int            # its entry of the lists `stand` and `stand_hud`
    replaces: str        # the rifles' clip there
    frames: float        # its length
    second_piece: float  # the frame at which its second piece begins
    metres: float        # how far forward it takes the body


# The game picks a clip by the way a man walks. Five ways that a calm man never takes carry other clips: he sets off,
# stops, turns to the right, turns to the left, and jogs.
#
# Every walking clip of the game has two pieces, a step each, and one that joins another takes over its piece and how
# far it has got. So the start ends in the walk's second step, and the stop begins with the walk's first.
CLIPS = {
    'stand': Clip(0, 'on_site/on_site_idle', 798.0, 399.0, 0.0),
    'walk': Clip(6, 'run/forward', 38.0, 19.0, 1.8513),
    'start': Clip(12, 'run/forward_right', 80.4505, 61.4505, 3.2534),
    'turn_right': Clip(18, 'run/right', 97.5676, 66.7568, -0.04),
    'turn_left': Clip(42, 'run/left', 97.5676, 66.7568, 0.0131),
    'stop': Clip(48, 'run/forward_left', 122.9009, 19.0, 2.4614),
    'jog': Clip(30, 'run/backward', 24.0, 12.0, 2.8),
}
# The entry after a walking clip's is the same way while he fires. Firing where he stands stays the rifles'.
FIRING_TOO = {'walk', 'start', 'stop', 'turn_right', 'turn_left', 'jog'}

CLIP_FOLDER = 'animations/single/weapons/srp_calm/player/'

FRAMES_A_SECOND = 30
# The game plays a man's forward clips so much faster than they are (his desired over his default speed), times his own
# factor: what he wears and holds, his skills.
FORWARD_RATE = 3.71 / 3.5


def pace(clip):
    """How fast a man without a load goes in a walking clip, m/s."""
    return clip.metres / clip.frames * FRAMES_A_SECOND * FORWARD_RATE
