#!/usr/bin/env python3
"""Model London's seepage in metres. Keep the native School shader switches.

A bay is a single static visual with two LODs. A taper grows out of a
fluted skirt, thick on the uphill side and forked into straw-like drips.
The low rims of the former pools are surface detail. The larger growths
share the garage's two static bodies for shot and player contact.
"""
import argparse
from collections.abc import Callable
from dataclasses import dataclass
import hashlib
import json
from math import cos, dist, hypot, pi, sin, tau
from pathlib import Path
from random import Random
import struct
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'research-mode')]
import bcw
from garage import BAYS, DUCT, Growth, LOW_DUCT, SLAB, world
import abutment
import atmosphere
import bloom
import canopy
import calthemites
import capillaries
import blackout
import membrane
import sparite
import waterlines
import downpipe
import grounding
import boards
import patina
import tea
import supplies
import rill
import basins
import strand
import wash
import rail
import shore
import rock
import grit
import pavement
import temper
import salts
import soakage
import well
import threshold_iron
import colonies
import walls
import remains
import drapery
import escarpment
import terraces
import vault
import lift
import lift_collision
import rays
import field
import wrecks
import reliquary
import fossil
import thresholds
import cargo
from spectrum import Deposit, ONYX_POCKETS, deposit

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

KARST = dict(vault=vault, organ=drapery, rim=terraces, wreck=wrecks, fossil=fossil, lip=thresholds,
             cargo=cargo, lift=lift, abutment=abutment, straw=calthemites, works=downpipe,
             salt=salts, rill=rill, rail=rail, shore=shore, basin=basins,
             strand=strand, wash=wash)

PACK = 'london-stalactite'
MINERAL = 'material_instances/anomaly/anomaly_stalactite.material'
MATERIAL = 'level/09/srp/calcite'
WELL = 'level/09/srp/sinter'
CRUST = 'level/09/srp/chalk'
SPAR = 'level/09/srp/sparite'
MASK = MATERIAL + '_smap'
INNER = Deposit.ICE.path
SEEP = 'level/09/srp/calcite_seep'


def crust(name):
    if name in downpipe.STEEL:
        return downpipe.IRON
    if name in ('shore_lace', 'strand_drift', 'straw_ward', 'straw_radio',
                'straw_trolley', 'straw_turn') or name.startswith(('salt_', 'wash_')):
        return CRUST
    if (name.startswith(('lip_', 'straw_', 'rail_', 'organ_', 'abutment_', 'vault_', 'basin_')) or
            name == 'strand_cut' or
            name in ('crossing', 'elbow', 'pillar', 'wgate', 'wcoil', 'rib', 'north', 'clasp',
                     'center', 'pool', 'road', 'roost', 'east', 'egate', 'vault')):
        return SPAR
    return WELL if name == 'lift_breach' or name in ONYX_POCKETS else MATERIAL


def mineral(stock, layer):
    # Limestone with matched relief, wet glancing highlights and a faint cold edge.
    # Do not change School's own material or require a new shader permutation.
    instance = bcw.load(stock / MINERAL)
    effect = instance['material']['g_stage']['effect']
    # Dry efflorescence scatters the light. The down-shaft seam stays
    # saturated even where the high-water mark has receded.
    rough, fresnel, fuzz, emission = {
        CRUST: ((.61, .96), (.012, .052), .76, (.015, .068, .059, 1.)),
        SPAR: ((.21, .82), (.033, .046), .85, (.047, .15, .13, 1.)),
        MATERIAL: ((.33, .83), (.017, .067), .99, (.036, .165, .144, 1.)),
        WELL: ((.14, .53), (.015, .084), 1.26, (.075, .37, .44, 1.)),
    }[layer]
    # Roughness and Fresnel both read G. Keep the Fresnel range
    # narrow on freshly cut faces so the wet grooves still catch light.
    relief = SPAR if layer == SPAR else MATERIAL
    mask = relief + '_smap'
    specular = {CRUST: (.58, .60, .59), SPAR: (.82, .85, .85)}
    for key, value in {
        'texture_diffuse': layer,
        'texture_normal': relief + '_nmap',
        'texture_emissive': relief + '_seep',
        'texture_fresnel': mask,
        'texture_roughness': mask,
        'texture_detail_normal': 'tiled/concrete/concrete_03_nmap',
        'constant_emissive': emission,
        'constant_emissive_flickering_intensity': .71,
        'constant_emissive_flickering_frequency': Deposit.ICE.frequency,
        'constant_specular_color_multiplier': specular.get(layer, (.72, .87, .93)),
        'fuzziness_multiplier': fuzz,
        'scale_detail_normal': .51 if layer == SPAR else .68,
        'tile_detail_normal': 7,
        'constant_roughness_min': rough[0],
        'constant_roughness_max': rough[1],
        'constant_fresnel_min': fresnel[0],
        'constant_fresnel_max': fresnel[1],
        'max_roughness': rough[1],
    }.items():
        effect[key]['value'] = value
    return bcw.dump(instance)


def tissue(stock, kind):
    # The softer tissue transmits light over its whole surface. Retain the
    # native animated stage so a pulse reaches the shelves and the ceiling.
    instance = bcw.load(stock / MINERAL)
    effect = instance['material']['g_stage']['effect']
    effect['texture_diffuse']['value'] = INNER
    effect['texture_emissive']['value'] = INNER
    effect['texture_normal']['value'] = 'tiled/concrete/concrete_03_nmap'
    effect['texture_detail_normal']['value'] = 'tiled/concrete/concrete_03_nmap'
    effect['fuzziness_multiplier']['value'] = 1.83
    effect['constant_emissive']['value'] = kind.emission
    effect['constant_emissive_flickering_intensity']['value'] = .74
    effect['constant_emissive_flickering_frequency']['value'] = kind.frequency
    return bcw.dump(instance)


def sculpture(bay):
    rng = Random(bay.name)
    shapes = []

    def add(u, v, y, length, radius, aspect=1., angle=0.):
        x, z = world(u, v)
        shapes.append(Growth((x, y + .032, z), length, radius, aspect, angle - .356, rng.random()*tau))

    def seam(start, end, y, count, peak, breadth):
        """A low continuous crust on a joint, with unequal pendants concentrated toward its leak."""
        du, dv = end[0] - start[0], end[1] - start[1]
        run = hypot(du, dv)
        angle = 0. if abs(du) > abs(dv) else pi / 2
        for i in range(count):
            t = (i + rng.uniform(.14, .86)) / count
            weight = sin(pi*t)**.6
            lateral = rng.uniform(-.11, .11)
            u = start[0] + t*du - lateral*dv/run
            v = start[1] + t*dv + lateral*du/run
            radius = breadth*(.42 + weight)*rng.uniform(.29, .88)
            add(u, v, y, .10 + peak*weight*rng.uniform(.14, .97), radius, .7, angle)
            if i % 2 == 0:
                add(u, v, y, .209 + .125*weight, run/count*1.49, .574, angle)
            for _ in range(rng.randrange(1, 4)):
                add(u + rng.uniform(-.15, .15), v + rng.uniform(-.15, .15), y,
                    .11 + peak*weight*rng.uniform(.1, .53), rng.uniform(.015, .048))

    if bay.name == 'crossing':
        # The lower return crosses the high duct to the west. The longest
        # ivory needles hang just off the metal, on the concrete lip.
        seam((-.36, .62), (2.92, .62), DUCT, 18, .85, .19)
        seam((-2.81, .58), (-1.53, .58), LOW_DUCT, 9, .40, .115)
        seam((-2.24, -2.16), (-2.24, -.25), DUCT, 11, .71, .14)
        seam((-1.55, -.45), (1.36, -.45), SLAB, 14, 1.26, .23)
        seam((.48, -.51), (.48, -2.45), SLAB, 9, .69, .14)
    elif bay.name == 'pillar':
        # Thin, widely spaced curtains framing the striped column.
        seam((-2.2, .08), (1.62, .08), SLAB, 18, 1.17, .18)
        seam((-.44, -1.32), (-.44, 1.86), SLAB, 13, .97, .16)
        seam((1.24, -.89), (1.24, .38), SLAB, 7, .74, .11)
    else:
        # A fan coming round the bend of the west air duct.
        seam((-1.72, .39), (.26, .39), DUCT, 12, .87, .15)
        seam((.86, .83), (.86, 2.92), DUCT, 11, .73, .13)
        seam((-.37, -.58), (2.34, -.58), SLAB, 12, 1.14, .2)
        seam((-.46, -2.12), (-.46, -.69), SLAB, 7, .78, .12)

    # Hard scutes curl around the luminous veins below the principal leaks.
    shapes.extend(bloom.carapace(bloom.throat(bay), Growth))
    shapes.extend(bloom.tassels(bloom.throat(bay), Growth))
    shapes.extend(bloom.crown(bay, Growth))
    return shapes


def unit(v):
    size = hypot(*v)
    return tuple(c/size for c in v)


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w - z*v, z*u - x*w, x*v - y*u


def difference(a, b):
    return tuple(x-y for x, y in zip(a, b, strict=True))


def packed(v, alpha):
    # The game's 28-byte static basis stores Z, Y, X and a fourth byte.
    return bytes([*(round(127.5*(1 + c)) for c in reversed(v)), alpha])


class Surface:
    # 0.26g keeps 20 bytes per vertex on the loader's stack (0x16EBE4)
    # while allocating another float per triangle (0x1C83D1). The u16
    # index ceiling alone cannot protect the loader. Leave ample room
    # for the rest of the cook on the worker's stack.
    LOAD_BUDGET = 640*1024

    def __init__(self):
        self.vertices = bytearray()
        self.points = []
        self.indices = []

    def grow(self, g, lod, *, minimum=(0., .06, .135)):
        # Keep the outline and endpoints at every LOD. Distant views lose
        # the needle fringe first, then the small calcite scales.
        if g.radius < minimum[lod]:
            return
        seed = g.seed
        sides = (10, 7, 5)[lod] if g.radius > .145 else (6, 5, 4)[lod]
        if g.length > 0 and g.root[1] > 2.92:
            # A broad mass clings to the roof. Only the water-bearing
            # ribs continue into the air. Preserve the .235 fork socket.
            if g.radius > .33:
                sides = (16, 10, 6)[lod]
            elif g.radius > .093:
                sides = (11 if g.radius > .18 else 9, 8, 5)[lod]
            else:
                sides = (6 if g.radius > .045 else 5, 5, 4)[lod]
            if g.length < 1.52*g.radius:
                profile = [(0., 1.), (.111, .84), (.235, .66), (.34, .55), (.426, .563),
                           (.55, .407), (.664, .393), (.79, .29), (.89, .226), (.957, .19), (1., .064)]
            else:
                end = .095+.055*cos(2.7*seed)
                profile = [(0., 1.), (.108, .73), (.235, .52), (.392, .43), (.47, .45),
                           (.536, .32), (.718, .211), (.794, .194), (.87, end),
                           (.978, end*1.03), (1., end*.57)]
            if lod == 2 or (not lod and g.radius < .045):
                profile = [profile[i] for i in (0, 2, 6, 10)]
            elif lod or g.radius < .093:
                profile = [profile[i] for i in (0, 2, 4, 6, 8, 10)]
            elif g.radius < .22:
                # Keep the fork socket, lip and two changes in slope.
                profile = [profile[i] for i in (0, 1, 2, 4, 5, 6, 8, 9, 10)]
        else:
            profile = [(0., 1.), (.095, .74), (.235, .51), (.47, .36), (.69, .244), (.89, .146), (1., .042)]
            if g.length < 0 and g.reach == (0., 0.):
                profile = [(0., 1.), (.53, .84), (.89, .45), (1., .12)]
            if lod or g.radius < .09:
                profile = [profile[0], profile[2], profile[-1]] if lod == 2 else profile[::2] + (
                    [profile[-1]] if len(profile) % 2 == 0 else [])
        sign = 1 if g.length > 0 else -1
        ca, sa = cos(g.bearing), sin(g.bearing)
        rings = []
        for t, size in profile:
            ring = []
            for i in range(sides):
                a = sign*tau*i/sides
                # Mineral ribs run with gravity. Early rings follow the
                # fissure. The tips become rounder as they leave it.
                ribs = 1 + .16*cos(3*a + seed + .75*t) + .09*sin(5*a - seed) + .04*sin(a + 11*t)
                station = t
                if g.length > 0 and g.root[1] > 2.92:
                    # Wind the grooves a little at the collar and then
                    # let them run vertically down the mineral stem.
                    furrow = max(0., cos(4*a+seed+.92*sin(3*t)))**4
                    ribs *= 1 + (.12*furrow-.055*cos(2*a-seed))*(1.-t)
                    station += (.074*sin(3*a+seed)+.061*cos(a-2*seed))*sin(pi*t)
                radius = size*g.radius*ribs
                u = radius*cos(a) + .19*g.radius*sin(seed + 3*t)*t
                v = radius*sin(a)*(g.aspect + (1 - g.aspect)*t) + .14*g.radius*cos(seed)*t
                x, y, z = g.root
                x += 4*t*(1-t)*g.bend[0] + t*g.reach[0]
                z += 4*t*(1-t)*g.bend[1] + t*g.reach[1]
                ring.append((x + u*ca - v*sa, y - station*g.length, z + u*sa + v*ca))
            rings.append(ring)
        # On the contact mesh skip only nearly collinear stations. Keep the
        # .235 shoulder carrying the forks, as well as both ends. Test
        # every rib, so a curved branch never straightens into a cone.
        if lod == 1 and g.root[1] >= LOW_DUCT and g.length > 0:
            t = (profile[-2][0]-profile[-3][0])/(1-profile[-3][0])
            if all(dist(p, tuple(a + (b-a)*t for a, b in zip(left, right, strict=True))) < .017
                   for left, p, right in zip(*rings[-3:], strict=True)):
                del rings[-2], profile[-2]
        layout = self.stone_uv(rings, seed, .70 if g.radius > .15 else .56)
        if not lod and g.radius*profile[-1][1] < .005:
            self.spire(rings, profile, seed, g.radius, g.length, -sign, layout)
        else:
            self.rings(rings, profile, seed, g.radius, g.length, tip_normal=-sign, profile_uv=layout)

    @staticmethod
    def stone_uv(rings, seed, tile=.70):
        """Unroll each flute in metres. Only the buried seam gets two coordinates.

        A complete tile around every row made a fine straw select distant
        mips even at arm's length. Account for the shrinking circumference,
        and use the mean slant distance between rows for the other axis.
        Keep the island centred for the engine's half-precision UVs.
        """
        phase = .5*sin(seed)
        station = [0.]
        for a, b in zip(rings, rings[1:]):
            station.append(station[-1]+sum(map(dist, a, b))/(len(a)*tile))
        offset = .5*(cos(seed)-station[-1])
        layout = []
        for ring, v in zip(rings, station, strict=True):
            run = [0.]
            for i, p in enumerate(ring):
                run.append(run[-1]+dist(p, ring[(i+1) % len(ring)])/tile)
            layout.append([(phase+u-.5*run[-1], offset+v) for u in run])
        return layout

    def spire(self, rings, profile, seed, radius, length, up, layout):
        """Converge the final ridges on one point for millimetre-wide tips."""
        sides = len(rings[0])
        self.rings(rings[:-1], profile[:-1], seed, radius, length, profile_uv=layout[:-1])
        # Replace the temporary closure of the last shoulder with its point.
        del self.indices[-3*(sides-2):]
        tip = tuple(sum(axis)/sides for axis in zip(*rings[-1], strict=True))
        end = len(self.points)
        rim = end-sides-1
        self.vertex(tip, (0., up, 0.), (1., 0., 0.), (0., 0., -up), layout[-1][sides//2])
        for i in range(sides):
            self.indices.extend((rim+i, rim+i+1, end))

    def rings(self, rings, profile, seed, radius, length, *, wrap=None, shelf=False, crosswise=False,
              tip_normal=None, balance_faces=False, turns=1, profile_uv=None):
        sides = len(rings[0])
        # Match the grain of the flowstone on the sides of each flute.
        # Keep a whole number of turns across large shells.
        u0, v0 = .5*sin(seed), .5*cos(seed)
        du = turns*min(1., .086 + radius*2.9)
        dv = min(2., .075 + abs(length)*.83)
        start = len(self.points)
        for j, ring in enumerate(rings):
            for i in range(sides + 1):
                k = i % sides
                p = ring[k]
                along = unit(difference(ring[(i+1) % sides], ring[k-1]))
                down = difference(rings[min(j+1, len(rings)-1)][k], rings[max(0, j-1)][k])
                if balance_faces:
                    # At a turned-back cup rim or on a leaning flake the
                    # long side can swamp its short neighbour. Bisect the
                    # two directions and give each face equal weight.
                    if 0 < j < len(rings)-1:
                        before = unit(difference(p, rings[j-1][k]))
                        after = unit(difference(rings[j+1][k], p))
                        down = tuple(r+s for r, s in zip(before, after, strict=True))
                    left = unit(cross(difference(p, ring[k-1]), down))
                    right = unit(cross(difference(ring[(i+1) % sides], p), down))
                    normal = unit(tuple(r+s for r, s in zip(left, right, strict=True)))
                    bitangent = unit(cross(normal, along))
                    along = cross(bitangent, normal)
                else:
                    normal = unit(cross(along, down))
                    bitangent = unit(cross(normal, along))
                t = profile[j][0]
                if profile_uv is not None:
                    uv = profile_uv[j][i]
                elif wrap is not None:
                    uv = wrap + i/sides, .025 + .95*t
                else:
                    uv = u0 + du*i/sides, v0 + dv*t
                # Along a horizontal fan the wet bands follow its lower
                # rim. Rotate the tangent basis with the normal map.
                if crosswise:
                    along, bitangent = bitangent, tuple(-a for a in along)
                    uv = uv[1], -uv[0]
                self.vertex(p, normal, along, bitangent, uv)
                if i < sides and j < len(rings)-1:
                    a = start + j*(sides + 1) + i
                    b = a + sides + 1
                    self.indices.extend((a, a+1, b, b, a+1, b+1))
        if shelf:
            self.cap(rings[-1], 1)
            self.cap(rings[0], -1)
            return
        if tip_normal is not None:
            # Nested flutes make a non-convex rim. A centre fan keeps
            # every triangle inside it and gives the wet end its own
            # normal instead of borrowing the steep sides of the straw.
            rim = rings[-1]
            self.cap(rim if tip_normal > 0 else rim[::-1], tip_normal, uv=uv)
            return
        # Close the tiny rounded tip. The open root is embedded in the host.
        end = len(self.points) - sides - 1
        for i in range(1, sides-1):
            self.indices.extend((end, end+i, end+i+1))

    def vertex(self, p, normal, along, bitangent, uv):
        self.points.append(p)
        self.vertices += struct.pack('<3f', *p) + packed(normal, 127) + packed(along, 255)
        self.vertices += packed(bitangent, 255) + struct.pack('<2e', *uv)

    def sheet(self, rows):
        """A continuous open surface. Derive its frame from neighbouring samples."""
        first = len(self.points)
        stride = len(rows[0])
        for j, row in enumerate(rows):
            above = rows[max(0, j-1)]
            below = rows[min(len(rows)-1, j+1)]
            for i, (p, uv) in enumerate(row):
                tangent = unit(difference(row[min(i+1, stride-1)][0], row[max(0, i-1)][0]))
                normal = unit(cross(tangent, difference(below[i][0], above[i][0])))
                self.vertex(p, normal, tangent, cross(normal, tangent), uv)
                if i+1 < stride and j+1 < len(rows):
                    a = first + j*stride+i
                    b = a+stride
                    self.indices.extend((a, a+1, b, b, a+1, b+1))

    def cap(self, rim, up, *, uv=None):
        # A broad lip needs its own planar mapping. Reusing the side seam
        # pulls one row of the texture into stripes when looking down the lift.
        center = tuple(sum(axis)/len(rim) for axis in zip(*rim))
        start = len(self.points)
        # A planar cap needs no centre vertex if a fan from one edge
        # can reach every segment without turning back across the rim.
        # Keep the separate UVs and hard normals even on tiny drop ends.
        a = rim[0]
        fan = all(p[1] == a[1] for p in rim) and all(
            (b[2]-a[2])*(c[0]-a[0]) - (b[0]-a[0])*(c[2]-a[2]) > 1e-10
            for b, c in zip(rim[1:-1], rim[2:], strict=True))
        for p in (rim if fan else (center, *rim)):
            offset = (p[0], -up*p[2]) if uv is None else (
                uv[0] + p[0]-center[0], uv[1] - up*(p[2]-center[2]))
            self.vertex(p, (0, up, 0), (1, 0, 0), (0, 0, -up), offset)
        for i in range(len(rim)-2 if fan else len(rim)):
            a = start+1+i
            b = start+1+(i+1)%len(rim)
            self.indices.extend((start, a, b) if up == 1 else (start, b, a))

    def batches(self):
        if 20*len(self.points)+4*(len(self.indices)//3) <= self.LOAD_BUDGET:
            yield self
            return
        # Preserve every packed normal, UV seam, triangle and material.
        # Only vertices shared across a batch boundary need duplicating.
        part = Surface()
        indices = {}
        for i in range(0, len(self.indices), 3):
            face = self.indices[i:i+3]
            if 20*(len(indices)+3)+4*(len(part.indices)//3+1) > self.LOAD_BUDGET:
                yield part
                part = Surface()
                indices.clear()
            for k in face:
                if k not in indices:
                    indices[k] = len(part.points)
                    part.points.append(self.points[k])
                    part.vertices.extend(self.vertices[28*k:28*k+28])
                part.indices.append(indices[k])
        yield part

    def files(self, name, material):
        n, m = len(self.points), len(self.indices)
        if not 0 < n < 65536 or len(self.vertices) != 28*n:
            raise ValueError(f'{name}: static vertex count {n}')
        indices = struct.pack(f'<{m}H', *self.indices)
        mesh = (struct.pack('<III', 3, 4+len(self.vertices), n) + self.vertices
                + struct.pack('<III', 4, 4+len(indices), m) + indices)
        bounds = self.bounds(self.points)
        center = tuple((a+b)/2 for a, b in zip(bounds['min'], bounds['max'], strict=True))
        sphere = dict(center=center, radius=max(dist(center, p) for p in self.points) + .001)
        source = dict(vertices=n, indices=m, primitives=m//3, mesh_name=name, texture_name=material)
        props = dict(type=0, version=0, source=source, bounding_box=bounds, bounding_sphere=sphere)
        return mesh, bcw.dump(props)

    @staticmethod
    def bounds(points):
        return dict(min=tuple(min(c) - .001 for c in zip(*points)),
                    max=tuple(max(c) + .001 for c in zip(*points)))


@dataclass(frozen=True)
class Formation:
    name: str
    x: float
    z: float
    shapes: list
    grow: Callable[[Surface, object, int], None]
    lobes: tuple[bloom.Lobe, ...] = ()

    @property
    def model(self):
        return 'level/09/srp/calcite_' + self.name

    def surfaces(self, lod):
        stone = Surface()
        for shape in self.shapes:
            self.grow(stone, shape, lod)
        yield 'calcite', crust(self.name), stone
        if self.name == escarpment.GROUP:
            face, = (s for s in self.shapes if isinstance(s, escarpment.Wall))
            for name, material, sculpt in (('chalk', CRUST, face.chalk), ('sinter', WELL, face.sinter)):
                ledge = Surface()
                sculpt(ledge, lod)
                yield name, material, ledge
        if self.lobes:
            tissue = Surface()
            for lobe in self.lobes:
                lobe.grow(tissue, lod)
            yield 'medulla', deposit(self.name).path, tissue
        if self.name in supplies.HOSTS:
            debris = Surface()
            supplies.HOSTS[self.name](debris, complex(self.x, self.z), lod)
            yield 'supplies', supplies.MATERIAL, debris


def pendants():
    for bay in BAYS:
        yield bloom.throat(bay)
    for name, x, z, _ in canopy.groups():
        yield bloom.satellite(name, x, z)


def wall_buds(organ):
    if organ in drapery.PANELS:
        name = drapery.PANELS[organ]
        points = walls.glints(name)
    else:
        name = organ.replace('organ_', 'veins_')
        points = colonies.GLINTS[organ.removeprefix('organ_')]
    for i, (point, normal, radius) in enumerate(points):
        yield bloom.WallBud(f'{name}_bud_{i}', point, normal, radius)


def fissures():
    return [bloom.Fissure(*rift) for rift in canopy.rifts()]


def formations():
    for bay in BAYS:
        lobes = (*bloom.throat(bay).lobes(), *capillaries.trail(bay))
        yield Formation(bay.name, bay.x, bay.z, sculpture(bay), bloom.grow, lobes)
    for name, x, z, shapes in canopy.groups():
        lobes = (*bloom.satellite(name, x, z).lobes(),
                 *canopy.inclusions(name, x, z),
                 *(lobe for f in fissures() if f.name == name for lobe in f.threads(x, z)))
        yield Formation(name, x, z, shapes, canopy.grow, lobes)
    for site in reliquary.SITES:
        x, _, z = site.centre
        shapes, lobes = reliquary.enclosure(site)
        yield Formation('seat_'+site.name, x, z, shapes, reliquary.grow, lobes)
    for designer in KARST.values():
        for name, x, z, shapes in designer.groups():
            lobes = ()
            if designer is drapery:
                lobes = tuple(lobe for bud in wall_buds(name) for lobe in bud.lobes(x, z))
            elif designer is wrecks:
                lobes = tuple(wrecks.window_lobes(name, x, z))
            elif designer is lift:
                lobes = tuple(lift.glints())
            if designer in (drapery, terraces, thresholds, cargo, fossil, salts, rill, rail, shore,
                            basins, strand):
                lobes = (*lobes, *designer.inclusions(name, x, z))
            yield Formation(name, x, z, shapes, designer.grow, lobes)


def detail_levels(group):
    # All distance meshes occupy the same fixed vertex and index pools,
    # including at Maximum detail. Like stock pans and kettles, leave unused
    # trailing levels empty. Small artifact pockets keep the exact opening
    # at every distance. The rock collision cook uses its own sampling.
    if not isinstance(group, Formation):
        return (0, 1, 2)
    if group.name.startswith('seat_'):
        return (0,)
    return (0, 2)


def model(group):
    materials, levels = {}, {'unassigned': {}, 'LOD0': {}, 'LOD1': {}, 'LOD2': {}}
    points = []
    for lod, source in enumerate(detail_levels(group)):
        prefix = f'lod{lod}_' if lod else ''
        names = []
        for surface_name, material, surface in group.surfaces(source):
            for i, part in enumerate(surface.batches()):
                name = prefix + surface_name + (f'_{i}' if i else '')
                names.append(name)
                points.extend(part.points)
                mesh, props = part.files(name, material)
                materials[name] = dict(material_name=material, used_in_portals=False)
                yield f'render/{name}/converted_model', mesh
                yield f'render/{name}/export_properties', props
        levels[f'LOD{lod}'] = dict(surfaces=names)
    # Different ring subdivisions can put a coarser vertex outside the fine silhouette.
    yield 'render/export_properties', bcw.dump(dict(type=1, version=0, src_filename=group.model,
                                                    bounding_box=Surface.bounds(points)))
    yield 'settings', bcw.dump(dict(collision_use_raytrace_for_walker=False, collision_enabled=False,
                                    walker_collision_enabled=False, calculate_ao=False, game_material_settings={},
                                    lod_hierrarchy=levels, material_settings=materials,
                                    lod_switching=dict(default_params=False, type=0,
                                                       param0=19 if isinstance(group, Formation) else 13,
                                                       param1=26, param2=72)))


def file_operation(packs, path):
    # Private surfaces are additions. The remaining London files are
    # edits to the ports' existing decks, doors, ducts and shot meshes.
    # Require those exact inputs, including the bytes that determine indices.
    if path.startswith('models/ported/') and not any(
            '/render/' + prefix in path for prefix in ('srp_', 'lod1_srp_')):
        port = path.split('/')[2]
        original = packs / blackout.PORTS[port] / 'files' / path
        return dict(op='replace_file', path=path, base_sha256=hashlib.sha256(original.read_bytes()).hexdigest())
    return dict(op='add_file', path=path)


def spar_files(stock, maps):
    files = {'material_instances/' + SPAR + '.material': mineral(stock, SPAR)}
    diffuse = (stock / 'textures/anomaly/anomaly_stalactite.options').read_bytes()
    normal = (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()
    mask = bcw.loads(diffuse)
    mask['options']['srgb'] = 0
    options = {'': diffuse, '_nmap': normal, '_seep': diffuse, '_smap': bcw.dump(mask)}
    for suffix, data in zip(options, maps, strict=True):
        prefix = f'textures/{SPAR}{suffix}'
        files[prefix + '.options'] = options[suffix]
        files[prefix + '.dds'] = data
    return files


def build(stock, packs):
    scene = tuple(formations())
    files = {f'models/{group.model}.model/{part}': data for group in scene for part, data in model(group)}
    for layer in (MATERIAL, WELL, CRUST):
        files['material_instances/' + layer + '.material'] = mineral(stock, layer)
    files.update(spar_files(stock, sparite.stone()))
    for kind in Deposit:
        files['material_instances/' + kind.path + '.material'] = tissue(stock, kind)
    stone, normals, light, wet, crust, mask = membrane.stone()
    files[f'textures/{MATERIAL}_nmap.dds'] = normals
    files[f'textures/{MATERIAL}_nmap.options'] = (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()
    spec = bcw.load(stock / 'textures/anomaly/anomaly_stalactite.options')
    spec['options']['srgb'] = 0
    files[f'textures/{MASK}.dds'] = mask
    files[f'textures/{MASK}.options'] = bcw.dump(spec)
    for material, data in ((INNER, membrane.tissue()), (MATERIAL, stone), (SEEP, light),
                           (WELL, wet), (CRUST, crust)):
        files[f'textures/{material}.dds'] = data
        files[f'textures/{material}.options'] = (stock / 'textures/anomaly/anomaly_stalactite.options').read_bytes()
    files.update(waterlines.build_files(stock))
    files.update(grounding.build_files(stock))
    files.update(downpipe.material_files(stock, packs))
    files.update(downpipe.collision(packs, files, rock.solids(scene, Surface)))
    files.update(boards.build_files(packs))
    files.update(patina.build_files(stock, packs))
    files.update(supplies.build_files(stock))
    files.update(tea.build_files(stock, Surface, CRUST))
    files.update(grit.build_files(packs))
    files.update(pavement.build_files(stock, packs))
    files.update(temper.build_files(stock, packs))
    files.update(soakage.build_files(stock, packs, well.cut(packs)))
    files.update(lift.build_files(stock, packs))
    files.update(lift_collision.build_files(packs, files))
    files.update(well.build_files(packs, files))
    threshold_iron.finish(stock, packs, files)
    files.update(rays.build_files(stock, packs))
    files[field.EFFECT_FILE] = field.warning(stock)
    files.update(remains.build_files(stock, packs))
    files.update(blackout.build_files(packs))
    files.update(atmosphere.build_files(stock, packs))
    return manifest_for(packs, files), files


def manifest_for(packs, files):
    # Hash in operation order without allocating a second copy of every
    # model and texture while the game is loading.
    paths = sorted(files)
    digest = hashlib.sha256()
    for path in paths:
        digest.update(files[path])
    manifest = dict(format_version=1, id=PACK, version='1', target_build='0.26g',
                    description='Gherkin garage: flowstone vaults, mineralised convoy and active calcite in both Londons.',
                    requires=[name.rsplit('-', 1)[0] for name in blackout.PORTS.values()],
                    operations=[file_operation(packs, p) for p in paths],
                    notes=['scripts/london-stalactite/make_pack.py, from stock ' + MINERAL,
                           'SHA-256 of the files in operation order: ' + digest.hexdigest()])
    return (json.dumps(manifest, indent=2) + '\n').encode()


def write_pack(out, manifest, files):
    out.mkdir(parents=True)
    (out / 'pack.json').write_bytes(manifest)
    for part, blob in files.items():
        dest = out / 'files' / part
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(blob)
    manifest = pack_manifest.seal(out)
    print(PACK + '@1', hashlib.sha256(manifest).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stock', type=Path, required=True, help='extracted stock tree')
    parser.add_argument('--packs', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    write_pack(args.out, *build(args.stock, args.packs))
