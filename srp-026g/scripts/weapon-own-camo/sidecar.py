#!/usr/bin/env python3
"""The remodel sidecar's guns of the weapons' own camouflages (docs/notes/weapon-camo.md, "A weapon's
own camouflage"): paints-069d.json beside, which ../weapon-modules/make_pack.sh lays over
../remodel-069/remodel-069d.json for resource-porter's port-modules.

usage: python3 -I sidecar.py <0.69d0 game leaves>

<0.69d0 game leaves>  `vostok-port dump-db-config --path gameplay/game.options --leaves` of the
                      0.69d0 split (one `key<TAB>type:value` a line)

Each row of camouflages.tsv whose body (a 0.69d0 item) is no gun of remodel-069d.json yet is a gun
here, by ../remodel-069/sidecar.py's rules over the paint's own default modules, on the rig of the
gun its weapon is (items.tsv): its skeleton, bind pose and hand points, its factory suppressor,
bone map, iron sights rule and default optic, so the weapon's clips play on it. Its default modules
(its parts in the paint: a magazine, a brake, a handguard, a decoration) and a premium item's
bundled parts are in its body; a premium item's bundled attachments are not (nor SHAPED's parts).
A paint of PLAIN is on the plain gun's parts instead of the other shapes its item brings, each plain
part in the look of the paint's part it stands for (resource-porter's `plain`); for a paint whose body
is a gun of remodel-069d.json already (the AK-74N "'82", a retired premium item's), under `plain`
beside the guns, which make_pack.sh lays on that gun.
"""
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'remodel-069'))
import sidecar as remodel  # noqa: E402
sys.path.insert(0, str(HERE))
from hand_painted import hand_painted  # noqa: E402

KEPT = ('replaceable_suppressor', 'fixed', 'bone_map', 'aim_069', 'optic')
# Paints whose bundled parts make another gun of the weapon: the KS-23M "Catbird"'s long barrel and
# frame stock (the weapon has a pistol grip), the Mauser "Black Harvest"'s holster stock and
# 20-round magazine (a pistol's clips with a stock at the cheek).
SHAPED = {'ks_23_camo', 'mauser_camo'}
# Paints whose item brings parts of other shapes than the plain gun's (the owner, 2026-12-07: "bring
# them in but without new attachments, just camos and we can repaint original ones if needed"; of the
# VSS "Victory"'s tape: "they are not modules"): a module of another shape is the plain gun's, in the
# look of the paint's part it stands for; decoration stays. `model`: the plain gun's model (the TOZ's
# stock); `swap`: the paint's module -> the plain one; `drop`: the paint's modules the plain gun has
# none of; `add`: the plain gun's it lacks; `tuck`: the paint's modules over its model that stay, the
# plain model moved beneath them where it would show through.
PLAIN = {
    # the camouflaged 30-round magazines (another model): the plain bakelite one, camouflaged
    'ak_74n_premium': {'swap': {'ak74n_545x39_30_round_camo_mag': 'ak_545x39_backelite_30_round_default_mag'}},
    'ak_74n_premium_2': {'swap': {'ak74n_545x39_30_round_camo_st_mag': 'ak_545x39_backelite_30_round_default_mag'}},
    # 0.69d0's index fire selector and charging handle (modules) beside the plain ones
    'akmsu_sum19': {'drop': ['akm_armacon_index_fireselector', 'armacon_charging_handle']},
    # no fire selector
    'glock_17_hw2017': {'add': ['glock17_fireselector']},
    # the 33-round magazine and the lightweight slide
    'glock_17_leagues_08_2017': {'swap': {'glock17_9x19_33_round_mag': 'glock17_9x19_17_round_mag',
                                          'glock17_lightweight_bolt': 'glock17_polished_bolt'}},
    # the stock is its model's; the stitched leather over it a decoration made for that stock (the
    # plain stock's tape would poke through it)
    'toz_122_premium': {'model': True, 'tuck': ['toz_122_huntersface_decor']},
    # the one PPSh's (2026-12-17): its painted drum out, the plain box magazine in, the drum a part
    'ppsh_event_09_05_2017': {'drop': ['ppsh_762x25_71_round_event_09_05_2017_mag'], 'add': ['ppsh_762x25_30_round_mag']},
}
# Paints whose body players have without their weapon's factory suppressor (the plain MP7's since
# 2026-12-08): a fresh model path, as the guns' own (../remodel-069/sidecar.py: a surface an older body
# left mounted makes the renderer refuse the new one's materials).
REFITTED = {'mp7_newyear2019', 'mp7_silencer_special'}
# Paints whose body players have with the drum, the PPSh event's (2295's paint until 2026-12-17): a
# fresh model path for its body with the box magazine.
BOXED = {'ppsh_event_09_05_2017'}


def main():
    D = remodel.leaves(sys.argv[1])
    spec = json.loads((HERE.parent / 'remodel-069' / 'remodel-069d.json').read_text())
    donor_of = {}
    for line in (HERE.parent / 'remodel-069' / 'items.tsv').read_text().splitlines():
        if not line.startswith('#'):
            item, _, _, donor, _ = line.split('\t')
            donor_of[item] = donor

    def attachment(mid):
        if 'ironsight' in mid:
            return False
        model = D.get(f'weapon_modules.{mid}.model', '')
        slots = remodel.listed(D, f'weapon_modules.{mid}.slots_to_attach_to', 'slot')
        return (any(k in mid or f'/{k}' in model for k in remodel.KINDS)
                or bool(slots) and all(any(k in s for k in remodel.SLOT_KINDS) for s in slots))

    guns, plain = {}, {}
    with (HERE / 'camouflages.tsv').open(encoding='utf-8', newline='') as stream:
        rows = list(csv.DictReader((line for line in stream if not line.startswith('#')), delimiter='\t'))
    for row in rows:
        paint, host = row['body'], donor_of[row['weapon']]
        if hand_painted(paint):
            continue  # hand-painted: no 0.69d0 item; laid over the port's packs (painted.py, ariadne/build.py)
        if paint in spec['guns']:
            if paint in PLAIN:
                plain[paint] = {'item': host, **PLAIN[paint]}
            continue
        if f'weapons.{paint}.object.model' not in D:
            sys.exit(f'{row["name"]}: 0.69d0 has no weapon {paint}')
        base = spec['guns'][host]
        defaults = remodel.listed(D, f'weapons.{paint}.default_modules', 'module')
        # A premium item's bundled attachments (an optic, a laser, a brake, a grip) are the kit's, not
        # the paint's (separable below); its other bundled parts are the paint's (the AKMSU "Hot
        # Sun"'s receiver cover, handguard and stock), but for SHAPED's, which would change the
        # weapon's shape: they are left out.
        bundled = [m for m in remodel.listed(D, f'weapons.{paint}.bundled_modules', 'module') if m not in defaults]
        dropped = bundled if paint in SHAPED else [m for m in bundled if attachment(m)]
        defaults += [m for m in bundled if m not in dropped]
        # The default in the slot of the host's built-in suppressor leaves the body, as on the host.
        displaced = [m for i, m in enumerate(defaults)
                     if any(D.get(f'weapons.{paint}.default_modules[{i}].slot') == slot for _, slot in base.get('fixed', []))]
        bake = [m for m in defaults if attachment(m) and m not in displaced
                and any(k in m or f'/{k}' in D.get(f'weapon_modules.{m}.model', '') for k in remodel.BAKED_KINDS)]
        gun = {'rig': base['rig'], 'separable': dropped + [m for m in defaults if attachment(m) and m not in bake],
               'bake': bake, 'model_path': f'weapons/remodel_069/{paint}/{paint}' + ('_factory' if paint in REFITTED else '_box' if paint in BOXED else '')}
        gun.update({key: base[key] for key in KEPT if key in base})
        if paint in PLAIN:
            gun['plain'] = {'item': host, **PLAIN[paint]}
        guns[paint] = gun
    assert REFITTED <= {gun for gun, body in guns.items() if 'fixed' in body}, 'REFITTED names a paint with no factory suppressor'
    assert PLAIN.keys() <= guns.keys() | plain.keys(), f'PLAIN names no paint: {sorted(PLAIN.keys() - guns.keys() - plain.keys())}'
    out = {'format_version': 1, 'guns': guns, 'plain': plain}
    (HERE / 'paints-069d.json').write_text(json.dumps(out, indent=1) + '\n')
    print(f'{len(guns)} paints')


if __name__ == '__main__':
    main()
