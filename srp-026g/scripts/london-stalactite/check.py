"""Reproduce the pack and edit. Check placement and gameplay in the actual London projects."""
from collections import Counter
import hashlib
import json
from math import cos, dist, hypot, isfinite, sin, tau
from pathlib import Path
import struct
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[2] / 'release'), str(HERE.parent / 'content-edit')]
import make_pack
import make_edits
import bcw
import atmosphere
import chiaroscuro
import blackout
import burials
import survivors
import supplies
import wrecks
import cargo
import boards
import patina
import grit
import pavement
import temper
import soakage
import well
import threshold_iron
import reliquary
import remains
import lift
import lift_collision
import downpipe
import rays
from spectrum import Deposit, deposit
from content_edit import same
from field import check_field, check_warning
from garage import BAYS
from waterlines import Bed
import content_type_check as types

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402


def check_position(group, x, y, z):
    prefix = group.name.partition('_')[0]
    if prefix == 'seat':
        reliquary.check_position(group, x, y, z)
    elif prefix in make_pack.KARST:
        make_pack.KARST[prefix].check_position(group, x, y, z)
    elif group.name in ('crossing', 'pillar', 'elbow') and .81 <= y <= 2.92:
        # Only the three central pedestals and the tips of the helictites
        # enter this interval. At least two metres above the parking deck.
        assert y < 1.06 and hypot(x, z) < 1.05 or y > 2.60 and hypot(x, z) < .68
    else:
        assert .3 < y < .81 or 2.92 < y < 4.77, (group.name, x, y, z)


def check_onyx(stock, site, vertices, web):
    # Look from the authored standing approach through the packed fracture.
    # Transform the horizontal sightline to +Z for the shot mesh ray test.
    cx, cy, cz = site.centre
    px, py, pz = site.feet
    toward = -site.facing.conjugate()

    def local(x, y, z):
        depth = complex(x, z)*toward
        return depth.imag, y, depth.real

    def points(surface):
        model = stock / 'models/item/artefacts/artefact_onyx.model/render' / surface
        raw, _ = lift.decode((model / 'converted_model').read_bytes(), 28)
        return {local(*struct.unpack_from('<3f', v)) for v in raw}

    rock = [([local(x, y-cy, z) for x, y, z in vertices], web)]
    start = local(px-cx, py+1.30-cy, pz-cz)
    u, h, d = start

    def hidden(point):
        x, y, z = point
        slope = (x-u)/(z-d), (y-h)/(z-d)
        return any(hit < z for hit, _, _ in lift_collision.intersections(rock, start, slope))

    # The two submeshes share a pivot but have different outlines. Bury
    # the complete metal frame and keep the upper 70 mm of crystal exposed.
    metal = points('artefacts_s')
    stone = points('artefacts_s1')
    crown = [p for p in stone if p[1] > .157]
    assert metal and all(map(hidden, metal)), site.name
    assert crown and not any(map(hidden, crown)), site.name


def check_bearing(stock, site, vertices, faces):
    # Project down on the actual packed triangles. Sponge's pivot is in
    # the body, while Onyx stands on its base. Probe the actual contact
    # patch sheltered by the pickup. The surrounding fractures are open.
    radius = .025
    depth = .06375 if site.name in reliquary.SPONGE_SITES else -.00020
    points = [(x, z, site.centre[1] - y) for x, y, z in vertices]
    web = [(face, site.name) for face in faces]
    for step in range(72):
        angle = step * tau / 72
        start = (radius*cos(angle), radius*sin(angle), -.1)
        hit, _, _ = lift_collision.trace([(points, web)], start, (0., 0.))
        assert abs(hit - depth) < .0001, (site.name, step, hit)
    if site.name not in reliquary.SPONGE_SITES:
        check_onyx(stock, site, vertices, web)


def check_model(stock, files, group):
    prefix = f'models/{group.model}.model/'
    settings = bcw.loads(files[prefix + 'settings'])
    assert not settings['collision_enabled'] and not settings['walker_collision_enabled']
    root = bcw.loads(files[prefix + 'render/export_properties'])['bounding_box']
    previous = None
    counts = []
    slots = set()
    vertex_bytes = index_bytes = 0
    for level in range(3):
        entry = settings['lod_hierrarchy'][f'LOD{level}']
        if level >= len(make_pack.detail_levels(group)):
            assert entry == {}
            counts.append(0)
            continue
        names = entry['surfaces']
        materials = {'calcite': make_pack.crust(group.name)}
        if group.name == make_pack.escarpment.GROUP:
            materials.update(chalk=make_pack.CRUST, sinter=make_pack.WELL)
        if group.lobes:
            materials['medulla'] = deposit(group.name).path
        if group.name in supplies.HOSTS:
            materials['supplies'] = supplies.MATERIAL
        prefix_lod = f'lod{level}_' if level else ''
        assert all(prefix_lod+suffix in names for suffix in materials)
        assert len(set(names)) == len(names) and slots.isdisjoint(names)
        slots.update(names)
        triangles = 0
        for name in names:
            material = materials[name.removeprefix(prefix_lod).split('_')[0]]
            assert settings['material_settings'][name]['material_name'] == material
            folder = prefix + 'render/' + name + '/'
            props = bcw.loads(files[folder + 'export_properties'])
            data = files[folder + 'converted_model']
            tag, size, n = struct.unpack_from('<III', data)
            assert tag == 3 and size == 4 + 28*n and 0 < n < 65536
            tag, length, m = struct.unpack_from('<III', data, size+8)
            assert tag == 4 and length == 4 + 2*m and len(data) == 16 + size + length
            vertex_bytes += 28*n
            index_bytes += 2*m
            assert m % 3 == 0 and max(struct.unpack_from(f'<{m}H', data, size+20)) < n
            assert 20*n+4*(m//3) <= make_pack.Surface.LOAD_BUDGET, name
            assert props['source']['vertices'] == n and props['source']['primitives'] == m//3
            sphere = props['bounding_sphere']
            foot = next((s for s in reliquary.SITES if 'seat_'+s.name == group.name
                         and material == make_pack.crust(group.name)), None)
            vertices = []
            for x, y, z, u, v in struct.iter_unpack('<3f12x2e', data[12:size+8]):
                assert all(map(isfinite, (x, y, z, u, v)))
                check_position(group, x, y, z)
                if foot:
                    vertices.append((x, y, z))
                assert dist((x, y, z), sphere['center']) <= sphere['radius']
                for box in (root, props['bounding_box']):
                    assert all(a <= p <= b for a, p, b in zip(box['min'], (x, y, z), box['max'], strict=True))
            if foot:
                check_bearing(stock, foot, vertices, struct.iter_unpack('<3H', data[size+20:]))
            triangles += m//3
        assert previous is None or triangles < previous
        previous = triangles
        counts.append(triangles)
    assert slots == settings['material_settings'].keys(), group.name
    return counts, vertex_bytes, index_bytes


def check_depth():
    # Floor-level ends of the two entrance slopes. This is a conservative
    # horizontal clearance check. The walk round the cars is longer.
    mouths = ((-25.84, 10.57), (26., -10.41))
    for site in reliquary.SITES:
        for x, _, z in (site.centre, site.feet):
            nearest = min(dist((x, z), mouth) for mouth in mouths)
            if site.name in reliquary.SPONGE_SITES:
                assert nearest < 15., (site, nearest)
            else:
                assert nearest > 17., (site, nearest)


def check_project(path, project, models):
    port = path.split('/')[1].split('_')[0]
    lift_collision.check_project(project, port)
    downpipe.check_project(project, port)
    boards.check_project(project, port)
    patina.check_project(project, port)
    objects = project['client_objects']
    by_name = {o['full_name']: o for o in objects}
    assert len(by_name) == len(objects), path
    # Tied decal priorities flicker on movement, even at constant height.
    # Check the final projections, including the native paint under them.
    orders = {}
    for name, o in by_name.items():
        if 'decal_material' not in o:
            continue
        order = o['draw_priority']
        if not name.startswith(make_edits.ROOT):
            assert order <= 4, (name, order)
            continue
        assert 4 < order < 256, (name, order)
        r = hypot(o['decal_width']*.5, o['decal_height']*.5, o['decal_far_distance'])
        for centre, radius, label in orders.setdefault(order, []):
            assert dist(centre, o['position']) > radius+r, (path, label, name)
        orders[order].append((o['position'], r, name))
    assert not by_name['srp/artefact_keeper/pool']['artefact_containers']
    cores = [o for o in objects if o['game_object_type'] == 'generic_anomaly_core' and o['artefact_containers']]
    groups, searches = [], {}
    for core, (kind, first) in zip(cores, ((758, 70), (76, 150)), strict=True):
        assert core['artefacts_enabled'] and core['artefacts_respawn_chance'] == 1
        assert core['artefacts'] == [dict(dict_id=kind, count=5)]
        assert (core['max_artefacts_count'], core['artefacts_first_spawn_time_sec'],
                core['artefacts_respawn_time_sec'], core['artefacts_respawn_variation_sec']) == (1, first, 160, 30)
        state, = core['states']
        group, = state['groups']
        assert state['enabled'] and group['enabled'] and group['keep_all_zones_active']
        assert len(group['zones']) == 2
        groups.append(group)
        sites = [s for s in reliquary.SITES if (s.name in reliquary.SPONGE_SITES) == (kind == 758)]
        assert len(sites) == 3
        searches.update(zip(core['artefact_containers'], sites, strict=True))
    assert len(searches) == 6 and len({k for g in groups for k in g['zones']}) == 4
    blackout.check_project(by_name)
    probe = lift.probe_edit(port)
    well_light = by_name[probe['values']['full_name']]
    assert well_light['texture'] == by_name[probe['like']['full_name']]['texture']
    assert well_light['enabled'] and well_light['geometry'] == 1
    assert well_light['diffuse_multiplier'] == well_light['specular_multiplier'] == 0
    u, y, d = lift.local(*well_light['position'])
    w, h, depth = well_light['scale']
    assert abs(u) < .001 and .66 < w < .8 and d-depth < 0 and 2.1 < d+depth < 2.2
    assert y-h < 4.725 and lift.SILL-.10 < y+h < lift.SILL
    assert abs(well_light['rotation'][1]+lift.ANGLE) < .001
    atmosphere.check_project(by_name)
    burials.check_project(project['render_visuals'])
    wrecks.check_project(project['render_visuals'], port)
    cargo.check_project(project['render_visuals'])
    rays.check_project(project['render_visuals'])
    survivors.check_project(project['render_visuals'], by_name)

    def shape_of(obj):
        link, = obj['collision_geometries']
        volume = by_name[link['name']]
        assert volume['game_object_type'] == 'collision_geometry'
        for mesh in volume['meshes']:
            assert mesh['type'] == 2 and mesh['scale'][0] == mesh['scale'][2]
            x, y, z = (a+b for a, b in zip(volume['position'], mesh['position'], strict=True))
            yield x, y, z, *mesh['scale'][:2]

    spawns = [p['position'] for p in project['server_objects']['respawn_points']]
    deposits, aisles = groups
    margin = check_field(by_name, deposits, aisles, spawns)
    for key, hard in zip(deposits['zones'], (False, True), strict=True):
        zone = by_name[key]
        assert zone['damage_type'] == 'radiation'
        assert round(zone['max_hit'], 3) == (.05 if hard else .023)
        for (x, y, z, r, h), bay in zip(shape_of(zone), BAYS, strict=True):
            assert dist((x, z), (bay.x, bay.z)) < .001 and abs(r - (1.05 if hard else bay.radius)) < .001
            assert y-h < bay.floor < y+h < 4.72
            for px, py, pz in spawns:
                if py < y+h:
                    margin = min(margin, hypot(px-x, pz-z)-r)
    assert margin >= 2., (path, margin)
    for name, site in searches.items():
        container = by_name[name]
        assert (container['artefacts_search_time_sec'], container['artefacts_cooldown_time_sec']) == (6, 80)
        (x, y, z, r, h), = shape_of(container)
        assert dist((x,y,z), site.centre) < .001 and dist(container['position'], site.centre) < .001
        assert dist((r,h), (reliquary.RADIUS,reliquary.HALF_HEIGHT)) < .001
        px, py, pz = site.feet
        assert dist((px,py+1.30,pz), site.centre) < 1.8
        assert y-h < site.floor < y
        assert all(hypot(x-b.x,z-b.z) > 1.05+r for b in BAYS)
        pearl = by_name[make_edits.ROOT+'pearl_'+site.name]
        expected = site.reflection({})
        assert dist(pearl['position'], expected['position']) < .001
        assert pearl['color'] == expected['color']
    sources = [o for o in objects if o['game_object_type'] == 'ambient_light'
               and o['full_name'].startswith(make_edits.ROOT)]
    chiaroscuro.check_project(by_name)
    assert len(sources) == 38 + len(list(wrecks.reflections({}))) + len(list(chiaroscuro.reflections({})))
    for light in wrecks.reflections({}):
        assert dist(light['position'], by_name[light['full_name']]['position']) < .001
    for fissure in make_pack.fissures():
        for light in fissure.reflections({}):
            bounce = by_name[light['full_name']]
            assert dist(light['position'], bounce['position']) < .001
    for pendant in make_pack.pendants():
        bounce = by_name[make_edits.ROOT + 'weeping_' + pendant.name]
        assert dist(pendant.tip(), bounce['position']) < .14
    placed = [o for o in project['render_visuals'] if o['lib_name'] in models]
    assert Counter(o['lib_name'] for o in placed) == Counter(models.keys())
    for o in placed:
        assert o['visual_name'] == o['lib_name'] and dist(o['position'], models[o['lib_name']]) < .001
    return margin


def check_materials(stock, files):
    native = bcw.load(stock / make_pack.MINERAL)['material']['g_stage']['effect']
    stone = (make_pack.MATERIAL, make_pack.WELL, make_pack.CRUST, make_pack.SPAR)
    masks = (make_pack.MASK, make_pack.SPAR + '_smap')
    veins = (make_pack.SEEP, make_pack.SPAR + '_seep')
    size = make_pack.membrane.SIZE
    for name in (*stone, *(d.path for d in Deposit)):
        base = make_pack.SPAR if name == make_pack.SPAR else make_pack.MATERIAL
        path = f'material_instances/{name}.material'
        effect = bcw.loads(files[path])['material']['g_stage']['effect']
        assert all(effect[k] == native[k] for k in native if k.startswith('use_'))
        for channel in ('diffuse', 'normal', 'detail_normal', 'specular_intensity',
                        'roughness', 'fresnel', 'emissive'):
            binding = effect['texture_' + channel]['value']
            path = f'textures/{binding}.dds'
            if binding == base + '_nmap':
                assert name in stone and channel == 'normal'
                data = files[path]
                assert data[:4] == b'DDS ' and data[84:88] == b'DXT5' and data[-1] == 0
                assert len(data) == 129 + sum((size >> i)**2 for i in range(size.bit_length()-2))
                options = bcw.loads(files[path[:-3] + 'options'])['options']
                assert options['format'] == 'NORMAL_MAP' and not options['srgb']
            elif binding in (*stone, make_pack.INNER, *veins, *masks):
                if name in stone:
                    assert binding == {'diffuse': name, 'emissive': base + '_seep'}.get(channel, base + '_smap')
                else:
                    assert binding == make_pack.INNER
            else:
                assert (stock / path).read_bytes()[:4] == b'DDS ', path
    for material, dimension in ((make_pack.INNER, 256), *((layer, size//2) for layer in masks),
                                *((layer, size) for layer in (*stone, *veins))):
        prefix = 'textures/' + material
        data = files[prefix + '.dds']
        options = bcw.loads(files[prefix + '.options'])['options']
        assert options['format'] == 'DXT1' and options['srgb'] == data[-1] == (material not in masks)
        assert data[:4] == b'DDS ' and data[84:88] == b'DXT1'
        h, w, size, _, levels = struct.unpack_from('<5I', data, 12)
        assert h == w == dimension and levels == dimension.bit_length()-2
        assert len(data) - 128 == size == 1 + sum((w >> i)**2//2 for i in range(levels))
    for bed in Bed:
        material = bcw.loads(files[f'material_instances/decals/{bed.material}.material'])['material']
        effect = material['decals']['effect']
        assert effect['use_tdiffuse']['value'] and effect['use_nmap']['value']
        for channel, suffix, fmt, srgb in (('diffuse', '', 'DXT5', 1), ('normal', '_nmap', 'NORMAL_MAP', 0)):
            path = effect['texture_' + channel]['value']
            assert path == bed.texture + suffix
            data = files[f'textures/{path}.dds']
            options = bcw.loads(files[f'textures/{path}.options'])['options']
            assert options['format'] == fmt and options['srgb'] == srgb == data[-1]
            assert data[:4] == b'DDS ' and data[84:88] == b'DXT5'
            h, w, size, _, levels = struct.unpack_from('<5I', data, 12)
            assert h == w == 512 and levels == 8
            assert len(data) - 128 == size == 1 + sum((w >> i)**2 for i in range(levels))
    for port in make_edits.PORTS:
        path = f'material_instances/{blackout.dark_fixture(port)}.material'
        effect = bcw.loads(files[path])['material']['g_stage']['effect']
        assert not effect['use_emissive']['value']


def main(stock, packs, projects):
    check_depth()
    manifest, files = make_pack.build(stock, packs)
    atmosphere.check_files(stock, files)
    remains.check_files(files)
    boards.check_files(packs, files)
    patina.check_files(stock, packs, files)
    grit.check_files(packs, files)
    pavement.check_files(packs, files)
    unpainted = threshold_iron.revert(files, packs)
    temper.check_files(packs, unpainted)
    soakage.check_files(packs, files, well.cut(packs))
    lift.check_files(packs, unpainted)
    lift_collision.check_files(packs, unpainted)
    well.check_files(packs, unpainted)
    downpipe.check_files(packs, files)
    rays.check_files(stock, files)
    check_warning(stock, files)
    check_materials(stock, files)
    folder = packs / 'london-stalactite-1'
    assert pack_manifest.plain((folder / 'pack.json').read_bytes()) == manifest
    rows = (HERE.parents[2] / 'release/content.tsv').read_text()
    assert 'pack\tlondon-stalactite@1\t' + hashlib.sha256(manifest).hexdigest() in rows
    assert 'edit\t' + make_edits.EDIT.name + '\t-' in rows
    for path, data in files.items():
        assert (folder / 'files' / path).read_bytes() == data, path
    formations = list(make_pack.formations())
    models = {b.model: (b.x, 0., b.z) for b in formations}
    assert len(models) == len(formations)
    assert all(any(f.name.startswith(key + '_') for f in formations) for key in make_pack.KARST)
    counts, vertices, indices = zip(*(check_model(stock, files, group) for group in formations), strict=True)
    print('Triangles per LOD', *map(sum, zip(*counts, strict=True)))
    # All distance meshes are resident, even on Maximum. Charge the full
    # buffers before sharing. Leave space for the stock level and players.
    print('Calcite vertex and index bytes', sum(vertices), sum(indices))
    assert sum(vertices) <= 25*1024**2, 'Calcite exceeds 25 MiB of the 88 MiB vertex pool'
    assert sum(indices) <= 7680*1024, 'Calcite exceeds 7.5 MiB of the 20 MiB index pool'
    edits = make_edits.build(stock, packs)
    # Some files under decals/ are forward-only mesh materials. Projecting
    # one of those onto the floor can crash the renderer during map load.
    additions, = edits['append_entry']
    objects_to_add = additions['values']
    marks = {o['decal_material'] for o in objects_to_add if 'decal_material' in o}
    for material in marks:
        path = f'material_instances/{material}.material'
        data = bcw.loads(files[path]) if path in files else bcw.load(stock / path)
        assert 'decals' in data['material'], material
    assert make_edits.EDIT.read_text() == make_edits.encode(edits)
    walk = types.load_walk(str(HERE.parent / 'content-edit'))
    school = (stock / make_edits.SCHOOL).read_bytes()
    corpus = types.corpus_with(walk, {make_edits.SCHOOL: school})
    paths = list(make_edits.projects())
    assert len(paths) == len(set(paths)) == 29
    changes = {p: {} for p in paths}
    for e in edits['set_entry']:
        if e['list'] == 'client_objects':
            changes[e['file']][e['where']['full_name']] = e['to']
    margins = []
    for path in paths:
        assert (projects / path).stat().st_size <= 12*1024*1024, path
        project = bcw.load(projects / path)
        margins.append(check_project(path, project, models))
        lights = changes[path]
        objects = {o['full_name']: o for o in project['client_objects']}
        for name, changes_at_light in lights.items():
            for key, value in changes_at_light.items():
                current = objects[name][key]
                assert same(list(current) if isinstance(current, tuple) else current, value), (name, key)
        if '/day_4/' in path:
            port = path.split('/')[1].split('_')[0]
            before = (packs / make_edits.PORTS[port] / 'files' / path).read_bytes()
            # Compare only the new objects with their native structural types.
            new = [o for o in project['client_objects'] if o['full_name'].startswith(make_edits.ROOT)]
            assert len(new) == len(objects_to_add)
            original = bcw.loads(before)
            original['client_objects'].extend(new)
            problems = types.violations(walk, before, bcw.dump(original), path, corpus, {})
            assert not problems, problems[:5]
    print(f'{len(paths)} London projects, {len(models)} models, six containers, minimum spawn clearance from stronger radiation {min(margins):.3f} m')


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:]))
