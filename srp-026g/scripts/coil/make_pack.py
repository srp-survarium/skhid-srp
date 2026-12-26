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
  model's, which no 0.26g item showed), in the icon's cobalt, lit through at its edges as glass,
  darker in the middle, faintly glowing (the owner, 2026-12-14: "coil is too bright", "I think coil
  blue can be darker, similar to the icon", then "that crystal had a different way light passes
  through it based on whether it was on edges or not (like glass)"). 0.26g's material is
  item/artefacts (the body's) with two things on: its edge light (fuzziness: x10, power 1, its
  colour at saturation 0.1, nearly white: over the whole face it washed the crystal out pale and
  flat) and an emission of 100 x (0.07, 0.09, 0.33) over the whole crystal (luminance 10.2, past
  Larkspur's brightest spot, 5.0; coil@3 and @4 16). The copy keeps the edge light at x10, at the
  edges alone (power GLASS_POWER, as item/artefacts' 4) and in the crystal's own blue (saturation
  GLASS_SATURATION: the diffuse's colour, the texture there blue, sRGB (50, 120, 186) on average),
  and emits ICON_BLUE at CRYSTAL_EMISSION: luminance 0.10, a faint glow (coil@5 had the edge light
  off). The model's settings name the copy for the crystal's surface (artefacts_s1);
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

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

# the Rattle's pack maker: its glow (a kind's, in a colour) and its checked inputs
_spec = importlib.util.spec_from_file_location('rattle', HERE.parent / 'rattle' / 'make_pack.py')
rattle = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rattle)

PACK_ID = 'coil'
VERSION = '6'
DICT_ID = 760
KIND = 'coil'
CONFIG = 'gameplay/items/artefacts/artefact_coil.options'
MODEL = 'item/artefacts/artefact_coil'
SETTINGS = f'models/{MODEL}.model/settings'
STOCK_CRYSTAL = 'item/artefacts_glow_crystal'
CRYSTAL = 'item/artefact_coil_crystal'
# its crystal's emission (the docstring; 0.26g's material says 100, coil@3 and @4 16)
CRYSTAL_EMISSION = 1
# The icon's crystal blue: the pixels of its lobby cell [18, 1] (lobby_menu.swf 3276,
# LobbyMenu_AmmoIcons) bluer than red by 40 and than green by 25 (1520 of them), their mean, sRGB
# 0..255 (HSV 0.61, 0.73, 0.65: a deep cobalt); emitted as its linear colour.
ICON_BLUE = (45.5, 87.4, 166.4)
# its edge light (fuzziness; the docstring): at the edges alone (0.26g's crystal 1: the whole face),
# in the crystal's own colour (0.26g's 0.1: nearly white)
GLASS_POWER = 4
GLASS_SATURATION = 1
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
# a violet, no other kind's (Spring blue, Larkspur green, Onyx orange, Rattle cool grey), no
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
    log.append(f'model {MODEL}: 0.26g\'s own, its crystal (artefacts_s1) in {CRYSTAL}: 0.26g\'s {STOCK_CRYSTAL} '
               f'with its edge light at the edges in its own colour (fuzziness power 1 -> {GLASS_POWER}, saturation '
               f'0.1 -> {GLASS_SATURATION}), its emission {linear(ICON_BLUE)} (the icon\'s blue, sRGB {ICON_BLUE}) x '
               f'{CRYSTAL_EMISSION} instead of 100 x its own blue')
    rattle.glow(stock, files, log, kind=KIND, colour=VIOLET)
    write_pack(args.out, files, log, stock)


def linear(srgb):
    """An sRGB 0..255 colour as the linear one a material's constant takes, 4 places."""
    return tuple(round((value / 255) ** 2.2, 4) for value in srgb)


def crystal(stock):
    """0.26g's glow crystal material, its edge light at the edges in its own colour, emitting the
    icon's blue faintly (the docstring): each value it changes checked to be 0.26g's first."""
    effect = ('material', 'g_stage', 'effect')
    changes = {
        effect + ('fuzziness_power', 'value'): (1, GLASS_POWER),
        effect + ('fuzziness_saturation', 'value'): (0.1, GLASS_SATURATION),
        effect + ('constant_emissive_multiplier', 'value'): (100, CRYSTAL_EMISSION),
        effect + ('constant_emissive', 'value'): ((0.0702, 0.0883, 0.3336, 1.0), (*linear(ICON_BLUE), 1.0)),
    }
    found = []

    def change(path, node):
        if path not in changes:
            return None
        stock_value, value = changes[path]
        have = bcw.to_py(node)
        same = tuple(round(v, 4) for v in have) == stock_value if isinstance(have, tuple) else round(have, 4) == stock_value
        if not same:
            sys.exit(f'stock {STOCK_CRYSTAL}: {"/".join(path)} is not {stock_value} ({have})')
        found.append(path)
        if node[0] == bcw.INT:
            return bcw.from_py(int(value))
        if node[0] == bcw.FLOAT:
            return bcw.from_py(float(value))
        return bcw.from_py(value)
    data = rattle.edit(bcw.read(stock.read(f'material_instances/{STOCK_CRYSTAL}.material')), (), change)
    if sorted(found) != sorted(changes):
        sys.exit(f'stock {STOCK_CRYSTAL}: not every value to change ({sorted(set(changes) - set(found))})')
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
                       'patches 59 and 109), its crystal in the icon\'s cobalt, lit at its edges as glass, faintly glowing, its active\'s '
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
    pack_manifest.seal(out)
    digest = hashlib.sha256((out / 'pack.json').read_bytes()).hexdigest()
    print('\n'.join(log))
    print(f'{out}: {len(files)} files, pack.json sha256 {digest}')
    print(f'manifest row: pack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]}')


if __name__ == '__main__':
    main()
