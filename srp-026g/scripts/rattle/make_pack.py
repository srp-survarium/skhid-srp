#!/usr/bin/env python3
"""make_pack.py: the content pack of the Rattle (0.20e's artefact_rattle, items_dict 759).

usage: python3 -I make_pack.py --stock <folder> --donor <folder> --out <packs folder>/rattle-<version>

--stock  0.26g's files the pack is made from, at their game paths (`vostok-port extract --db
         <0.26g resources.db> --path <path> --output <folder>/<path>`, or `srp-game-data get` of
         the stock db and the base rows' patches): every `stock/` path of inputs.sha256.
--donor  0.20e's files, at their game paths (`vostok-port extract --db <0.20e resources.db>
         --path <path> --output <folder>/<path>`): every `donor/` path of inputs.sha256.
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
         manifest's `pack` row (release/content.tsv).

Every input is checked against inputs.sha256. What the pack holds (docs/notes/rattle.md):
- items_dict row 759 (artefact_rattle, category 12, a stack, base cost 0, as Spring's 74);
- gameplay/items/artefacts/artefact_rattle.options: 0.20e's file, which exe patch 59 (the Rattle's
  artefact_rattle_core) reads, made 0.26g's (CONFIG below): the duration under data/active, the
  passive its carrier's steps heard 15 % less far (@7: srp_quiet_steps_modifier, which exe patch
  259 adds to his kit's; @4 to @6 0.20e's step volume 0.5), the active's sound factors (@4: 0.20e's
  own third-person step volume 0, for the carrier too, and its shots 0; 0.20e's first-person keys
  and its passive's dropped), cooldown 40 s,
  amount -1 (0.20e's 1 would use it up at its first active's end: artefact_base::decrement_amount
  0x313530), 0.26g's lobby cell [21, 1], Lifebone's spawn particle (0.20e's fx/explosions/grenate
  is not in 0.26g), spawn_sec 0.26g's Spring's (1, an int as every 0.26g artefact's; 0.20e's 0.5
  is a float, which release/build-content's value-type check refuses at that path: @2); its effect
  0.20e's name artefact_rattle, made here (@3);
- the active's glow (@8), a faint cool grey at 65% of the original particle rate in both views,
  before the normal wear scaling. The particle fx/artifacts/human_rattle is 0.26g's
  human_zhivokost with its materials' copies (GLOW_MATERIALS: up_green, stroke_scroll_green and
  rays_green, their constant_emissive MIST in place of green, alpha kept) and its point light's
  colour (LightColor and its data source) MIST. The green is the materials' constant_emissive (the
  particles' ColorLife is white; 0.26g's plain up, stroke_scroll and rays give the same textures an
  orange one): the copies change that colour alone. Lifebone keeps its green;
- that glow as Onyx, Spring and Lifebone have theirs (@6: until then the carrier saw none of his own,
  the owner, 2026-12-13): the artefact-glow pack's maker makes it of 0.26g's effect_artefact_lifebone
  playing human_rattle (0.20e's effect_artefact_rattle was Lifebone's particle too), as it makes each
  kind's of its stock effect (../artefact-glow/make_pack.py kind_glow): effect_artefact_rattle a
  composite of that effect (no `view`: what everyone else sees) and a first-person twin (`view` 0)
  playing human_rattle_fp (Head, Face and Neck off), and a worn copy's
  effect_artefact_rattle_wear_<tier>, the same at each tier's share of the emission (exe patch 109
  plays the tier of the copy's power);
- the model item/artefacts/artefact_pogremushka: 0.20e's files (0.26g's model format: 0.20e's and
  0.26g's Spring are byte for byte the same), its settings' LOD switching Spring's in 0.26g
  (200, 300, 400; 0.20e said default). Its materials item/artefacts_02 and
  item/artefacts_pogremushka and texture item/artefacts/arttfacts02 are 0.26g's own. No collision:
  0.26g's Spring and Onyx have none either (an artefact is taken through its anomaly's container);
- the client localization tables provide all names and hints.
"""
import argparse
import copy
import hashlib
import importlib.util
import json
import struct
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

# the artefact-glow pack's maker: what makes a kind's glow of its particle effect (kind_glow)
_spec = importlib.util.spec_from_file_location('artefact_glow', HERE.parent / 'artefact-glow' / 'make_pack.py')
artefact_glow = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(artefact_glow)

PACK_ID = 'rattle'
VERSION = '8'
DICT_ID = 759
CONFIG = 'gameplay/items/artefacts/artefact_rattle.options'
MODEL = 'models/item/artefacts/artefact_pogremushka.model/'
SETTINGS = MODEL + 'settings'
# 0.20e's own third-person step volumes, carried and active (rattle.md, @4)
RETAIL_STEPS = {'passive': 0.5, 'active': 0}
# Carried (@7; the owner, 2026-12-14: "-15% not sound but length"): its carrier's steps are heard
# 15 % less far, the boots' quiet steps' key, which exe patch 259 adds to his kit's sum. Active
# (10 s, cooldown 40 s): his steps (0.20e's 0) and shots silent (the owner, 2026-10-25: an active
# Rattle dampens 100 %), for the carrier himself too (the owner, 2026-10-24).
PASSIVE = {'srp_quiet_steps_modifier': 0.15}
ACTIVE = {'duration': 10, 'steps_sound_volume_3rd_person': RETAIL_STEPS['active'], 'shots_sound_volume_3rd_person': 0}
COOLDOWN_SEC = 40
ICON = [21, 1]
# 0.20e's spawn particle 0.26g has not
SPAWN_PARTICLE = ('fx/explosions/grenate', 'fx/artifacts/emergence_zhivokost_single')
# The active's glow: 0.20e's effect name, made of 0.26g's Lifebone's effect and particle in MIST
EFFECT = 'artefact_rattle'
LIFEBONE_EFFECT = 'gameplay/effects/effect_artefact_lifebone.options'
GLOW_PARTICLE = ('fx/artifacts/human_zhivokost', 'fx/artifacts/human_rattle')
GLOW_MATERIALS = {'fx/artifacts/up_green': 'fx/artifacts/up_rattle',
                  'fx/artifacts/stroke_scroll_green': 'fx/artifacts/stroke_scroll_rattle',
                  'fx/artifacts/rays_green': 'fx/artifacts/rays_rattle'}
# A cooler grey with less than half the previous emissive luminance.
# Thin the particles before making either view and the worn variants.
MIST = (0.26, 0.27, 0.28)
MIST_DENSITY = 0.65
# 0.26g's Spring's LOD switching (its 0.20e settings said default_params true, as the Rattle's)
LOD_SWITCHING = {'default_params': False, 'type': 0, 'param0': 200, 'param1': 300, 'param2': 400}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


class Folder:
    """Files at their game paths, checked against inputs.sha256."""

    def __init__(self, root, sums, what):
        self.root, self.sums, self.what = Path(root), sums, what

    def read(self, path):
        want = self.sums.get(f'{self.what}/{path}')
        if want is None:
            sys.exit(f'inputs.sha256 has no {self.what}/{path}')
        file = self.root / path
        if not file.is_file():
            sys.exit(f'{self.what}: no {path} in {self.root}')
        data = file.read_bytes()
        if sha256(data) != want:
            sys.exit(f'{self.what}: {path} is not the file this pack is made of (sha256 {want})')
        return data


def rattle_config(donor, spring):
    """0.20e's artefact_rattle.options as exe patch 59 reads it, 0.26g's way (the docstring)."""
    data = donor['data']
    want = {'type': 8, 'amount': 1, 'cooldown_sec': 0, 'duration': 10, 'effect': EFFECT,
            'pickup_hint': 'st_rattle_pickup_hint', 'activation_hint': 'st_rattle_activation_hint'}
    for key, value in want.items():
        if data.get(key) != value:
            sys.exit(f'donor {CONFIG}: data/{key} is {data.get(key)!r}, not {value!r}')
    if set(data['passive']) != {'steps_sound_volume_3rd_person', 'steps_sound_volume_1st_person'} \
            or set(data['active']) != {'steps_sound_volume_3rd_person', 'steps_sound_volume_1st_person'}:
        sys.exit(f'donor {CONFIG}: its passive and active are not the four step volumes')
    for part, value in RETAIL_STEPS.items():
        if data[part]['steps_sound_volume_3rd_person'] != value:
            sys.exit(f'donor {CONFIG}: data/{part}/steps_sound_volume_3rd_person is not 0.20e\'s {value}')
    if donor['object']['model'] != 'item/artefacts/artefact_pogremushka' \
            or donor['object']['particle_on_spawn'] != SPAWN_PARTICLE[0] or donor['ui_desc']['icon'] != 19 \
            or donor['parameters'] != {'weight': bcw.loads(bcw.dump({'w': 0.2}))['w']}:
        sys.exit(f'donor {CONFIG}: not 0.20e\'s model, particle, icon 19 and weight 0.2')
    config = copy.deepcopy(donor)
    config['ui_desc']['icon'] = list(ICON)
    config['object']['particle_on_spawn'] = SPAWN_PARTICLE[1]
    out = config['data']
    del out['duration']
    out['passive'] = dict(PASSIVE)
    out['active'] = dict(ACTIVE)
    out['cooldown_sec'] = COOLDOWN_SEC
    out['amount'] = -1
    out['spawn_sec'] = spring['data']['spawn_sec']
    # 0.26g's artefacts as Spring has them: the same keys of the same types (the passive and the
    # active are the Rattle's own, read by the exe's patch alone)
    for key in ('type', 'amount', 'cooldown_sec', 'effect', 'pickup_hint', 'activation_hint', 'spawn_sec'):
        if key not in spring['data'] or type(spring['data'][key]) is not type(out[key]):
            sys.exit(f'0.26g\'s Spring has no data/{key} of the type the Rattle\'s is')
    if set(config) != set(spring) or set(config['object']) != set(spring['object']) \
            or set(config['ui_desc']) != set(spring['ui_desc']):
        sys.exit('the Rattle\'s config has not the sections and keys of 0.26g\'s Spring')
    return config


def model_settings(donor):
    settings = copy.deepcopy(donor)
    if settings.get('lod_switching') != {'default_params': True, 'type': 0}:
        sys.exit(f'donor {SETTINGS}: its LOD switching is not 0.20e\'s default {settings.get("lod_switching")}')
    if settings['material_settings'] != {
            'arttfacts02_s': {'material_name': 'item/artefacts_02', 'used_in_portals': False},
            'arttfacts02_glasssg': {'material_name': 'item/artefacts_pogremushka', 'used_in_portals': False}}:
        sys.exit(f'donor {SETTINGS}: not the materials item/artefacts_02 and item/artefacts_pogremushka')
    settings['lod_switching'] = dict(LOD_SWITCHING)
    return settings


def edit(node, path, change):
    """The node tree with change(path, node) applied to every node (None: kept); path the keys."""
    got = change(path, node)
    if got is not None:
        return got
    kind = node[0]
    if kind == bcw.NAMED:
        return (kind, [(key, edit(child, path + (key.decode('cp1251'),), change)) for key, child in node[1]],
                node[2])
    if kind == bcw.INDEXED:
        return (kind, [edit(child, path + (str(i),), change) for i, child in enumerate(node[1])], node[2])
    return node


def float4(node):
    return struct.unpack('<4f', node[1]) if node[0] == 8 else None


def recoloured(node, colour=MIST):
    """A float4 colour node in `colour`, its alpha kept."""
    return (8, struct.pack('<4f', *colour, float4(node)[3]), node[2])


def is_green(rgba):
    return rgba is not None and rgba[1] > 0.7 and rgba[0] < 0.15 and rgba[2] < 0.05


def glow(stock, files, log, kind=PACK_ID, colour=MIST, *, density=1.0):
    """The active's glow of `kind` in `colour` (the docstring; the Coil's too, ../coil/make_pack.py):
    its particle and the materials, and of them the effect, its first-person twin and the worn tiers,
    as the artefact-glow pack makes a kind's."""
    system = f'fx/artifacts/human_{kind}'
    glow_materials = {green: green.replace('_green', f'_{kind}') for green in GLOW_MATERIALS}
    effect = bcw.read(stock.read(LIFEBONE_EFFECT))
    seen = []

    def particle_name(path, node):
        if path == ('effect', 'particle_system'):
            if node[1].decode('cp1251') != GLOW_PARTICLE[0]:
                sys.exit(f'stock {LIFEBONE_EFFECT}: its particle is not {GLOW_PARTICLE[0]}')
            seen.append(path)
            return (bcw.STRING, system.encode('cp1251'), len(system) + 1)
        return None
    effect = bcw.write(edit(effect, (), particle_name))
    if len(seen) != 1:
        sys.exit(f'stock {LIFEBONE_EFFECT}: no effect/particle_system')

    source = f'particles/{GLOW_PARTICLE[0]}.particle'
    particle = bcw.read(stock.read(source))
    materials, lights = [], []

    def recolour(path, node):
        if path and path[-1] == 'Material' and node[0] == bcw.STRING:
            name = node[1].decode('cp1251')
            if name in glow_materials:
                materials.append(name)
                new = glow_materials[name]
                return (bcw.STRING, new.encode('cp1251'), len(new) + 1)
            if name.endswith('_green'):
                sys.exit(f'stock {source}: a green material {name} this pack has no copy of')
            return None
        # the point light's colour: the Light action's LightColor ramp and the data source it names
        if path and path[-1] == 'value' and ('LightColor' in path or path[:3] == ('data_sources', 'color', 'color0')):
            if not is_green(float4(node)):
                sys.exit(f'stock {source}: {"/".join(path)} is not Lifebone\'s green {float4(node)}')
            lights.append('/'.join(path))
            return recoloured(node, colour)
        return None
    particle = bcw.write(edit(particle, (), recolour))
    if set(materials) != set(GLOW_MATERIALS) or len(lights) != 2:
        sys.exit(f'stock {source}: not the materials {sorted(GLOW_MATERIALS)} and one light '
                 f'({sorted(set(materials))}, {lights})')
    log.append(f'particle {system}: 0.26g\'s {GLOW_PARTICLE[0]}, its {len(materials)} emitters\' materials '
               f'the copies below, its light\'s colour (LightColor, data source color0) green -> {colour}')
    tree = artefact_glow.parse(particle)
    if density != 1.0:
        tree = artefact_glow.smoke_scaled(tree, density, names=None)
        particle = artefact_glow.serialize(tree)
        log.append(f'particle {system}: all emitter rates and particle limits x {density} before wear')
    files[f'particles/{system}.particle'] = particle
    made = artefact_glow.kind_glow(kind, system, artefact_glow.parse(effect), tree)
    for path, tree in made:
        files[path] = artefact_glow.serialize(tree)
    tiers = [tier for tier, _ in artefact_glow.wear_tiers()]
    log.append(f'gameplay/effects/effect_artefact_{kind}.options: a composite of 0.26g\'s {LIFEBONE_EFFECT} playing '
               f'{system} and its first-person twin (view 0) playing {system}_fp (Head, Face and '
               f'Neck off); effect_artefact_{kind}_wear_<tier> the same of {system}_wear_<tier>, the emission '
               f'at 0.8^tier, for the {len(tiers)} tiers {tiers[0]}..{tiers[-1]} of a distinct 8-bit intensity '
               f'(artefact-glow\'s kind_glow: {len(made)} files)')

    for green, copy_name in glow_materials.items():
        found = []

        def emissive(path, node):
            if path == ('material', 'forward', 'effect', 'constant_emissive', 'value'):
                if not is_green(float4(node)):
                    sys.exit(f'stock {green}: constant_emissive {float4(node)} is not green')
                found.append(float4(node))
                return recoloured(node, colour)
            return None
        data = edit(bcw.read(stock.read(f'material_instances/{green}.material')), (), emissive)
        if len(found) != 1:
            sys.exit(f'stock {green}: no forward constant_emissive')
        files[f'material_instances/{copy_name}.material'] = bcw.write(data)
        log.append(f'material {copy_name}: 0.26g\'s {green}, constant_emissive '
                   f'{tuple(round(v, 4) for v in found[0][:3])} -> {colour}')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--stock', required=True, type=Path)
    parser.add_argument('--donor', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    sums = {}
    for line in (HERE / 'inputs.sha256').read_text().splitlines():
        if line and not line.startswith('#'):
            sha, path = line.split(None, 1)
            sums[path.strip()] = sha
    stock = Folder(args.stock, sums, 'stock')
    donor = Folder(args.donor, sums, 'donor')
    files, log = {}, []

    spring = bcw.loads(stock.read('gameplay/items/artefacts/artefact_spring.options'))
    files[CONFIG] = bcw.dump(rattle_config(bcw.loads(donor.read(CONFIG)), spring))
    log.append(f'{CONFIG}: 0.20e\'s, data/duration into data/active, passive {PASSIVE}, active {ACTIVE}, '
               f'cooldown_sec 0 -> {COOLDOWN_SEC}, amount 1 -> -1, spawn_sec 0.5 -> {spring["data"]["spawn_sec"]} '
               f'(Spring\'s int), icon 19 -> {ICON}, '
               f'particle_on_spawn {SPAWN_PARTICLE[0]} -> {SPAWN_PARTICLE[1]}, effect {EFFECT} (0.20e\'s, made below)')
    glow(stock, files, log, density=MIST_DENSITY)
    spring_settings = bcw.loads(stock.read('models/item/artefacts/artefact_spring.model/settings'))
    if spring_settings['lod_switching'] != LOD_SWITCHING:
        sys.exit(f'0.26g\'s Spring\'s LOD switching is not {LOD_SWITCHING}')
    for path in sorted(p[len('donor/'):] for p in sums if p.startswith('donor/' + MODEL)):
        data = donor.read(path)
        files[path] = bcw.dump(model_settings(bcw.loads(data))) if path == SETTINGS else data
    log.append(f'model item/artefacts/artefact_pogremushka: 0.20e\'s {len([p for p in files if p.startswith(MODEL)])} '
               f'files, its settings\' LOD switching 0.26g\'s Spring\'s {LOD_SWITCHING}')

    write_pack(args.out, files, log)


def write_pack(out, files, log):
    operations = [{'op': 'add_file', 'path': path} for path in sorted(files)]
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [{
        'base_cost': 0, 'cfg_name': CONFIG, 'dict_id': DICT_ID, 'is_premium': False, 'is_stack': True,
        'item_category': 12, 'name': 'artefact_rattle'}]})
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': 'the Rattle (items_dict 759, 0.20e\'s artefact_rattle): its config (carried, steps '
                       'heard 15 % less far, exe patch 259; active, silent steps and shots, exe patch 59), 0.20e\'s '
                       'model, its active\'s glow '
                       '(Lifebone\'s effect in a faint cool grey at 65% particle rate, with the first-person twin and the '
                       'worn tiers every kind\'s glow has)',
        'operations': operations,
        'notes': ['made by srp-026g/scripts/rattle/make_pack.py from inputs.sha256',
                  'donor: Survarium 0.20e'] + log,
    }
    for path, data in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (out / 'pack.json').write_text(json.dumps(pack, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    pack_manifest.seal(out)
    digest = sha256((out / 'pack.json').read_bytes())
    print('\n'.join(log))
    print(f'{out}: {len(files)} files, pack.json sha256 {digest}')
    print(f'manifest row: pack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]}')


if __name__ == '__main__':
    main()
