"""Block-compressed mip chains for London's calcite, waterlines and luminous seams."""
from enum import Enum
from math import cos, exp, sin, tau
from random import Random
import struct


def rind(u, v):
    # The base and point gather to a dark knot. Warp a bundle of long,
    # narrow vessels round the swelling, then fork it into smaller veins.
    a = tau*u
    v += .036*sin(2*a + v*12) + .022*cos(4*a - v*8)
    a += .16*sin(8*v + a) + .062*cos(19*v - 3*a) + .021*sin(41*v + 5*a)
    stem = 5*a + 4*v + .36*cos(8*a + 9*v)
    split = 2*stem + 2.7*sin(12*v + 2*a) + .67*cos(13*a - 7*v)
    fibre = .5 + .5*cos(57*a + 7*cos(2*a + 6*v) + 10*v)
    grain = .5 + .5*sin(71*a + 171*v + 4*cos(11*a - 121*v))
    pulse = exp(-16*(v-.69)**2)
    soft = exp(-1.6*(1 + cos(stem)))
    veins = exp(-29*(1 + cos(split))) + .8*exp(-48*(1 + cos(stem)))
    # Thin lamellae cross the vascular grain of the translucent calcite.
    # In a long view the occluded bands must survive mip filtering. Only
    # the tightest seams should reach the white point at peak intensity.
    front = .5 + .5*cos(30*v + 1.9*sin(a*3+12*v) - 4.2*cos(a+5*v) + .21*fibre)
    cap = .24 + .76*front**.66
    value = .042 + pulse*(cap*(.16 + .28*soft + .073*fibre + .027*grain) + .53*veins)
    return min(1., value)


def nacre(t):
    return round(t*29) << 11 | round(t*63) << 5 | round(t*30)


def ochre(t):
    return round(30*t) << 11 | round(60*t**1.07) << 5 | round(29*t**1.14)


def block(values, rgb565):
    # Endpoints lie on a single colour ramp, so interpolate the intensity.
    hi, lo = max(values), min(values)
    a, b = rgb565(hi), rgb565(lo)
    indices = 0
    if a != b:
        for i, t in enumerate(values):
            slot = (0, 2, 3, 1)[round(3*(hi-t)/(hi-lo))]
            indices |= slot << (i*2)
    return struct.pack('<HHI', a, b, indices)


class Noise:
    """Periodic value noise. Stretch the grid vertically for thin runnels."""
    def __init__(self, rng, width, height):
        self.rows = [[rng.uniform(-1., 1.) for _ in range(width)] for _ in range(height)]

    def __call__(self, u, v):
        w, h = len(self.rows[0]), len(self.rows)
        x, y = u % 1 * w, v % 1 * h
        i, j = int(x), int(y)
        x, y = x-i, y-j
        x, y = x*x*(3-2*x), y*y*(3-2*y)
        a, b = self.rows[j], self.rows[(j+1) % h]
        k = (i+1) % w
        return (a[i]*(1-x) + a[k]*x)*(1-y) + (b[i]*(1-x) + b[k]*x)*y


def tufa(size):
    """Pore rims in the dry crust, stair-step ledges and narrow wet cuts.

    Displaced level sets break apart and coalesce as the substrate changes.
    Only the most continuous seams run parallel with the wall of the leak.
    """
    rng = Random('limestone through reinforcing mesh')
    bank, fold, cloud, drip, grit, pores, aggregate, wash, fines = [
        Noise(rng, w, h) for w, h in ((4, 3), (10, 7), (22, 21), (58, 12),
                                     (74, 73), (211, 255), (136, 158), (14, 4), (405, 381))]
    tones, relief, veins, chalk, rough = [], [], [], [], []
    for y in range(size):
        row, heights, channels, dry, resistance = [], [], [], [], []
        v = (y+.5)/size
        for x in range(size):
            u = (x+.5)/size
            base, channel = bank(u, v), fold(u, v)
            p, q = u + .016*channel + .025*base, v + .019*channel + .045*base
            fleck = cloud(p, q)
            stripe = drip(p + .004*fleck, v)
            g, pit = grit(p, q), pores(u, v)
            c, grain = aggregate(u+.003*g, v+.004*stripe), fines(u, v)
            dust = rng.uniform(-.041, .041)
            tide = wash(u+.007*channel+.002*g, v)
            # Pitted, dry limestone retains parallel rows of small scale.
            # The darkest points are the shear faces and narrow holes.
            pore = max(0., min(1., (pit+.32*grain+.27*c-.44)*3.3))
            grain_edge = max(0., 1-abs(c-.17)*5)
            broken = c*.49+g*.39+pit*.18+grain*.19
            crust = min(1., max(0., .5+(fleck*.69+tide*.62+broken*.7)*3.1))
            crag = max(0., 1-abs(channel+fleck*.51+broken*.33-.12)*11)
            # Laminations end against breaks in the rock. Moving the thin
            # edges independently keeps broad bands off the exposed eaves.
            trace = sin(tau*11*q + 3.5*fleck + 1.15*g + .4*c)
            edge = max(0., trace)**8*max(0., .22+.66*tide+.19*broken)
            bed = sin(tau*6*q+3.1*channel+1.6*fleck+.22*g)
            dark = max(0., -bed)**8 * (.41+.36*channel)
            wet = max(0., min(1., (stripe+.8*tide+.19*broken-.25)*2.1))
            roughness = (.102*g+.063*c+.056*pit+.044*grain+.035*grain_edge
                         -.189*pore-.164*crag + dust)
            tone = (.387+.101*base+.087*channel+.047*fleck+.107*crust
                    +.102*edge-.114*dark-.103*wet+roughness)
            row.append(max(.046, min(.94, tone)))
            dry.append(max(.044, min(.94, .429+.078*base+.127*tide+.07*fleck
                                      +.123*crust-.096*wet+1.11*roughness)))
            heights.append(.304*channel+.19*fleck+.13*stripe+.049*g+.082*crust
                           +.043*edge+.022*c+.009*pit+.0048*grain-.027*pore-.041*crag)
            # A rough, dry face and a polished interior can share an albedo.
            # Encode the difference as a linear mask for the deferred shader.
            resistance.append(min(.97, max(.06, .69+.092*g+.16*crust-.49*wet-.09*tide)))
            exposed = max(0., min(1., (stripe+.72*fleck-.09)*1.6))
            cut = max(0., -bed)**21 + .45*max(0., 1-abs(bed+.54)*8)
            channels.append(min(1., .018+.75*exposed*cut*(.7+.3*pit)+.22*crag*wet))
        tones.append(row)
        relief.append(heights)
        veins.append(channels)
        chalk.append(dry)
        rough.append(resistance)
    return tones, relief, veins, chalk, rough


def alpha_block(xs):
    # A constant block has identical endpoints and zero selectors.
    x0, x1 = max(xs), min(xs)
    xbits = 0
    if x0 != x1:
        for i, x in enumerate(xs):
            xbits |= (0, 2, 3, 4, 5, 6, 7, 1)[round(7*(x0-x)/(x0-x1))] << (3*i)
    return bytes((x0, x1)) + xbits.to_bytes(6, 'little')


def normal_block(slope):
    # DXT5nm stores tangent X in alpha and Y in green.
    xs, ys = zip(*slope)
    return alpha_block(xs) + block(ys, lambda y: round(y*63/255) << 5)


def normals(heights):
    def slope(x, y):
        dx = (heights[y][x-1] - heights[y][(x+1) % n])*n/233
        dy = (heights[y-1][x] - heights[(y+1) % n][x])*n/233
        scale = 127/(1 + dx*dx + dy*dy)**.5
        return round(127.5 + scale*dx), round(127.5 + scale*dy)

    n = len(heights)
    while n >= 4:
        yield [[slope(x, y) for x in range(n)] for y in range(n)]
        heights = reduce(heights)
        n //= 2


def reduce(rows):
    n = len(rows)
    return [[sum(p[x] + p[x+1] for p in rows[y:y+2])*.25
             for x in range(0, n, 2)] for y in range(0, n, 2)]


def mips(rows):
    while len(rows) >= 4:
        yield rows
        rows = reduce(rows)


class Format(Enum):
    # FourCC and 0.26g sRGB trailer byte.
    BC1 = b'DXT1', 1
    MASK = b'DXT1', 0
    BC3 = b'DXT5', 1
    NORMAL = b'DXT5', 0


def dds(size, levels, compress, kind=Format.BC1):
    data = bytearray()
    for texels in levels:
        n = len(texels)
        for y in range(0, n, 4):
            for x in range(0, n, 4):
                data += compress([t for row in texels[y:y+4] for t in row[x:x+4]])
    code, srgb = kind.value
    data.append(srgb)
    return struct.pack('<4s7I44sII4s10I', b'DDS ', 124, 0xA100F, size, size, len(data), 0,
                       size.bit_length()-2, bytes(44), 32, 4, code,
                       0, 0, 0, 0, 0, 0x401008, 0, 0, 0, 0) + data


SIZE = 1024


def stone():
    tones, heights, veins, chalk, roughness = tufa(SIZE)
    return (dds(SIZE, mips(tones), lambda ts: block(ts, ochre)),
            dds(SIZE, normals(heights), normal_block, Format.NORMAL),
            dds(SIZE, mips(veins), lambda ts: block(ts, nacre)),
            dds(SIZE, mips(tones), lambda ts: block(ts, lambda t: nacre(t**1.19*.82))),
            dds(SIZE, mips(chalk), lambda ts: block(ts, ochre)),
            dds(SIZE//2, mips(reduce(roughness)), lambda ts: block(ts, nacre), Format.MASK))


def tissue():
    rows = [[rind((x+.5)/256, (y+.5)/256) for x in range(256)] for y in range(256)]
    return dds(256, mips(rows), lambda ts: block(ts, nacre))
