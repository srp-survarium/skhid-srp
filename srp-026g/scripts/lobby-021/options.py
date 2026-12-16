"""0.21 Esc menu and the settings sheet, including the current options."""
from dataclasses import replace
import struct

from layouts import children
import references as ref
import swf

WINDOWS = {name: name for name in ('SrvActionMenu', 'ButtonBarMenu', 'DefaultButtonBarChat', 'ButtonCloseWindow2',
           'InventoryTabButton', 'SvButton1', 'SvButton2', 'EqButton', 'SrvSettingsWndow',
           'McMeesageBackground_01', 'ContextPattern', 'MessageSmallBackground', 'SetingsButton',
           'SliderSrv', 'sliderThumb', 'sliderTrack', 'sliderTrackSel', 'SrvOptionSlider')}


def assemble(definitions, names, visit, pages, page_names, page):
    for name in WINDOWS:
        if name not in ('SrvSettingsWndow', 'SrvOptionSlider'):
            visit(names[name])
    # Bindings uses the same metal as Esc. Export the bitmap that the
    # original frame wraps so its existing nine-slice renderer can draw it.
    plate = children(definitions[names['MessageSmallBackground']][1], names)[1]
    kind, raw = definitions[plate.cid]
    body = swf.payload(raw)
    at, = ref._shape_bitmaps(body, ref.SHAPES[kind])
    names['ActionPlateArt'] = visit(struct.unpack_from('<H', body, at)[0])

    def sources(name):
        raw = next(raw for k, raw in pages if k == ref.SPRITE and
                   struct.unpack_from('<H', swf.payload(raw))[0] == page_names[name])
        return children(definitions[names[name]][1], names), children(raw, page_names)

    def stock(key):
        return replace(old[key], cid=visit(old[key].cid))

    def control(key):
        return replace(live[key], cid=page(live[key].cid))

    frames = {}

    def window(name, parts):
        symbol = names[name]
        body = struct.pack('<HH', symbol, 1) + b''.join(p.tag(i) for i, p in enumerate(parts, 1))
        frames[symbol] = swf.tag(ref.SPRITE, body + swf.tag(1, b'') + swf.tag(0, b''))

    # The old border has a central divider and a 30 px tab rail. Run its
    # lower rule only from the last bevel to the right edge.
    old, live = sources('SrvSettingsWndow')
    parts = [stock(1), control('textFieldLabel'), control('bottomContainer'),
             control('settings_content').scaled(1, 1, left=23, top=37),
             stock('tabs'), stock(211).scaled(-33 / 110, 1, left=646, top=15), stock('btn_close'),
             stock('btn_accept'), stock('btn_cancel')]
    window('SrvSettingsWndow', parts)

    # Preserve the label and editable value used by today's controls. The
    # track, thumb, value indicator and recessed well are the 0.21 slider.
    old, live = sources('SrvOptionSlider')
    window('SrvOptionSlider', [stock(1).scaled(266 / 311, 23 / 29, top=-6),
             stock('slider').scaled(1, 1, left=16, top=-1),
             control('textField').scaled(1, 1, top=-29),
             control('textFieldValue').scaled(1, 1, left=211, top=-7)])
    return frames
