"""Write bitmaps/<picture>Tile.jpg, a third of the size, and its class src/<picture>Tile.as, for
each map picture of pictures/ (Level*).

    nix shell --impure --expr 'with import <nixpkgs> {}; python3.withPackages (p: [p.pillow])' \
        -c python3 srp-026g/flash/lobby_menu/map_tiles.py

A map's picture is decoded only while the loading screen shows it (pictures/); the rooms cut their
cards (at most 330 x 190) from its tile, a library bitmap, decoded with the movie. Run it again when a
map picture is added or changed.
"""
from pathlib import Path

from PIL import Image

TREE = Path(__file__).resolve().parent
CLASS = '''package
{{
   import flash.display.BitmapData;

   // A third of the map picture {picture} (pictures/; bitmaps/, made by map_tiles.py): the rooms' cards.
   public dynamic class {name} extends BitmapData
   {{

      public function {name}(w:int = {width}, h:int = {height})
      {{
         super(w,h);
      }}
   }}
}}
'''

for picture in sorted((TREE / 'pictures').glob('Level*')):
    if picture.name.endswith('.alpha.png'):
        continue
    image = Image.open(picture).convert('RGB')
    tile = image.resize((round(image.width / 3), round(image.height / 3)), Image.LANCZOS)
    name = f'{picture.stem}Tile'
    tile.save(TREE / 'bitmaps' / f'{name}.jpg', quality=92, optimize=True, progressive=False)
    (TREE / 'src' / f'{name}.as').write_text(
        CLASS.format(picture=picture.stem, name=name, width=tile.width, height=tile.height))
    print(name, tile.size)
