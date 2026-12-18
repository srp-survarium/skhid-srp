"""Private paint for the four leaves of the west shaft, after they have slid."""
from random import Random
import struct

import bcw
from blackout import PORTS
import grit
from lift import MESH, PROPS, decode, encode
from membrane import Noise, reduce
from pavement import blank, saturate

ROOT = 'models/ported/{}/level/09/the_gherkin/'
DONOR = 'level/level_09/the_door'
FINISH = 'level/09/srp/well_iron'
SURFACE = 'srp_well_iron'
MAPS = (('diffuse', ''), ('roughness', '_smap'), ('fresnel', '_fmap'), ('normal', '_nmap'))
# The triangle numbers change between ports. The disconnected leaves
# occupy the same interval of 118 vertices in each.
LEAVES = (('parking', 304), ('gherkin_floor_02', 1244))


def weather():
    """Follow the folded centre seam and the old tide line near the sill."""
    n = 256
    rust, mineral, wash = blank(n), blank(n), blank(n)
    rng = Random('two levels of the same shaft')
    flood, scale, peeling, grit_noise, runoff, thread = (
        Noise(rng, w, h) for w, h in ((9, 6), (19, 17), (56, 49), (137, 171), (81, 5), (197, 8)))
    for j in range(n):
        v = (j+.5)/n
        for i in range(n):
            u = (i+.5)/n
            lower = i < n//2
            # The compressed centre fillet occupies x=1586..1604 on
            # the original 2048 sheet. Run both stains along its edges.
            across = 2*u % 1
            seam = abs(across - .505)
            if not lower and across < .0875:
                seam = .023  # The upper folded returns have their own UV island.
            a, b = flood(u, v), scale(u, v)
            c, g = peeling(u, v), grit_noise(u, v)
            p = u+.002*b+.0007*c
            flow = runoff(p, v)+.54*thread(p, v)
            fleck = .23*b+.24*c+.19*g+.15*(rng.random()-.5)
            worn = saturate(1.-seam/.132)
            ledge = saturate(1.-seam/.055)
            if lower:
                # A broad old wash above the toe plate. The water has
                # fallen twice, leaving broken salt lines at both heights.
                tide = v-.805+.044*a+.018*b+.01*c+.005*g
                wet = saturate(.62+3.1*tide+.31*a+.29*flow)
                # Rain starts at two chips in the enamel beside the gap.
                # A broken streak falls away below each scar.
                stain = max(0., 1.-min(abs(across-.571), abs(across-.389))*57)
                run = stain*saturate((.54-v)*3.2)*saturate((v-.14)*20.)
                chip = wet+.27*worn+.23*ledge+fleck+.25*flow+.57*run
                crust = max(0., 1.-abs(tide)*96)+.7*max(0., 1.-abs(tide-.067)*115)
                rust[j][i] = saturate((chip-.752)*2.48)*(.91+.086*c)
                crust *= saturate(.57+.41*a+.35*b+.74*fleck+.27*flow)
                mineral[j][i] = saturate((crust+.32*fleck-.09)*.59)
                wash[j][i] = saturate(.095+.43*wet+.11*worn+.08*flow+.17*fleck+.29*run)
            else:
                # A mostly dry landing. White salt creeps up the inner
                # fold in the draught from below, with sparse iron pits.
                wet = saturate((v-.812)*4.3+.39*worn+.13*flow)
                cold = .67*wet+.35*ledge+.47*worn+.26*flow+fleck+.16*a
                rust[j][i] = .57*saturate((.54*wet+.26*worn+fleck-.63)*2.9)
                mineral[j][i] = .76*saturate((cold-.58)*2.1)
                wash[j][i] = saturate(.077+.23*wet+.12*worn+.072*flow+.16*fleck)
    while n:
        yield n, rust, mineral, wash
        n //= 2
        if n:
            rust, mineral, wash = reduce(rust), reduce(mineral), reduce(wash)


def tint(data, oxide, salt, damp):
    # Preserve the individual scratches and scuffs in the donor BC1
    # selectors. Avoid accidentally turning a four-colour block transparent.
    def color(value):
        r, g, b = value >> 11, (value >> 5) & 63, value & 31
        steel = (1.-.72*oxide)*(1.-.76*salt)*(1.-.63*damp)
        rust = oxide*(1.-salt)
        return (min(31, round(r*steel+12*rust+19*salt)) << 11 |
                min(63, round(g*steel+10*rust+46*salt)) << 5 |
                min(31, round(b*steel+2*rust+22*salt)))

    a, b, selectors = struct.unpack('<HHI', data)
    x, y = color(a), color(b)
    if a > b:
        if x < y:
            x, y, selectors = y, x, selectors ^ 0x55555555
        if x == y:
            if x < 65535:
                x += 1
            else:
                y -= 1
    return struct.pack('<HHI', x, y, selectors)


def atlas(raw, channel, fields):
    """Fit the original four maps side by side, preserving compressed detail."""
    normal = channel == 'normal'
    code = b'DXT5' if normal else b'DXT1'
    if raw[84:88] != code or struct.unpack_from('<2I', raw, 12) != (2048, 2048):
        raise ValueError(f'unexpected door {channel} atlas')
    data = bytearray(raw[:128])
    stride = 16 if normal else 8
    offset = 128
    for n, rust, mineral, wash in fields:
        # The upper metal returns occupy x=966..1010 on the donor.
        # Bring them across into the 62 px gutter left of the upper leaf.
        columns = []
        for i in range(n):
            u = (i+.5)*2/n
            x = 1272 + 640*(u % 1)
            if u >= 1 and x < 1328:
                x -= 312
            columns.append(int(x*n/1024)*stride)
        for j in range(n):
            y = int(956*n/1024 + j+.5)
            row = offset + y*2*n*stride
            for i, column in enumerate(columns):
                block = raw[row+column:row+column+stride]
                if channel == 'diffuse':
                    block = tint(block, rust[j][i], mineral[j][i], wash[j][i])
                data.extend(block)
        offset += 4*n*n*stride
    data.append(raw[-1])
    struct.pack_into('<5I', data, 12, 1024, 1024, len(data)-128, 0, 9)
    return bytes(data)


def remap(vertex, upper):
    u, v = struct.unpack_from('<2e', vertex, 24)
    x, y = 2048*(u % 1), 2048*(v % 1)
    if upper and x < 1024:
        x += 312
    assert 1272 < x < 1912 and 956 < y < 1980
    return vertex[:24] + struct.pack('<2e', ((x-1272)/640+upper)*.5, (y-956)/1024)


def doors(port):
    for model, first in LEAVES:
        yield ROOT.format(port)+model+'.model/', set(range(first, first+118))


def parts(vertices, faces, selected):
    if any(selected.intersection(f) and not selected.issuperset(f) for f in faces):
        raise ValueError('lift door shares a vertex with another surface')
    for label, region in (('the_door', set(range(len(vertices)))-selected), (SURFACE, selected)):
        points, triangles = grit.section(vertices, faces, region)
        if label == SURFACE and (len(points), len(triangles)) != (118, 94):
            raise ValueError('unexpected lift leaf topology')
        yield label, points, triangles


def binding(base, port):
    instance = bcw.load(base/f'material_instances/ported/{port}/{DONOR}.material')
    effect = instance['material']['g_stage']['effect']
    for channel, suffix in MAPS:
        entry = effect['texture_'+channel]
        assert entry['value'] == DONOR+suffix
        entry['value'] = FINISH+suffix
    return bcw.dump(instance)


def finish(stock, packs, files):
    fields = list(weather())
    for channel, suffix in MAPS:
        stem = 'textures/'+FINISH+suffix
        path = stock/('textures/'+DONOR+suffix)
        files[stem+'.dds'] = atlas(path.with_suffix('.dds').read_bytes(), channel, fields)
        files[stem+'.options'] = path.with_suffix('.options').read_bytes()
    for port, pack in PORTS.items():
        base = packs/pack/'files'
        material = FINISH+'_'+port
        files[f'material_instances/{material}.material'] = binding(base, port)
        for upper, (root, indices) in enumerate(doors(port)):
            key = root+'settings'
            settings = bcw.loads(files[key]) if key in files else bcw.load(base/key)
            names = settings['lod_hierrarchy']['LOD0']['surfaces']
            names.insert(names.index('the_door')+1, SURFACE)
            settings['material_settings'][SURFACE] = dict(material_name=material)
            files[key] = bcw.dump(settings)
            donor = root+'render/the_door/'
            props = bcw.load(base/donor/PROPS)
            vertices, faces = decode(files[donor+MESH], 28)
            for name, points, triangles in parts(vertices, faces, indices):
                folder = root+'render/'+name+'/'
                source = props['source']
                if name == SURFACE:
                    points = [remap(v, upper) for v in points]
                    source = dict(mesh_name=name, texture_name=material)
                files[folder+MESH] = encode(points, triangles)
                files[folder+PROPS] = grit.properties(props, points, triangles, source)


def revert(files, packs):
    """Verify both partitions and expose the unpainted geometry to collision checks."""
    original = files.copy()
    for channel, suffix in MAPS:
        stem = 'textures/'+FINISH+suffix
        data = original.pop(stem+'.dds')
        options = bcw.loads(original.pop(stem+'.options'))['options']
        height, width, size, _, levels = struct.unpack_from('<5I', data, 12)
        assert height == width == 1024 and levels == 9
        assert data[-1] == options['srgb'] == int(channel == 'diffuse')
        assert data[84:88] == (b'DXT5' if channel == 'normal' else b'DXT1')
        divisor = 1 if channel == 'normal' else 2
        assert len(data)-128 == size == 1+sum((width >> i)**2//divisor for i in range(levels))
    for port, pack in PORTS.items():
        base = packs/pack/'files'
        material = FINISH+'_'+port
        assert original.pop(f'material_instances/{material}.material') == binding(base, port)
        for upper, (root, indices) in enumerate(doors(port)):
            key = root+'settings'
            settings = bcw.loads(original.pop(key))
            names = settings['lod_hierrarchy']['LOD0']['surfaces']
            assert names.pop(names.index('the_door')+1) == SURFACE
            assert settings['material_settings'].pop(SURFACE) == dict(material_name=material)
            if upper:
                assert settings == bcw.load(base/key)
            else:
                original[key] = bcw.dump(settings)
            donor = root+'render/the_door/'
            vertices, faces = decode((base/donor/MESH).read_bytes(), 28)
            props = bcw.load(base/donor/PROPS)
            for name, before, triangles in parts(vertices, faces, indices):
                folder = root+'render/'+name+'/'
                points, after = decode(original.pop(folder+MESH), 28)
                assert after == triangles and len(points) == len(before)
                source = props['source']
                if name == SURFACE:
                    source = dict(mesh_name=name, texture_name=material)
                    for i, vertex in zip(sorted(indices), points, strict=True):
                        assert vertex[12:] == remap(vertices[i], upper)[12:]
                        vertices[i] = vertex[:12]+vertices[i][12:]
                else:
                    assert points == before
                assert original.pop(folder+PROPS) == grit.properties(props, points, triangles, source)
            original[donor+MESH] = encode(vertices, faces)
    return original
