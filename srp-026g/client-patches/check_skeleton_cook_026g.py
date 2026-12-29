#!/usr/bin/env python3
"""Patch 573 (skeleton_cook over crates/animation): a skeleton made of its config by the original exe and by the built one, on
this machine's CPU (calls_026g.py):

    python check_skeleton_cook_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is the config of a skeleton as its loader leaves it, and the callback of its cook (0x3ACFB0): 1 to 90 bones on one
root, a bone with any number of others on it, in any order with its mask or without one, and values that are no bones. Names
are any bytes; some have one checksum, and some are the same in skeletons of up to 16 bones, where the original's sort
keeps their order. The config may not have been found, and there may be no memory. Compared are the whole skeleton with its
pointers, what the resource manager is told and in which order, the cook's query, and the config with its count.

The game's own skeletons (93 in its files and patches): a root `object_movement` with no mask, 2 to 69 bones on it, up to 13
deep, no name twice."""
import zlib

import resource_cooks_026g as cooks
from calls_026g import Program, main
from resource_cooks_026g import BOOLEAN, FLOAT, INTEGER, NAMED, TEXT, forged, node

COOK, HEAD, BONE = 0x3ACFB0, 0x110, 0x1C
ROOT = b"object_movement"


def names(rng, count):
    """Names of bones: many alike in how they begin, some of one checksum, some of one name."""
    out = [ROOT if rng.random() < 0.8 else b"r"]
    while len(out) < count:
        how = rng.random()
        if how < 0.15:
            like = rng.choice(out)
            name = forged(bytes(rng.choices(b"abAB_", k=rng.randrange(3))), zlib.crc32(like))
            if name is None:
                continue
        elif how < 0.2 and count <= 16:
            name = rng.choice(out)
        else:
            name = rng.choice((b"", b"Left", b"Right", b"finger_")) + bytes(rng.choices(b"abcdefgh_0129\xE9", k=rng.randint(1, 18)))
        if count <= 16 or name not in out:
            out.append(name)
    return out


def tree(rng, count):
    """What hangs on each bone, by the numbers of names."""
    on = [[] for _ in range(count)]
    deep = rng.random()
    for bone in range(1, count):
        on[bone - 1 if rng.random() < deep else rng.randrange(bone)].append(bone)
    return on


def table(rng, program, name, on, bone):
    """A bone's table: its mask and its bones' tables among each other, and now and then a value that says nothing."""
    values = [table(rng, program, name, on, one) for one in on[bone]]
    if rng.random() < 0.8:
        values.insert(rng.randint(0, len(values)), node(program, INTEGER, rng.choice((1, 2, 4, 0, 0xFFFFFFFF, 0x80000001)), b"mask"))
    if rng.random() < 0.1:
        kind, value = rng.choice(((BOOLEAN, 1), (FLOAT, 0.5), (TEXT, b"mask"), (INTEGER, 7)))
        values.insert(rng.randint(0, len(values)), node(program, kind, value, rng.choice((b"length", b"Mask", b"masks"))))
    return node(program, NAMED, values, name[bone])


def asks(program, root, name, memory=True, found=1):
    """The cook's callback for a config whose root value is `root`, with bones of these names."""
    size = HEAD + BONE * len(name) + sum(len(one) + 1 for one in name)
    config = cooks.config(program, root)
    # the memory ends in the middle of a word: what is behind the skeleton is compared with it
    room = program.put(b"\xCD" * (size + 8 & ~3)) if memory and found == 1 else 0
    program.spare = [(room + HEAD + BONE * n + 0x19, 3) for n in range(len(name))] if room else []
    query = cooks.query(program)
    asked = cooks.results(program, query, [config], found)
    cooks.listens(program)
    program.write(cooks.MEMORY, room)
    cooks.everything(program)
    program.call(COOK, asked)
    return program


def skeleton(rng):
    count = rng.choice((1, 2, 3, 5, 8, 11, 14, 16, 17, 24, 33, 48, 70, 90))
    name, on = names(rng, count), tree(rng, count)
    program = Program("small skeletons" if count <= 16 else "skeletons")
    root = node(program, NAMED, [table(rng, program, name, on, 0)])
    return asks(program, root, name)


def without(rng):
    """No config, or no memory."""
    count = rng.randint(1, 20)
    name, on = names(rng, count), tree(rng, count)
    memory = rng.random() < 0.5
    program = Program("configs that are not there" if memory else "skeletons there is no memory for")
    root = node(program, NAMED, [table(rng, program, name, on, 0)])
    return asks(program, root, name, memory, rng.choice((0, 2, 3)) if memory else 1)


CHECK = cooks.Cooks(
    kinds=((skeleton, 0.9), (without, 0.1)),
    own={},
    ported=((0x3ACD30, 0x3ACD91), (0x3ACDA0, 0x3ACF57), (0x3ACF60, 0x3ACFAA), (COOK, 0x3AD241), (0x3AD320, 0x3AD3AB),
            (0x3AD3B0, 0x3AD41E), (0x3AD470, 0x3AD4EA), (0x3AD4F0, 0x3AD5A7), (0x3AD5B0, 0x3AD65F), (0x3AD6F0, 0x3AD7B2),
            (0x3AD7C0, 0x3AD802), (0x3AD810, 0x3AD875), (0x3AD880, 0x3AD8D2), (0x3AD8E0, 0x3AD98E), (0x3AD990, 0x3ADA28)),
    entry=COOK,
    told=1.0,
    # the library's sort: whichever way these go, its last pass (0x3AD3B0) still puts every bone where it belongs
    untold=frozenset((
        # which of three bones the others are parted by
        0x3ACF68, 0x3ACF77, 0x3ACF7B, 0x3ACF83, 0x3ACF8D, 0x3AD48B, 0x3AD49E, 0x3AD4AB, 0x3AD4CE, 0x3AD4DF,
        # on which side of it one with its checksum goes
        0x3AD51A, 0x3AD51E, 0x3AD526, 0x3AD530, 0x3AD564, 0x3AD568, 0x3AD570, 0x3AD57A,
        # after how many partings it gives up and sorts by a heap instead: no row gets there
        0x3AD196, 0x3AD347,
        # that heap
        0x3AD712, 0x3AD72A, 0x3AD73C, 0x3AD74C, 0x3AD750, 0x3AD758, 0x3AD762, 0x3AD774, 0x3AD795, 0x3AD7CA, 0x3AD7FE, 0x3AD8B1,
        0x3AD8CC, 0x3AD8F3, 0x3AD910, 0x3AD924, 0x3AD928, 0x3AD930, 0x3AD93A, 0x3AD94C, 0x3AD961, 0x3AD965, 0x3AD9A4, 0x3AD9C0,
        0x3AD9D4, 0x3AD9D8, 0x3AD9E0, 0x3AD9EA, 0x3ADA00, 0x3ADA12)))

if __name__ == "__main__":
    main(CHECK, __doc__, 573, "a skeleton, what the manager is told of it and its config are the original's", cases=10_000)
