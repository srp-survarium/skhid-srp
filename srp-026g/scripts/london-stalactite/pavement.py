"""The water table is just below the floor.

The original parking UVs span 4.34 m on the slab and about 4.14 m on
the sand. Work in that scale, so a pebble and its relief stay together
as they fall through the mip chain. The painted piers have 6.4 m of
limewash per tile. Keep the original atlas for the hazard stripes and
stencilled numbers.
"""
from array import array
from enum import Enum
from math import cos, floor, hypot, sin, tau
from random import Random
import struct

import bcw
from blackout import PORTS
import grit
from membrane import Format, Noise, block, dds, mips, normals, normal_block, reduce


class Layer(Enum):
    TAR = 'spalled'
    SILT = 'shoal'
    PLASTER = 'limewash'

    @property
    def path(self):
        return 'level/09/srp/' + self.value


DIM = 2048
PARKING = 'level/level_09/asphalt'
PIERS = 'level/level_09/concrete_color_crack_vc'
SAND = {'sand_base_s': 'terrain_tile_aref/sand_base', 'sand_base_aref_s_vc': 'terrain_tile_aref/sand_base_alpha_vc'}


def blank(n):
    return [array('f', [0.])*n for _ in range(n)]


def saturate(x):
    return min(1., max(0., x))


def chips(rng, n, layer):
    """Broken aggregate. Scatter the small chips in the lee of the large.

    The light plane, the opposite bruised edge and the sunken gap below
    it are cut from the same footprint. Work across all four tile edges.
    """
    color, height = blank(n), blank(n)
    dry = layer == Layer.TAR
    for _ in range(2400 if dry else 1500):
        x0, y0 = rng.random()*n, rng.random()*n
        wind = rng.random()*tau if dry else .45 + rng.gauss(0., .65)
        a, b = cos(wind), sin(wind)
        size = (1.7 + 7.3*rng.random()**3)*n/DIM
        for i in range(rng.randint(3, 10)):
            speed = rng.expovariate(.21) * size
            delta = rng.gauss(0., size*1.35)
            x = x0+speed*a-delta*b
            y = y0+speed*b+delta*a
            radius = size*(.72 if i else 1.)*rng.uniform(.43, 1.15)
            # A few broken scales of the crust lead each long trail of grit.
            shale = not dry and i == 0 and size > 7.1*n/DIM
            if shale:
                radius *= 1.94
            if radius < .5:
                continue
            angle = wind+rng.uniform(-1.6, 1.6)
            c, s = cos(angle)/radius, sin(angle)/radius
            narrow = rng.uniform(1.02, 2.95 if dry else 3.8)
            sheen = rng.uniform(-.135, .23) if dry else rng.uniform(-.14, .142)
            tilt = rng.uniform(-.068, .068)
            rise = min(.081, .017*radius*DIM/n)
            for j in range(floor(y-radius), floor(y+radius)+1):
                row, relief = color[j % n], height[j % n]
                for k in range(floor(x-radius), floor(x+radius)+1):
                    u = (k-x)*c+(j-y)*s
                    v = ((j-y)*c-(k-x)*s)*narrow
                    d = u*u+v*v+.32*abs(u*v)
                    if shale:
                        d = max(.59*d, abs(.91*u+.47*v), abs(.24*u-v), abs(.77*u-.53*v))
                    if d < 1:
                        w = min(1., (1.-d)*3.1)
                        row[k % n] = (sheen+tilt*u)*w-.094*(1.-w)
                        relief[k % n] = rise*(w*(.78+.22*v) - .21*(1.-w))
    return color, height


def joints(rng, n):
    """Fissures fork while the asphalt corrodes under a thin film of salt."""
    hit = blank(n)

    def cut(x, y, angle, length, radius, depth):
        bearing = angle
        for j in range(length):
            if j and j % 13 == 0:
                bearing += (angle-bearing)*.27 + rng.gauss(0., .39)
            if depth and length//6 < j < length*.8 and rng.random() < .008:
                cut(x, y, bearing+rng.choice((-1, 1))*rng.uniform(.69, 1.38),
                    rng.randrange(26, 132), radius*.59, depth-1)
            dx, dy = cos(bearing), sin(bearing)
            kink = rng.uniform(-.72, .72)
            x, y = x+dx-kink*dy, y+dy+kink*dx
            w = radius*(.36+.64*sin(j*tau*.5/length)) * rng.uniform(.78, 1.19)
            for i in range(floor(y-w), floor(y+w)+1):
                row = hit[i % n]
                for k in range(floor(x-w), floor(x+w)+1):
                    row[k % n] = max(row[k % n], 1.-hypot(k-x, i-y)/w)

    for _ in range(10):
        cut(rng.random()*n, rng.random()*n, rng.random()*tau,
            round(rng.uniform(.09, .42)*n), rng.uniform(2.5, 6.)*n/DIM, 2)
    return hit


def bed(layer, n):
    rng = Random(layer.value)
    tar = layer == Layer.TAR
    tones, rock = chips(rng, n, layer)
    spec = blank(n)
    cracks = joints(rng, n) if tar else None
    cloud, wash, cut, grit, pores = (Noise(rng, *wh) for wh in (
        (4, 5), (11, 12), (43, 49) if tar else (22, 43), (133, 158), (403, 397)))
    for j in range(n):
        v = (j+.5)/n
        colors, heights, masks = tones[j], rock[j], spec[j]
        for i in range(n):
            u = (i+.5)/n
            drift = cloud(u, v)
            slab = wash(u, v)
            p, q = u+.012*slab, v+.032*drift+.008*slab
            vein, fleck, pit = cut(p, q), grit(p, q), pores(u, v)
            grain = rng.random()-.5
            if tar:
                # Broken dark binder, pale polished inclusions and calcite
                # precipitating along one interrupted shoulder of the crack.
                joint = cracks[j][i]
                salt = max(0., 1.-abs(joint-.26)*7.)*saturate(.31+.95*vein+.52*fleck)
                split = max(0., joint-.25)
                porous = max(0., pit+.5*fleck-.39)
                damp = saturate(.34+.68*drift+.4*slab+.19*vein)
                tone = (.456-.076*damp+.038*slab+.043*vein+.06*fleck+.056*pit+.089*grain
                        +.177*salt-.38*split-.16*porous)
                h = .07*slab+.054*vein+.034*fleck+.021*pit+.019*grain-.069*porous+.05*salt-.20*split
                mask = .074+.12*damp+.05*fleck+.083*joint-.06*porous
            else:
                # The last wash cut obliquely through earlier ripples.
                # Long crests break at the overlap, leaving flat tongues
                # of silt with mica on the wet side of the bank.
                washout = saturate(.51+.83*drift+.31*slab)
                old = cos(tau*(17*q-3*p)+.92*vein+1.4*slab+.13*fleck)
                new = cos(tau*(11*q+4*p)+2.7*slab+.73*vein)
                wave = (.69-.64*washout)*old + .43*washout*new
                bank = max(0., wave)**3
                mica = max(0., pit+.33*fleck+.27*grain-.55)
                damp = saturate(.46+.53*drift-.44*slab+.13*wave+.2*vein)
                edge = bank*saturate(.52+slab+.59*fleck)
                # U climbs the bank. 3U + V follows its long contour while
                # wrapping both axes. Two close water marks break into flakes
                # around the grit. A darker undercut trails the lower edge.
                tide = (3*p + q + .11*drift + .021*vein + .0036*fleck
                        + .0018*pit + .018*bank + .003*grain) % 1 - .5
                scale = saturate(.38+.73*drift-.52*slab+.64*vein-.29*fleck+.14*pit)
                lip = scale*(max(0., 1.-abs(tide)*58.)
                             + .56*max(0., 1.-abs(tide+.039+.014*slab)*96.))
                pool = max(0., 1.-abs(tide+.062)*13.)*scale
                # The higher, friable silt is peeling away in patches. Deep
                # hollows collect dark grains behind the paler broken faces.
                stain = .31*drift+.34*slab+.35*vein+.081*fleck+.031*pit
                peel = saturate((stain-.23)*14.)
                split = max(0., 1.-abs(stain-.22)*22.)
                tone = (.437-.076*damp+.038*slab+.035*vein+.037*fleck+.032*pit
                        +.084*grain+.082*edge+(.16+.18*damp)*mica
                        +.165*lip-.069*pool+.031*peel-.056*split)
                h = (.153*wave+.112*bank+.12*slab+.095*vein+.036*fleck+.021*pit
                     +.015*grain+.038*mica+.063*lip-.034*pool+.021*peel-.022*split)
                mask = .047+.063*damp+.021*fleck+.18*mica+.037*lip+.092*pool-.026*peel
            colors[i] = saturate(tone+colors[i])
            heights[i] += h
            masks[i] = saturate(mask)
    return tones, rock, reduce(spec)


def tar(t):
    return round(31*t) << 11 | round(62*t) << 5 | round(30*t**1.035)


def sand(t):
    return round(31*t) << 11 | round(58*t) << 5 | round(27*t**1.085)


def plaster(n):
    """Blue-green paint breaking off a warmer concrete core.

    V runs down each pier. Hairline cracks cut through both coats. Long
    dark runs follow them downwards into the flaked edges of old paint.
    """
    rng = Random('flood under the bay numbers')
    tones, rock, spec = blank(n), blank(n), blank(n)
    cracks = joints(rng, n)
    cloud, chips, grain, pores, streak = (Noise(rng, *wh) for wh in (
        (8, 7), (39, 36), (137, 171), (437, 453), (211, 7)))
    for j in range(n):
        v = (j+.5)/n
        colors, heights, masks = tones[j], rock[j], spec[j]
        for i in range(n):
            u = (i+.5)/n
            base, island = cloud(u, v), chips(u, v)
            grit, fine = grain(u, v), pores(u, v)
            run = streak(u+.002*base, v)
            speck = rng.uniform(-1., 1.)
            fault = cracks[j][i]
            # The face beside the Ford in the eastern study spans U=.864
            # to .962. A hand-sized piece has peeled just above the stripe.
            spot = max(0., 1.-hypot((u-.924)/.053, (v-.487)/.066))
            lost = (.66*base + .32*island + .19*grit + .105*fine + .054*speck
                    + 1.42*spot + .53*fault - .52)
            core = saturate(.5+lost*14)
            flake = max(0., 1.-abs(lost+.049)*12)
            hole = max(0., fine-.37*speck+.19*grit-.79)
            damp = saturate((run-.09-.29*base+.18*grit)*1.48)
            chalk = saturate((island+.37*run-.17*grit-.45)*2)
            colors[i] = saturate(.424+.043*base+.032*island+.028*grit+.035*fine
                                 +.023*speck-.23*hole-.087*damp+.058*chalk
                                 +.211*core+.091*flake-.38*fault)
            heights[i] = (.027*speck+.038*fine+.024*grit-.29*hole-.27*fault
                          -.131*core+.081*flake+.021*chalk)
            masks[i] = saturate(.21+.11*damp-.117*core+.033*grit+.029*fine)
    return tones, rock, reduce(spec)


def patinated(t):
    # Keep red monotone for BC1 endpoint ordering while shifting the
    # exposed concrete towards ochre and the darker paint towards green.
    cool = max(0., .5-abs(t-.355)*3.)
    return round(31*t) << 11 | round(60*t+9*cool) << 5 | round(26*t+3*cool)


def grey(t):
    return round(31*t) << 11 | round(63*t) << 5 | round(31*t)


def bake(layer, n=DIM):
    tones, heights, spec = plaster(n) if layer == Layer.PLASTER else bed(layer, n)
    tint = {Layer.TAR: tar, Layer.SILT: sand, Layer.PLASTER: patinated}[layer]
    yield '', dds(n, mips(tones), lambda ts: block(ts, tint))
    yield '_nmap', dds(n, normals(heights), normal_block, Format.NORMAL)
    yield '_smap', dds(n//2, mips(spec), lambda ts: block(ts, grey), Format.MASK)


def slab(port):
    return f'level/09/srp/{port}_pavement'


def materials(port):
    yield slab(port), PARKING, Layer.TAR
    yield f'level/09/srp/{port}_piers', PIERS, Layer.PLASTER
    for surface in grit.SAND:
        yield grit.sand(port, surface), SAND[surface], Layer.SILT


def build_files(stock, packs):
    files = {}
    options = (stock / 'textures/anomaly/anomaly_stalactite.options').read_bytes()
    normal = (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()
    linear = bcw.loads(options)
    linear['options']['srgb'] = 0
    settings = {'': options, '_nmap': normal, '_smap': bcw.dump(linear)}
    for layer in Layer:
        for suffix, data in bake(layer):
            name = 'textures/' + layer.path + suffix
            files[name + '.dds'] = data
            files[name + '.options'] = settings[suffix]
    for port, pack in PORTS.items():
        for name, old, layer in materials(port):
            source = packs / pack / 'files' / f'material_instances/ported/{port}/{old}.material'
            material = bcw.load(source)
            effect = material['material']['g_stage']['effect']
            effect['texture_diffuse']['value'] = layer.path
            effect['texture_normal']['value'] = layer.path + '_nmap'
            effect['texture_roughness']['value'] = layer.path + '_smap'
            files[f'material_instances/{name}.material'] = bcw.dump(material)
    return files


def surfaces(port):
    for name, old, layer in materials(port):
        if layer != Layer.SILT:
            yield old.split('/')[-1], f'ported/{port}/{old}', name


def check_files(packs, files):
    for port, pack in PORTS.items():
        for name, old, layer in materials(port):
            mat = bcw.loads(files[f'material_instances/{name}.material'])
            source = bcw.load(packs / pack / 'files' / f'material_instances/ported/{port}/{old}.material')
            for key, suffix in (('diffuse', ''), ('normal', '_nmap'), ('roughness', '_smap')):
                channel = 'texture_' + key
                effect = mat['material']['g_stage']['effect']
                assert effect[channel]['value'] == layer.path + suffix
                effect[channel] = source['material']['g_stage']['effect'][channel]
            assert source == mat
    for layer in Layer:
        for suffix, n, kind in (('', DIM, Format.BC1), ('_nmap', DIM, Format.NORMAL),
                                ('_smap', DIM//2, Format.MASK)):
            path = 'textures/' + layer.path + suffix
            data = files[path+'.dds']
            opt = bcw.loads(files[path+'.options'])['options']
            code, srgb = kind.value
            assert data[:4] == b'DDS ' and data[84:88] == code and data[-1] == srgb == opt['srgb']
            assert opt['format'] == ('NORMAL_MAP' if kind == Format.NORMAL else 'DXT1')
            h, w, size, _, levels = struct.unpack_from('<5I', data, 12)
            assert h == w == n and levels == n.bit_length()-2
            scale = 1 if kind == Format.NORMAL else 2
            assert len(data) - 128 == size == 1 + sum((n >> i)**2//scale for i in range(levels))
