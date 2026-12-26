#!/usr/bin/env python3
"""Patch 600 (mission_rule): the adapter that eases a man onto the exact place of a motion (`Command::Ease`), run in the
built exe from the respawn rule's tick, with the game's own set_transform pair:

    python check_mission_ease_026g.py <original survarium.exe>

At ticks of 50, 25 and 20 ms: from the command's tick the player at a body's place walks evenly onto the spot and its
heading, his capsule with him, his look up or down kept; once he is there, or the way's time is over, he is moved no
more; one who has been taken too far off is left where he is. The head's matrix (0x2DA4B0), which needs a skeleton, is
replaced by a `ret`; the controller is made-up memory. Requires Python `unicorn`.
"""
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX

import check_mission_rule_026g as rule
import patch_026g as base

PLACE = 2
EASE, SPAWN_CODE = 0x2D, 0x08
EASE_MS, STEP_M, TURN_STEP = 250, 0.002, math.tau / 512
HEAD = 0x2DA4B0
CORE_TICK_MS = 0x18FBC                 # the match's tick length, in its core
# A lane's value is taken at the tick of its 50 ms wire tick. Values this far apart end on a tick of each length.
VALUE_MS = 100
# The player's transform, feet, pitch, yaw and controller; the controller's capsule and position.
FEET, PITCH, YAW, CONTROLLER_HOLDER = 0x43C, 0x48C, 0x490, 0x494
CAPSULE, KIND, POSITION = 0x1D0, 0x1F0, 0xB0
BODY_MEMORY = 0x37000000
RADIUS, HALF, ABOVE_FEET = 0.3, 0.6, 0.2
START, LOOKS, PITCHED = (12.5, 3.25, -40.0), 1.0, 0.3
OVER, TURN = (0.06, -0.05), 0.1


def tick(game, step, time):
    """One tick of the respawn rule of `step` ms that ends at `time`."""
    game.word(rule.CLOCK, 100 * time)
    sp = rule.hide.STACK + 0x9000 - 16
    game.emu.mem_write(sp, struct.pack("<4I", rule.respawn.RETURN, step, time, 1))
    _, sp_after = game.run(rule.TICK, (rule.respawn.RETURN,), sp, {**rule.hide.GAME, UC_X86_REG_ECX: rule.respawn.RULE})
    assert game.stopped == rule.respawn.RETURN and sp_after == sp + 16, hex(game.stopped or 0)


def floats(game, at, count=1):
    return struct.unpack(f"<{count}f", game.emu.mem_read(at, 4 * count))


def spot_bits(x, z, yaw):
    """mission_rule::Spot: 8 bits of each coordinate in 2 mm, 9 of the heading."""
    return round(x / STEP_M) % 256 | (round(z / STEP_M) % 256) << 8 | (round(yaw / TURN_STEP) % 512) << 16


def stand(game, player, feet, yaw):
    game.emu.mem_write(player + FEET, struct.pack("<3f", *feet))
    game.emu.mem_write(player + PITCH, struct.pack("<2f", PITCHED, yaw))


def sends(game, step, time, code, bits, count):
    """A command to PLACE from `time` on, the match ticking meanwhile. Gives the time of its last value, whose tick has
    not been run."""
    values = rule.command(code, bits, count)
    times = [time + VALUE_MS * at for at in range(len(values))]
    game.lanes({PLACE: list(zip(times, values))})
    for now in range(time, times[-1], step):
        tick(game, step, now)
    return times[-1]


def standing_body(exe, step):
    """A game in which the body at PLACE lives, with a controller, and a time from which it can be sent a command."""
    game = rule.Game(exe, *rule.mission(3, 3))
    game.emu.mem_write(HEAD, b"\xC3")
    game.word(rule.respawn.CORE + CORE_TICK_MS, step)
    last = sends(game, step, VALUE_MS, SPAWN_CODE, PLACE | 1 << 5, 3)
    tick(game, step, last)
    game.enters(PLACE, last + step)
    tick(game, step, last + step)
    begun = [begins for begins in game.lives if begins[1] == PLACE]
    assert len(begun) == 1, game.lives
    player = game.player(PLACE, begun[0][2])
    game.emu.mem_map(BODY_MEMORY, 0x40000, UC_PROT_ALL)
    wrapper, controller = BODY_MEMORY, BODY_MEMORY + 0x1000
    game.word(player + CONTROLLER_HOLDER, wrapper)
    game.word(wrapper, controller)
    game.emu.mem_write(controller + CAPSULE, struct.pack("<3f", RADIUS, HALF, ABOVE_FEET))
    game.word(controller + KIND, 0)
    # The ticks up to the next whole time, so that none is left out before the next command.
    after = last + VALUE_MS
    for now in range(last + 2 * step, after, step):
        tick(game, step, now)
    return game, player, controller, after


def eases(game, step, time, spot):
    """Sends the command from `time` on. Gives the tick of its last value, at which the way begins."""
    return sends(game, step, time, EASE, PLACE | spot << 5, 5)


def a_man_walks_evenly_onto_his_spot(exe, step):
    game, player, controller, time = standing_body(exe, step)
    stand(game, player, START, LOOKS)
    goal = (START[0] + OVER[0], START[2] + OVER[1])
    since = eases(game, step, time, spot_bits(*goal, LOOKS + TURN))
    assert floats(game, player + FEET, 3) == struct.unpack("<3f", struct.pack("<3f", *START)), "moved before the command"
    walked = [START[0]]
    for now in range(since, since + EASE_MS + 3 * step, step):
        tick(game, step, now)
        walked.append(floats(game, player + FEET, 3)[0])
    feet, pitch, yaw = floats(game, player + FEET, 3), floats(game, player + PITCH)[0], floats(game, player + YAW)[0]
    assert abs(feet[0] - goal[0]) <= STEP_M and abs(feet[2] - goal[1]) <= STEP_M, (step, feet, goal)
    assert abs(yaw - (LOOKS + TURN)) <= TURN_STEP, (step, yaw)
    assert abs(feet[1] - START[1]) < 1e-5 and abs(pitch - PITCHED) < 1e-6, (step, feet, pitch)
    position = floats(game, controller + POSITION, 3)
    assert abs(position[0] - feet[0]) < 1e-4 and abs(position[2] + feet[2]) < 1e-4, (step, position, feet)
    # Even steps over the way's time: as many as ticks from its beginning to its end, each as long as the others.
    moves = [after - before for before, after in zip(walked, walked[1:]) if abs(after - before) > 1e-5]
    ticks = -(-EASE_MS // step) + 1
    assert len(moves) == ticks, (step, moves)
    whole = moves[:EASE_MS // step]
    assert max(whole) - min(whole) < 2e-4, (step, moves)
    # The way is over: whoever is moved a little now stays where he is.
    aside = (goal[0] + 0.01, START[1], goal[1])
    stand(game, player, aside, LOOKS)
    tick(game, step, since + EASE_MS + 3 * step)
    assert abs(floats(game, player + FEET, 3)[0] - aside[0]) < 1e-5, (step, "moved after the way's end")


def one_taken_off_is_left_alone(exe, step):
    game, player, _, time = standing_body(exe, step)
    stand(game, player, START, LOOKS)
    since = eases(game, step, time, spot_bits(START[0] + OVER[0], START[2] + OVER[1], LOOKS))
    tick(game, step, since)
    off = (START[0] + 0.2, START[1], START[2])
    stand(game, player, off, LOOKS)
    for now in range(since + step, since + EASE_MS + 2 * step, step):
        tick(game, step, now)
    assert floats(game, player + FEET, 3) == struct.unpack("<3f", struct.pack("<3f", *off)), (step, "pulled from afar")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    for step in (50, 25, 20):
        a_man_walks_evenly_onto_his_spot(bytes(built), step)
        one_taken_off_is_left_alone(bytes(built), step)
    print("mission ease: at 50, 25 and 20 ms ticks a man walks evenly onto his spot and no farther")


if __name__ == "__main__":
    main()
