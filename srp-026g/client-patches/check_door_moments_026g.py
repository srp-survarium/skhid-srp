#!/usr/bin/env python3
"""The moments at which a door's move could part two games, each by itself. The game's own physics, walkers and
bullets in Unicorn (2.1.4).

    python check_door_moments_026g.py <original survarium.exe> [--stock]

The door is the one `check_door_body_026g.py` found to hold (`Way.SWITCHED`). `check_door_rollback_026g.py` meets
these moments at random; here each is made on purpose, for the door that opens and for the one that shuts:

- `who_was_away`: a man steps at the leaf, dies, and comes back to the very place after the door has moved. His
  body was not in the world when the door threw the kept answers away; his must go too.
- `taken_back`: a game believes in a move, plays on with it for 1 to 8 ticks, and learns that there was none, that
  it came two ticks later, or that it was so. Men press at the leaf and walk through meanwhile.
- `comes_in`: a game that comes in from the world just before the move, from the move's own, from the one after.
- `bullets`: one through the doorway in every tick. The door moves at the end of its tick, so a bullet in the
  very tick meets the door as it was, and one in the next the door as it is; in every game.
- `in_the_doorway`: a man stands where the leaf wants to be. The door waits, and shuts within a second after he
  has gone; also in a game that believed him gone and the door shut. A battery that lies there keeps it open
  as he does.
- `at_the_leaf`: a grenade that flies at the leaf and one that lies against it while the door moves, and a battery
  beside it while it opens. The physics keeps the pairs of boxes that touch, so without new ones (`World.switch`) a
  grenade goes on lying against a leaf that is open, or in one that is shut.
- `left_alone`: what a move does not touch. A grenade and a battery that rest elsewhere make the same moves to the
  bit as with a door that never moves, though their pairs too are made anew; and a battery that sleeps at the
  leaf sleeps on when it opens.

The exe is built as patch_026g.py builds it (`--stock`: the original).
"""
import argparse
import sys
from collections import Counter
from pathlib import Path

import patch_026g as base
from bullet_rig_026g import Bullets
from door_scene_026g import (LEAF, REACH, RUN_STEP, SHUT_AGAIN, TOUCHES, WOOD, Belief, Enters, Falls, Gone, LetFall,
                             Order, Script, Shot, Thrown, Way, flat_gap, late, must_agree, rolled_back, straight)
from physics_rig_026g import Walker
from thing_rig_026g import Battery, Grenade

DOOR_SHUT = {"open": False, "shut": True}
DIRECTIONS = (("shut", "open"), ("open", "shut"))        # what the door is, and what it becomes
WALK = Order(x=RUN_STEP)
ASIDE = ((0, Order(x=0.05, z=-0.12)), (15, Order()))     # the enemy, out of the others' way


def feet(world, man):
    return Walker.feet_of(world.walkers[man])


def play(exe, script, commands, ticks, **more):
    return straight(exe, Way.SWITCHED, False, script, commands, ticks=ticks, **more)[0]


def who_was_away(exe):
    for was, becomes in DIRECTIONS:
        first = play(exe, Script({0: ((0, WALK),), 1: ASIDE}), {0: was}, 20)
        at = max(tick for tick, world in enumerate(first.worlds) if feet(world, 0)[0] <= -REACH + 0.01)
        place = feet(first.worlds[at], 0)                # from here the next step meets the leaf, or its place
        falls, moves, returns = at + 2, at + 5, at + 10
        script = Script({0: ((0, WALK),), 1: ASIDE}, {(0, falls): Falls(), (0, returns): Enters(place)})
        scene = play(exe, script, {0: was, moves: becomes}, returns + 10)
        went_through = feet(scene.worlds[-1], 0)[0] > REACH
        assert went_through == (becomes == "open"), f"back at the door that is {becomes} now, he met it as it was"
        must_agree("a man who was away", late(exe, Way.SWITCHED, 1, scene, returns - 1))
    print("ok: a man who was dead while the door moved meets it as it is when he comes back")


def taken_back(exe):
    undone, games = Counter(), 0
    for was, becomes in DIRECTIONS:
        moves = 4 if was == "open" else 12               # he is just before the doorway; he presses at the leaf
        script = Script({0: ((0, WALK),), 1: ASIDE, 2: ((0, Order(z=RUN_STEP)), (6, WALK))})
        for truth in ({}, {moves: becomes}, {moves + 2: becomes}):
            scene = play(exe, script, {0: was, **truth}, 40)
            for depth in range(1, 9):
                known_at = [moves - 1 if moves <= now < moves + depth else now for now in range(40)]
                answer = rolled_back(exe, Way.SWITCHED, depth, scene, known_at, {moves: Belief(becomes)})
                must_agree(f"a door believed {becomes} for {depth} ticks", answer)
                undone += answer[1].taken_back
                games += 1
    assert undone["openings taken back"] and undone["shuttings taken back"], "no move was taken back"
    print(f"ok: a move of the door believed and taken back: {games} games, " +
          ", ".join(f"{count} {what}" for what, count in undone.items()))


def comes_in(exe):
    for was, becomes in DIRECTIONS:
        moves = 4 if was == "open" else 12
        script = Script({0: ((0, WALK),), 1: ASIDE, 2: ((0, Order(z=RUN_STEP)), (6, WALK))})
        scene = play(exe, script, {0: was, moves: becomes}, 40)
        assert scene.worlds[moves - 1].door.shut != scene.worlds[moves].door.shut, "the door did not move"
        for entry in range(moves - 1, moves + 3):
            must_agree(f"coming in {entry - moves:+d} ticks from the move", late(exe, Way.SWITCHED, entry, scene, entry))
    print("ok: a game that comes in just before the door's move, at it and just after it has the same world")


def bullets(exe):
    start, speed, moves = (-3.0, 1.0, 0.0), 40.0, 12     # 2 m a tick: at the leaf in the middle of its second tick
    for was, becomes in DIRECTIONS:
        shots = {tick: (Shot(start, (speed, 0.0, 0.0), 0),) for tick in range(1, 25)}
        scene = play(exe, Script({1: ASIDE}), {0: was, moves: becomes}, 30, shots=shots)
        for tick in (moves - 1, moves, moves + 1, moves + 2):
            passed, _ = sorted(Bullets.records(scene.worlds[tick].bullets), key=lambda bullet: bullet.id)[-2:]
            assert (passed.struck == WOOD) == scene.worlds[tick - 1].door.shut, f"tick {tick}: it met another door"
        for entry in range(moves - 2, moves + 2):
            must_agree("bullets, a game that came in", late(exe, Way.SWITCHED, entry, scene, entry))
        for depth in range(1, 9):
            known_at = [moves - 1 if moves <= now < moves + depth else now for now in range(30)]
            for believed in ({}, {moves: Belief(becomes)}):
                must_agree("bullets, a game set back", rolled_back(exe, Way.SWITCHED, depth, scene, known_at, believed))
    print("ok: a bullet in the very tick of the move meets the door as it was, the next as it is, in every game")


def in_the_doorway(exe):
    stops, told, goes_on = 8, 13, 60
    script = Script({0: ((0, WALK), (stops, Order()), (goes_on, WALK)), 1: ASIDE})
    scene = play(exe, script, {0: "open", told: "shut"}, 100)
    shut = [tick for tick, world in enumerate(scene.worlds) if tick >= told and world.door.shut]
    left = next(tick for tick, world in enumerate(scene.worlds) if tick >= goes_on and feet(world, 0)[0] >= REACH)
    assert flat_gap(feet(scene.worlds[told], 0), LEAF) < REACH, "he does not stand in the doorway"
    assert shut and left <= shut[0] <= left + SHUT_AGAIN, "the door did not wait for him, or not only for him"
    known_at = [stops - 1 if stops <= now < stops + 8 else now for now in range(100)]
    answer = rolled_back(exe, Way.SWITCHED, 1, scene, known_at, {told: Belief("shut")})
    must_agree("a man believed gone", answer)
    assert answer[1].taken_back["shuttings taken back"], "the game never believed the door shut"
    for entry in (told - 1, told, told + 1, shut[0] - 1, shut[0]):
        must_agree("a door that waits, a game that came in", late(exe, Way.SWITCHED, entry, scene, entry))
    print(f"ok: a door told to shut on a man waits {shut[0] - told} ticks for him, and in the game that believed "
          f"him gone it is open again")


    script, falls, told, taken = Script({1: ASIDE}), 2, 30, 60
    scene = play(exe, script, {0: "open", told: "shut"}, 100, things=(Battery,),
                 thrown={falls: (LetFall((0.05, 1.0, 0.0)),), taken: (Gone(),)})
    shut = next(tick for tick, world in enumerate(scene.worlds) if tick >= told and world.door.shut)
    assert taken <= shut <= taken + SHUT_AGAIN, "the door did not wait for the battery, or not only for it"
    for entry in (told, taken - 1, taken, shut):
        must_agree("a door that waits for a battery", late(exe, Way.SWITCHED, entry, scene, entry))
    print("ok: a door told to shut on a battery waits until it is taken")


# What is at the leaf, from the tick 2 on, the ticks tried for the move, while it touches it, and the moves: a
# battery there keeps the door from shutting.
AT_THE_LEAF = (
    (Grenade, Thrown((-3.0, 1.5, 0.0), (12.0, 1.0, 0.0)), (4, 5, 6, 7), DIRECTIONS),         # flies at it
    (Grenade, Thrown((-0.35, 0.12, 0.0), (1.2, 0.0, 0.0)), (8, 15, 30), DIRECTIONS),         # rolls to it, lies there
    (Battery, LetFall((-0.33, 1.0, 0.0)), (9, 13, 30), (("shut", "open"),)))                 # falls beside it


def at_the_leaf(exe):
    games = 0
    for kind, event, ticks, directions in AT_THE_LEAF:
        for was, becomes in directions:
            touching = 0
            for moves in ticks:
                length = moves + 20
                scene = play(exe, Script({1: ASIDE}), {0: was, moves: becomes}, length, things=(kind,), thrown={2: (event,)})
                assert scene.worlds[moves].door.shut == DOOR_SHUT[becomes], "the door did not move"
                touching += flat_gap(kind.place_of(scene.worlds[moves].things[0]), LEAF) < TOUCHES[kind]
                for entry in (moves - 1, moves, moves + 1, moves + 4):
                    must_agree(f"{kind.__name__} at a door that is {becomes}", late(exe, Way.SWITCHED, entry, scene, entry))
                known_at = [moves - 1 if moves <= now < moves + 4 else now for now in range(length)]
                for believed in ({}, {moves: Belief(becomes)}):
                    must_agree(f"{kind.__name__}, set back", rolled_back(exe, Way.SWITCHED, 1, scene, known_at, believed))
                games += 6
            assert touching, f"{kind.__name__}: never at the leaf when the door is {becomes}"
    print(f"ok: a grenade in the air, a grenade and a battery that lie at the leaf while the door moves: {games} games "
          f"with the same world")


def left_alone(exe):
    def things(kinds, events, commands, ticks):
        scene = play(exe, Script({1: ASIDE}), commands, ticks, things=kinds, thrown={2: events})
        return scene, [world.things for world in scene.worlds]

    corner = (Grenade, Battery), (Thrown((-3.0, 0.5, 2.0), (-3.0, 0.0, 3.0)), LetFall((-3.6, 0.5, 2.7)))
    scene, beside_moves = things(*corner, {20: "open", 33: "shut", 50: "open", 70: "shut"}, 81)
    moves = sum(before.door.shut != after.door.shut for before, after in zip(scene.worlds, scene.worlds[1:]))
    assert moves == 4 and beside_moves == things(*corner, {}, 81)[1], "a thing that rests elsewhere was moved by the door"
    at_leaf, opens = ((Battery,), (LetFall((-0.33, 0.4, 0.0)),)), 85
    scene, there = things(*at_leaf, {opens: "open"}, 120)
    assert not scene.worlds[opens].door.shut and there == things(*at_leaf, {}, 120)[1], "the door woke the battery"
    print("ok: the door's moves leave a grenade and a battery elsewhere, and a battery asleep at the leaf, as they are")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("original", type=Path)
    parser.add_argument("--stock", action="store_true")
    args = parser.parse_args()
    exe = args.original.read_bytes()
    if not args.stock:
        exe, _ = base.build(exe, "section", Path(base.default_bin("section")).read_bytes(), None,
                            Path(base.late_join_bin()).read_bytes())
    exe = bytes(exe)
    for moment in (who_was_away, taken_back, comes_in, bullets, in_the_doorway, at_the_leaf, left_alone):
        moment(exe)


if __name__ == "__main__":
    sys.exit(main())
