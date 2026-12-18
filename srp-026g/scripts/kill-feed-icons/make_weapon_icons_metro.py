#!/usr/bin/env python3
"""make_weapon_icons_metro.py: the kill feed's icons of the nine workshop weapons (pack metro-weapons;
../../docs/notes/kill-feed-icons.md).

usage: python3 -I make_weapon_icons_metro.py --cells <folder> --out <hud folder>

--cells  the pack's icons folder (metro-weapons-<n>/icons: the guns' lobby icons)
--out    srp-026g/flash/hud: writes bitmaps/CombatLogWeapon<icon>.png and src/CombatLogWeapon<icon>.as

No build has a kill log icon of these guns: each is drawn from its lobby cell as the Colt M1911's 99
(make_weapon_icons_046.py's from_cell), fitted into the box of the guns of its length. Then rerun
make_lobby_weapon_icons.py for the lobby's tooltips. The sources' sha256 are checked.

Needs Pillow.
"""
import argparse
import hashlib
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_weapon_icons_046 as m046  # noqa: E402

# icon: (its cell image, its sha256, the box it is fitted into, the weapon)
ICONS = {
    102: ('metro_kalash.png', 'e9caea4065224fbc7d3e9a5d602d902d4522431a841618847cb73ea9c4f5dafd', (50, 21), 'metro_kalash'),
    103: ('metro_bastard.png', '1e5ba0537f93d68160be4f9184f8c7653a859d9b939f5f1aa94df0366996b612', (38, 17), 'metro_bastard'),
    104: ('metro_valve.png', '662960214d8841ec1eb7865341999794571b89ed7018713951dfc391639908c1', (60, 21), 'metro_valve'),
    105: ('metro_bulldog.png', '6cf12ece4ea22416b55cdd82b9bca04e0084b19a765d85c230d90703cc189ccb', (50, 21), 'metro_bulldog'),
    106: ('metro_shambler.png', 'c6387179313b0eedc4361dfa12ea9f76bcbbaef650a0fc192033e6db677208d4', (50, 21), 'metro_shambler'),
    107: ('metro_stallion.png', '99e082ba91f4b49d6d2d0b5864e92c3d1e376d296aafce1d2688fd6ed15ee8b2', (21, 15), 'metro_stallion'),
    108: ('metro_sammy.png', 'e491bd227b0f27e17193c79664877e03e31ee30eaab338beb171b668df7b942a', (50, 21), 'metro_sammy'),
    109: ('metro_revolver.png', 'bf08d80cc80a787a18340781e7adb52a6b3bd14224fa319b43dad79e084ff83e', (27, 15), 'metro_revolver'),
    110: ('metro_ashot.png', '495aeeba46ea01153a30369b40ce33d923c4267c926a51227ba190c3cae1da8d', (50, 21), 'metro_ashot'),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--cells', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    for icon, (name, digest, size, weapon) in ICONS.items():
        data = (args.cells / name).read_bytes()
        got = hashlib.sha256(data).hexdigest()
        if got != digest:
            sys.exit(f'{args.cells / name}: not the cell this was made from (sha256 {got})')
        m046.ICON_SIZE = size
        image = m046.from_cell(Image.open(args.cells / name))
        image.save(args.out / 'bitmaps' / f'CombatLogWeapon{icon}.png', optimize=True)
        (args.out / 'src' / f'CombatLogWeapon{icon}.as').write_text(m046.CLASS.format(
            icon=icon, weapons=weapon, source=f'drawn from its lobby cell {name} (pack metro-weapons)',
            width=image.width, height=image.height), newline='\n')
    print(f'Wrote {len(ICONS)} icons to {args.out}/bitmaps and their classes to {args.out}/src')


if __name__ == '__main__':
    main()
