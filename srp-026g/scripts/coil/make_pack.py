#!/usr/bin/env python3
"""make_pack.py: the content pack of the Coil (artefact_coil, items_dict 760; docs/notes/coil.md).

usage: python3 -I make_pack.py --stock <folder> --out <packs folder>/coil-<version>

--stock  0.26g's files the pack is made from, at their game paths (`vostok-port extract --db
         <0.26g resources.db> --path <path> --output <folder>/<path>`): every `stock/` path of
         inputs.sha256.
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
         manifest's `pack` row (release/content.tsv).

No Survarium build implemented the Coil: 0.26g ships its model alone (render and collision, its
materials 0.26g's own), no config, text or code. It is built as the Rattle was (../rattle/make_pack.py):
- items_dict row 760 (artefact_coil, category 12, a stack, base cost 0, as Spring's 74 and the
  Rattle's 759);
- gameplay/items/artefacts/artefact_coil.options, which exe patch 59 (the Coil: Rattle's object with
  its own vtable) and 109 (its Interference, what its press does) read: 0.26g's Spring's config with
  the Coil's values (CONFIG below): type 13, its passive's reach and share (data/passive/radius,
  interference: @2), its active's duration and reach (data/active/radius),
  cooldown 60 s, amount -1 (never used up), weight 0.2 (the Rattle's), 0.26g's lobby cell [18, 1]
  (the crystal coil no 0.26g item uses; the hud's quick slot cell 0), its model
  item/artefacts/artefact_coil as 0.26g ships it but for its crystal's material (below), its effect
  artefact_coil (made here);
- its crystal's material, item/artefact_coil_crystal: 0.26g's item/artefacts_glow_crystal (the
  model's, which no 0.26g item showed) emitting at CRYSTAL_EMISSION instead of 100 (the owner,
  2026-12-14: "coil is too bright"). At 100 its whole crystal shone at luminance 10.2 (blue 33),
  past the brightest spot of 0.26g's Larkspur (5.0), the one stock artefact whose model glows (its
  emissive map lights part of it; the Rattle's map is dark where its model lies, Onyx's and the
  Sponge's materials emit nothing, Spring's has its emission off),
  and lit the room around in blue. At 16 the Coil's model gives off what Larkspur's does: its mean
  emitted luminance over the model 0.47 (Larkspur's 0.46; the crystal is 29 % of the model's
  surface), its crystal 1.64, under Larkspur's brightest 5 % (2.1). Its blue kept, the icon's. The
  model's settings name the copy for the crystal's surface (artefacts_s1);
- the active's glow in a static violet (VIOLET; the owner, 2026-12-14: "something which screams
  'disabling artis'", then "coil is too bright"), made as the Rattle's is (rattle's `glow`): 0.26g's
  Lifebone effect playing fx/artifacts/human_coil, human_zhivokost with its materials' copies in
  VIOLET, the composite with the first-person twin and a worn copy's tiers;
- the client localization tables provide its texts (st_artefact_coil_*, st_coil_*).

A file made at the path of a stock file it was made from (the model's settings) replaces 0.26g's
(replace_file, guarded by that file's sha256); every other is new (add_file).
"""
import argparse
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

# the Rattle's pack maker: its glow (a kind's, in a colour) and its checked inputs
_spec = importlib.util.spec_from_file_location('rattle', HERE.parent / 'rattle' / 'make_pack.py')
rattle = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rattle)

PACK_ID = 'coil'
VERSION = '4'
DICT_ID = 760
KIND = 'coil'
CONFIG = 'gameplay/items/artefacts/artefact_coil.options'
MODEL = 'item/artefacts/artefact_coil'
SETTINGS = f'models/{MODEL}.model/settings'
STOCK_CRYSTAL = 'item/artefacts_glow_crystal'
CRYSTAL = 'item/artefact_coil_crystal'
# its crystal's emission (the docstring; 0.26g's material says 100)
CRYSTAL_EMISSION = 16
# The owner's (2026-12-14): every artefact within 10 m, passive and active. Proposed (coil.md): 10 s
# (the Rattle's), cooldown 60 s (Onyx's).
ACTIVE = {'duration': 10, 'radius': 10}
# The owner's Interference (2026-12-14, @2: "other players' artefacts within 10 m of you work at 90%,
# every single new coil stacks those 10%"): the share of power each carried copy takes, its reach.
PASSIVE = {'radius': 10, 'interference': 0.1}
COOLDOWN_SEC = 60
WEIGHT = 0.2
ICON = [18, 1]
EFFECT = 'artefact_coil'
# a violet, no other kind's (Spring blue, Larkspur green, Onyx orange, Rattle greyish yellow), no
# brighter than Lifebone's green by either measure: its luminance 0.51 (the green's 0.57..0.59), its
# strongest channel 0.80 (the green's 0.77..0.80). Was (0.70, 0.40, 1.00), its blue past the green's
# strongest, more saturated ("coil is too bright", 2026-12-14).
VIOLET = (0.62, 0.44, 0.80)


def coil_config(spring):
    """0.26g's Spring's config with the Coil's values (the docstring), its sections and keys."""
    config = copy.deepcopy(spring)
    config['parameters']['weight'] = bcw.loads(bcw.dump({'w': WEIGHT}))['w']
    config['ui_desc']['text_descriptions'] = {'name': 'st_artefact_coil_name',
                                              'description': 'st_artefact_coil_description'}
    config['ui_desc']['icon'] = list(ICON)
    config['object']['model'] = MODEL
    data = config['data']
    data['type'] = 13
    data['amount'] = -1
    data['cooldown_sec'] = COOLDOWN_SEC
    data['effect'] = EFFECT
    data['pickup_hint'] = 'st_coil_pickup_hint'
    data['activation_hint'] = 'st_coil_activation_hint'
    data['passive'] = {key: bcw.loads(bcw.dump({'v': value}))['v'] for key, value in PASSIVE.items()}
    data['active'] = dict(ACTIVE)
    if set(config) != set(spring) or set(data) != set(spring['data']):
        sys.exit('the Coil\'s config has not the sections and keys of 0.26g\'s Spring')
    return config


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--stock', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    sums = {}
    for line in (HERE / 'inputs.sha256').read_text().splitlines():
        if line and not line.startswith('#'):
            sha, path = line.split(None, 1)
            sums[path.strip()] = sha
    stock = rattle.Folder(args.stock, sums, 'stock')
    files, log = {}, []

    spring = bcw.loads(stock.read('gameplay/items/artefacts/artefact_spring.options'))
    files[CONFIG] = bcw.dump(coil_config(spring))
    log.append(f'{CONFIG}: 0.26g\'s Spring\'s keys, type 13, passive {PASSIVE}, active {ACTIVE}, cooldown_sec '
               f'{COOLDOWN_SEC}, amount -1, weight {WEIGHT}, icon {ICON}, model {MODEL}, effect {EFFECT} (made below)')
    settings = bcw.loads(stock.read(SETTINGS))
    surfaces = {name: s['material_name'] for name, s in settings['material_settings'].items()}
    if surfaces != {'artefacts_s': 'item/artefacts', 'artefacts_s1': STOCK_CRYSTAL}:
        sys.exit(f'0.26g\'s {MODEL}: not the surfaces artefacts_s item/artefacts and artefacts_s1 {STOCK_CRYSTAL} ({surfaces})')
    settings['material_settings']['artefacts_s1']['material_name'] = CRYSTAL
    files[SETTINGS] = bcw.dump(settings)
    files[f'material_instances/{CRYSTAL}.material'] = crystal(stock)
    log.append(f'model {MODEL}: 0.26g\'s own, its crystal (artefacts_s1) in {CRYSTAL}: 0.26g\'s {STOCK_CRYSTAL}, '
               f'its emission multiplier 100 -> {CRYSTAL_EMISSION}')
    rattle.glow(stock, files, log, kind=KIND, colour=VIOLET)
    write_pack(args.out, files, log, stock)


def crystal(stock):
    """0.26g's glow crystal material emitting at CRYSTAL_EMISSION (the docstring)."""
    found = []

    def emission(path, node):
        if path == ('material', 'g_stage', 'effect', 'constant_emissive_multiplier', 'value'):
            if bcw.to_py(node) != 100:
                sys.exit(f'stock {STOCK_CRYSTAL}: its emission multiplier is not 100 ({bcw.to_py(node)})')
            found.append(path)
            return bcw.from_py(CRYSTAL_EMISSION if node[0] == bcw.INT else float(CRYSTAL_EMISSION))
        return None
    data = rattle.edit(bcw.read(stock.read(f'material_instances/{STOCK_CRYSTAL}.material')), (), emission)
    if len(found) != 1:
        sys.exit(f'stock {STOCK_CRYSTAL}: no g_stage constant_emissive_multiplier')
    return bcw.write(data)


def write_pack(out, files, log, stock):
    operations = [{'op': 'replace_file', 'path': path, 'base_sha256': base}
                  if (base := stock.sums.get(f'{stock.what}/{path}')) else {'op': 'add_file', 'path': path}
                  for path in sorted(files)]
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [{
        'base_cost': 0, 'cfg_name': CONFIG, 'dict_id': DICT_ID, 'is_premium': False, 'is_stack': True,
        'item_category': 12, 'name': 'artefact_coil'}]})
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': 'the Coil (items_dict 760; 0.26g\'s unused model artefact_coil): its config (carried, other '
                       'players\' artefacts near it weakened; its press disables every artefact within its reach, exe '
                       'patches 59 and 109), its crystal\'s glow at Larkspur\'s level, its active\'s '
                       'glow (Lifebone\'s effect and particle in a violet, with the first-person twin and the '
                       'worn tiers every kind\'s glow has)',
        'operations': operations,
        'notes': ['made by srp-026g/scripts/coil/make_pack.py from inputs.sha256', 'no donor: 0.26g\'s own model'] + log,
    }
    for path, data in files.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (out / 'pack.json').write_text(json.dumps(pack, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    digest = hashlib.sha256((out / 'pack.json').read_bytes()).hexdigest()
    print('\n'.join(log))
    print(f'{out}: {len(files)} files, pack.json sha256 {digest}')
    print(f'manifest row: pack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]}')


if __name__ == '__main__':
    main()
