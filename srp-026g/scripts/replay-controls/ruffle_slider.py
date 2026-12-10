"""Give Ruffle the three state labels expected on the one-frame replay seek slider.

The Scaleform player accepts a missing frame label. Ruffle throws in Slider.draw.
Only the harness copy receives these frame labels.
"""
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tools/actionscript'))
import swf

movie = Path(sys.argv[1])
header, tags = swf.split(movie.read_bytes())
slider = next(number for number, name in swf.symbol_classes(tags) if name == 'SliderSrvF')
for index, (kind, record) in enumerate(tags):
    body = swf.payload(record)
    if kind == 39 and struct.unpack_from('<H', body)[0] == slider:
        assert struct.unpack_from('<H', body, 2)[0] == 1
        labels = b''.join(swf.tag(43, name + b'\0') for name in (b'default', b'disabled', b'focused'))
        tags[index] = kind, swf.tag(kind, body[:4] + labels + body[4:])
        break
else:
    raise ValueError('missing SliderSrvF sprite')
movie.write_bytes(swf.join(header, tags))
