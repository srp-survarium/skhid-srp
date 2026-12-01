#!/usr/bin/env python3
"""Each locomotion loop's step contacts where its boots come down, from the mounted 0.26g clips' own
curves (after crouch-steps-2); the retail 0.69d clips' only where those curves do not tell."""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / 'content-edit'), str(HERE.parent / 'battery-hit')]
import clips
import content_edit as edit

ROOT = Path('animations/single/weapons')
DIRECTIONS = ('forward', 'forward_left', 'forward_right', 'left', 'right',
              'backward', 'backward_left', 'backward_right')


def loops():
    for direction in DIRECTIONS:
        for aim in ('', 'aimed_'):
            yield f'ak/player/crouch/3rd_view/{aim}{direction}', f'crouch/{direction}'
        for name in (direction, 'aimed_' + direction, direction + '_fire'):
            yield f'ak/player/stand/3rd_view/run/{name}', f'run/{name}'
    for weapon, directory in [('ak', ''), ('tt33', 'pistol/')]:
        for suffix in ('', '_left', '_right'):
            yield f'{weapon}/player/stand/3rd_view/sprint/sprint{suffix}', f'run/{directory}sprint_forward{suffix}'


def sound_track(path, header, *, retail=False):
    _, _, tracks, channels, _ = edit.clip_parse(path.read_bytes(), event_header=header)
    channel, = (c for c in channels if c['name'] == 'player_sound_events' and c['type'] == 2)
    events = list(zip(channel['knots'], channel['domains'], strict=True))
    if retail:
        # The retail equipment effect never starts the domain-2 clothing sound
        # (0x2002B52B4). Clothing already plays inside the footstep composite.
        events = [(frame, domain) for frame, domain in events if domain != 2]
    knots, domains = zip(*events)
    return dict(frames=edit.clip_end(tracks), knots=list(knots), domains=list(domains))


def boot_contacts(live, clip):
    """Each boot's contact in a loop, from the clip's own bone curves (root motion included). Where
    both its ankle and its toe are within 1 cm of their lowest heights in the loop, on a
    tenth-of-a-frame grid, the longest stretch is the boot on the ground and its first moment the
    contact. None when a foot's longest stretch is not twice its next: the toe scuffs the ground in
    the swing as low as it stands, and the curves do not tell."""
    data = (live / clip).read_bytes()
    names = clips.parse_names((live / clip.with_suffix('.bones_names')).read_bytes())
    parents = clips.skeleton_parents((live / 'animations/skeletons/scavengers_01.skeleton').read_bytes())
    channels = clips.parse_clip(data)[0]
    frames = clips.clip_end(channels)
    times = [i / 10 for i in range(round(frames * 10))]
    poses = [clips.world_pose(clips.local_pose(channels, names, t), parents, names) for t in times]
    events = []
    for domain, side in ((0, 'Left'), (1, 'Right')):
        heights = [np.array([pose[side + bone][1][1] for pose in poses]) for bone in ('Foot', 'Toe')]
        down = np.maximum(*(h - h.min() for h in heights)) <= 0.01
        n = len(times)
        stretches = []
        for i in range(n):
            if down[i] and not down[i - 1]:
                length = 1
                while length < n and down[(i + length) % n]:
                    length += 1
                stretches.append((length, times[i]))
        stretches.sort(reverse=True)
        if len(stretches) > 1 and stretches[1][0] * 2 > stretches[0][0]:
            return None
        events.append((stretches[0][1], domain))
    events.sort()
    return dict(frames=frames, channel='player_sound_events', knots=[k for k, _ in events],
                domains=[d for _, d in events])


def settled(native, contacts):
    """Each native contact is its foot's, at most a frame after the boot comes down."""
    down = dict(zip(contacts['domains'], contacts['knots']))
    return sorted(native['domains']) == [0, 1] and all(
        (knot - down[foot]) % native['frames'] <= 1 for knot, foot in zip(native['knots'], native['domains']))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--live', required=True, type=Path)
    parser.add_argument('--donor', required=True, type=Path)
    parser.add_argument('--out', type=Path, default=HERE.parent / 'content-edit/movement-sounds-069d.json')
    args = parser.parse_args()
    entries = []
    for live, donor in loops():
        target = ROOT / (live + '.b-spline')
        before = sound_track(args.live / target, 16)
        after = boot_contacts(args.live, target)
        if after is None:
            # The retail clip's contacts (what #3019 played), on the clip's own channel.
            retail = sound_track(args.donor / ROOT / 'base/player/1st_view' / (donor + '.b-spline'), 12, retail=True)
            if retail['frames'] != before['frames']:
                raise ValueError(f'{live}: the retail loop is {retail["frames"]} frames, not {before["frames"]}')
            after = dict(retail, channel='player_sound_events')
        elif settled(before, after):
            continue
        if dict(after, channel=None) != dict(before, channel=None):
            entries.append(dict(file=str(target), **{'from': before, 'to': after}))
    args.out.write_text(json.dumps({'_about': __doc__, 'movement_sound_track': entries}, indent=1) + '\n')
    print(f'{len(entries)} movement clips changed out of {len(list(loops()))}')


if __name__ == '__main__':
    main()
