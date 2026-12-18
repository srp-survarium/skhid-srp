"""Age the underside of the parking deck and the paint below its high-water mark."""
from collections import Counter
from random import Random
import struct

import bcw
from blackout import PORTS
import grit
from lift import MESH, PROPS, decode, encode
from membrane import Format, Noise, block, dds, mips, normals, normal_block, reduce
from pavement import blank, grey, joints, saturate

ROOT = 'models/ported/{}/level/09/the_gherkin/parking.model/'
PAINT = 'level/09/srp/scoured'
SLAB = 'level/09/srp/soffit'
DIM = 1024
CEILINGS = (('LOD0', 'concrete_crack_vc', 'srp_soffit'),
            ('LOD1', 'lod1_concrete_crack_vc', 'lod1_srp_soffit'))
MARKINGS = ('poloski', 'lod1_poloski', 'poloski_aref_vc')


def limestone(t):
    # Iron stains the wet underlayer. The salt that dries on the edge
    # returns to a cold grey. Keep the red ramp monotone for BC1.
    oxide = max(0., 1.-abs(t-.274)*8.)
    chalk = max(0., t-.37)
    return (round(31*t) << 11 |
            round(61*t-4*oxide+2*chalk) << 5 |
            round(28*t-2*oxide+4*chalk))


def soffit(n):
    # Four metres per repeat on the underside. Two generations of
    # shuttering joints, the worst corrosion where hairline cracks meet
    # them. Keep the panels quiet enough to see the wet straws against.
    rng = Random('salt on the underside of the deck')
    tones, relief, gloss = blank(n), blank(n), blank(n)
    cracks = joints(rng, n)
    damp, rind, ruin, grit_noise, pores = (Noise(rng, k, k+1) for k in (5, 14, 43, 122, 316))
    for j in range(n):
        v = (j+.5)/n
        colors, height, mask = tones[j], relief[j], gloss[j]
        across = abs(v-.523)
        for i in range(n):
            u = (i+.5)/n
            cloud = damp(u, v)
            fold = rind(u, v)
            peel = ruin(u+.004*cloud, v+.004*fold)
            grain = grit_noise(u, v)
            grit = pores(u, v)
            rock = rng.random()-.5
            fault = cracks[j][i]
            edge = min(abs(u-.137), abs(u-.654), across)
            seam = max(0., 1.-edge/.0014)*(.60+.25*peel+.12*grain)
            wash = max(0., 1.-edge/.049)
            water = (.56*cloud+.34*fold+.16*peel+.11*grain
                     +.34*fault+.21*wash+.06*grit)
            wet = saturate(.47+1.5*water)
            loss = .36*fold+.28*peel+.14*grain+.079*grit+.29*water+.22*wash
            chip = saturate(7*(loss-.49))
            lip = max(0., 1.-abs(loss-.453)*18.)
            salt = max(0., 1.-abs(water-.183)*11.) * saturate(.34+.69*peel+.44*grain)
            pore = saturate((.54*grit+.41*grain+.6*rock-.58)*3.2)
            colors[i] = saturate(.458+.04*cloud+.037*fold+.054*peel+.055*grain
                                 +.037*grit+.076*rock-.157*wet-.077*chip-.156*pore
                                 -.247*fault-.177*seam+.097*lip+.187*salt)
            height[i] = (.022*peel+.018*grain+.019*grit+.024*rock
                         -.093*chip+.038*lip+.031*salt-.138*fault-.086*pore-.079*seam)
            mask[i] = saturate(.15+.22*wet+.026*grain-.08*salt-.12*chip-.055*pore)
    return tones, relief, reduce(gloss)


def wear(n):
    # The wall skirting wraps over V=1 and the piers run the other way.
    # Both pass V=.55 at about Y=.93, 35 cm above the slab. The numbers
    # occupy V=.124 to .218. Only the plain strip at .239 to .335 is
    # painted on the asphalt. No new coplanar surfaces or decals.
    rng = Random('garage paint')
    fade, stone = blank(n), blank(n)
    patch, skin, flake, grain, streak = (Noise(rng, w, h) for w, h in (
        (7, 9), (24, 21), (58, 65), (136, 141), (79, 10)))
    for j in range(n):
        v = (j+.5)/n
        lane = .232 < v < .35
        if not lane and not .406 < v < 1:
            continue
        for i in range(n):
            u = (i+.5)/n
            a, b = patch(u, v), skin(u, v)
            c, g = flake(u, v), grain(u, v)
            if lane:
                # The intermittent tyre track scuffs the paint down to
                # flecks among the dark grains of asphalt.
                scuff = .51*a+.31*b+.18*c+.097*g
                lost = saturate((scuff-.066)*2.65)
                fade[j][i] = .215+.419*lost+.034*c
                stone[j][i] = (.132+.03*b+.024*g)*lost
            else:
                drips = streak(u+.002*c, v)
                d = v-.551+.008*a+.004*b+.002*c+.0015*g
                damp = max(0., 1.-abs(d)*9)
                brine = max(0., 1.-abs(d)*165)*saturate(.67+.46*c+.28*g)
                wet = saturate(.17+.37*damp+.26*drips+.26*b+.15*a+.09*g)
                tear = .27*a+.29*b+.20*c+.098*g+.26*wet+.25*damp
                edge = max(0., 1.-abs(tear-.514)*16.)
                lost = saturate((tear-.533)*5.)
                fade[j][i] = .09+.218*wet+.423*lost+.054*damp
                stone[j][i] = (.133+.039*g)*lost+.129*brine+.044*edge
    return fade, stone


def stain(raw):
    # Tint both RGB565 endpoints at 6 mm intervals. Keep the original
    # grain, stencil and cutout selectors. Reduce the weather masks with
    # the source mip chain to stop the chipped edges sparkling at range.
    result = bytearray(raw)
    if raw[84:88] != b'DXT1' or struct.unpack_from('<2I', raw, 12) != (2048, 2048):
        raise ValueError('unexpected stripe atlas')
    n = 512
    fade, stone = wear(n)
    offset = 128
    while n >= 1:
        for j in range(n):
            for i in range(n):
                base = 1.-fade[j][i]
                salt = stone[j][i]
                # Never alter a compressed block touching a bay number.
                # This also keeps the tiny terminal mip intact.
                if (base != 1. or salt) and j/n > .22:
                    def tint(c):
                        r, g, b = c >> 11, (c >> 5) & 63, c & 31
                        return (min(31, round(r*base + 31*salt)) << 11 |
                                min(63, round(g*base + 61*salt)) << 5 |
                                min(31, round(b*base + 28*salt)))

                    a, b, indices = struct.unpack_from('<HHI', raw, offset)
                    x, y = tint(a), tint(b)
                    if a > b:
                        # Keep BC1 in four-colour mode even if rounding
                        # collapsed or transposed its two endpoints.
                        if x < y:
                            x, y, indices = y, x, indices ^ 0x55555555
                        if x == y:
                            if (x & 31) < 31:
                                x += 1
                            else:
                                y -= 1
                    struct.pack_into('<HHI', result, offset, x, y, indices)
                offset += 8
        n //= 2
        if n:
            fade, stone = reduce(fade), reduce(stone)
    assert offset == len(result)-1 and raw[-1] == 1
    return bytes(result)


def layer(port, name):
    return f'level/09/srp/{port}_{name}'


def paint(port, label):
    return f'ported/{port}/level/level_09/' + label.removeprefix('lod1_')


def apply(settings, port):
    slots = settings['material_settings']
    for label in MARKINGS:
        assert slots[label]['material_name'] == paint(port, label)
        slots[label]['material_name'] = layer(port, label.removeprefix('lod1_'))
    for lod, name, local in CEILINGS:
        surfaces = settings['lod_hierrarchy'][lod]['surfaces']
        assert surfaces.count('asphalt') == 1
        surfaces.insert(surfaces.index(name)+1, local)
        slots[local] = dict(material_name=layer(port, 'soffit'))


def revert(settings, port):
    slots = settings['material_settings']
    for label in MARKINGS:
        assert slots[label]['material_name'] == layer(port, label.removeprefix('lod1_'))
        slots[label]['material_name'] = paint(port, label)
    for lod, name, local in CEILINGS:
        surfaces = settings['lod_hierrarchy'][lod]['surfaces']
        assert surfaces.pop(surfaces.index(name)+1) == local
        assert slots.pop(local) == dict(material_name=layer(port, 'soffit'))


def underside(vertices, face):
    # The upper deck has the very same material. Test winding, not Y:
    # some of the slab bows up through the height of the opposite face.
    (a, y, b), (c, h, d), (e, k, f) = (grit.point(vertices[i]) for i in face)
    return (c-a)*(f-b) > (d-b)*(e-a) and min(y, h, k) > 4.65 and max(y, h, k)-min(y, h, k) < .10


def channels():
    yield 'concrete_crack_vc', 'soffit', dict(diffuse=SLAB, normal=SLAB+'_nmap', roughness=SLAB+'_smap')
    for name in ('poloski', 'poloski_aref_vc'):
        yield name, name, dict(diffuse=PAINT)


def floor(vertices, face):
    return all(grit.point(vertices[i])[1] < .7 for i in face)


def check_overlap(vertices, faces, asphalt):
    # LOD1 draws the dedicated asphalt and a second concrete floor.
    # Twenty-eight triangles match exactly. At the south edge the asphalt
    # splits the last one in two, extending it a further 48 mm outwards.
    def triangles(verts, tris):
        return {frozenset(grit.point(verts[i]) for i in face) for face in tris}

    def side(a, b, point):
        return (b[0]-a[0])*(point[2]-a[2]) - (b[2]-a[2])*(point[0]-a[0])

    low = [f for f in faces if floor(vertices, f)]
    concrete = triangles(vertices, low)
    road = triangles(*decode(asphalt, 28))
    assert len(low) == len(concrete) == 29 and len(road) == 30
    assert len(concrete & road) == 28
    last, = concrete - road
    left, right = road - concrete
    c, = last & left & right
    d, = (left & right) - last
    a, = left - right
    b, = right - left
    assert last == {a, b, c}
    # The diagonals cross inside both segments. The two road triangles
    # therefore cover the old one and the small additional triangle ABD.
    assert side(a, b, c)*side(a, b, d) < 0 and side(c, d, a)*side(c, d, b) < 0
    assert .69 < abs(side(a, b, d))*.5 < .691


def surfaces(vertices, faces, label, local):
    if label == 'lod1_concrete_crack_vc':
        faces = [f for f in faces if not floor(vertices, f)]
    for name in (label, local):
        group = [f for f in faces if underside(vertices, f) == (name == local)]
        if not group:
            raise ValueError(f'empty parking surface {name}')
        yield name, grit.section(vertices, group, {i for f in group for i in f})


def ceiling(packs):
    return {path: (packs / pack / 'files' / path).read_bytes()
            for port, pack in PORTS.items() for _, name, _ in CEILINGS
            for path in (ROOT.format(port) + 'render/' + name + '/' + MESH,)}


def build_files(stock, packs, cut):
    files = {}
    diffuse = (stock / 'textures/anomaly/anomaly_stalactite.options').read_bytes()
    normal = (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()
    linear = bcw.loads(diffuse)
    linear['options']['srgb'] = 0
    tones, height, spec = soffit(DIM)
    for key, data, options in (
            (SLAB, dds(DIM, mips(tones), lambda ts: block(ts, limestone)), diffuse),
            (SLAB+'_nmap', dds(DIM, normals(height), normal_block, Format.NORMAL), normal),
            (SLAB+'_smap', dds(DIM//2, mips(spec), lambda ts: block(ts, grey), Format.MASK), bcw.dump(linear)),
            (PAINT, stain((stock / 'textures/level/level_09/poloski.dds').read_bytes()), diffuse)):
        files['textures/' + key + '.dds'] = data
        files['textures/' + key + '.options'] = options
    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        for old, local, values in channels():
            instance = bcw.load(source / f'material_instances/{paint(port, old)}.material')
            effect = instance['material']['g_stage']['effect']
            for channel, texture in values.items():
                effect['texture_' + channel]['value'] = texture
            files[f'material_instances/{layer(port, local)}.material'] = bcw.dump(instance)
        root = ROOT.format(port) + 'render/'
        for _, name, local in CEILINGS:
            folder = root + name + '/'
            props = bcw.load(source / folder / PROPS)
            vertices, faces = decode(cut[folder+MESH], 32)
            for label, (verts, tris) in surfaces(vertices, faces, name, local):
                target = root + label + '/'
                meta = props['source'] if label == name else dict(mesh_name=local, texture_name=layer(port, 'soffit'))
                files[target+MESH] = encode(verts, tris)
                files[target+PROPS] = grit.properties(props, verts, tris, meta)
    return files


def check_files(packs, files, cut):
    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        for old, local, values in channels():
            original = bcw.load(source / f'material_instances/{paint(port, old)}.material')
            changed = bcw.loads(files[f'material_instances/{layer(port, local)}.material'])
            for channel, texture in values.items():
                key = 'texture_' + channel
                assert changed['material']['g_stage']['effect'][key]['value'] == texture
                changed['material']['g_stage']['effect'][key] = original['material']['g_stage']['effect'][key]
            assert changed == original
        root = ROOT.format(port) + 'render/'
        assert root+'asphalt/'+MESH not in files
        for lod, name, local in CEILINGS:
            before, tris = decode(cut[root+name+'/'+MESH], 32)
            if lod == 'LOD1':
                check_overlap(before, tris, (source / root / 'asphalt' / MESH).read_bytes())
                tris = [t for t in tris if not floor(before, t)]
            unchanged = Counter(tuple(before[i] for i in t) for t in tris)
            for label in (name, local):
                target = root + label + '/'
                vertices, faces = decode(files[target+MESH], 32)
                props = bcw.loads(files[target+PROPS])
                assert len(vertices) == props['source']['vertices']
                assert len(faces) == props['source']['primitives']
                assert len(faces)*3 == props['source']['indices']
                assert {i for f in faces for i in f} == set(range(len(vertices)))
                assert all(underside(vertices, f) == (label == local) for f in faces)
                unchanged.subtract(tuple(vertices[i] for i in t) for t in faces)
            assert not any(unchanged.values())
    for name, n, fmt in ((SLAB, DIM, Format.BC1), (SLAB+'_nmap', DIM, Format.NORMAL),
                         (SLAB+'_smap', DIM//2, Format.MASK), (PAINT, 2048, Format.BC1)):
        tex = 'textures/' + name
        raw = files[tex+'.dds']
        options = bcw.loads(files[tex+'.options'])['options']
        code, srgb = fmt.value
        assert raw[:4] == b'DDS ' and raw[84:88] == code and raw[-1] == srgb == options['srgb']
        h, w, size, _, levels = struct.unpack_from('<5I', raw, 12)
        scale = 1 if fmt == Format.NORMAL else 2
        assert h == w == n and levels == n.bit_length()-2
        assert len(raw) - 128 == size == 1 + sum((n >> i)**2//scale for i in range(levels))
