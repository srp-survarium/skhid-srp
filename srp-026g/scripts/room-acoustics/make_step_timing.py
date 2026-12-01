#!/usr/bin/env python3
"""Read the mounted 0.26g locomotion clips (after crouch-steps-2) and the retail 0.69d clips."""
import argparse
import json
from math import gcd
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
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


def sprint_beats(body, donor):
    # The native pose loops every 18 frames. Three six-frame callbacks on that
    # loop also visit every contact of the independent 24-frame sound loop.
    cycle = int(donor['frames'])
    right, left = donor['knots']
    if (body['frames'] != 18 or cycle != 24 or donor['domains'] != [1, 0]
            or left - right != cycle / 2 or right not in (1, 2)):
        raise ValueError(f'unexpected sprint timing: {body} / {donor}')
    spacing = gcd(int(body['frames']), cycle // 2)
    return dict(frames=body['frames'], channel='srp_sprint_beats',
                knots=list(range(int(right), int(body['frames']), spacing)), domains=[0, 1, 2])


def shared_strafe(body, rifle, pistol, before):
    # The 0.26 rifle and pistol tables select the same left / left_fire body.
    # Both use the same right contact. The two left contacts need a weapon-set filter.
    right, rifle_left = rifle['knots']
    pistol_right, pistol_left = pistol['knots']
    if (rifle['domains'] != [1, 0] or pistol['domains'] != [1, 0] or right != pistol_right
            or not rifle_left < pistol_left or rifle['frames'] != pistol['frames']):
        raise ValueError(f'unexpected left strafe tracks: {rifle} / {pistol}')
    common = dict(frames=rifle['frames'], knots=[right], domains=[1])
    edited = edit.movement_sound_track(body.read_bytes(), before, common)
    live_channels = edit.clip_parse(edited)[3]
    alternate = dict(name='srp_strafe_contact', type=2, knots=[rifle_left, pistol_left], domains=[3, 4])
    return common, {'from': live_channels, 'add': alternate}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--live', required=True, type=Path)
    parser.add_argument('--donor', required=True, type=Path)
    parser.add_argument('--out', type=Path, default=HERE.parent / 'content-edit/movement-sounds-069d.json')
    parser.add_argument('--variants-out', type=Path,
                        default=HERE.parent / 'content-edit/movement-strafe-069d.json')
    args = parser.parse_args()
    entries, variants = [], []
    for live, donor in loops():
        target = ROOT / (live + '.b-spline')
        source = ROOT / 'base/player/1st_view' / (donor + '.b-spline')
        before = sound_track(args.live / target, 16)
        after = sound_track(args.donor / source, 12, retail=True)
        if donor in ('run/left', 'run/left_fire'):
            pistol = ROOT / 'base/player/1st_view/run/pistol' / (donor.split('/')[-1] + '.b-spline')
            after, variant = shared_strafe(args.live / target, after,
                                            sound_track(args.donor / pistol, 12, retail=True), before)
            variants.append(dict(file=str(target), donors=[str(source), str(pistol)], **variant))
        elif '/sprint/' in live:
            after = sprint_beats(before, after)
        if before != after:
            entries.append(dict(file=str(target), donor=str(source), **{'from': before, 'to': after}))
    args.out.write_text(json.dumps({'_about': __doc__, 'movement_sound_track': entries}, indent=1) + '\n')
    args.variants_out.write_text(json.dumps({'_about': 'Weapon-specific left contacts on the shared 0.26g strafe clips.',
                                            'add_event_channel': variants}, indent=1) + '\n')
    print(f'{len(entries)} movement clips changed out of {len(list(loops()))}')


if __name__ == '__main__':
    main()
