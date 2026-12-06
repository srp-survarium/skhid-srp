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
"""
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'remodel-069'))
import sidecar as remodel  # noqa: E402

KEPT = ('replaceable_suppressor', 'fixed', 'bone_map', 'aim_069', 'optic')
# Paints whose bundled parts make another gun of the weapon: the KS-23M "Catbird"'s long barrel and
# frame stock (the weapon has a pistol grip), the Mauser "Black Harvest"'s holster stock and
# 20-round magazine (a pistol's clips with a stock at the cheek).
SHAPED = {'ks_23_camo', 'mauser_camo'}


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

    guns = {}
    with (HERE / 'camouflages.tsv').open(encoding='utf-8', newline='') as stream:
        rows = list(csv.DictReader((line for line in stream if not line.startswith('#')), delimiter='\t'))
    for row in rows:
        paint, host = row['body'], donor_of[row['weapon']]
        if paint in spec['guns']:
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
               'bake': bake, 'model_path': f'weapons/remodel_069/{paint}/{paint}'}
        gun.update({key: base[key] for key in KEPT if key in base})
        guns[paint] = gun
    out = {'format_version': 1, 'guns': guns}
    (HERE / 'paints-069d.json').write_text(json.dumps(out, indent=1) + '\n')
    print(f'{len(guns)} paints')


if __name__ == '__main__':
    main()
