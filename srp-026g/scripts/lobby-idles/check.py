"""Rebuild from both sources, then check the cooked 0.26g files."""
import bisect
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_pack as m
import clips
import contact
import event_check
import stance
import content_edit as ce


def sample(channel, time):
    # Evaluate just the span containing time, including the last frame.
    i = min(len(channel.knots) - 2, bisect.bisect_right(channel.knots, time) - 1)
    a, b, c, d = channel.coefficients(i)
    t = time - channel.knots[i]
    return a + t * (b + t * (c + t * d))


def check_steps(channels, bones, parents, start, end, donor):
    def feet(t):
        local = {}
        for bone in stance.BONES:
            v = [sample(c, t) for c in channels[bones.index(bone)][:6]]
            local[bone] = clips.rotation(v[3:]), np.array(v[:3])
        world = clips.world_pose(local, parents, stance.BONES)
        return np.array([world[n][1] for n in ('LeftFoot', 'RightFoot', 'LeftToe', 'RightToe')])

    neutral = feet(0)
    for at in (start, end - m.BLEND):
        step = np.array([feet(at + t / 2) for t in range(m.BLEND * 2 + 1)])
        assert np.max(np.linalg.norm(step - neutral, axis=2)) < .002, (at, step - neutral)
    # A real step within a motion must keep its size and its timing.
    source = stance.channels(donor)

    def ankles(t):
        _, pose = stance.pose(source, parents, t)
        return np.array([pose[name][1] for name in ('LeftFoot', 'RightFoot')])

    first = ankles(0)
    for t in range(int(donor.end) + 1):
        moved = feet(start + m.BLEND + t)[:2] - neutral[:2]
        error = np.linalg.norm(moved - (ankles(t) - first), axis=1)
        assert np.max(error) < .0001, (t, error)


def check_clips(base, donor, files, exe):
    iterator = event_check.engine(exe)
    parents = clips.skeleton_parents((base / m.RIG).read_bytes())
    copies = set()
    for folder, slot, group, number, order in m.slots():
        path = m.stock(folder, slot)
        old = m.read(base / path)
        data = (files / path).read_bytes()
        channels, kind = clips.parse_clip(data)
        _, _, raw, events, _ = ce.clip_parse(data)
        assert kind == 0 and len(channels) == len(old.bones)
        if slot == 'loby_6':
            copies.add(m.digest(raw))
        duration = clips.clip_end(channels)
        pause = m.pause_frames(group, slot)
        assert 240 <= pause <= 450
        if group == 'rifle' and slot in ('loby', 'loby_3'):
            assert pause == old.end
        event_check.check_events(iterator, path, events, duration)
        for bone, axes in zip(old.bones, channels):
            for i, c in enumerate(axes):
                assert c.knots == sorted(c.knots) and c.knots[-1] == duration
                assert len(c.knots) == len(c.points) and all(map(math.isfinite, c.points))
                assert c.knots[4] >= pause and len(set(c.points[:4])) == 1, (path, bone, i)
                assert abs(sample(c, pause) - sample(c, 0)) < 1e-5, (path, bone, i)
                if bone in m.INDEX and 3 <= i < 6:
                    limit = .5 if bone == 'RightIndex1' else .25
                    assert max(map(abs, c.points[:-1])) < limit, (path, bone, i)
                if group != 'heavy':
                    delta = sample(c, duration) - sample(c, 0)
                    if 3 <= i < 6:
                        delta = math.remainder(delta, math.tau)
                    assert abs(delta) < .001, (path, bone, i, delta)
        if group == 'heavy':
            assert events == old.events and duration == pause + old.end
            for i, track in enumerate(ce._spline_tracks(raw)):
                if old.bones[i // 9] not in m.INDEX:
                    source = clips.Channel(*old.tracks[i])
                    for t in (0, old.end * .37, old.end * .8, old.end):
                        assert abs(sample(clips.Channel(*track), pause + t) - sample(source, t)) < 1e-5
            continue
        new = m.read(donor / m.DONOR / f'lobby_{group}_{number:02}.b-spline', donor=True)
        end = new.end + 2 * m.BLEND
        start = pause + (old.end if order == m.Order.OLD_FIRST else 0)
        assert duration == pause + end + (old.end if 'old' in order.value else 0)
        check_steps(channels, old.bones, parents, start, start + end, new)
        # Compare actual poses inside each motion, independently of its slot.
        parts = [(new, start + m.BLEND)]
        if 'old' in order.value:
            parts.append((old, pause + (end if order == m.Order.NEW_FIRST else 0)))
        for source, at in parts:
            for name in ('Head', 'LeftHand', 'RightHand', 'Weapon'):
                i = old.bones.index(name)
                for j in range(3, 6):
                    c = clips.Channel(*source.tracks[9 * i + j])
                    for t in (0, source.end * .37, source.end * .8, source.end):
                        diff = sample(c, t) - sample(channels[i][j], at + t)
                        assert abs(math.remainder(diff, math.tau)) < 1e-4, (path, name, t)
            for event in source.events:
                out = next(e for e in events if e['name'] == event['name'])
                assert out['knots'] == sorted(set(out['knots'])) and out['knots'][0] == 1
                for t, value in zip(event['knots'], event['domains']):
                    index = bisect.bisect_right(out['knots'], max(1, at + t)) - 1
                    assert out['domains'][index] == value, (path, event, out)
    assert len(copies) == 1, 'carry across equipment changes requires identical motion data'


def check_model(original, data, folder, glove):
    before, after = m.locators(original), m.locators(data)
    # Apart from extra records and the three index poses every value,
    # including shared vector payloads and in-match poses, must survive.
    current = {key: (kind, v) for key, kind, v in ce.walk(data)}
    skip = set()
    for i, entry in enumerate(ce.children(original, ce.find(original, 'locators'))):
        name = ce.value_of(original, ce.find(original, 'name', entry))
        if name in {n + '_lobby' for n in m.INDEX}:
            skip.update(f'/locators[{i}]/{k}' for k in ('rotation', 'position'))
    for key, kind, value in ce.walk(original):
        if key != '/locators' and key not in skip:
            assert current[key] == (kind, value), key
    for name in before:
        if name.endswith('_idle') and name[:-5] not in m.INDEX:
            dest = name[:-5] + '_lobby'
            assert after[dest] == before.get(dest, before[name])
    a, b, c = [after[n + '_lobby'] for n in m.INDEX]
    assert a['position'] == before.get('RightIndex1_lobby', before['RightIndex1_idle'])['position']
    for parent, child, length in [(a, b, .0395365), (b, c, .0296522)]:
        expected = np.array(parent['position']) - length * clips.rotation(parent['rotation'])[0]
        assert np.linalg.norm(expected - child['position']) < 1e-6
    tip = np.array(c['position']) - .024 * clips.rotation(c['rotation'])[0]
    assert a['position'][2] - tip[2] > .074 and tip[0] < -.009, (folder, tip)
    joints = [(np.array(x['position']), clips.rotation(x['rotation'])) for x in (a, b, c)]
    # Measure curl in the parent frame so wrist orientation and the
    # finger's overall direction don't count against the relaxed bend.
    bends = [math.degrees(clips.euler(child @ parent.T)[2])
             for (_, parent), (_, child) in zip(joints, joints[1:])]
    assert all(8 < angle < 16 for angle in bends) and 20 < sum(bends) < 27, (folder, bends)
    gap = contact.gap(contact.surface(folder, clips.rotation), contact.skin(glove, joints))
    assert -.0013 < gap < -.0007, (folder, gap)


# The version built from weapon-modules@51, which the later ones are made over (make_pack.py OVER).
FIVE = '299a38fa021334337652d4b31a9ef277f6aef9bc7f6b6b09c98bb071b71587de'


def main(work, packs, out):
    manifest = (m.RELEASE / 'content.tsv').read_text().splitlines()
    rows = {name: sha for kind, name, sha, *_ in (line.split('\t') for line in manifest
                                                  if line.startswith('pack\t'))}
    # Rebuild from the authoring inputs. Later module packs can reuse
    # the fit while their bodies match the replacement preconditions.
    modules = packs / 'weapon-modules-51'
    base, donor = work / 'base', work / 'donor069/overlay'
    sha = m.pack(base, donor, modules, out)
    assert sha == FIVE, sha
    check_clips(base, donor, out / 'files', work.parent / 'function-map/inputs/026g/survarium.exe')
    glove = contact.glove(base / m.GLOVE, clips.rotation, m.INDEX)
    paths = sorted((out / 'files').glob(m.MODELS))
    for file in paths:
        source = modules / 'files' / file.relative_to(out / 'files')
        check_model(source.read_bytes(), file.read_bytes(), source.parent.parent, glove)
    # each later version over the one before, for its weapon-modules version
    previous, version = out, '5'
    for version, (folder, _) in m.OVER.items():
        made_out = out.with_name(f'{out.name}-{version}')
        sha, made = m.over(previous, base, packs / folder, made_out, version)
        for path in made + [Path(p) for p in m.OVER[version][1]]:
            source = packs / folder / 'files' / path
            check_model(source.read_bytes(), (made_out / 'files' / path).read_bytes(), source.parent.parent, glove)
        previous = made_out
    assert sha == rows[f'lobby-idles-069@{version}'], sha
    print(f'Validated {len(list(m.slots()))} previews and {len(paths)} model poses, versions over them to {version}')


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:]))
