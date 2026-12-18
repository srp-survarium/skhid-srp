"""Light through the different layers of a single mineral deposit."""
from enum import Enum
from math import cos, sin, tau

from reliquary import SITES, SPONGE_SITES


ONYX_POCKETS = frozenset('seat_' + s.name for s in SITES if s.name not in SPONGE_SITES)


class Deposit(Enum):
    # Linear emission, native pulse frequency and the packed ABGR colour
    # reflected by concrete. Keep the saturation at the source. Neutral
    # bone, paint and rust must be legible even beside an active deposit.
    ICE = ('medulla', (.42, .94, 1.03), .137, 0xff988e70)
    # Golden transmission belongs to the sunlit fracture on the east ramp.
    HONEY = ('amber', (1.14, .82, .48), .109, 0xff74a6d8)
    OPAL = ('opal', (.59, .93, .91), .109, 0xff9a9380)
    MILK = ('pearl', (.78, 1.11, .94), .183, 0xffb5ba93)
    CORE = ('heart', (.46, 1.23, 1.04), .219, 0xffb4b87b)

    def __init__(self, path, color, frequency, bounce):
        self.path = 'level/09/srp/' + path
        self.emission = (*color, 1.)
        self.frequency = frequency
        self.bounce = bounce - 2**32

    def ramp(self, tint, offset):
        """Native render::light reads a linear RGBA ramp over a full period.

        Light::color goes through pow(2.2) on insertion. The per-view update
        replaces it with the interpolated ramp directly. Match the first and
        last samples exactly so the penumbra never pops.
        """
        keys = {}
        for i in range(13):
            phase = tau*((i % 12)/12 - offset)
            power = .92 + .55*sin(phase) - .10*cos(2*phase)
            color = tuple(c**2.2 * power for c in tint)
            keys[f'key{i}'] = dict(value=(*color, 1.), key=i/12)
        return dict(is_light_animated=True, light_animation_length=1/self.frequency,
                    color_curve={'source': {'data': {'ramp': keys}}})


def deposit(name):
    # The hard zones transmit the strongest green-blue. The northern
    # shelving has a thinner blue crust. The southern seams grow pale
    # over iron bands. The shallow filters share the milk colour of wet bone.
    # Deep clefts expose the same cold blue as the inside of the lift.
    if name in ('crossing', 'pillar', 'elbow'):
        return Deposit.CORE
    if name in ONYX_POCKETS:
        return Deposit.ICE
    if name.startswith(('seat_', 'fossil_', 'cargo_')):
        return Deposit.MILK
    if name in ('egate', 'lip_east', 'organ_gate', 'rim_threshold', 'wreck_east'):
        return Deposit.HONEY
    if name in ('roost', 'road', 'organ_south', 'rim_south', 'rim_drain',
                'wreck_door', 'wreck_south', 'wreck_shell'):
        return Deposit.OPAL
    return Deposit.ICE
