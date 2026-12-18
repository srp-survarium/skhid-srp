"""Compose the nave. Each component has an independent seed for repeatable edits."""

from random import Random

from mesh import Model
from roof import roof
from windows import windows
from gallery import gallery
from masonry import masonry
from west import WEST_SHAFTS, west
from hearth import hearth
from ground import ground
from structure import at


def water_step(frame, visual):
    # A couple of salvaged boards over the soft bank let the watch
    # fill the kettle by the fire. The pegs continue into the stream bed.
    deck = 'level/chapel/deck'
    frame.beam(deck, (1.607, 0.036, 3.49), (2.144, 0.036, 3.38), 0.137, 0.036, offset=(0.51, 0.88))
    frame.beam(deck, (1.680, 0.036, 3.63), (2.184, 0.036, 3.519), 0.142, 0.036, offset=(0.31, 0.43))
    truss = 'level/chapel/truss'
    frame.beam(truss, (1.706, 0.003, 3.399), (1.766, 0.003, 3.67), 0.056, 0.031)
    for x, z, h in [(1.722, 3.466, 0.069), (1.753, 3.610, 0.065)]:
        frame.beam(truss, (x + 0.013, -0.128, z), (x, h, z), 0.036)
    visual('props/kitchen/teapot', (1.91, 0.0535, 3.50), 0.98, 0.76)


def build(visual):
    models = {}

    def part(name):
        model = Model()
        models['level/chapel/' + name] = model
        return model

    roof(part('roof'), Random(172))
    gallery(part('gallery'), visual, Random(253))
    masonry(part('stonework'), Random(229))
    windows(part('windows'), Random(94))
    west(part('west'), visual, Random(573))
    floor = part('floor')
    ground(floor, visual, Random(817))
    water_step(floor, visual)
    hearth(part('hearth'), visual, Random(9))
    # Dust in three open bays and the two gaps in the boarded west
    # window. The volumes follow the sun down to the walls and paving.
    for u, y, d, radius, length in [
        (2.44, 4.9544, 10.8588, 0.169, 1.877),
        (2.84, 4.6841, 8.0488, 0.213, 2.877),
        (1.44, 5.63, 7.1288, 0.136, 2.260),
        *WEST_SHAFTS,
    ]:
        visual(
            'level/chapel/sunshaft',
            at(u, y, d),
            (radius, length, radius),
            roll=0.90241025,
            pitch=0.60692571,
        )
    rng = Random(2605)
    for d in (4.10, 6.89, 9.62):
        for side in (-1, 1):
            visual('flora/roots/roots_ceil_mass_03_', at(side * 3.1, 3.81, d), 0.74, rng.random() * 6)
    for i in range(14):
        d = rng.choice([6.91, 7.6, 8.3, 10.77])
        visual(
            'flora/bush_s_003',
            at(-3.14 + rng.uniform(-0.45, 0.65), rng.choice([0, 3.26]), d),
            0.52,
            rng.random() * 6,
        )
    for x, z, h, s in [
        (5.14, 4.18, 3.2, 1.42),
        (-1.94, 3.84, 3.74, 1.27),
    ]:
        visual('flora/roots/roots_ceil_mass_02_', (x, h, z), s, rng.random() * 6)
    for x, z, s in [(-3.91, 1.61, 0.44), (-2.42, 2.45, 0.42), (4.68, 3.17, 0.33), (5.16, 4.48, 0.82)]:
        visual('flora/bush_s_dead_006', (x, 0, z), s, rng.random() * 6)
    for d in (1.7, 2.16, 2.41, 2.56, 2.95, 3.58):
        visual(
            'flora/roots/roots_ceil_mass_03_', at(3.66, 3.71, d), rng.uniform(0.68, 1.23), rng.random() * 6
        )
    # Hang the trailing stems off the front of the tie. The crown
    # sits in the broken boarding, with the longer shoots at the east end.
    for j, scale in enumerate((0.31, 0.42, 0.56, 0.63)):
        visual('flora/bush_s_003', at(-1.67 + 0.25 * j, 4.12, 9.49), scale, rng.random() * 6, 3.39 - 0.12 * j)
    visual('flora/roots/roots_ceil_mass_03_', at(2.79, 3.8, 6.78), 0.81, 2.08)
    # The bracken gathers at the foot of the pierced wall and behind the hearth.
    for x, z, s in [
        (-1.22, 3.06, 0.42),
        (-1.08, 3.49, 0.55),
        (-1.52, 3.1, 0.36),
        (-1.69, 3.52, 0.48),
        (-1.09, 3.27, 0.42),
        (-1.63, 2.83, 0.31),
        (3.95, 5.86, 0.51),
        (4.34, 5.91, 0.44),
    ]:
        visual('flora/bush_s_003', (x, -0.04, z), s, rng.random() * 6)
    return models
