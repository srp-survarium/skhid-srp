"""Calcite waterlines on the parking floor and the southern sand bank."""
from enum import Enum
from math import cos, hypot, sin
from random import Random

import bcw
from membrane import Format, Noise, alpha_block, block, dds, mips, normals, normal_block, ochre


class Bed(Enum):
    FINGERS = 'meander'
    STEPS = 'shore'
    EDDY = 'gyre'
    SILT = 'silt_margin'

    @property
    def material(self):
        return 'level_09_' + self.value

    @property
    def texture(self):
        return 'level/09/srp/' + self.value


# The fan below the organ follows the aisle. At pillar 27 the water drops
# in steps. At the crossing it turns in on itself under the pendant.
POOLS = {
    'elbow': (Bed.FINGERS, 4, 5, -.43),
    'pillar': (Bed.STEPS, 5, 4, .71),
    'crossing': (Bed.EDDY, 5, 5, 1.13),
}


def saturate(x):
    return min(1., max(0., x))


def finish(x):
    s = saturate(x)
    return s*s*(3.-2.*s)


def surface(bed, n):
    rng = Random('tide/' + bed.value)
    ridges, wash, cut, grit, pores = (Noise(rng, m, m) for m in (5, 9, 21, 67, 151))
    for j in range(n):
        row = []
        v = (j+.5)/n
        z = 2*v-1
        for i in range(n):
            u = (i+.5)/n
            x = 2*u-1
            r = hypot(x, z)
            if r > 1.:
                row.append((.19, .0, .0))
                continue
            # A broad, gently sloping bed folds into increasingly fine
            # lips. Small irregularities displace all the bands at once.
            fold = ridges(u, v)
            back = wash(u, v)
            p, q = u+.062*fold, v-.033*back
            bar = cut(p, q)
            grain = grit(p, q)
            pit = pores(u, v)
            if bed == Bed.SILT:
                # The last shallow stand left broken flakes and a rim of
                # iron fines. Sand still shows through the middle of it.
                a = x+.15*fold+.052*back+.031*bar
                b = z+.27*x+.092*back+.037*bar+.012*grain+.006*pit
                channel = b+.137*sin(6*a+2*b)+.042*sin(16*a+3*b+.43*bar)
                edge = min(abs(channel+.13), .7*abs(channel-.37-.17*a*a),
                           .56*abs(channel+.45+.11*a))
                lime = finish(1.-edge*35)*finish(.81+.57*grain+.75*back+.39*pit)
                fines = finish(1.-abs(edge-.039)*43)*finish(.33+.84*bar+.37*pit)
                chip = finish(.16+.48*grain+.53*pit+.42*bar)
                beach = finish(1.-3.8*edge)*finish((.94-r)*6)
                alpha = beach*(.13+.29*chip+.63*lime+.44*fines)
                shade = .33+.09*back+.11*pit+.18*chip+.57*lime-.18*fines
                row.append((saturate(shade), saturate(alpha), beach*(.25*lime+.11*chip-.09*fines)))
                continue
            a = x + .21*fold + .084*back + .042*bar + .011*grain
            b = z - .17*fold + .087*back - .024*bar + .009*grain
            if bed == Bed.EDDY:
                t = hypot(a*.92, b*1.04)+.049*cos(9*a + 4*b)
                layer = (t + .064*sin(11*b+5*a))*5.
                exposure = .66*back + .34*fold
            elif bed == Bed.FINGERS:
                t = hypot((a-.08*sin(7*b))*1.12, b*.73)
                layer = 3.8*(abs(a+.052*cos(17*b)) + .29*t - .22*b + .18*sin(9*a-2*b))
                exposure = .44*bar-.52*back
            else:
                t = hypot(a*.82, b*1.05)
                layer = 3.6*(b+.17*cos(8*a) + .4*a*a)
                exposure = .73*fold - .22*back
            edge = (layer + .035*grain + .023*pit)%1
            # A raised, undercut cream lip with a black rust shadow on its
            # downstream side. A finer echo marks the last dry interval.
            lip = max(0., 1.-abs(edge-.56)*5.5)**1.4
            line = max(0., 1.-abs(edge-.22)*11.)
            salt = (.45+.55*finish(.49+exposure+.4*grain))*(lip+.38*line)
            stain = max(0., 1.-abs(edge-.77)*6.5)
            tone = saturate(.177+.071*back+.048*bar+.04*grain+.073*pit+.875*salt-.089*stain)
            cover = finish((1.-r)*7.5)*finish((.89-t+.103*bar)*6.3)
            alpha = cover * (.47+.38*salt+.074*edge+.09*back)
            height = cover*(salt*.46-.08*stain+.047*bar+.081*grain+.044*pit)
            row.append((tone, saturate(alpha), height))
        yield row


def wet(t):
    return round(30*t**1.23) << 11 | round(61*t) << 5 | round(29*t**1.15)


def colour_block(texels, ramp=wet):
    tones, alphas = zip(*texels)
    return alpha_block(tuple(round(a*255) for a in alphas)) + block(tones, ramp)


def colour_mips(tones, alphas):
    for level, mask in zip(mips(tones), mips(alphas), strict=True):
        yield [list(zip(t, a, strict=True)) for t, a in zip(level, mask, strict=True)]


def bake(bed, n):
    tones, alphas, heights = [], [], []
    for row in surface(bed, n):
        t, a, h = zip(*row)
        tones.append(t)
        alphas.append(a)
        heights.append(h)
    ramp = ochre if bed == Bed.SILT else wet
    return (dds(n, colour_mips(tones, alphas), lambda block: colour_block(block, ramp), Format.BC3),
            dds(n, normals(heights), normal_block, Format.NORMAL))


def build_files(stock):
    files = {}
    for bed in Bed:
        template = bcw.load(stock / 'material_instances/decals/puddle.material')
        effect = template['material']['decals']['effect']
        effect['diffuse_alpha']['value'] = .79
        effect['smoothness_interpolation']['value'] = .26 if bed == Bed.SILT else .82
        effect['blend_with_geometry_normals']['value'] = True
        colour, normal = bake(bed, 512)
        for channel, suffix, data in (('diffuse', '', colour), ('normal', '_nmap', normal)):
            path = bed.texture + suffix
            effect['texture_' + channel]['value'] = path
            files[f'textures/{path}.dds'] = data
            options = stock / f'textures/decal/puddle{suffix}.options'
            files[f'textures/{path}.options'] = options.read_bytes()
        files[f'material_instances/decals/{bed.material}.material'] = bcw.dump(template)
    return files
