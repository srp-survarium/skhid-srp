#!/usr/bin/env python3
"""The remodel list: every live gun on 0.69d0's model (docs/notes/remodel-069.md).

usage: python3 -I sidecar.py <0.69d0 game leaves> <players' files> <out folder>

<0.69d0 game leaves>  `vostok-port dump-db-config --path gameplay/game.options --leaves` of the
                      0.69d0 split (one `key<TAB>type:value` a line)
<players' files>      the players' gameplay/db_static_dictionaries and gameplay/items/weapons/*
                      (rifle-scopes/prepare_live.sh's folder)
Writes <out folder>/remodel-069d.json (resource-porter's remodel sidecar) and items.tsv. Each live
gun item takes the 0.69d0 item of its name (ALIAS the renamed ones, and the event MP7: 0.69d0 has
none of its name, and it is the MP7 with a silencer whose model it has), the six of pack weapons-069 too (0.69d0's models already: remodelled all the same,
for their bare bodies). For each 0.69d0 item:
- rig: the live model's (its skeleton, bind pose and hand points: the live clips play on it);
  bone_map where a live bone is named otherwise (the VSS's spare magazine); aim_069 where its iron
  sights stand otherwise than ours; optic where the live gun carries an optic by default (its
  config's rifle scope): its whole body with the iron sights folded, as 0.69d0 folds them under an
  optic. Where 0.69d0 placed the model otherwise on the rig is measured by the build
  (resource-porter's port-modules, fit.rs), never typed here;
- bake: the gun's own default muzzle device, bipod or foregrip (0.69d0's default_modules), in the
  whole body as 0.69d0 shows the gun; separable: every other attachment (default optics, the
  premium items' bundled optics, lasers, brakes and grips): the scopes' and the kit's;
- fixed: the suppressor the live gun has built in, where 0.69d0 links it only in another shape
  (BUILT_IN), with its slot. FACTORY_MUZZLES names the guns whose silencer a fitted device
  displaces. The others keep it in both bodies; a default in that slot (the MP7's brake) leaves the body. port-modules finds the
  others by laying each linked suppressor on the live mesh (the VSK-94's);
- model_path: weapons/remodel_069/<item>/<item>, new to the players' files; the bare body (without
  the own parts a fit can displace) is made beside it at model_path + '_bare'.
"""
import json
import struct
import sys
from pathlib import Path

ALIAS = {'a_545': 'a545', 'g3sg1': 'g3a3', 'ks_23m': 'ks_23', 'mauser_m712': 'mauser',
         'wpn_mp7_silencer_special': 'mp7_silencer'}
KINDS = ('muzzlebrake', 'flashhider', 'silencer', 'suppressor', 'foregrip', 'scope', 'collimator')
SLOT_KINDS = ('muzzle', 'tactical', 'picatinny_grip', 'scope', 'collim', 'laser')
BAKED_KINDS = ('muzzlebrake', 'flashhider', 'barrelnut', 'firearrestor', 'suppressor', 'silencer', 'bipod', 'foregrip')
BONE_MAP = {'vss': {'magazin3': 'magazin2'}, 'vss_premium': {'magazin3': 'magazin2'}}
# Where 0.69d0's iron sights stand otherwise than ours on the same body (the Uzi's taller rear sight):
# the aim on 0.69d0's own sight line (aim_069), as the renders compare them.
AIM_069 = {'uzi', 'uzi_premium', 'uzi_premium_2'}
# The suppressor a live gun fires and is drawn with (its config's shot sound and flash), where 0.69d0
# links it only in another shape, so it lies off the live mesh (the 9A-91's VSK can 4.6 mm, the
# KRISS's Defiance 16 mm), or gives the item of that name none (0.69d0's "MP7 silencer" is a
# camouflaged MP7 with a brake; the MP7's B&T can takes the brake's thread). Lost with revision 69.
# The plain MP7's too, as the SR-3M's (the owner, 2026-12-08: "H&K MP7A1 should have a built-in
# silencer"; its brake's thread takes the can).
BUILT_IN = {'a9_91': 'vsk_94_suppressor', 'kriss_vector': 'defiance_hps4gsk_m16x1l_suppressor',
            'mp7': 'bandt_mp7_lock_suppressor', 'mp7_silencer': 'bandt_mp7_lock_suppressor',
            'sr3m': 'sr3m_suppressor', 'sr3m_premium': 'sr3m_suppressor'}
# The one PPSh (the owner, 2026-12-17: "1 + module"): 0.69d0's rig, the PPSh-41 "Drum"'s (pack
# weapons-069's model of 0.69d0's PPSh), whose clips it plays; the drum, which 0.69d0 links to its
# PPSh with the drum alone, a part it takes; the Drum (2295) its form, no gun of its own.
RIG = {'ppsh': 'weapons/smg/ppsh/ppsh'}
LINKS = {'ppsh': ['ppsh_762x25_71_round_mag']}
FORMS = {'ppsh_drum'}
# The VSK variants retain the suppressor and grip rail identified on each donor mesh.
FACTORY_MUZZLES = dict(BUILT_IN)
FACTORY_MUZZLES.update(vsk_94='vsk_94_suppressor', vsk_94_premium='vsk_94_camo_suppressor')

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'sight-alignment'))
import model as cfgs  # noqa: E402


def leaves(path):
    out = {}
    for line in open(path, encoding='utf-8'):
        k, _, v = line.rstrip('\n').partition('\t')
        out[k] = v.partition(':')[2].strip('"')
    return out


def listed(D, prefix, field):
    out, i = [], 0
    while f'{prefix}[{i}].{field}' in D:
        out.append(D[f'{prefix}[{i}].{field}'])
        i += 1
    return out


def main():
    D = leaves(sys.argv[1])
    live, out = Path(sys.argv[2]), Path(sys.argv[3])
    weapons069 = {k.split('.')[1] for k in D if k.startswith('weapons.') and k.endswith('.object.model')}

    def attachment(mid):
        if 'ironsight' in mid:
            return False  # a sight stays baked, though it sits on a scope rail (the M4A1's rear one)
        model = D.get(f'weapon_modules.{mid}.model', '')
        slots = listed(D, f'weapon_modules.{mid}.slots_to_attach_to', 'slot')
        return (any(k in mid or f'/{k}' in model for k in KINDS)
                or bool(slots) and all(any(k in s for k in SLOT_KINDS) for s in slots))

    items = cfgs.config(live / 'gameplay/db_static_dictionaries')['items_dict']
    guns, rows = {}, []
    for r in sorted(items, key=lambda r: r['name']):
        if r['item_category'] not in (8, 13, 14, 15, 16, 17):
            continue
        name = r['name']
        if name in FORMS:
            continue
        w = name if name in weapons069 else ALIAS.get(name, ALIAS.get(name.rsplit('_premium', 1)[0]))
        if w not in weapons069:
            print(f'{name}: not in 0.69d0, kept', file=sys.stderr)
            continue
        cfg = cfgs.config(live / r['cfg_name'])
        live_model = cfg['object']['model']
        model_path = f'weapons/remodel_069/{w}/{w}'
        # Mounted archives merge render directories. A retired surface from an older
        # body makes the renderer reject every material on the new one.
        if w in ('sr3m', 'sr3m_premium'):
            model_path += '_suppressed'
        elif w in ('mp7', 'mp7_silencer', 'vsk_94', 'vsk_94_premium'):
            model_path += '_factory'
        rows.append(f"{name}\t{r['cfg_name']}\t{live_model}\t{w}\t{model_path}")
        if w in guns:
            continue
        defaults = listed(D, f'weapons.{w}.default_modules', 'module')
        modules = listed(D, f'weapons.{w}.bundled_modules', 'module') + defaults
        fixed, displaced = [], []
        if w in BUILT_IN:
            slot = listed(D, f'weapon_modules.{BUILT_IN[w]}.slots_to_attach_to', 'slot')[0]
            fixed = [[BUILT_IN[w], slot]]
            # The default in that slot leaves the body (separable: drawn by neither).
            displaced = [m for i, m in enumerate(defaults) if D.get(f'weapons.{w}.default_modules[{i}].slot') == slot]
        bake = [m for m in defaults if attachment(m) and m not in displaced
                and any(k in m or f"/{k}" in D.get(f'weapon_modules.{m}.model', '') for k in BAKED_KINDS)]
        guns[w] = {'rig': {'live': f'models/{RIG.get(w, live_model)}.skinned_model'},
                   'separable': [m for m in modules if attachment(m) and m not in bake],
                   'bake': bake, 'model_path': model_path}
        if w in LINKS:
            guns[w]['links'] = LINKS[w]
        if w in FACTORY_MUZZLES:
            guns[w]['replaceable_suppressor'] = FACTORY_MUZZLES[w]
        if fixed:
            guns[w]['fixed'] = fixed
        if w in BONE_MAP:
            guns[w]['bone_map'] = BONE_MAP[w]
        if w in AIM_069:
            guns[w]['aim_069'] = True
        if cfg.get('addons', {}).get('rifle_scope_dict_id') is not None:
            guns[w]['optic'] = True
    spec = {'format_version': 1, 'guns': guns, 'renames': {'clips': {}, 'sounds': {}}, 'clip_events': {}}
    (out / 'remodel-069d.json').write_text(json.dumps(spec, indent=1) + '\n')
    (out / 'items.tsv').write_text(
        '# made by sidecar.py: each live gun item, its config and model, its 0.69d0 item and its remodel\n'
        '# item\tconfig\tlive model\t0.69d0 item\tmodel\n' + '\n'.join(rows) + '\n')
    print(f'{len(guns)} 0.69d0 guns for {len(rows)} live items')


if __name__ == '__main__':
    main()
