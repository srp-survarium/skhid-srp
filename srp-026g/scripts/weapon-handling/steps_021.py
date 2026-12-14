#!/usr/bin/env python3
"""A 0.21 player's steps (docs/notes/weapon-handling-021.md, "A 0.21 player's steps"): the edit list
animation-set-steps-1.json over the 0.21 sets' first-person clips of pack animation-set-021.

    steps_021.py <pack folder> <live 0.26g tree> [--out <edit list>]

A player's simulation runs his set's first-person clips (the `_hud` entries): their
`player_sound_events` are his steps, which every game plays. Every moving clip of a 0.26 set steps.
Of the 0.21 sets' (0.21d's own clips), the runs and the sprints step on 0.21d's own contacts; these
do not, and get them here, from 0.21d's own clips:

- the crouched walks: 0.21d's has two knots of its pants rustle (domain 2) and no step. Each knot
  names the foot whose boot comes down nearest to it (handling.boots_down), so a 0.21 player's
  crouched walk steps where 0.21d's rustled, as a 0.26 player's crouched walk steps (crouch-steps-2);
- the fire clips of the runs and the crouched walks: none of 0.21d's has a contact. Each takes its
  move clip's (after the above): its body is the move clip's to 0 mm, its length and its intervals
  the same.

No knot of a clip moves (where a knot is, is part of how a player moves: room-acoustics.md); a fire
clip's new knots are its move clip's. The idles, the looks, the jumps and the clips 0.26g's sets
keep are not touched.
"""
import argparse
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import handling  # noqa: E402
from handling import ce, clips  # noqa: E402

STEPS = 'player_sound_events'
FEET = {'Left': 0, 'Right': 1}  # the step's domain (on_player_sound_event 0x2A64A2: 0 on_foot_step left, 1 right)
RUSTLE = 2                      # the pants' rustle (0x2A6580): no foot, no ground
GROUPS = ('stand', 'aimed_stand', 'crouch', 'aimed_crouch')
OUT = HERE.parent / 'content-edit' / 'animation-set-steps-1.json'
OWN = 'animations/single/weapons/srp_set_021/'
SETS = 'gameplay/items/weapons/common/'
SKELETON = 'animations/skeletons/scavengers_01.skeleton'


def first_view(config):
    """A set config's first-person clips, {group: [paths]}, the `resources/` prefix off."""
    arrays = {}
    for path, kind, value in ce.walk(config):
        m = re.fullmatch(r'/(\w+_hud)\[(\d+)\]', path)
        if m and kind == ce.T_STR:
            arrays.setdefault(m[1], []).append(value.decode().removeprefix('resources/'))
    return arrays


def moving(arrays):
    """Each moving slot's (move clip, fire clip): the four groups' directions 1..8, 6d and 6d + 1."""
    for group in GROUPS:
        slots = arrays[group + '_hud']
        for d in range(1, 9):
            yield slots[6 * d], slots[6 * d + 1]


def track(channels, name):
    found = [c for c in channels if c['name'] == name]
    if len(found) > 1:
        raise ValueError(f'two channels {name}')
    return found[0] if found else None


def step_feet(knots, down, length):
    """Each knot's foot (FEET): the one whose boot comes down nearest to it around the loop (`down`, per
    side the moments boots_down gives). A knot as near to both feet, or two knots on one foot, is no
    step of 0.21d's: refused."""
    def apart(a, b):
        d = abs(a - b) % length
        return min(d, length - d)

    feet = []
    for knot in knots:
        near = {side: min((apart(knot, t) for t in down[side]), default=None) for side in FEET}
        if None in near.values() or near['Left'] == near['Right']:
            raise ValueError(f'the knot {knot} is no foot\'s: {down}')
        feet.append(FEET[min(near, key=near.get)])
    if sorted(feet) != sorted(FEET.values()):
        raise ValueError(f'the knots {knots} are not one of each foot: {down}')
    return feet


def plan(move, fire, feet_of):
    """The edits of one slot: `move` and `fire` the two clips' channels ({path, channels, length}),
    `feet_of(path, knots)` the feet of a move clip's rustle knots. Returns (the move clip's steps, the
    edits: event_domains and add_event_channel entries)."""
    steps = track(move['channels'], STEPS)
    if steps is None or steps['type'] != 2:
        raise ValueError(f"{move['path']}: no steps of 0.21d's")
    edits = []
    if set(steps['domains']) == {RUSTLE}:
        domains = feet_of(move['path'], steps['knots'])
        edits.append(('event_domains', dict(file=move['path'], channel=STEPS, knots=steps['knots'],
                                            **{'from': steps['domains'], 'to': domains})))
        steps = dict(steps, domains=domains)
    elif not set(steps['domains']) <= set(FEET.values()):
        raise ValueError(f"{move['path']}: steps {steps['domains']} neither feet nor a rustle")
    if fire['path'] != move['path']:
        if track(fire['channels'], STEPS) is not None:
            raise ValueError(f"{fire['path']}: a fire clip with steps of its own")
        intervals = [track(c['channels'], ce.CLIP_INTERVALS) for c in (move, fire)]
        if fire['length'] != move['length'] or intervals[0] != intervals[1]:
            raise ValueError(f"{fire['path']}: not its move clip's length and intervals")
        edits.append(('add_event_channel', dict(file=fire['path'], **{'from': fire['channels']},
                                                add=dict(name=STEPS, type=2, knots=steps['knots'],
                                                         domains=steps['domains']))))
    return steps, edits


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('pack', type=Path)
    parser.add_argument('live', type=Path)
    parser.add_argument('--out', type=Path, default=OUT)
    args = parser.parse_args()
    files = args.pack / 'files'
    rig = None
    read = {}

    def clip(path):
        if path not in read:
            raw = (files / (path + '.b-spline')).read_bytes()
            _, _, tracks, channels, _ = ce.clip_parse(raw)
            read[path] = dict(path=path + '.b-spline', channels=channels, length=ce.clip_end(tracks), raw=raw)
        return read[path]

    feet = {}

    def feet_of(path, knots):
        if path not in feet:
            feet[path] = measured(path, knots)
        return feet[path]

    def measured(path, knots):
        nonlocal rig
        names = clips.parse_names((files / path.replace('.b-spline', '.bones_names')).read_bytes())
        if rig is None:
            rig = handling.Rig(names, clips.skeleton_parents((args.live / SKELETON).read_bytes()))
        motion = handling.Motion(read[path.removesuffix('.b-spline')]['raw'], names)
        down = handling.boots_down(rig, motion)
        stepped = step_feet(knots, down, motion.length)
        print('%s\tknots %s\tdown L %s R %s\tfeet %s' % (path.removeprefix(OWN), knots, down['Left'], down['Right'], stepped))
        return stepped

    edits = {}
    sets = sorted(p for p in (files / SETS).glob('*.user_animations'))
    if not sets:
        sys.exit(f'{args.pack}: no set')
    for set_file in sets:
        arrays = first_view(set_file.read_bytes())
        for move, fire in moving(arrays):
            if not (move.startswith(OWN) and fire.startswith(OWN)):
                raise ValueError(f'{set_file.name}: a moving slot of 0.26g\'s ({move}, {fire})')
            for kind, entry in plan(clip(move), clip(fire), feet_of)[1]:
                if edits.setdefault((kind, entry['file']), entry) != entry:
                    raise ValueError(f"{entry['file']}: two slots make it otherwise")
    out = {'_about': __doc__.split('\n\n')[0],
           'event_domains': [e for (k, _), e in sorted(edits.items()) if k == 'event_domains'],
           'add_event_channel': [e for (k, _), e in sorted(edits.items()) if k == 'add_event_channel']}
    args.out.write_text(json.dumps(out, indent=1) + '\n')
    print(f"{len(out['event_domains'])} crouched walks step, {len(out['add_event_channel'])} fire clips take their"
          f" move clip's steps, of {len(sets)} sets: {args.out}")


if __name__ == '__main__':
    main()
