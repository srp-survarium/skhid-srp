"""Close calcite on the broken slab. One repeat is 70 cm, V runs downhill."""
from array import array
from math import ceil, cos, floor, hypot, sin, tau
from random import Random

import membrane

SIZE = 1024
MM = SIZE/700


def field():
    return [array('f', [0.])*SIZE for _ in range(SIZE)]


def clamp(x):
    return min(1., max(0., x))


def druses(rng):
    """Small groups of interlocked rhombs with a shared cleavage direction."""
    rock = field()
    for _ in range(32):
        ox, oy = rng.random()*SIZE, rng.random()*SIZE
        axis = rng.uniform(-.63, .63)
        for _ in range(rng.randint(12, 27)):
            x = ox+rng.gauss(0., 19*MM)
            y = oy+rng.gauss(0., 11*MM)
            a = axis+rng.uniform(-.23, .23)
            if rng.random() < .24:
                a += 1.09
            c, s = cos(a), sin(a)
            length = rng.uniform(4.5, 16.)*MM
            width = length*rng.uniform(.31, .75)
            depth = rng.uniform(.26, .55)
            # Shear a prism, then clip its end to a tilted cleavage plane.
            # Keep the tallest face where separate crystals have coalesced.
            rx = length*abs(c)+1.54*width*abs(s)
            ry = length*abs(s)+1.54*width*abs(c)
            for j in range(floor(y-ry), ceil(y+ry)):
                row = rock[j % SIZE]
                dy = j+.5-y
                for i in range(floor(x-rx), ceil(x+rx)):
                    dx = i+.5-x
                    p = (dx*c+dy*s)/length
                    q = (dy*c-dx*s)/width+.54*p
                    h = min(1.-abs(p), 1.-abs(q), .52+.25*p-.14*q)
                    if h > 0.:
                        k = i % SIZE
                        row[k] = max(row[k], h*depth)
    return rock


def faults(rng):
    """Short, feathered fractures cutting across the bedding."""
    cracks = field()

    def scribe(x, y, angle, reach, width, forks):
        for step in range(reach):
            if step % 19 == 0:
                angle += rng.uniform(-.42, .42)
            if step in forks:
                scribe(x, y, angle+rng.choice((-1., 1.))*rng.uniform(.54, 1.09),
                       reach//3, width*.56, ())
            # A dark, narrow wet joint with a wider broken rind. Taper
            # both ends, including those that cross the texture boundary.
            radius = width*(.14+.86*sin(step*tau*.5/reach)**.55)
            for j in range(floor(y-radius), ceil(y+radius)):
                row = cracks[j % SIZE]
                for i in range(floor(x-radius), ceil(x+radius)):
                    t = 1.-hypot(i+.5-x, j+.5-y)/radius
                    k = i % SIZE
                    if t > row[k]:
                        row[k] = t
            x += .8*cos(angle)
            y += .8*sin(angle)

    for _ in range(9):
        n = round(rng.uniform(51, 153)*MM/.8)
        scribe(rng.random()*SIZE, rng.random()*SIZE, rng.uniform(0., tau),
               n, rng.uniform(2.6, 5.3)*MM, (n//3, n*3//5))
    return cracks


def strata():
    rng = Random('limestone / lip of the breach')
    crystals, fractures = druses(rng), faults(rng)
    basin, shelf, flute, thread, flake, grain, grit = (
        membrane.Noise(rng, w, h) for w, h in (
            (4, 3), (11, 8), (16, 4), (47, 9), (57, 55), (125, 103), (304, 273)))
    # Each course has a different thickness, edge and translucency.
    # Lift the exposed side gradually, then break it off at the wet cut.
    courses = [(rng.uniform(.39, .61), rng.uniform(.58, 1.08), rng.uniform(.17, 1.))
               for _ in range(18)]
    tone, height, light, resistance = field(), field(), field(), field()
    for j in range(SIZE):
        v = (j+.5)/SIZE
        colour, relief, seam, rough = tone[j], height[j], light[j], resistance[j]
        blades, cracks = crystals[j], fractures[j]
        for i in range(SIZE):
            u = (i+.5)/SIZE
            bank = basin(u, v)
            fold = shelf(u+.036*bank, v)
            p = u+.022*bank+.009*fold
            run = flute(p, v)
            fillet = thread(p+.006*run, v)
            q = v+.039*bank+.012*fold+.008*run
            g = flake(p, q)
            c = grain(u+.002*fillet, v+.004*run)
            fine = grit(u, v)
            chip = .58*g+.45*c+.31*fine
            fault = cracks[i]
            split = clamp((fault-.58)*3.25)
            flow = .74*run+.34*fillet+.22*bank
            wet = clamp(.16+1.91*flow+.58*fault-.13*chip)
            dry = 1.-wet
            crust = dry*clamp(.42+.68*fold+.43*bank+.81*chip)
            pore = clamp((.61*c+.77*fine+.21*g-.56)*4.)*dry

            level = len(courses)*(q+.0024*g+.0012*c+.00054*fine)
            k = floor(level)
            centre, depth, clear = courses[k % len(courses)]
            d = level-k-centre
            exposed = clamp(.44+.58*fold+.54*fillet+.63*chip)
            ledge = max(0., min(1.+d/.32, (.032-d)/.064))*exposed
            return_edge = max(0., 1.-abs(d+.052)/.027)*exposed
            incision = max(0., 1.-abs(d-.064)/.046)*exposed
            # A druse of young spar cuts through the dry shell. A trickle
            # planes off its edges. The joint runs through both generations.
            blade = blades[i]*(1.-.73*wet)*(1.-fault)
            spar = clamp((blade-.012)*22.)
            mineral = .105*crust+.12*ledge+.034*return_edge-.117*incision
            worn = .046*g+.039*c+.046*fine-.148*pore
            colour[i] = max(.058, min(.91, .435+.045*bank+.043*fold+.024*run
                            +mineral+.152*spar-.166*wet-.073*fault-.119*split
                            +worn*(1.-.63*wet)))
            # The normal stencil makes one height unit about 6 mm here.
            # Fine pitting disappears on the polished surface before the
            # much larger broken growth ledges do.
            relief[i] = (.39*bank+.27*fold-.21*run-.079*fillet
                         +(.16*ledge+.038*return_edge-.061*incision)*depth*(1.-.36*wet)
                         +(.046*g+.018*c+.009*fine+.069*crust-.057*pore)*(1.-.88*wet)
                         +blade-.094*fault-.141*split)
            rough[i] = clamp(.687+.135*crust+.078*g+.048*c+.12*pore
                             -.593*wet-.21*spar-.064*split)
            # The light exits through thin interior laminae and a few
            # reopened joints, never along every raised edge.
            window = max(0., 1.-abs(d-.142)/.061)*clear
            seam[i] = min(.91, .013+wet*(1.-.82*spar)*(
                .84*window*clamp(.64+.57*fillet+.54*g)+.38*split*clamp(.32+fold+.4*c)))
    return tone, height, light, resistance


def normal_block(slope):
    # The static shader reconstructs (2a-1, 1-2g, z). The lip's authored
    # bitangent points down the sheet, in the direction of increasing V.
    return membrane.normal_block([(x, 255-y) for x, y in slope])


def stone():
    albedo, heights, emission, resistance = strata()
    return (membrane.dds(SIZE, membrane.mips(albedo), lambda ts: membrane.block(ts, membrane.ochre)),
            membrane.dds(SIZE, membrane.normals(heights), normal_block, membrane.Format.NORMAL),
            membrane.dds(SIZE, membrane.mips(emission), lambda ts: membrane.block(ts, membrane.nacre)),
            membrane.dds(SIZE//2, membrane.mips(membrane.reduce(resistance)),
                         lambda ts: membrane.block(ts, membrane.nacre), membrane.Format.MASK))
