"""The camp kitchen. Keep the two bouquets under the damaged enamel."""
from math import cos, hypot, pi, radians, sin, tau
from random import Random
import struct

import bcw
import supplies
from membrane import Format, Noise, block, dds, mips, normals, normal_block
from pavement import blank, grey, saturate

DONOR = 'props/kitchen/dishes'
GLAZE = 'level/09/srp/scald'
COUNTER = {'kitchen/teapot': 'level/09/srp/depot_kettle',
           'kitchen/pan_cooker_01': 'level/09/srp/depot_saucepan'}
MAPS = (('diffuse', ''), ('roughness', '_smap'), ('normal', '_nmap'))


def line(d, width):
    return max(0., 1.-abs(d)/width)


def wear(u, v, cloud, grain, grit):
    # Coordinates are thousandths of the original shared sheet. Heights
    # run along U inside the kettle, down V outside. At y=.155 the two
    # sides read U=552 and V=613. Keep the old shoreline level across both.
    fleck = .49*grain+.36*grit+.29*cloud
    shift = 1.24*cloud+.69*grain+.49*grit
    cut = salt = stain = ridge = 0.
    if 455 < u < 592 and 497 < v < 842:
        d = u-552+shift
        rim = line(u-584, 5)
        ledge = line(d, 3.6)+.52*line(d+5.8, 1.5)
        low = line(u-523+.65*shift, 2.5)
        # Trapped water has twice fallen. The highest ledge has a
        # black undercut, the next is still wet on its lower side.
        stain = .13+.48*saturate(-d/82)+.25*line(d+3, 2.5)
        salt = (.92*ledge+.64*low+.61*rim)*saturate(.91+fleck)
        salt += .27*saturate(.23+.69*cloud+.65*grain)*saturate((u-513)/32)
        cut = .8*rim+.57*line(v-766, 12)*line(u-578, 9)+.41*ledge
        ridge = .032*ledge-.026*line(d+3, 2)
    elif u > 616 and 567 < v < 708:
        # The near edge at +Z maps to U=696. Chips at the rolled rim
        # lead into two short oxide trails, stopping above the flowers.
        rim = line(v-577, 6)
        nick = line(u-697, 14)*line(v-579, 9)+line(u-891, 17)*line(v-576, 7)
        drips = line(u-700+.57*shift, 3.1)+.63*line(u-694+shift, 1.9)
        run = drips*saturate((624-v)/27)
        tide = line(v-613+shift, 2.6)
        heel = saturate((v-666)/29)
        cut = .76*rim+1.41*nick+.72*heel+.46*run
        salt = (.52*tide+.68*rim+.43*line(v-679+shift, 4))*saturate(.73+fleck)
        stain = .39*run+.34*heel+.11*saturate((v-599)/23)
        ridge = .045*line(v-579, 1.9)-.022*line(v-583, 1.6)
    elif 96 < u < 240 and 482 < v < 711:
        # The blue lid is a tilted disc. V decreases towards the player.
        # The spout flares around the opposite corners of the same island.
        x, y = u-170.3, v-637.7
        r = hypot(x, y)
        if r < 69:
            rim = line(r-64, 5.1)
            roll = line(r-54, 2.5)
            well = line(r-35, 2.1)
            seat = line(r-6, 6)
            split = line(x-19, 17)*line(y+59, 9)+line(x+58, 9)*line(y-17, 16)
            # A crescent of dried runoff on the low side of the lid.
            pool = line(hypot(x+5, y-13)-42+shift, 3.6)*saturate(y/31)
            cut = .84*rim+1.27*split+.93*seat+.23*roll
            salt = (.54*roll+.29*well+.78*pool+.54*rim)*saturate(.68+fleck)
            ridge = .088*roll+.044*well+.073*rim-.048*line(r-50, 2)
            stain = .56*seat+.28*pool+.19*line(r-50, 3)+.14*saturate((y-20)/24)
        else:
            lip = line(v-497, 10)
            run = line(u-155+.92*shift, 4.7)*saturate((548-v)/33)
            cut = .88*lip+.54*run+.82*line(v-578, 6)
            salt = (.84*lip+.78*run)*saturate(.83+fleck)
            stain = .17+.14*line(v-568, 14)
    elif u > 769 and 123 < v < 200:
        # Below the dark handle strip the saucepan's outside wraps twice
        # over this part of the sheet. No directional scratches here.
        foot = saturate((v-162)/28)
        cut = .22+.66*foot
        salt = .46*line(v-147+shift, 3)*saturate(.8+fleck)
        stain = .13+.31*foot
    elif (236 < u < 290 and 546 < v < 676 or
          648 < u < 697 and 124 < v < 169 or u > 646 and 76 < v < 123):
        # Black handle strap and the bare metal pivots.
        cut = .49+.42*line(v-79, 3)
        salt = .26*saturate(fleck+.05)
        stain = .06
    else:
        return None

    attack = cut+.72*fleck
    chip = saturate((attack-.68)*3.2)
    pit = saturate((attack+.44*grit-1.11)*4.7)
    edge = line(attack-.74, .19)
    chalk = saturate(salt+.21*edge)*(1.-.86*chip)
    soot = saturate(stain+.042*grain+.069*grit)
    relief = ridge+.11*chalk+.044*edge-.087*chip-.071*pit+.018*grit
    rough = saturate(.34+.037*grain+.12*soot+.38*chip+.49*chalk)
    return soot, chip, pit, chalk, relief, rough


def enamel(rgb, soot, chip, pit, chalk):
    # Dull iron with a warmer, thin return at the edges of a chip.
    iron = (137-102*pit, 66-40*pit, 33-10*pit)
    keep = (1.-.71*soot)*(1.-chip)*(1.-chalk)
    return tuple(round(c*keep+s*chip*(1.-chalk)+h*chalk)
                 for c, s, h in zip(rgb, iron, (219, 205, 166)))


def unpack(data, offset):
    # BC3 always uses the four-colour palette regardless of endpoint order.
    a, b, indices = struct.unpack_from('<HHI', data, offset+8)

    def rgb(x):
        return (round((x >> 11)*255/31), round(((x >> 5) & 63)*255/63), round((x & 31)*255/31))

    p, q = rgb(a), rgb(b)
    palette = (p, q, tuple((2*i+j)//3 for i, j in zip(p, q)), tuple((i+2*j)//3 for i, j in zip(p, q)))
    return [palette[(indices >> (2*i)) & 3] for i in range(16)]


def colour(data, offset, pixels):
    # Refit just the touched RGB blocks. Preserve the donor's alpha.
    def rgb565(rgb):
        r, g, b = rgb
        return round(r*31/255) << 11 | round(g*63/255) << 5 | round(b*31/255)

    luma = [2*r+4*g+b for r, g, b in pixels]
    hi, lo = max(luma), min(luma)
    a, b = rgb565(pixels[luma.index(hi)]), rgb565(pixels[luma.index(lo)])
    indices = 0
    if hi != lo:
        for i, t in enumerate(luma):
            indices |= (0, 2, 3, 1)[round(3*(hi-t)/(hi-lo))] << (2*i)
    struct.pack_into('<HHI', data, offset+8, a, b, indices)


def bake(raw):
    if raw[84:88] != b'DXT5' or struct.unpack_from('<2I', raw, 12) != (1024, 1024):
        raise ValueError('unexpected kitchen atlas')
    data = bytearray(raw)
    height = blank(512)
    rough = [[.48]*512 for _ in range(512)]
    rng = Random('north car / enamel')
    islands, scales = Noise(rng, 64, 64), Noise(rng, 233, 241)
    touched = {}
    # Only visit the islands used by the two dishes, plus their gutters.
    for left, top, right, bottom in ((640, 64, 1024, 208), (96, 488, 304, 732),
                                     (464, 508, 608, 864), (628, 580, 1024, 728)):
        for y in range(top, bottom):
            v = (y+.5)/1024
            for x in range(left, right):
                u = (x+.5)/1024
                change = wear(1000*u, 1000*v, islands(u, v), scales(u, v), rng.uniform(-1., 1.))
                if change is None:
                    continue
                soot, chip, pit, chalk, h, r = change
                height[y//2][x//2] += .25*h
                rough[y//2][x//2] += .25*(r-.48)
                key = x//4, y//4
                if key not in touched:
                    touched[key] = unpack(data, 128+16*(key[1]*256+key[0]))
                i = 4*(y%4)+x%4
                pixels = touched[key]
                pixels[i] = enamel(pixels[i], soot, chip, pit, chalk)

    # Propagate each edited quadrant into the next native mip. Untouched
    # blocks including the other dishes stay byte-identical.
    offset, n = 128, 1024
    while n >= 4:
        lower = {}
        for (x, y), pixels in touched.items():
            colour(data, offset+16*(y*(n//4)+x), pixels)
            if n == 4:
                continue
            key = x//2, y//2
            if key not in lower:
                lower[key] = unpack(data, offset+n*n+16*(key[1]*(n//8)+key[0]))
            for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1)):
                i = dx*2+dy*8
                square = (pixels[i], pixels[i+1], pixels[i+4], pixels[i+5])
                lower[key][2*(x%2)+8*(y%2)+dx+4*dy] = tuple(sum(c)//4 for c in zip(*square))
        touched = lower
        offset += n*n
        n //= 2
    return {'': bytes(data),
            '_smap': dds(512, mips(rough), lambda ts: block(ts, grey), Format.MASK),
            '_nmap': dds(512, normals(height), normal_block, Format.NORMAL)}


def brine(surface):
    # The kettle is level on the steel chest. The inside has nine flats,
    # offset ten degrees from +X. Interpolate each one to the waterline
    # instead of letting a circular cap poke through a thin wall.
    z0 = .074
    border = []
    for i in range(9):
        a = radians(10-i*40)
        border.append(complex(cos(a), sin(a)))
    rim = []
    for i, p in enumerate(border):
        q = border[(i+1) % len(border)]
        rim.extend((p, (p+q)*.5))
    # The worn waist is .093 m at the water's edge. Bury the outermost
    # return in the enamel. Let the meniscus catch the car's reflection.
    u, v = supplies.uv(supplies.WATER, .5, .5)

    def layer(r, height):
        return [((r*p.real-.0216, height, r*p.imag),
                 (u+r*p.real, v-r*p.imag)) for p in rim]

    flat = layer(.087, z0)
    surface.cap([point for point, _ in flat], 1, uv=(u, v))
    # Tangent follows the negative angle, so traverse from the outer
    # wall to the still centre for an upward-facing winding.
    rings = [layer(.096, z0+.003), layer(.091, z0+.0013), flat]
    surface.sheet([ring+[ring[0]] for ring in rings])


def scale(shell):
    # A broken white spill folds *over* the dark nick at the rim. Its
    # return inside stops on the old stain, above the standing water.
    for phase, arc, length in ((1.32, .545, .043), (1.983, .237, .022),
                               (3.66, .35, .033), (5.33, .239, .018)):
        rows = []
        for j in range(14):
            t = j/13
            a = phase+arc*t
            wick = (sin(t*pi)**.54)*(.75+.19*sin(4.2*j+phase)+.17*cos(3*j))
            row = []
            for k, (radius, y) in enumerate((
                    (.091, .201-length*wick), (.081-.003*wick, .198-length*.57*wick),
                    (.083-.005*wick, .207), (.086, .209+.008*wick),
                    (.092+.004*wick, .206), (.088+.016*wick, .201-.51*length*wick),
                    (.084, .2-length*wick))):
                p = (radius*cos(a)-.0216, y, radius*sin(a))
                row.append((p, (k*.053, .071*j+phase)))
            rows.append(row)
        shell.sheet(rows[::-1])
    # Flakes trapped by the spout and a few thin calcite rafts in the lee
    # of the mouth. Each protrudes above and returns into its receiver.
    for x, h, z, width, phase in (
            (.132, .192, .0057, .004, .2), (.138, .191, .004, .0031, 2.4),
            (-.033, .074, .076, .012, .8), (-.015, .074, .069, .006, 1.4),
            (-.047, .074, .067, .0071, 5.2), (.023, .074, -.058, .009, 1.8)):
        profile = [(0., .82), (.58, 1.), (1., .48)]
        rings = []
        for t, r in profile:
            ring = []
            for i in range(8):
                a = -tau*i/8
                radius = width*r*(1.+.19*sin(3*a+phase))
                ring.append((x+radius*cos(a), h-.0019+.005*t, z+.61*radius*sin(a)))
            rings.append(ring)
        shell.rings(rings, profile, phase, width, .005, tip_normal=1)


def build_files(stock, surface_type, chalk):
    files = {}
    instance = bcw.load(stock / f'material_instances/{DONOR}.material')
    effect = instance['material']['g_stage']['effect']
    linear = bcw.load(stock / 'textures/anomaly/anomaly_stalactite.options')
    linear['options']['srgb'] = 0
    options = {'': (stock / 'textures/decal/puddle.options').read_bytes(),
               '_smap': bcw.dump(linear),
               '_nmap': (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()}
    textures = bake((stock / f'textures/{DONOR}.dds').read_bytes())
    for channel, suffix in MAPS:
        path = GLAZE + suffix
        effect['texture_' + channel]['value'] = path
        files[f'textures/{path}.dds'] = textures[suffix]
        files[f'textures/{path}.options'] = options[suffix]
    files[f'material_instances/{GLAZE}.material'] = bcw.dump(instance)

    for original, model in COUNTER.items():
        source = stock / f'models/props/{original}.model'
        prefix = f'models/{model}.model/'
        settings = bcw.load(source / 'settings')
        settings.update(collision_enabled=False, walker_collision_enabled=False, game_material_settings={})
        for name, binding in settings['material_settings'].items():
            if binding['material_name'] != DONOR:
                raise ValueError(f'unexpected kitchen binding {name}')
            binding['material_name'] = GLAZE
            path = f'render/{name}/'
            props = bcw.load(source / path / 'export_properties')
            props['source']['texture_name'] = GLAZE
            files[prefix+path+'export_properties'] = bcw.dump(props)
            files[prefix+path+'converted_model'] = (source / path / 'converted_model').read_bytes()
        if original == 'kitchen/teapot':
            for name, material, sculpt in (('brine', supplies.MATERIAL, brine), ('scale', chalk, scale)):
                surface = surface_type()
                sculpt(surface)
                mesh, props = surface.files(name, material)
                settings['material_settings'][name] = dict(material_name=material, used_in_portals=False)
                settings['lod_hierrarchy']['LOD0']['surfaces'].append(name)
                files[prefix+f'render/{name}/converted_model'] = mesh
                files[prefix+f'render/{name}/export_properties'] = props
        header = bcw.load(source / 'render/export_properties')
        header['src_filename'] = model
        files[prefix+'render/export_properties'] = bcw.dump(header)
        files[prefix+'settings'] = bcw.dump(settings)
    return files
