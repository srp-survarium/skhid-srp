#!/usr/bin/env python3
"""crumble_order.py <out>: the order in which crumble.ps renews the grains of a tile (srp_demo crumble,
docs/notes/anomaly-demos.md), as SIZE x SIZE little-endian u16: each of the SIZE^2 ranks once, as a fraction of 65536.
The committed client-patches/rust/patches/src/demo_zone/crumble_order.u16 is its output.

Void and cluster (Ulichney 1993), the tile repeating without a seam: every grain is taken in turn where the ones
taken before it are farthest away, so the grains of any stretch of the order lie evenly and with no pattern. Needs numpy."""
import sys

import numpy as np

SIZE, SIGMA = 64, 1.5


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    count = SIZE * SIZE
    away = np.minimum(np.arange(SIZE), SIZE - np.arange(SIZE)) ** 2
    bell = np.exp(-(away[:, None] + away[None, :]) / (2 * SIGMA ** 2))
    around = lambda at: np.roll(bell, divmod(int(at), SIZE), (0, 1))

    # A tenth of the tile at random, then its tightest cluster moved into its largest void until that is one place.
    taken = np.zeros((SIZE, SIZE), bool)
    taken.flat[np.random.default_rng(1).choice(count, count // 10, replace=False)] = True
    field = sum(around(at) for at in np.flatnonzero(taken))
    tightest = lambda: np.argmax(np.where(taken, field, -np.inf))
    largest = lambda: np.argmin(np.where(taken, np.inf, field))
    while True:
        cluster = tightest()
        taken.flat[cluster] = False
        field = field - around(cluster)
        void = largest()
        taken.flat[void] = True
        field = field + around(void)
        if void == cluster:
            break

    ranks = np.zeros((SIZE, SIZE), np.uint16)
    first, first_field = taken.copy(), field.copy()
    for rank in range(int(taken.sum()) - 1, -1, -1):
        cluster = tightest()
        ranks.flat[cluster] = rank
        taken.flat[cluster] = False
        field = field - around(cluster)
    taken, field = first, first_field
    for rank in range(int(taken.sum()), count):
        void = largest()
        ranks.flat[void] = rank
        taken.flat[void] = True
        field = field + around(void)
    assert sorted(ranks.flat) == list(range(count))
    with open(sys.argv[1], 'wb') as out:
        out.write((ranks * (65536 // count) + 32768 // count).astype('<u2').tobytes())


if __name__ == '__main__':
    main()
