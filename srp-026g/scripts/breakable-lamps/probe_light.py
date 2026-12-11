"""Which room probes hold a lamp's light, and the lamp-free probe drawn in their place.

A ported map's room is lit mostly by its environment probes, whose cubemaps
the donor's editor baked with the lamps on. A lamp that breaks takes its own
light away, not what it put into the probe of its room. The donor ties no
probe (nor ambient light) to a lamp, and has no lamp-off bake: this tells a
lamp's probes by colour, and draws a lamp-free room's cubemap in their place.

A probe's light is the mean of its irradiance cubemap (its `_diffuse.dds`),
as 0.26g's probe shader reads it (RGBM: the texel squared over its alpha
squared). It is taken as a mix of two colours: the lamp's (its light
object's colour) and the room's light without lamps (the mean colour of the
map's probes that hold no lamp). Where those two colours differ enough (a
fluorescent tube's lavender against the warm daylight), the mix's two
weights say how much of the probe is the lamp's. A kerosene lamp's flame
(no light object) or a warm bulb is the daylight's colour: no split.

A weather's sky can have the tubes' colour (London's rain is as blue as
them). The lamp is the same in every weather, and so is the probe (its
place and box): where a weather's own split cannot be made, the lamp's light
the day's split found in the probe of that name and place is taken out of
the weather's, where some of each channel is left (London (v0.42)'s rain:
a bake without the lamp in it leaves less than nothing).

A weather's bake is graded as a whole, the lamp's light in it too: London
(v0.42)'s evening draws its tubes' light on the corridor walls as warm as
the sunset, so its own split finds a few per cent of lamp in probes the
tube lights as much as the day's. Where its own split finds less of the
lamp than the day's did in the probe of that name and place, the day's
share stands.

A lamp's probe is not dimmed once the lamp breaks: one multiplier dims its
light, not its picture, and the lamp's tint and the lit walls in its
reflection stayed (London (v0.32)'s tower corridor, the owner's
2026-12-07-11-11-21.png: purple walls and a white band). Its stand-in is
drawn instead: a probe of the same box with the cubemap of the room beside
it the lamp does not light (stand_in).
"""
import math
import struct
from pathlib import Path

# The lamp's part of a probe's light from which the probe is the lamp's.
LAMP_SHARE = 0.4
# The least angle between the lamp's colour and the room's for a split.
SPLIT_ANGLE = 8.0
# A probe beside a lamp's: one that overlaps it without holding all of it,
# at most this many times its radius (not the level's sky or a building's).
NEIGHBOUR_SIZE = 2.0


def _rgb565(v):
    return ((v >> 11 & 31) / 31, (v >> 5 & 63) / 63, (v & 31) / 31)


def _dxt5_block(b):
    a0, a1 = b[0], b[1]
    if a0 > a1:
        alphas = [a0, a1] + [((6 - i) * a0 + (i + 1) * a1) / 7 for i in range(6)]
    else:
        alphas = [a0, a1] + [((4 - i) * a0 + (i + 1) * a1) / 5 for i in range(4)] + [0, 255]
    alpha_bits = int.from_bytes(b[2:8], 'little')
    c0, c1, bits = struct.unpack('<HHI', b[8:16])
    p0, p1 = _rgb565(c0), _rgb565(c1)
    colours = [p0, p1, tuple((2 * x + y) / 3 for x, y in zip(p0, p1)), tuple((x + 2 * y) / 3 for x, y in zip(p0, p1))]
    return [(colours[bits >> 2 * i & 3], alphas[alpha_bits >> 3 * i & 7] / 255) for i in range(16)]


def irradiance(path):
    """The mean linear light of a DXT5 cube map's first mip over its six faces."""
    data = Path(path).read_bytes()
    if data[:4] != b'DDS ' or data[84:88] != b'DXT5':
        raise ValueError(f'{path}: not a DXT5 DDS')
    height, width = struct.unpack('<II', data[12:20])
    mips = max(1, struct.unpack('<I', data[28:32])[0])
    total, count, offset = [0.0, 0.0, 0.0], 0, 128
    for _ in range(6):
        w, h = width, height
        for mip in range(mips):
            blocks = max(1, w // 4) * max(1, h // 4)
            if mip == 0:
                for k in range(blocks):
                    for rgb, a in _dxt5_block(data[offset + 16 * k:offset + 16 * k + 16]):
                        if a > 0:
                            for c in range(3):
                                total[c] += rgb[c] * rgb[c] / (a * a)
                        count += 1
            offset += 16 * blocks
            w, h = max(1, w // 2), max(1, h // 2)
    return [t / count for t in total]


def luminance(c):
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def hue(c):
    """A colour scaled to luminance 1."""
    return [x / luminance(c) for x in c]


def _local(probe, point):
    """A point in the probe's frame (mapdata::Rotation::from_angles: row-vector Rx * Ry * Rz)."""
    x, y, z = probe['rotation']
    xs, xc, ys, yc, zs, zc = math.sin(x), math.cos(x), math.sin(y), math.cos(y), math.sin(z), math.cos(z)
    axes = ((yc * zc, -yc * zs, ys),
            (ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc),
            (-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc))
    d = [p - q for p, q in zip(point, probe['position'])]
    return [sum(d[k] * axes[j][k] for k in range(3)) for j in range(3)]


def holds(probe, point):
    """Whether a point is inside a probe's volume: its box (half extents its scale) or its sphere."""
    if probe.get('geometry') == 1:
        return all(abs(a) <= b for a, b in zip(_local(probe, point), probe['scale']))
    return math.dist(probe['position'], point) < probe['radius']


def split(light, lamp, room):
    """The lamp's share of a probe's light `light` from the hues `lamp` and `room`, or None where
    the two hues are too alike to tell apart."""
    cos = sum(a * b for a, b in zip(lamp, room)) / math.sqrt(sum(a * a for a in lamp) * sum(b * b for b in room))
    if math.degrees(math.acos(min(1.0, cos))) < SPLIT_ANGLE:
        return None
    # Least squares: light = a * lamp + d * room.
    ll, lr, rr = (sum(a * b for a, b in zip(u, v)) for u, v in ((lamp, lamp), (lamp, room), (room, room)))
    bl, br = sum(a * b for a, b in zip(lamp, light)), sum(a * b for a, b in zip(room, light))
    det = ll * rr - lr * lr
    return (bl * rr - br * lr) / det / luminance(light)


def _surface(probe):
    """Points on a probe's volume: a box's corners, edge middles and face centres, a sphere's
    six poles."""
    if probe.get('geometry') != 1:
        r = probe['radius']
        return [[c + r * d for c, d in zip(probe['position'], axis)]
                for axis in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))]
    x, y, z = probe['rotation']
    xs, xc, ys, yc, zs, zc = math.sin(x), math.cos(x), math.sin(y), math.cos(y), math.sin(z), math.cos(z)
    axes = ((yc * zc, -yc * zs, ys),
            (ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc),
            (-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc))
    points = []
    for f in ((a, b, c) for a in (-1, 0, 1) for b in (-1, 0, 1) for c in (-1, 0, 1)):
        if f == (0, 0, 0):
            continue
        local = [f[j] * probe['scale'][j] for j in range(3)]
        points.append([probe['position'][k] + sum(local[j] * axes[j][k] for j in range(3)) for k in range(3)])
    return points


def _inside(probe, n=5):
    """Points through a box probe's volume: an n x n x n grid of its cells' centres."""
    x, y, z = probe['rotation']
    xs, xc, ys, yc, zs, zc = math.sin(x), math.cos(x), math.sin(y), math.cos(y), math.sin(z), math.cos(z)
    axes = ((yc * zc, -yc * zs, ys),
            (ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc),
            (-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc))
    steps = [(2 * i + 1) / n - 1 for i in range(n)]
    points = []
    for f in ((a, b, c) for a in steps for b in steps for c in steps):
        local = [f[j] * probe['scale'][j] for j in range(3)]
        points.append([probe['position'][k] + sum(local[j] * axes[j][k] for j in range(3)) for k in range(3)])
    return points


def stand_in(probe, others, light_of):
    """The probe whose cubemap a lamp's probe draws once the lamp is broken: of `others` (probes
    no lamp's light is in), one beside it on its storey (its centre within the probe's height),
    the one that covers most of it, of those no brighter than it (breaking a lamp never lights
    a room), else the darkest; None where none is beside it."""
    edge, inside = _surface(probe), _inside(probe)
    low, high = probe['position'][1] - probe['scale'][1], probe['position'][1] + probe['scale'][1]
    beside = [p for p in others if p['radius'] <= NEIGHBOUR_SIZE * probe['radius']
              and low <= p['position'][1] <= high and 0 < sum(holds(p, point) for point in edge) < len(edge)]
    if not beside:
        return None
    own = luminance(light_of[id(probe)])
    dimmer = [p for p in beside if luminance(light_of[id(p)]) <= own]
    if not dimmer:
        return min(beside, key=lambda p: luminance(light_of[id(p)]))
    return max(dimmer, key=lambda p: (sum(holds(p, point) for point in inside + edge), -luminance(light_of[id(p)])))


def lamp_probes(probes, lamp_lights, cubemap, day=None):
    """({lamp: [(probe, its stand-in)]}, {probe name: (position, the lamp's light in it, its
    share)}): each diffuse probe that holds the light of one lamp alone and whose light is at
    least LAMP_SHARE that lamp's, with the lamp-free probe whose cubemap is drawn in its place once
    the lamp is broken (one with none beside it is not the lamp's), and the lamp's light the split
    found in it and its share. `lamp_lights` is [(lamp, light object)], `cubemap(probe)` a
    probe's irradiance file, `day` the day project's second result (for a weather's probes its
    own split cannot tell apart, or tells less of the lamp in)."""
    diffuse = [p for p in probes if p.get('affect_diffuse', 1)]
    light_of = {id(p): irradiance(cubemap(p)) for p in diffuse}
    free = [p for p in diffuse if not any(holds(p, light['position']) for _, light in lamp_lights)]
    if not free:
        return {}, {}
    room = [sum(hue(light_of[id(p)])[c] for p in free) / len(free) for c in range(3)]
    found, lamp_light = {}, {}
    for probe in diffuse:
        inside = {lamp for lamp, light in lamp_lights if holds(probe, light['position'])}
        if len(inside) != 1:
            continue
        lamp = inside.pop()
        colours = [hue(light['color']) for owner, light in lamp_lights if owner == lamp]
        colour = [sum(c[k] for c in colours) / len(colours) for k in range(3)]
        light = light_of[id(probe)]
        share = split(light, colour, room)
        if share is not None:
            lamp_light[probe['full_name']] = (probe['position'], [share * luminance(light) * c for c in colour], share)
        dayside = day.get(probe['full_name']) if day else None
        if dayside and dayside[0] == probe['position']:
            if share is None:
                left = [a - b for a, b in zip(light, dayside[1])]
                if min(left) > 0:
                    share = 1 - luminance(left) / luminance(light)
            elif share < dayside[2]:
                # The weather's bake is graded as a whole (the evening's warm,
                # the tube in it too): its own split sees less of the lamp than
                # the day's, which then stands.
                share = dayside[2]
        if share is not None and share >= LAMP_SHARE:
            found.setdefault(lamp, []).append(probe)
    stand_ins = {}
    for lamp, own in found.items():
        for probe in own:
            other = stand_in(probe, free, light_of)
            if other is not None:
                stand_ins.setdefault(lamp, []).append((probe, other))
    return stand_ins, lamp_light
