#!/usr/bin/env python3
"""Read the mounted 0.26g locomotion clips (after crouch-steps-2) and the retail 0.69d clips."""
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
    """Each boot's contact in a loop, from the clip's own bone curves (root motion included): the
    first moment, on a tenth-of-a-frame grid, at which both its ankle and its toe are within 1 cm of
    their lowest heights in the loop. The native player_sound_events track with its knots there."""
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
        frame, = (times[i] for i in range(len(times)) if down[i] and not down[i - 1])
        events.append((frame, domain))
    events.sort()
    return dict(frames=frames, channel='player_sound_events', knots=[k for k, _ in events],
                domains=[d for _, d in events])


def shared_strafe(rifle, pistol):
    right, rifle_left = rifle['knots']
    pistol_right, pistol_left = pistol['knots']
    if (rifle['domains'] != [1, 0] or pistol['domains'] != [1, 0] or right != pistol_right
            or not right < rifle_left < pistol_left or rifle['frames'] != pistol['frames']):
        raise ValueError(f'unexpected left strafe tracks: {rifle} / {pistol}')
    return dict(frames=rifle['frames'], channel='srp_movement_audio',
                knots=[right, rifle_left, pistol_left], domains=[6, 3, 4])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--live', required=True, type=Path)
    parser.add_argument('--donor', required=True, type=Path)
    parser.add_argument('--out', type=Path, default=HERE.parent / 'content-edit/movement-sounds-069d.json')
    args = parser.parse_args()
    entries = []
    for live, donor in loops():
        target = ROOT / (live + '.b-spline')
        source = ROOT / 'base/player/1st_view' / (donor + '.b-spline')
        before = sound_track(args.live / target, 16)
        if '/sprint/' in live:
            # The sprint loops' contacts are the boots' own: the 24-frame retail
            # sound loop has no common beat with the 18-frame body.
            after = boot_contacts(args.live, target)
            if before != after:
                entries.append(dict(file=str(target), **{'from': before, 'to': after}))
            continue
        after = sound_track(args.donor / source, 12, retail=True)
        if donor in ('run/left', 'run/left_fire'):
            pistol = ROOT / 'base/player/1st_view/run/pistol' / (donor.split('/')[-1] + '.b-spline')
            after = shared_strafe(after, sound_track(args.donor / pistol, 12, retail=True))
        elif before != after:
            after = dict(after, channel='srp_movement_audio', domains=[5 + side for side in after['domains']])
        if before != after:
            entries.append(dict(file=str(target), donor=str(source), **{'from': before, 'to': after}))
    args.out.write_text(json.dumps({'_about': __doc__, 'movement_sound_track': entries}, indent=1) + '\n')
    print(f'{len(entries)} movement clips changed out of {len(list(loops()))}')


if __name__ == '__main__':
    main()
