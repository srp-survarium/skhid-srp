"""Sinter climbing the lift shafts and the two broken approaches."""
from dataclasses import dataclass
from cmath import rect
from math import atan2, pi

from colonies import BEARING, COLONIES, HALF


@dataclass(frozen=True)
class Seam:
    # Each edge is a vertical wall traced on parking#concrete_color_crack_vc,
    # ordered so that its left normal faces the aisle. Coordinates on it are
    # (distance from the first end, height above datum), in metres.
    start: complex
    end: complex
    radius: float
    stem: tuple[complex, ...]
    bud: complex | None = None

    @property
    def along(self):
        edge = self.end - self.start
        return edge / abs(edge)


SEAMS = {
    'seam_passage': (
        Seam((-7.983-10.228j), (-5.265-2.391j), 0.128,
             (7.66+0.52j, 7.3+1.07j, 7.46+1.68j, 7.24+2.1j, 6.43+2.62j, 6.07+3.46j), bud=(7.636+1.81j)),
        Seam((-2.105-1.628j), (0.545-2.653j), 0.108,
             (1.52+4.083j, 1.41+3.53j, 1.12+3.17j, 0.98+2.69j, 0.46+2.35j, 0.23+1.61j), bud=(1.184+3.04j)),
        Seam((-0.068+3.756j), (-0.399+2.713j), 0.119,
             (0.35+0.52j, 0.59+1.22j, 0.49+1.81j, 0.71+2.23j, 0.73+2.92j, 1.06+3.43j), bud=(0.472+2.05j)),
        Seam((-0.406+2.707j), (-2.562+0.856j), 0.076,
             (0.025+3.42j, 0.6+3.21j, 0.98+2.68j, 1.6+2.51j, 2.29+1.88j)),
        Seam((-5.796+0.52j), (-10.974+7j), 0.136,
             (3.91+4.74j, 3.68+4.18j, 2.92+3.91j, 2.33+3.42j, 1.58+3.21j, 1.06+2.42j, 0.42+2.18j, 0.18+1.65j)),
        Seam((-4.567+12.204j), (0.568+5.77j), 0.142,
             (6.28+0.54j, 6.61+1.26j, 6.48+1.86j, 5.82+2.27j, 5.53+3.03j, 4.77+3.36j, 4.52+3.84j, 3.07+4.11j, 2.57+4.75j)),
        Seam((-10.974+7.024j), (-8.402+9.114j), 0.097,
             (0.33+4.75j, 0.57+4.11j, 1.17+3.87j, 1.72+3.26j, 1.63+2.81j, 1.93+2.07j)),
        Seam((-7.364+9.958j), (-4.598+12.207j), 0.092,
             (3.15+4.74j, 3.08+4.03j, 2.56+3.73j, 1.8+3.69j, 1.11+3.33j, 0.12+3.42j)),
        Seam((-28.917+8.133j), (-29.896+5.98j), 0.079,
             (0.94+4.72j, 0.8+4.17j, 1.37+3.89j, 1.66+3.12j)),
        Seam((-24.48+18.259j), (-25.619+15.496j), 0.113,
             (1.18+4.72j, 1.36+3.94j, 1.97+3.51j, 2.09+3.08j, 2.73+2.41j)),
    ),
    'seam_south': (
        Seam((-0.235-13.008j), (-3.594-11.811j), 0.159,
             (1.14+4.75j, 1.05+4.08j, 1.62+3.21j, 1.49+2.71j, 1.95+2.11j, 2.46+1.96j, 2.84+1.28j, 3.35+0.76j), bud=(1.72+3.09j)),
        Seam((1.804-7.182j), (-0.207-12.994j), 0.129,
             (4.08+4.73j, 4.32+4.11j, 4.27+3.53j, 3.91+3.31j, 3.57+2.79j, 2.77+2.43j, 2.53+1.67j, 1.9+1.45j, 1.43+0.58j)),
        Seam((-2.572+0.847j), (-3.75+0.725j), 0.091,
             (0.11+4.71j, 0.28+4.33j, 0.33+3.69j, 0.79+3.32j, 1.03+2.63j, 0.93+1.87j), bud=(0.971+2.34j)),
        Seam((-3.268-1.901j), (-2.117-1.623j), 0.063,
             (0.31+4.72j, 0.18+4.13j, 0.51+3.77j, 0.63+3.11j, 1.02+2.71j)),
        Seam((0.554-2.657j), (1.214-3.529j), 0.086,
             (0.91+4.73j, 0.79+4.19j, 0.46+3.82j, 0.54+3.25j, 0.07+2.69j)),
    ),
    'seam_ramp': (
        Seam((16.282-18.742j), (19.09-11.592j), 0.176,
             (6.12+0.51j, 5.8+1.34j, 5.11+1.83j, 4.07+2.06j, 3.47+2.74j, 2.35+2.99j, 1.39+3.57j, 0.55+3.46j), bud=(5.244+2.002j)),
        Seam((19.199-11.553j), (36.481-17.223j), 0.139,
             (6.56+4.75j, 6.83+4.11j, 6.7+3.47j, 6.92+2.98j, 6.79+2.36j, 7.31+1.95j, 7.51+1.22j), bud=(6.56+3.402j)),
        Seam((38.262-10.438j), (21.476-5.867j), 0.122,
             (11.64+4.74j, 11.96+4.04j, 12.52+3.89j, 13.47+3.41j, 14.19+3.56j, 14.96+3.26j, 15.28+2.47j, 16.01+2.33j, 16.78+1.59j)),
        Seam((21.429-5.768j), (25.636+8.566j), 0.108,
             (1.63+4.72j, 1.75+4.18j, 1.51+3.63j, 0.94+3.51j, 0.71+2.9j, 0.23+2.39j)),
    ),
}


def glints(group_name):
    for wall in SEAMS[group_name]:
        if wall.bud is not None:
            p = wall.start + wall.along*wall.bud.real
            normal = 1j*wall.along
            yield (p.real, wall.bud.imag, p.imag), (normal.real, normal.imag), wall.radius*.51


def objects(stock, packs):
    """Seepage directly under the mineral, clipped to one face of the host."""
    import bcw
    from field import LANES
    from garage import C, ROOT, S, SCHOOL
    school = bcw.load(stock / SCHOOL)['client_objects']
    stamp = next(o for o in school if o.get('decal_material') == 'decals/puddle_rust' and o['clip_angle'] > 0)

    def deposit(name, point, normal, y, w, h, material):
        p = point + normal*.045
        return dict(stamp, name=name, full_name=ROOT + name,
                    position=(p.real, y, p.imag), rotation=(0., atan2(normal.real, -normal.imag), 0.),
                    decal_width=w, decal_height=h, decal_far_distance=.12, decal_material='decals/' + material,
                    projection_on_skeleton_geometry=False, projection_on_particle_geometry=False,
                    projection_on_terrain_geometry=False)

    def stain(p):
        # Dry fractures survive in the lee of the lifts and near the
        # entrances. At aisle strength the same cracks grow wet with moss.
        u, v = p.real*C - p.imag*S, p.real*S + p.imag*C
        if any(a < u < b and c < v < d for a, b, c, d in LANES):
            return 'editor_decals_moss_01'
        return 'asphalt_crack_01'

    for group, walls in SEAMS.items():
        for i, wall in enumerate(walls):
            if group == 'seam_ramp' and i == 0:
                # The upper sand bank was once continuous with the painted
                # wall. A dry crack shows through a gap in the wet shelf.
                shoulder = wall.start+wall.along*.74
                yield deposit('east_bank_fall', shoulder, 1j*wall.along, 3.29, 4, 3, 'dirt_wall')
                yield deposit('east_bank_scar', wall.start-wall.along*1.14, 1j*wall.along,
                              3.57, 2, 2, 'asphalt_crack_01')
            root = wall.stem[2]
            normal = 1j*wall.along
            p = wall.start + wall.along*root.real
            width = min(5, int(abs(wall.end - wall.start)))
            if width == 1:
                yield deposit(f'split_{group}_{i}', p, normal, 3.63, 1, 2, stain(p + normal*.9))
                continue
            yield deposit(f'seep_{group}_{i}', p, normal, 3.24, width, 3, 'dirt_wall')
            if width > 3 and root.imag > 3.:
                tip = wall.stem[-2]
                p = wall.start + wall.along*tip.real
                yield deposit(f'split_{group}_{i}', p, normal, tip.imag, 1, 1, stain(p + normal*.9))
    for group, posts in COLONIES.items():
        for i, post in enumerate(posts):
            if post.width > .093:
                normal = rect(1., BEARING + post.face*pi/2)
                p = complex(post.x, post.z) + normal*HALF
                yield deposit(f'seep_{group}_{i}', p, normal, post.bottom+1.06, 1, 2, stain(p))
