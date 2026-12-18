"""Parking return ducts. Keep the lamp housings and painted pipes on their atlas."""
from collections import Counter
from math import hypot, sin
from random import Random
import struct

import bcw
import blackout
from blackout import PORTS
import grit
from lift import MESH, PROPS, decode, encode
from membrane import Format, Noise, block, dds, mips, normals, normal_block, reduce
import pavement
import soakage
from pavement import blank, grey, saturate

ROOT = 'models/ported/{}/level/09/the_gherkin/parking.model/'
LOCAL = 'srp_return_duct'
STEEL = 'level/09/srp/galvanised'
DIM = 2048


def wash(rng, n):
    """Uneven clusters of streaks descending from the folded seam."""
    wet = blank(n)
    for u0 in (.014, .105, .217, .34, .438, .595, .675, .779, .854, .944):
        direction = 1 if u0 not in (.34, .675, .779) else -1
        for _ in range(rng.randint(5, 15)):
            x = n*(u0+rng.gauss(0., .012))
            y = n*(.443 if direction > 0 else .584)
            width = n*rng.uniform(.00063, .0043)
            length = round(n*rng.uniform(.022, .151))
            value = rng.uniform(.26, .93)
            for k in range(length):
                f = k/length
                row = wet[int(y)+k*direction]
                x += rng.uniform(-.17, .17)
                r = width*(.36+.8*(1.-f)**2+.29*sin(19*f))
                for i in range(round(x-2*r), round(x+2*r)+1):
                    edge = max(0., 1.-abs(i-x)/(2*r))
                    row[i % n] = max(row[i % n], edge*value*(1.-f**3))
    return wet


def zinc(t):
    # A monotone red channel keeps the BC1 endpoints ordered. The dark
    # scale is iron oxide, exposed zinc shines through the lighter patches.
    iron = max(0., 1.-abs(t-.285)*5.8)
    return (round(31*(t+.093*iron)) << 11 |
            round(63*t*(.965-.34*iron)) << 5 |
            round(30*t*(.954-.54*iron)))


def panels(n):
    rng = Random('return flanges')
    tones, height, mask = blank(n), blank(n), blank(n)
    wet = wash(rng, n)
    cloud, islands, scale, pores, drip = (Noise(rng, w, h) for w, h in (
        (6, 8), (31, 33), (105, 121), (333, 349), (173, 9)))
    # Four metres per tile. The flanges use these narrow strips a second
    # time on the actual lips of the box. Keep their rolled edges sharp.
    strips = []
    for i in range(n):
        u = (i+.5)/n
        center = min((.1025, .376, .609, .832), key=lambda x: abs(u-x))
        d = abs(u-center)
        rim = max(0., 1.-abs(d-.013)/.0025)
        split = max(0., 1.-abs(d-.016)/.0021)
        strips.append((d, rim, split, max(0., 1.-d/.034)))
    for j in range(int(.28*n), int(.87*n)):
        v = (j+.5)/n
        colors, relief, gloss = tones[j], height[j], mask[j]
        # The visible outside wall runs downwards from .446 to .577.
        # The far wall uses this same strip upside down. Along the soffit
        # U is longitudinal, V rises from .586 at the near arris to .828.
        wall = .442 < v < .583
        underside = v >= .583
        fold = min(abs(v-.447), abs(v-.581), abs(v-.831))
        edge = max(0., 1.-fold/.025)
        seam = max(0., 1.-abs(fold-.0036)/.0012)
        row = min(abs(v-.601), abs(v-.727), abs(v-.816))
        for i in range(n):
            u = (i+.5)/n
            d, rim, split, width = strips[i]
            bath = cloud(u, v)
            bruise = islands(u, v)
            a = scale(u+.003*bath, v+.004*bruise)
            b = pores(u, v)
            grain = rng.random()-.5
            track = wet[j][i]
            flow = drip(u+.002*bruise, v) if wall else 0.
            # The near bend is rotten around the two surviving groups
            # of soda straws. Corrosion spreads onto the underside.
            bleed = max(0., 1.-hypot(min(abs(u-.944), abs(u-.052))/.051, (v-.603)/.058))
            stain = (.23*bath+.23*bruise+.22*a+.15*b+.08*grain
                     +.53*edge+.41*width+.76*track+.68*bleed+.13*flow)
            oxide = saturate((stain-.31)*2.65)
            pit = saturate((stain+.14*b+.14*grain-.78)*5.)
            flake = max(0., 1.-abs(stain-.565)*14.)
            tone = (.514+.047*bath+.047*bruise+.042*a+.054*b+.085*grain
                    -.082*edge-.073*width-.152*oxide-.088*pit+.065*flake)
            h = (.009*bruise+.009*a+.012*b+.012*grain+.016*flake
                 -.026*oxide-.040*pit)
            if wall:
                tone -= .068+.084*track+.026*flow
            if underside:
                hole = hypot(d, row)
                head = saturate((.0085-hole)*520.)
                groove = max(0., 1.-abs(hole-.0088)/.0018)
                slot = max(0., 1.-hole/.003)
                tone += .161*rim-.137*split-.039*head-.105*groove-.213*slot
                h += .045*rim-.037*split+.072*head-.029*groove-.061*slot
            colors[i] = max(.092, saturate(tone-.069*seam))
            relief[i] = h-.033*seam
            gloss[i] = saturate(.395+.056*bath+.054*a+.042*b+.102*track-.223*oxide-.12*pit)
    return tones, height, reduce(mask)


def bake(n):
    tones, heights, spec = panels(n)
    yield '', dds(n, mips(tones), lambda ts: block(ts, zinc))
    yield '_nmap', dds(n, normals(heights), normal_block, Format.NORMAL)
    yield '_smap', dds(n//2, mips(spec), lambda ts: block(ts, grey), Format.MASK)


def ducts(vertices, faces):
    # The middle atlas strip is unpainted metal. Follow the soffit and
    # clamp islands over their UV seams to the back of each box. The
    # fluorescent housings use a different section of this same strip.
    points = {}
    seeds = set()
    for i, vertex in enumerate(vertices):
        v, = struct.unpack_from('<e', vertex, 26)
        if .302 < v < .848:
            points[i] = tuple(round(c*1000) for c in grit.point(vertex))
            if v > .582:
                seeds.add(points[i])
    joints = [tuple(points[i] for i in f) for f in faces if f[0] in points]
    previous = 0
    while previous < len(seeds):
        previous = len(seeds)
        for f in joints:
            if seeds.intersection(f):
                seeds.update(f)
    selected = {i for i, p in points.items() if p in seeds}
    if len(selected) != 10798 or sum(f[0] in selected for f in faces) != 6282:
        raise ValueError('unexpected ventilation mesh')
    return selected


def material(port):
    return f'level/09/srp/{port}_galvanised'


def build_files(stock, packs):
    files = {}
    diffuse = (stock / 'textures/anomaly/anomaly_stalactite.options').read_bytes()
    normal = (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()
    linear = bcw.loads(diffuse)
    linear['options']['srgb'] = 0
    options = {'': diffuse, '_nmap': normal, '_smap': bcw.dump(linear)}
    for suffix, data in bake(DIM):
        path = 'textures/' + STEEL + suffix
        files[path + '.dds'] = data
        files[path + '.options'] = options[suffix]

    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        root = ROOT.format(port)
        settings = bcw.load(source / root / 'settings')
        old = settings['material_settings']['corrugated']['material_name']
        instance = bcw.load(source / f'material_instances/{old}.material')
        effect = instance['material']['g_stage']['effect']
        effect['texture_diffuse']['value'] = STEEL
        effect['texture_normal']['value'] = STEEL + '_nmap'
        effect['texture_roughness']['value'] = STEEL + '_smap'
        files[f'material_instances/{material(port)}.material'] = bcw.dump(instance)
        settings['material_settings'][LOCAL] = dict(material_name=material(port))
        # All local parking surfaces share a single settings file. Keep this
        # in the pack with the duct split so no second edit can erase a slot.
        for label, original, replacement in (*blackout.fixtures(port), *pavement.surfaces(port)):
            slot = settings['material_settings'][label]
            assert slot['material_name'] == original
            slot['material_name'] = replacement
        # LOD1 has only west light housings, with no duct geometry.
        surfaces = settings['lod_hierrarchy']['LOD0']['surfaces']
        surfaces.insert(surfaces.index('corrugated')+1, LOCAL)
        soakage.apply(settings, port)
        files[root+'settings'] = bcw.dump(settings)
        path = source / root / 'render/corrugated'
        props = bcw.load(path / PROPS)
        vertices, faces = decode((path / MESH).read_bytes(), 28)
        subset = ducts(vertices, faces)
        for label, selection in (('corrugated', set(range(len(vertices))) - subset), (LOCAL, subset)):
            folder = root + f'render/{label}/'
            verts, tris = grit.section(vertices, faces, selection)
            meta = dict(mesh_name=LOCAL, texture_name=material(port)) if label == LOCAL else props['source']
            files[folder+MESH] = encode(verts, tris)
            files[folder+PROPS] = grit.properties(props, verts, tris, meta)
    return files


def check_files(packs, files):
    for port, pack in PORTS.items():
        source = packs / pack / 'files'
        root = ROOT.format(port)
        settings = bcw.loads(files[root+'settings'])
        assert settings['material_settings'].pop(LOCAL) == dict(material_name=material(port))
        for label, original, replacement in (*blackout.fixtures(port), *pavement.surfaces(port)):
            slot = settings['material_settings'][label]
            assert slot['material_name'] == replacement
            slot['material_name'] = original
        surfaces = settings['lod_hierrarchy']['LOD0']['surfaces']
        assert surfaces.pop(surfaces.index('corrugated')+1) == LOCAL
        soakage.revert(settings, port)
        assert settings == bcw.load(source / root / 'settings')
        old = settings['material_settings']['corrugated']['material_name']
        native = bcw.load(source / f'material_instances/{old}.material')
        instance = bcw.loads(files[f'material_instances/{material(port)}.material'])
        effect = instance['material']['g_stage']['effect']
        for channel, suffix in (('texture_diffuse', ''), ('texture_normal', '_nmap'), ('texture_roughness', '_smap')):
            assert effect[channel]['value'] == STEEL + suffix
            effect[channel] = native['material']['g_stage']['effect'][channel]
        assert instance == native
        original, before = decode((source / root / 'render/corrugated' / MESH).read_bytes(), 28)
        remaining = Counter(tuple(original[i] for i in f) for f in before)
        for label in ('corrugated', LOCAL):
            folder = root + f'render/{label}/'
            vertices, faces = decode(files[folder+MESH], 28)
            props = bcw.loads(files[folder+PROPS])
            assert props['source']['vertices'] == len(vertices)
            assert props['source']['indices'] == 3*len(faces)
            assert props['source']['primitives'] == len(faces)
            assert {i for f in faces for i in f} == set(range(len(vertices)))
            if label == LOCAL:
                assert len(vertices) == 10798 and len(faces) == 6282
                assert all(grit.point(v)[1] > 3.50 for v in vertices)
            remaining.subtract(tuple(vertices[i] for i in f) for f in faces)
        assert not any(remaining.values())

    for suffix, n, kind in (('', DIM, Format.BC1), ('_nmap', DIM, Format.NORMAL), ('_smap', DIM//2, Format.MASK)):
        path = 'textures/' + STEEL + suffix
        data = files[path+'.dds']
        opt = bcw.loads(files[path+'.options'])['options']
        code, srgb = kind.value
        assert data[:4] == b'DDS ' and data[84:88] == code and data[-1] == srgb == opt['srgb']
        h, w, size, _, levels = struct.unpack_from('<5I', data, 12)
        scale = 1 if kind == Format.NORMAL else 2
        assert h == w == n and levels == n.bit_length()-2
        assert len(data) - 128 == size == 1 + sum((n >> i)**2//scale for i in range(levels))
