"""Flowstone and broken flakes along the foot of the east retaining wall."""
from math import cos, dist, sin


# Two surveys through the sand, along the paint and 35 cm into the aisle.
# The sand thins to holes in front of the last stripes. Run the lowest
# course through it and into the asphalt at y=.578.
WALL = ((-4.538, 3.607), (-1.972, 2.839), (-1.804, 2.754), (-1.551, 2.672),
        (-.167, 2.177), (.168, 2.024), (1.148, 1.593), (1.624, 1.421),
        (3.077, .886), (3.612, .811), (4.866, .602), (6.781, .606), (7.68, .606))
AISLE = ((-4.092, 3.438), (-2.218, 2.877), (-1.800, 2.665), (-1.167, 2.459),
         (-.300, 2.149), (.411, 1.825), (.940, 1.592), (1.862, 1.260),
         (2.848, .896), (3.890, .751), (4.774, .603), (6.126, .606), (7.68, .606))


def bed(u, v):
    def level(line):
        for (x, y), (end, h) in zip(line, line[1:]):
            if u <= end:
                return y+(u-x)*(h-y)/(end-x)
        raise ValueError(u)

    h = level(WALL)
    return h+(level(AISLE)-h)*max(0., v)/.35


# Course stations: distance along the paint, rise above the drift,
# half-width, relief from the embedded back of the sheet. Two escaped
# rivulets bracket the old cascade. The third spills down the ramp.
COURSES = (
    (20, 1.32, (
        (3.148, .922, .088, .0), (3.162, .845, .109, .084),
        (3.189, .683, .135, .147), (3.172, .560, .118, .109),
        (3.168, .421, .145, .122), (3.214, .316, .195, .137),
        (3.248, .277, .211, .180), (3.261, .249, .216, .154),
        (3.268, .182, .244, .158), (3.334, .103, .325, .221),
        (3.368, .084, .361, .262), (3.384, .041, .404, .249),
        (3.411, -.081, .399, .241))),
    (18, 3.81, (
        (6.967, .834, .071, .0), (6.942, .747, .092, .066),
        (6.910, .627, .117, .169), (6.899, .491, .105, .135),
        (6.880, .379, .093, .113), (6.873, .261, .138, .144),
        (6.893, .229, .145, .177), (6.915, .187, .162, .153),
        (6.985, .118, .245, .217), (7.048, .068, .282, .248),
        (7.059, .037, .317, .225), (7.061, -.085, .332, .219))),
    (16, 5.26, (
        (-1.609, .508, .105, .0), (-1.626, .436, .143, .051),
        (-1.638, .329, .138, .082), (-1.591, .269, .152, .084),
        (-1.555, .216, .195, .132), (-1.527, .192, .223, .109),
        (-1.461, .129, .286, .134), (-1.399, .096, .347, .211),
        (-1.366, .038, .381, .193), (-1.357, -.084, .402, .176))),
)


def toe(mesh, lod, start, along):
    def sheet(rows, seed):
        # Follow the bend into the sand with the texture. A projection
        # from above would smear the grain on the standing part.
        mapped = []
        previous = None
        for row in rows:
            points = []
            for u, height, v in row:
                p = start+along*complex(u, v)
                points.append((p.real, bed(u, v)+height, p.imag))
            if previous is None:
                fall = [.46*sin(seed)]*len(points)
            else:
                fall = [f+dist(a, b)/.53 for a, b, f in zip(previous, points, fall, strict=True)]
            across = [0.]
            for a, b in zip(points, points[1:]):
                across.append(across[-1]+dist(a, b)/.53)
            offset = .45*cos(seed)-.5*across[-1]
            mapped.append([(p, (offset+x, y)) for p, x, y in zip(points, across, fall, strict=True)])
            previous = points
        mesh.sheet(mapped)

    # In each row work from high U to low U so the front faces the
    # aisle. Both edges and the top return behind the original paint.
    for count, seed, courses in COURSES:
        steps = (count, count//2, 6)[lod]
        rows = []
        for k, (center, rise, half, depth) in enumerate(courses):
            if lod and k not in (0, 2, len(courses)-1) and k % (lod+1):
                continue
            row = []
            for i in range(steps+1):
                t = 1.-2*i/steps
                phase = 7*t+seed+.47*sin(5*rise+seed)
                ridge = .853+.135*cos(2*phase)+.083*sin(3*phase-1.1)
                crest = (1.-t*t)**.66
                u = center+half*(t+.082*crest*sin(phase*.5))
                v = -.023+depth*crest*ridge
                h = rise*(1.+.041*sin(phase+2*t))+.007*cos(2*phase)
                row.append((u, h, v))
            rows.append(row)
        sheet(rows, seed)

    # Relict waterlines. The broken arcs open onto uncoated stretches
    # of paint between the wet channels, following the slope of the drift.
    for lo, hi, rise, depth, count, seed in (
            (-2.225, -1.394, .115, .167, 18, 1.63),
            (-1.331, -.914, .067, .096, 10, 4.16),
            (2.301, 3.137, .106, .143, 18, 3.32),
            (3.396, 4.162, .127, .187, 20, .04),
            (4.072, 4.567, .076, .122, 12, 2.18),
            (6.398, 6.846, .082, .144, 12, 5.23),
            (6.994, 7.593, .151, .174, 16, 1.85)):
        steps = max(4, count >> lod)
        profile = ((1., 0.), (.94, .36), (.71, .47), (.62, .391),
                   (.38, .52), (.28, .84), (.14, 1.), (-1., .94))
        use = (range(8), (0, 1, 3, 5, 6, 7), (0, 2, 5, 7))[lod]
        rows = []
        for k in use:
            tier, weight = profile[k]
            row = []
            for i in range(steps+1):
                s = i/steps
                # The last 12 mm of both ends stay behind the paint.
                # A slim return keeps a distinct normal for every fold.
                edge = .05+.95*(4*s*(1.-s))**.61
                wave = 13*s+seed+.38*cos(8*s)
                loss = max(0., cos(wave*.79+seed))**11
                height = rise*edge*(.86+.25*sin(wave)+.08*cos(4*wave)-.39*loss)
                h = tier*height if tier > 0 else -.078
                v = -.024+depth*weight*edge*(.97+.19*cos(2*wave+.63*tier))
                row.append((hi-(hi-lo)*s, h, v))
            rows.append(row)
        sheet(rows, seed)

    # Exposed triangular breaks in the older crust. Each plate shears
    # forward, then breaks sharply down into the sand. Split just that
    # edge so its sunlit plane stays independent of the darker cleft.
    if lod == 2:
        return
    for i, (head, width, rise, reach, shear) in enumerate((
            (-1.966, .126, .139, .154, .082), (-1.894, .091, .218, .103, .053),
            (-1.785, .116, .308, .143, .091), (-1.278, .152, .169, .195, .042),
            (-1.183, .091, .104, .238, .066), (-1.017, .054, .081, .116, .041),
            (2.557, .104, .078, .145, -.041), (2.714, .089, .155, .136, .043),
            (2.902, .109, .262, .131, .103), (2.961, .088, .313, .186, .079),
            (3.061, .128, .474, .138, .094), (3.348, .056, .367, .121, .038),
            (3.436, .111, .223, .177, .064), (3.717, .149, .151, .218, .082),
            (3.849, .119, .097, .216, -.037), (4.267, .083, .064, .136, .036),
            (6.696, .124, .122, .172, .046), (6.745, .099, .236, .145, .073),
            (6.788, .079, .327, .116, .043), (7.061, .075, .272, .181, -.064),
            (7.242, .098, .189, .223, -.052), (7.322, .122, .132, .241, -.073),
            (7.431, .109, .158, .175, .058), (7.474, .084, .099, .139, .046))):
        if lod and rise < .15:
            continue
        phase = i*2.39
        back, lip, base = [], [], []
        for t, depth in ((1., 0.), (.61, .68), (.14, 1.), (-.64, .79), (-1., 0.)):
            u = head+width*t
            y = rise*(.851+.146*t+.087*cos(5*t+phase))
            v = -.023+depth*reach*(1.+.09*sin(phase+3*t))
            back.append((u, y, -.043))
            lip.append((u, y*.91, v))
            base.append((u+shear, -.086, v-.024*depth))
        sheet((back, lip), phase)
        sheet((lip, base), phase)
