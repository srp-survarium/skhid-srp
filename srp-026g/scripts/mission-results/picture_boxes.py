#!/usr/bin/env python3
"""picture_boxes.py <original lobby_menu.swf>: writes StashPictures.as, where in its cell each picture of the
icon sheets lies that a stash's item can come from. The game does not give a lobby icon's pixels back, so the
results screen sizes and centres a picture by this table (StashBox). Run it again for another original."""
import struct
import sys
import zlib
from pathlib import Path

# The sheets by their IconContainer names (LobbyMenu.parseSpriteSheets).
SHEETS = {'consumables': 'LobbyMenu_AmmoIcons', 'equipment': 'LobbyMenu_EquipmentIcons',
          'vouchers': 'LobbyMenu_VoucherIcons', 'weapons': 'LobbyMenu_WeaponIcons'}
CELL_WIDE, CELL_HIGH, ROW = 171, 83, 91
# A pixel this faint is a shadow's edge, not the picture.
SEEN = 40
OUT = Path(__file__).resolve().parents[2] / 'flash/lobby_menu/src/survarium/controls/StashPictures.as'


def bitmaps(data):
    """{symbol name: (width, height, ARGB bytes)} of the movie's lossless bitmaps."""
    body = zlib.decompress(data[8:]) if data[:3] == b'CWS' else data[8:]
    at = (5 + 4 * (body[0] >> 3) + 7) // 8 + 4
    images, names = {}, {}
    while at < len(body):
        head = struct.unpack_from('<H', body, at)[0]
        at += 2
        tag, length = head >> 6, head & 0x3F
        if length == 0x3F:
            length = struct.unpack_from('<I', body, at)[0]
            at += 4
        chunk = body[at:at + length]
        at += length
        if tag == 36 and chunk[2] == 5:
            ident, _, width, height = struct.unpack_from('<HBHH', chunk)
            images[ident] = (width, height, zlib.decompress(chunk[7:]))
        elif tag == 76:
            place = 2
            for _ in range(struct.unpack_from('<H', chunk)[0]):
                ident = struct.unpack_from('<H', chunk, place)[0]
                end = chunk.index(0, place + 2)
                names[chunk[place + 2:end].decode()] = ident
                place = end + 1
    return {name: images[ident] for name, ident in names.items() if ident in images}


def boxes(width, height, argb):
    """{icon id: [x, y, width, height]} of the cells that hold a picture; the ids go down the columns."""
    rows = height // ROW
    found = {}
    for column in range(width // CELL_WIDE):
        for row in range(rows):
            lines, ends = [], []
            for y in range(CELL_HIGH):
                start = ((row * ROW + y) * width + column * CELL_WIDE) * 4
                seen = [x for x, alpha in enumerate(argb[start:start + CELL_WIDE * 4:4]) if alpha > SEEN]
                if seen:
                    lines.append(y)
                    ends += [seen[0], seen[-1]]
            if lines:
                found[column * rows + row] = [min(ends), lines[0], max(ends) + 1 - min(ends), lines[-1] + 1 - lines[0]]
    return found


def main():
    movie = bitmaps(Path(sys.argv[1]).read_bytes())
    sheets = []
    for sheet, symbol in SHEETS.items():
        entries = [f'{ident}:[{",".join(map(str, box))}]' for ident, box in boxes(*movie[symbol]).items()]
        lines = ',\n'.join('            ' + ','.join(entries[at:at + 5]) for at in range(0, len(entries), 5))
        sheets.append(f'         "{sheet}":{{\n{lines}\n         }}')
    source = """package survarium.controls
{
   import flash.geom.Rectangle;

   // Made by scripts/mission-results/picture_boxes.py from the original movie: do not edit.
   // Where in its 171 x 83 cell each picture lies: sheet, icon id, [x, y, width, height].
   public class StashPictures
   {
      private static const BOXES:Object = {
%s
      };

      // null for a picture the original movie does not have.
      public static function box(sheet:String, icon:int) : Rectangle
      {
         var at:Array = BOXES[sheet] != null ? BOXES[sheet][icon] : null;
         return at != null ? new Rectangle(at[0],at[1],at[2],at[3]) : null;
      }
   }
}
""" % ',\n'.join(sheets)
    OUT.write_bytes(source.encode())


if __name__ == '__main__':
    main()
