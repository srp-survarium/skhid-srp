"""Small translucent inclusions following the exposed edge of a calcite sheet."""
from math import sin, tau


def seam(surface, trace, radius, seed):
    """Taper a ribbon of nacre into the host at each end of the fissure."""
    rings, profile = [], []
    for i, (p, y) in enumerate(trace):
        t = i/(len(trace)-1)
        tangent = trace[min(len(trace)-1, i+1)][0] - trace[max(i-1, 0)][0]
        width = radius*(.13 + sin(t*tau*.5)**.43)*(.87 + .21*undulation(t, seed))
        side = 1j*tangent*width/abs(tangent)
        rings.append([(q.real, h, q.imag) for q, h in (
            (p, y+width*.62), (p+side, y), (p, y-width*.72), (p-side, y))])
        profile.append((t, width))
    start = len(surface.points)
    surface.rings(rings, profile, seed, radius, 1.)
    surface.indices.extend((start, start+2, start+1, start, start+3, start+2))


def undulation(t, seed):
    return sin(25*t+seed) + .58*sin(53*t-2*seed)
