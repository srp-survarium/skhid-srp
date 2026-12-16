"""Put the test driver on the original timeline. Loader.load constructs its
root without a Stage, which fails the game's DragManager.init in Ruffle."""
from pathlib import Path
import struct
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools/actionscript'))
import swf

work = Path(sys.argv[1])
header, tags = swf.split((work / 'lobby_menu.swf').read_bytes())
driver = sys.argv[2]
_, harness = swf.split((work / (driver + '.swf')).read_bytes())
sid = max(swf.character_ids(tags)) + 1
out = []
for k, raw in tags:
    if k == 76:
        out.append((39, swf.tag(39, struct.pack('<HHHH', sid, 1, 64, 0))))
        out.extend(t for t in harness if t[0] == 82)
        raw = swf.symbol_class(swf.symbol_classes(tags) + [(sid, driver)])
    if k == 1:
        out.append((26, swf.tag(26, struct.pack('<BHHB', 6, 1, sid, 0))))
    if k == 9:
        raw = swf.tag(9, bytes.fromhex('30302c'))
    out.append((k, raw))
(work / 'test.swf').write_bytes(swf.join(header, out))
