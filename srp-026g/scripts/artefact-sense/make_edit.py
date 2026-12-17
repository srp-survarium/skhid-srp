#!/usr/bin/env python3
"""make_edit.py: write content-edit/artefact-sense-1.json, what Sense of nature (503) and Gifts of
Nature (514) play (docs/notes/artefact-skills.md, "Sense of nature" and "Gifts of Nature").

usage: python3 -I make_edit.py <live folder> [--check]

<live folder>  the live files at their game paths (srp-game-data get over the stock resources.db
               and every offered patch): STOCK below. No patch carries them: they are stock 0.26g's.
--check        write nothing; say whether the edit list in the tree is what this makes.

An anomaly's artefact is born with its config's object/particle_on_spawn and sound_on_spawn, which
every game plays at its container when its client sees it appear (update_client_state, the
transition into state 1): fx/artifacts/emergence_<kind> (a 5 m point light, rays, rising sparks, a
smoke and a heat haze, about 5 s) and artefacts/artefact_appear_default (heard to 25 m). The edit
list copies them, and exe patch 111 plays the copies on the skilled player's own game only:

- fx/artifacts/sense_of_nature_<kind>: the birth SENSE times as large, played beside the stock one
  at a birth (Sense of nature): every particle's size and speed, every domain's place and extent,
  the turbulence and the light's radius times SENSE; times, rates and colours the stock's;
- fx/artifacts/gifts_of_nature_<kind>: the birth a little weaker, played on every waiting artefact
  every 12 s (Gifts of Nature): what each emitter makes times GLIMMER (its rate; an emitter that
  only bursts, whose count the edit list cannot reach (its key is `Burst[0]`), its particles' size),
  the light's intensity times GLIMMER and its shadows off;
- artefacts/artefact_appear_sense: the birth's sound heard to 75 m (Sense of nature): the stock
  composite with its close and far parts' distances, and its samples' spl preset (artefact_sense:
  artefact_appear's two curves stretched), SENSE times as far; the samples byte for byte.
"""
import importlib.util
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'content-edit', 'artefact-sense-1.json')
spec = importlib.util.spec_from_file_location('glow', os.path.join(HERE, '..', 'artefact-glow', 'make_pack.py'))
glow = importlib.util.module_from_spec(spec)
spec.loader.exec_module(glow)
T_NAMED, T_BOOL, T_INT, T_FLOAT, T_STR = glow.T_NAMED, glow.T_BOOL, glow.T_INT, glow.T_FLOAT, glow.T_STR

# The stock birth particles by their kinds' names in their paths: Spring's (the Coil's too), Larkspur's
# (zhivokost; the Rattle's too) and Onyx's.
KINDS = ('spring', 'zhivokost_single', 'onix')
SENSE = 3.0                             # Sense of nature: the birth three times as large and as far
GLIMMER = 0.7                           # Gifts of Nature: the birth a little weaker
STOCK_PARTICLE = 'particles/fx/artifacts/emergence_%s.particle'
SENSE_PARTICLE = 'particles/fx/artifacts/sense_of_nature_%s.particle'
GLIMMER_PARTICLE = 'particles/fx/artifacts/gifts_of_nature_%s.particle'
STOCK_SPL = 'sounds/spl/artefact_appear.spl'
SENSE_SPL = 'sounds/spl/artefact_sense.spl'
STOCK_COMPOSITE = 'sounds/composite/artefacts/artefact_appear_default.composite_sound'
SENSE_COMPOSITE = 'sounds/composite/artefacts/artefact_appear_sense.composite_sound'
SAMPLES = ('artefact_appear_01', 'artefact_appear_02', 'artefact_appear_distant_01', 'artefact_appear_distant_02')
STOCK = [STOCK_PARTICLE % kind for kind in KINDS] + [STOCK_SPL, STOCK_COMPOSITE]
# A curve's key: its point and both tangents, (x, y) each.
KEY_POINTS = ('position', 'left_tangent', 'right_tangent')
# Actions whose curves are a particle's size or speed (Sense: times SENSE).
SPATIAL_CURVES = {'particle_action_initial_size_type': 'InitSize', 'particle_action_initial_velocity_type': 'InitVelocity'}
LIGHT = 'particle_action_light_type'
SIZE = 'particle_action_initial_size_type'
TURBULENCE = 'particle_action_turbulence_type'


def f32(raw):
    return struct.unpack('<f', struct.pack('<I', raw & 0xffffffff))[0]


def number(value):
    t, data = value
    if t == T_FLOAT:
        return f32(data)
    if t == T_INT:
        return struct.unpack('<i', struct.pack('<I', data & 0xffffffff))[0]
    raise TypeError('not a number')


def tidy(x):
    """`x` to seven significant digits, as an f32 holds it (an integer stays one)."""
    return float('%.7g' % x)


def scaled(value, by):
    """`value` times `by`; a value not scaled stays exactly as it is."""
    return value if by == 1.0 else tidy(value * by)


def kids(value):
    return dict(value[1]) if value[0] == T_NAMED else {}


def curve_points(path, value, scale_x, scale_y):
    """set_vector edits: every curve key's point and tangents under `value`, x times scale_x and
    y times scale_y."""
    out = []
    for name, child in kids(value).items():
        at = path + '/' + name
        if name in KEY_POINTS and child[0] == 6:
            old = list(child[1])
            new = [scaled(old[0], scale_x), scaled(old[1], scale_y)]
            if new != old:
                out.append({'path': at, 'from': old, 'to': new})
        elif child[0] == T_NAMED:
            out += curve_points(at, child, scale_x, scale_y)
    return out


def emitters(tree):
    """(path, emitter) of each emitter of the particle's LOD 0."""
    lod = kids(tree)['LOD 0']
    return [('LOD 0/children/' + guid, emitter) for guid, emitter in kids(kids(lod)['children']).items()]


def actions(path, emitter):
    """(path, its entity type, its properties) of each action of an emitter."""
    out = []
    for guid, action in kids(kids(emitter)['children']).items():
        at = path + '/children/' + guid
        out.append((at, kids(action)['particle_entity_type'][1], kids(action)['properties']))
    return out


def sense_edits(tree):
    """Sense of nature: the birth SENSE times as large (set, set_vector)."""
    numbers, vectors = [], []
    for path, emitter in emitters(tree):
        for at, kind, properties in actions(path, emitter):
            props = kids(properties)
            if kind in SPATIAL_CURVES:
                name = SPATIAL_CURVES[kind]
                vectors += curve_points(at + '/properties/' + name, props[name], 1.0, SENSE)
            if kind == LIGHT:
                vectors += curve_points(at + '/properties/Radius', props['Radius'], 1.0, SENSE)
            if kind == TURBULENCE:
                old = number(props['Magnitude'])
                numbers.append({'path': at + '/properties/Magnitude', 'from': old, 'to': tidy(old * SENSE)})
            for name in ('Translate', 'Scale'):
                if kind != TURBULENCE and name in props and props[name][0] == 7:
                    old = list(props[name][1])
                    new = [scaled(v, SENSE) for v in old]
                    if new != old:
                        vectors.append({'path': at + '/properties/' + name, 'from': old, 'to': new})
    return numbers, vectors


def key_values(value):
    """The y of every curve key's point under `value`."""
    out = []
    for name, child in kids(value).items():
        if name == 'position' and child[0] == 6:
            out.append(child[1][1])
        elif child[0] == T_NAMED:
            out += key_values(child)
    return out


def positive_rate(properties):
    """Whether an emitter's Rate curve rises above 0 anywhere (it emits by its rate, not only bursts)."""
    rate = kids(properties).get('Rate')
    return rate is not None and any(y > 0 for y in key_values(rate))


def glimmer_edits(tree):
    """Gifts of Nature: the birth GLIMMER as strong (set_vector, set_bool)."""
    vectors, bools = [], []
    for path, emitter in emitters(tree):
        properties = kids(emitter)['properties']
        rated = positive_rate(properties)
        if rated:
            vectors += curve_points(path + '/properties/Rate', kids(properties)['Rate'], 1.0, GLIMMER)
        for at, kind, props in actions(path, emitter):
            props = kids(props)
            if kind == LIGHT:
                vectors += curve_points(at + '/properties/Intensity', props['Intensity'], 1.0, GLIMMER)
                if props['EnableShadows'] == (T_BOOL, 1):
                    bools.append({'path': at + '/properties/EnableShadows', 'from': True, 'to': False})
            elif kind == SIZE and not rated:
                vectors += curve_points(at + '/properties/InitSize', props['InitSize'], 1.0, GLIMMER)
    return vectors, bools


def spl_edits(tree):
    """The preset's curves (volume and spl by the distance, x) SENSE times as far."""
    out = []
    for name in ('volume', 'spl'):
        out += curve_points(name, kids(tree)[name], SENSE, 1.0)
    return out


def composite_edits(tree):
    """The composite's parts' distances SENSE times as far."""
    out = []
    for index, item in enumerate(tree_items(tree)):
        for name in ('min_distance', 'max_distance'):
            value = kids(item)[name]
            old = number(value)
            new = tidy(old * SENSE)
            if old:
                # an int stays one (a whole number of metres), a float one
                out.append({'path': 'composite_sound/sound_items[%d]/%s' % (index, name), 'from': old,
                            'to': int(new) if value[0] == T_INT else new})
    return out


def tree_items(tree):
    return kids(kids(tree)['composite_sound'])['sound_items'][1]


def make(live):
    def read(path):
        with open(os.path.join(live, path), 'rb') as f:
            return glow.parse(f.read())

    edits = {'_about': ABOUT, 'copy': [], 'replace_string': [], 'set': [], 'set_vector': [], 'set_bool': []}
    for kind in KINDS:
        stock = read(STOCK_PARTICLE % kind)
        for target in (SENSE_PARTICLE % kind, GLIMMER_PARTICLE % kind):
            edits['copy'].append({'files': STOCK_PARTICLE % kind, 'from': STOCK_PARTICLE % kind, 'to': target})
        numbers, vectors = sense_edits(stock)
        edits['set'] += [dict(file=SENSE_PARTICLE % kind, **e) for e in numbers]
        edits['set_vector'] += [dict(file=SENSE_PARTICLE % kind, **e) for e in vectors]
        vectors, bools = glimmer_edits(stock)
        edits['set_vector'] += [dict(file=GLIMMER_PARTICLE % kind, **e) for e in vectors]
        edits['set_bool'] += [dict(file=GLIMMER_PARTICLE % kind, **e) for e in bools]
    # The sound: its samples, their collections and the composite, each a copy naming the next.
    edits['copy'] += [
        {'files': 'sounds/single/artefacts/default/artefact_appear_*', 'from': 'sounds/single/artefacts/default/',
         'to': 'sounds/single/artefacts/sense/'},
        {'files': 'sounds/collections/artefacts/default_appear/*', 'from': 'sounds/collections/artefacts/default_appear/',
         'to': 'sounds/collections/artefacts/sense_appear/'},
        {'files': STOCK_COMPOSITE, 'from': STOCK_COMPOSITE, 'to': SENSE_COMPOSITE},
        {'files': STOCK_SPL, 'from': STOCK_SPL, 'to': SENSE_SPL},
    ]
    edits['replace_string'] += [
        {'files': 'sounds/single/artefacts/sense/*.raw_options', 'from': 'artefact_appear', 'to': 'artefact_sense'},
    ] + [
        {'files': 'sounds/collections/artefacts/sense_appear/*', 'from': 'artefacts/default/' + sample,
         'to': 'artefacts/sense/' + sample} for sample in SAMPLES
    ] + [
        {'files': SENSE_COMPOSITE, 'from': 'artefacts/default_appear/artefact_appear_' + part,
         'to': 'artefacts/sense_appear/artefact_appear_' + part} for part in ('close', 'far')
    ]
    edits['set'] += [dict(file=SENSE_COMPOSITE, **e) for e in composite_edits(read(STOCK_COMPOSITE))]
    edits['set_vector'] += [dict(file=SENSE_SPL, **e) for e in spl_edits(read(STOCK_SPL))]
    return {k: v for k, v in edits.items() if v}


ABOUT = ("Sense of nature (503) and Gifts of Nature (514), the artefact tree (docs/notes/artefact-skills.md): "
         "copies of an anomaly artefact's birth that exe patch 111 plays on the skilled player's own game only. "
         "fx/artifacts/sense_of_nature_<kind>: the stock birth (emergence_<kind>, its config's particle_on_spawn) "
         "three times as large: every particle's size and speed, every domain's place and extent, the turbulence and "
         "the light's radius x3. fx/artifacts/gifts_of_nature_<kind>: the stock birth a little weaker, x0.7: each "
         "emitter's rate (an emitter that only bursts: its particles' size; a burst's count has no path), the light's "
         "intensity, and the light without shadows. artefacts/artefact_appear_sense: the birth's sound "
         "(artefact_appear_default) heard to 75 m: its close and far parts' distances x3, its samples (byte for byte) "
         "with the spl preset artefact_sense (artefact_appear's volume and spl curves stretched x3). Live = stock 0.26g "
         "(no patch carries these files). Made by srp-026g/scripts/artefact-sense/make_edit.py.")


def text_of(edits):
    """The edit list's JSON, an edit a line (455 of them)."""
    lines = []
    for key, value in edits.items():
        if isinstance(value, list):
            items = ',\n'.join('  ' + json.dumps(e, ensure_ascii=False) for e in value)
            lines.append(' %s: [\n%s\n ]' % (json.dumps(key), items))
        else:
            lines.append(' %s: %s' % (json.dumps(key), json.dumps(value, ensure_ascii=False)))
    return '{\n' + ',\n'.join(lines) + '\n}\n'


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    if len(args) != 1:
        sys.exit(__doc__)
    text = text_of(make(args[0]))
    if '--check' in sys.argv:
        with open(OUT, encoding='utf-8') as f:
            sys.exit(0 if f.read() == text else '%s is not what make_edit.py makes' % OUT)
    with open(OUT, 'w', encoding='utf-8') as f:
        f.write(text)
    made = json.loads(text)
    print(OUT, ', '.join('%d %s' % (len(made[k]), k) for k in made if k != '_about'))


if __name__ == '__main__':
    main()
