"""Short-range ambient occlusion on the surfaces supporting the camp."""
from dataclasses import dataclass
from enum import Enum
from math import asin, atan2, cos, exp, hypot, pi, sin
from random import Random

import bcw
import burials
from fossil import Cast
from garage import ROOT, SCHOOL
from membrane import Format, Noise, alpha_block, block, dds, mips, normals, normal_block
from remains import cross, unit


class Contact(Enum):
    SOFT = 'contact'
    EDGE = 'contact_edge'

    @property
    def material(self):
        return 'decals/level_09_' + self.value

    @property
    def texture(self):
        return 'level/09/srp/' + self.value

    def coverage(self, x, y):
        # x and y span [-1,1]. Fade away well inside the projection box,
        # even along the long straight edges of the wooden cases.
        if self is Contact.EDGE:
            radius = hypot(max(0., abs(x)-.66), max(0., abs(y)-.63))
            return .95*exp(-36*radius**2)*max(0., min(1., (1.-max(abs(x), abs(y)))*9.))
        radius = hypot(max(0., abs(x)-.21)/.79, y)
        return (.67*exp(-4.8*radius**2)+.33*exp(-15.*radius**2))*min(1., max(0., 7.-7.*radius))


def bake(contact, n):
    # The grain belongs to the surface underneath. Transfer only the
    # diffuse occlusion, with a neutral tangent normal and no gloss.
    grit = Noise(Random(contact.value), 47, 53)
    rows = []
    for j in range(n):
        v = (j+.5)/n
        row = []
        for i in range(n):
            u = (i+.5)/n
            mask = contact.coverage(2*u-1., 2*v-1.)
            row.append(min(1., mask*(.96+.06*grit(u, v))))
        rows.append(row)

    dark = block([1]*16, lambda t: 0x0841)

    def compress(values):
        return alpha_block([round(a*255) for a in values]) + dark

    return dds(n, mips(rows), compress, Format.BC3)


def build_files(stock):
    n = 128
    normal = 'level/09/srp/contact_nmap'
    data = dds(n, normals([[0.]*n for _ in range(n)]), normal_block, Format.NORMAL)
    files = {f'textures/{normal}.dds': data,
             f'textures/{normal}.options': (stock / 'textures/decal/puddle_nmap.options').read_bytes()}
    for contact in Contact:
        instance = bcw.load(stock / 'material_instances/decals/puddle.material')
        effect = instance['material']['decals']['effect']
        effect['diffuse_alpha']['value'] = .82
        effect['blend_with_geometry_normals']['value'] = True
        effect['smoothness_interpolation']['value'] = 0.
        effect['constant_smoothness']['value'] = .23
        effect['constant_specular_mask']['value'] = .06
        effect['texture_diffuse']['value'] = contact.texture
        effect['texture_normal']['value'] = normal
        files[f'material_instances/{contact.material}.material'] = bcw.dump(instance)
        files[f'textures/{contact.texture}.dds'] = bake(contact, n)
        files[f'textures/{contact.texture}.options'] = (stock / 'textures/decal/puddle.options').read_bytes()
    return files


@dataclass(frozen=True)
class Surface:
    # Top and depth of the projection in metres. gx and gz are the grade
    # of the receiver. Keep the projector's near plane just above it.
    top: float
    depth: float
    gx: float = 0.
    gz: float = 0.

    def angles(self, yaw):
        # The decal projects down local +Z. Align its X axis with the
        # footprint on the slope, then decompose in engine XYZ order.
        x, z = cos(yaw), sin(yaw)
        along = unit((x, self.gx*x+self.gz*z, z))
        down = unit((self.gx, -1., self.gz))
        across = cross(down, along)
        return atan2(-across[2], down[2]), asin(along[2]), atan2(-along[1], along[0])


# Local cm measured from the limbs in contact with the ground, the
# fallen shoulder, the skull and the low folds of cloth. The endpoints
# follow the load on the surface, excluding the lifted ends of the bones.
CONTACTS = {
    'west': (
        ((2, 60), (7, 70), 16), ((-1, 5), (3, 47), 27),
        ((-14, 43), (-36, 22), 6), ((-36, 22), (-29, 48), 6),
        ((-29, 48), (-22, 63), 10), ((23, 45), (42, 69), 7),
        ((42, 69), (6, 79), 11), ((-9, -4), (-42, -29), 12),
        ((-42, -29), (-36, -68), 10), ((-35, -68), (-53, -75), 8),
        ((10, -3), (15, -46), 10), ((15, -46), (20, -86), 9),
        ((20, -86), (15, -106), 9),
    ),
    'cargo': (
        ((-13, 9), (24, 3), 29), ((-29, -17), (8, -4), 17),
        ((-37, -20), (-6, -52), 13), ((-19, -58), (-3, -58), 12),
        ((22, -42), (35, -62), 10), ((-72, -20), (-52, -18), 11),
        ((40, 5), (40, -15), 8), ((40, -13), (47, -30), 10),
    ),
    'hub': (
        ((-28, 27), (18, 30), 31), ((-61, 22), (-40, 30), 13),
        ((-16, -24), (-22, -63), 17), ((13, 21), (16, -14), 14),
        ((17, -15), (54, -33), 11), ((56, -34), (60, -57), 10),
        ((35, 29), (57, 12), 8), ((57, 12), (71, 1), 10),
    ),
    'south': (
        ((2, 56), (2, 68), 17), ((2, 44), (1, -8), 23),
        ((-2, 45), (-30, 34), 7), ((-30, 34), (-22, 58), 6),
        ((-22, 58), (-10, 70), 11), ((-14, 62), (-10, 79), 9),
        ((-2, -6), (-42, -19), 13), ((-38, 4), (-31, -30), 12),
        ((-42, -19), (-17, -52), 11), ((-17, -52), (-30, -69), 9),
        ((-28, -34), (-36, -50), 8),
    ),
    'wreck': (
        ((-60, 46), (-51, 40), 20), ((-41, 22), (8, -5), 28),
        ((-43, 9), (-42, -24), 13), ((-34, -22), (-10, -37), 9),
        ((-27, 35), (5, 39), 11), ((5, 39), (29, 42), 8), ((29, 42), (44, 39), 11),
        ((4, -12), (-3, -54), 14), ((-5, -55), (13, -80), 12),
        ((25, -80), (27, -104), 15), ((19, -5), (36, -45), 15),
        ((36, -46), (54, -83), 14), ((55, -86), (78, -91), 14),
    ),
    'east': (
        ((7, 74), (9, 85), 18), ((8, 52), (-5, -6), 30),
        ((-9, 50), (-34, 24), 16), ((-35, 24), (-62, 15), 8),
        ((-62, 15), (-79, 3), 12), ((31, 51), (37, 19), 12),
        ((36, 19), (32, -5), 7), ((32, -9), (37, -24), 10),
        ((-10, 3), (-32, -35), 16), ((-31, -37), (-67, -60), 15),
        ((-67, -60), (-86, -55), 14), ((10, -2), (-10, -40), 14),
        ((-8, -45), (3, -86), 13), ((-8, -89), (-25, -103), 14),
    ),
}


def beds(site):
    cast = Cast(site)
    # The upper mattress surface is about 12 mm above the slab. Stop
    # these projections there so they never join the shadow below it.
    flat = {
        'cargo': Surface(.590, .016), 'hub': Surface(.587, .016),
        'south': Surface(.621, .016), 'wreck': Surface(.585, .016),
        'east': Surface(.584, .016),
    }
    for i, (start, end, width) in enumerate(CONTACTS[site.name]):
        a, b = [cast.at((x, 0, z)) for x, z in (start, end)]
        x = site.position[0] + (a[0]+b[0])*.5
        z = site.position[2] + (a[2]+b[2])*.5
        dx, dz = b[0]-a[0], b[2]-a[2]
        if site.name == 'west':
            # The sand twists under the bent knee. Its lower edge falls
            # in a different direction from the shoulder and straight leg.
            if end[0] < 0 and end[1] < 0:
                gx, gz, lift = -.042, .040, .018
            elif end[1] < -80:
                gx, gz, lift = -.026, .102, .012
            else:
                gx, gz, lift = -.024, .071, .013
            surface = Surface((a[1]+b[1])*.5+lift, .022, gx, gz)
        elif site.name == 'cargo' and i in (0, 4, 6, 7):
            # A perforated sand skin 22 mm above the asphalt reaches
            # under the outstretched hand and part of the folded leg.
            surface = Surface(.612, .034)
        elif site.name == 'east' and i in (0, 1, 5):
            surface = Surface(.612, .040)
        else:
            surface = flat[site.name]
        yield (site.name+'_'+str(i), surface, x, z, atan2(dz, dx),
               hypot(dx, dz)+.004*width, .01*width, Contact.SOFT)


def supplies():
    # Project onto the underside contact of each prop. Several pivots,
    # particularly the toppled cylinder and shovel, sit well off centre.
    soft, edge = Contact.SOFT, Contact.EDGE
    radio = Surface(.590, .016)
    east = Surface(.619, .047)
    yield 'can', Surface(.884, .027, -.052, .158), -24.362, 11.417, -.538, .44, .20, soft
    yield 'sack', Surface(.917, .022, -.055, .149), -23.80, 11.81, -.385, .97, .44, soft
    yield 'meter', radio, -11.068, 12.30, -.011, .36, .34, edge
    yield 'receiver', radio, -10.524, 13.173, .921, .235, .222, edge
    yield 'cable', radio, -11.062, 12.757, -.11, .26, .19, soft
    # The pad is thin enough for a solid rectangle to stain the entire
    # visible upper face. Shade only its four rolled seams at slab level.
    for i, (yaw, offset, length) in enumerate(((-.34, .456, 1.76), (pi/2-.34, .951, .843))):
        for j, side in enumerate((-1, 1)):
            dx, dz = -side*offset*sin(yaw), side*offset*cos(yaw)
            slab = Surface(.604+.0041*dx-.0024*dz, .010, .0041, -.0024)
            yield f'bed_{i}_{j}', slab, -4.527+dx, -12.388+dz, yaw, length, .093, soft
    yield 'case', Surface(.601, .014), -5.892, -12.544, -.322, .504, .365, edge
    yield 'water', Surface(.898, .013), -5.959, -12.526, 0., .24, .20, soft
    yield 'pitcher', Surface(.602, .011), -5.475, -12.685, 0., .155, .125, soft
    yield 'empty', Surface(.587, .016), -4.868, .281, .373, .462, .216, soft
    yield 'oxygen', Surface(.589, .022), 15.694, -7.565, -.219, 1.46, .298, soft
    # Thin sand at .606 breaks open to asphalt at .579 below the drum.
    yield 'drum', Surface(.620, .055), 18.441, -5.347, -.52, 1.24, .647, soft
    yield 'bag_a', east, 22.704, -11., -.273, .97, .394, soft
    yield 'bag_b', east, 23.663, -11.01, .314, .94, .396, soft
    yield 'blade', east, 23.584, -10.491, .484, .32, .196, soft
    yield 'shaft', east, 24.154, -10.207, .484, .93, .052, soft


def foundations():
    # The Ford stands on asphalt. Seat each tyre separately inside the
    # much softer falloff from the chassis and rocker panels.
    soft = Contact.SOFT
    slab = Surface(.597, .030)
    yield 'chassis', slab, 13.418, -6.212, 1.566, 4.25, 1.45, soft
    for i, x in enumerate((12.58, 14.26)):
        for j, z in enumerate((-7.94, -4.62)):
            yield f'tyre_{i}_{j}', slab, x, z, 1.566, .48, .315, soft
    yield 'barrel', slab, 14.755, -5.934, .432, .63, .665, soft
    yield 'pier_19', slab, 14.884, -6.660, -.393, 1.41, 1.07, soft

    # Only the buried corners of the overturned car reach the sand.
    # Different ground triangles carry the two contacts, as on the
    # half-sunk sill west of the depot and the foot of the twin pier.
    yield 'roll_wing', Surface(2.054, .101, .186, .390), 4.48, 12.29, -.228, .87, .355, soft
    yield 'roll_roof', Surface(1.812, .082, -.062, .604), 6.32, 11.77, -.263, .83, .428, soft
    yield 'sill', Surface(.779, .137, -.002, -.097), -21.42, 9.40, 1.65, 1.13, .455, soft
    yield 'sill_wheel', Surface(.957, .130, .138, .087), -21.42, 11.45, 1.65, .783, .492, soft
    yield 'pier_17', Surface(1.069, .118, .212, .134), 17.55, -.64, -.393, .657, .41, soft
    yield 'pier_18', Surface(.965, .096, .244, .118), 17.16, -.71, 1.178, .62, .345, soft
    yield 'pier_35', Surface(1.766, .076, -.240, -.298), -18.27, -1.62, 1.085, .644, .326, soft

    # Broken lips at the toes of the piers and low islands of stone
    # alongside the drum. Keep the centre of each pool unobscured.
    yield 'pier_flute', slab, -15.20, 5.241, .734, .97, .384, soft
    yield 'pier_cross', slab, 5.995, -10.712, -.515, 1.02, .424, soft
    yield 'pier_choir', Surface(.617, .046), 12.032, 1.875, .823, 1.176, .495, soft
    yield 'pier_cargo', slab, 5.334, 4.745, -.393, 1.17, .951, soft
    yield 'drift', Surface(.621, .057), 17.45, -4.36, 2.005, 1.348, .713, soft
    yield 'threshold', slab, 19.77, -7.24, -.247, 1.56, .86, soft

    # Use the bottom runners, which do not align with the upper cases.
    # The irregular edge of the sand skin crosses three of these feet.
    for name, x, z, yaw in (
            ('radio', -14.077, 11.088, .308), ('north', -11.916, 13.074, -1.544),
            ('back', 6.224, 6.016, .949), ('cross', 7.459, -4.732, 1.112),
            ('pan', 8.870, -2.781, .662), ('door', 7.154, -11.983, -.357),
            ('store', 21.507, -11.587, -.389)):
        surface = Surface(.622, .056) if name in ('north', 'back', 'store') else slab
        yield 'crate_'+name, surface, x, z, yaw, 2.341, 1.247, Contact.EDGE


def objects(stock, packs):
    school = bcw.load(stock / SCHOOL)['client_objects']
    stamp = next(o for o in school if o.get('decal_material') == 'decals/puddle_rust' and o['clip_angle'] > 0)
    bodies = (mark for site in burials.sites() for mark in beds(site))
    for label, floor, x, z, yaw, length, width, contact in (*bodies, *supplies(), *foundations()):
        name = 'shade_' + label
        # The input dimensions describe the occluding geometry. Include
        # space in each projected texture for the fading edge.
        u, v = (1.32, 1.32) if contact is Contact.EDGE else (1.78, 2.55)
        yield dict(stamp, name=name, full_name=ROOT + name, position=(x, floor.top, z),
                   rotation=floor.angles(yaw), decal_material=contact.material,
                   decal_width=u*length, decal_height=v*width, decal_far_distance=floor.depth,
                   projection_on_skeleton_geometry=False, projection_on_particle_geometry=False)
