#!/usr/bin/env python3
"""make_weapon_icons_metro_hard.py: the kill feed's icons of the five hard workshop weapons
(pack metro-weapons-hard; ../../docs/notes/kill-feed-icons.md).

usage: python3 -I make_weapon_icons_metro_hard.py --cells <folder> --out <hud folder> [--lobby <lobby folder>]

--cells  the pack's icons folder (metro-weapons-hard-<n>/icons: the guns' lobby icons)
--out    srp-026g/flash/hud: writes bitmaps/CombatLogWeapon<icon>.png and src/CombatLogWeapon<icon>.as
--lobby  optional srp-026g/flash/lobby_menu: also writes matching bitmaps/KillFeedWeapon<icon>.png and
         src/KillFeedWeapon<icon>.as (identical pixels/text to make_lobby_weapon_icons.py)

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
    111: ('metro_tikhar.png', 'b2eb7f8ad88478a07182c86456ecbde78721898fc67479553d5092cfe2107179', (50, 21), 'metro_tikhar'),
    112: ('metro_railgun.png', '7502140550c9b8ee7f32e3b095e3e19376341dc18a960c648b43e93fac074bc2', (56, 21), 'metro_railgun'),
    113: ('metro_helsing.png', '683b84ba35cee4dc8286a8fc662309d75c93cba0bccd3f7b3d85e7c609ab4c85', (50, 21), 'metro_helsing'),
    114: ('metro_flamethrower.png', '5ef18137ae20c4924c5cbc5be0a1b7161ea067547d4993b955adde9145df3db7', (56, 21), 'metro_flamethrower'),
    115: ('metro_gatling.png', '2e6bb4d98ac8fb53bced21ef582888fafab8861512bc297bc228a8f22606df4a', (56, 21), 'metro_gatling'),
}


def trim_and_save(image, path):
    image = image.convert('RGBA')
    box = image.getchannel('A').getbbox()
    if box is not None:
        image = image.crop(box)
    image.save(path, optimize=True)
    return image.size


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--cells', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--lobby', type=Path)
    args = parser.parse_args()
    for icon, (name, digest, size, weapon) in ICONS.items():
        data = (args.cells / name).read_bytes()
        got = hashlib.sha256(data).hexdigest()
        if got != digest:
            sys.exit(f'{args.cells / name}: not the cell this was made from (sha256 {got})')
        m046.ICON_SIZE = size
        image = m046.from_cell(Image.open(args.cells / name))
        hud_png = args.out / 'bitmaps' / f'CombatLogWeapon{icon}.png'
        image.save(hud_png, optimize=True)
        (args.out / 'src' / f'CombatLogWeapon{icon}.as').write_text(m046.CLASS.format(
            icon=icon, weapons=weapon, source=f'drawn from its lobby cell {name} (pack metro-weapons-hard)',
            width=image.width, height=image.height), newline='\n')
        if args.lobby is not None:
            w, h = trim_and_save(Image.open(hud_png), args.lobby / 'bitmaps' / f'KillFeedWeapon{icon}.png')
            (args.lobby / 'src' / f'KillFeedWeapon{icon}.as').write_text(
                'package\n{\n   import flash.display.BitmapData;\n\n'
                f'   // The kill feed\'s weapon icon {icon} (ui_desc/combat_log_icon), from the hud\'s: made by\n'
                '   // scripts/kill-feed-icons/make_lobby_weapon_icons.py (bitmaps/, which the build adds).\n'
                f'   public dynamic class KillFeedWeapon{icon} extends BitmapData\n   {{\n'
                f'      public function KillFeedWeapon{icon}(w:int = {w}, h:int = {h})\n      {{\n'
                '         super(w,h);\n      }\n   }\n}\n', encoding='utf-8', newline='\n')
    print(f'Wrote {len(ICONS)} icons to {args.out}/bitmaps and their classes to {args.out}/src')


if __name__ == '__main__':
    main()
