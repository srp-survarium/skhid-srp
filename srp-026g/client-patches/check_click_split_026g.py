#!/usr/bin/env python3
"""A frame's own input cut in two or three at a click (../docs/notes/frame-warp.md, "Click split"):
the game's own input lists, snaps and sender, run on the inputs such a frame makes, in the original
and in the build.

    python check_click_split_026g.py <original survarium.exe> [--original]

Requires Python `unicorn`. The world cores and frames are check_own_input_026g.py's (the game's
change_input 0x1FAB50, snap_inputs 0x2D2E10, synchronize 0x27E6D0 with a sender that notes each
message). A frame here makes up to three own inputs, each through change_input as
`change_local_input` makes its one (from network 0), at times in (the frame before, the frame]:

- the turn up to the picture shown at the click, one millisecond before the press;
- the press (FIRE, bit 20h) at its time, with no turn;
- the rest of the frame's turn at the frame's time.

Two ways: "cut" makes them one after another, then the frame's snap and send; "as frames" also
snaps after each piece at its own time, as a frame of its own at that time would. Every message
sent goes to a second world core where the place is not the local one, through change_input as the
relay handler 0x27C280 calls it (from network 1, precise for 0xDD as for 0xEC): its list is what
every other game holds.

What a bullet reads is the turn of the place's nodes before the press's node (weapon_fire.md,
"Which eye a shot reads": the press's own turn is not in the eye, every earlier input's is). What
the run shows, the same in both exes, at four stack alignments:

- today's one input a frame: the frame's turn is in the press's node, not in the eye;
- the press off the grid, a turn of the frame before in its tick: the turn piece merges into that
  node, pulled to one millisecond before the press, which the press makes precise; both go as 0xDD,
  the rest waits for its tick and goes as 0xDC; the other game holds the same nodes; the shown turn
  is before the press. Both ways;
- cut, three cases lose a node: the frame before's input still waiting in the tick before (its mark,
  core+18FCCh, is cleared when the press flags the turn piece precise, so it is never snapped onto
  its tick and never sent); and, with an older node still waiting, the rest of the turn behind a
  precise press (the snap moves the older node, stops at the press, whose tick is not reached, and
  being precise it marks nothing after it). The local world plays a node nobody has. As frames,
  every node goes;
- the press on the grid is not precise and merges with the turn piece a millisecond before: the
  shown turn is in the press's node. A millisecond later the press is precise and the turn before it;
- a turn piece at the time of the frame before's own input: two nodes at one time, one sent;
- a piece at or before the last world loaded from the network (core+18FD4h): refused (6), no node.
"""
import struct
import sys

import patch_026g as base
import check_own_input_026g as own

PLACE, OTHER_LOCAL, RESYNC = own.PLACE, 5, own.RESYNC
WALK, FIRE = 0x1, 0x21
REFUSED = 6


def half(value):
    return struct.unpack("<H", struct.pack("<e", value))[0]


def turn_of(rotation):
    """The first half (the yaw's turn) of an input's rotation, as a float."""
    return struct.unpack("<e", struct.pack("<H", rotation & 0xFFFF))[0]


class Local(own.World):
    """The world core of the game that makes the inputs (its place is PLACE)."""

    def piece(self, time, turn, actions):
        return self.input(time, (half(turn), actions))

    def snap(self, now):
        self.game.call(own.SNAP_INPUTS, (), self.align, esi=self.core, edi=now)


class Remote(own.World):
    """Another game's world core: PLACE is not its own, PLACE's inputs come as relays."""

    def __init__(self, data, align, start):
        super().__init__(data, align, start)
        self.game.word(self.core + own.LOCAL, OTHER_LOCAL)

    def relay(self, kind, time, value):
        rotation, actions = value
        result, _ = self.game.call(own.CHANGE_PLAYER, (self.core, rotation, actions, time, PLACE, 1, 0,
                                                        int(kind == 0xDD), self.out), self.align)
        return result


def nodes(world):
    return [(time, struct.unpack("<II", value)) for time, value, *_ in world.nodes()]


def run(data, align, frames, as_frames):
    """frames: [(now, [(time, turn, actions)])]. The local world's nodes, every message, the other world's
    nodes, the refusals."""
    start = frames[0][0] - 16
    local, remote = Local(data, align, start), Remote(data, align, start)
    local.frame(start)
    remote.frame(start)
    refused = []
    for now, pieces in frames:
        for time, turn, actions in pieces:
            if local.piece(time, turn, actions) == REFUSED:
                refused.append(time)
            if as_frames and time < now:
                local.snap(time)
        local.frame(now)
    last = frames[-1][0]
    for later in (last + 16, last + 33, last + 66, last + 116, last + 216):
        local.frame(later)
    for kind, time, value in local.sent:
        remote.settle(max(time, remote.read(own.TIME)))
        remote.relay(kind, time, value)
    return nodes(local), list(local.sent), nodes(remote), refused


def shot_eye(nodes_list):
    """(the press's node time, the turn of every node before it, the press's own turn)."""
    press = next((time, value) for time, value in nodes_list if value[1] & 0x20)
    before = sum(turn_of(value[0]) for time, value in nodes_list if time < press[0])
    return press[0], before, turn_of(press[1][0])


OK, LOST, MERGED, TWICE = "every node sent", "a node nobody is sent", "the turn in the press", "two nodes at one time"


def check(data, label):
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, f"{label}: {what}"
        checks += 1

    def case(name, frames, shown, outcomes):
        """`shown`: the turn the picture at the click had (the inputs before the press). `outcomes`: (cut, as
        frames), each OK (every node sent, the other game's list the same, the shown turn before the press and
        none in it), LOST (a node the local world plays is sent to nobody), MERGED (all sent, the same lists,
        but the shown turn is in the press's own node: not in the eye) or TWICE (two own nodes at one time)."""
        for as_frames, outcome in zip((False, True), outcomes):
            mode = "as frames" if as_frames else "cut"
            for align in range(4):
                local, sent, remote, refusals = run(data, align, frames, as_frames)
                where = f"{name} ({mode}, alignment {align})"
                expect(refusals == [], f"{where}: nothing refused ({refusals})")
                unsent = [n for n in local if (0xDD, *n) not in sent and (0xDC, *n) not in sent]
                times = [time for time, _ in local]
                if outcome == TWICE:
                    expect(len(set(times)) < len(times) and unsent and local != remote,
                           f"{where}: two own nodes at one time, one sent ({local} / {sent})")
                    continue
                if outcome == LOST:
                    expect(unsent and local != remote, f"{where}: a node nobody is sent ({local} / {sent})")
                    continue
                expect(unsent == [] and local == remote,
                       f"{where}: every node sent, the other game's the same ({local} / {sent} / {remote})")
                _, before, own_turn = shot_eye(local)
                if outcome == MERGED:
                    expect(before != shown and own_turn != 0,
                           f"{where}: the shown turn in the press's own node ({before}, {own_turn}; {local})")
                else:
                    expect(before == shown and own_turn == 0,
                           f"{where}: the shown turn before the press ({before} of {shown}, {own_turn}; {local})")
            print(f"  {name}, {mode}: {outcome}; nodes {local}, sent {[(hex(k), t, v) for k, t, v in sent]}")

    print(f"{label}:")
    a, b, c = 0.25, 0.125, 0.0625          # the frame before's turn, the turn to the shown look, the rest
    case("today's press frame (one input, the frame's turn in the press)",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_733, b, FIRE)])], a + b, (MERGED, MERGED))
    case("press off the grid, the frame before in its tick",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (OK, OK))
    case("press off the grid, the frame before in the tick before",
         [(57_699, [(57_699, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (LOST, OK))
    case("press off the grid, no rest of the turn",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE)])], a + b, (OK, OK))
    case("press on the grid", [(57_733, [(57_733, a, WALK)]),
                               (57_766, [(57_749, b, WALK), (57_750, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (MERGED, MERGED))
    case("press on the grid stamped a millisecond later",
         [(57_733, [(57_733, a, WALK)]), (57_766, [(57_749, b, WALK), (57_751, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (LOST, OK))
    case("turn on the grid, the press a millisecond after (two ticks)",
         [(57_733, [(57_733, a, WALK)]), (57_766, [(57_750, b, WALK), (57_751, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (LOST, OK))
    case("a frame over two ticks, the frame before's input waiting in the first",
         [(57_690, [(57_690, a, WALK)]), (57_790, [(57_704, b, WALK), (57_705, 0, FIRE), (57_790, c, FIRE)])],
         a + b, (LOST, OK))
    case("press a millisecond after the frame before, no turn piece",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_717, 0, FIRE), (57_733, c, FIRE)])], a, (OK, OK))
    case("a turn piece at the frame before's own time",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_716, b, WALK), (57_717, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (TWICE, TWICE))
    # a piece at or before the last world loaded (core+18FD4h): refused
    for align in range(4):
        local = Local(data, align, 57_700)
        local.frame(57_700)
        local.game.word(local.core + RESYNC, 57_729)
        results = [local.piece(57_729, b, WALK), local.piece(57_730, 0, FIRE), local.piece(57_733, c, FIRE)]
        local.frame(57_733)
        expect(results[0] == REFUSED and REFUSED not in results[1:],
               f"a piece at the last resync's time is refused, the later ones taken ({results})")
        expect(57_729 not in [t for t, _ in nodes(local)], f"and makes no node ({nodes(local)})")
    print(f"  a piece at the last world loaded (core+18FD4h): refused ({REFUSED}), no node; the later pieces taken")
    print(f"{label}: {checks} click-split cases passed")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    check(original, "the original")
    if "--original" in sys.argv:
        return
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(bytes(built), "the build")


if __name__ == "__main__":
    main()
