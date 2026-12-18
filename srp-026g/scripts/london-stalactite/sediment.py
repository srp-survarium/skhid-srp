"""Water stains and deposits on the broken slab and the sandbanks."""
from math import dist, hypot


def depth_order(marks):
    """Keep film, debris and shade in order as the camera turns.

    The decal pass sorts on priority alone. London uses 0–4 for its original
    paint. Give intersecting projections a strict order above that range. The
    enclosing sphere also covers angled projections on walls and sand.
    """
    placed = []
    for mark in marks:
        centre = mark['position']
        radius = hypot(mark['decal_width']*.5, mark['decal_height']*.5,
                       mark['decal_far_distance'])
        priority = 1+max((p for point, r, p in placed
                          if dist(centre, point) <= r+radius+.002), default=4)
        placed.append((centre, radius, priority))
        yield dict(mark, draw_priority=priority)


def objects(stock, packs):
    import bcw
    from garage import BAYS, ROOT, SCHOOL
    from waterlines import Bed, POOLS
    base = bcw.load(stock / SCHOOL)['client_objects']
    puddles = [o for o in base if o.get('decal_material') == 'decals/puddle_rust']
    stamp = next(o for o in puddles if o['clip_angle'] == -90)
    # School also has a puddle which fades on steep faces. Use its angles
    # where the projection follows a sand drift past a column or a crate.
    slope = next(o for o in puddles if o['clip_angle'] > 0)
    # Keep most projections just above pavement level. Raise individual
    # ones over the sand banks. Leave gaps where the wheel tracks run.
    # The native anomalous moss includes its own normal and roughness.
    # The second variant branches in three directions like the crust above.
    mat = 'editor_decals_anomaly_moss_level_06'
    fork = mat + '_01'
    stains = (
        ('puddle_rust_02', -19.1, 8.9, 3, 4, -.17),
        # This windrow reaches y=.887. A pavement-height projection
        # slices a bright straight edge across the sand on both flanks.
        ('editor_decals_moss_01', -17.9, 11.6, 3, 5, .47, 1.08, .68),
        (fork, -13.5, 6.3, 5, 6, 1.52),
        (mat, -16.3, 4.1, 5, 3, -.55),
        (mat, -13.35, 14.54, 4, 3, -.31, .825, .38),
        # Stop on the damp side of the radio log. At the lift, expose
        # the torn cotton to the blue spill past the end of the fracture.
        ('editor_decals_moss', -10.6, 10.96, 3, 3, 2.97),
        ('puddle', -3.4, 12.3, 4, 5, 1.34),
        ('puddle_rust_01', -11.9, -1.2, 3, 4, 2.83),
        (mat, -10.5, .71, 6, 4, -.51),
        ('asphalt_crack', -6.05, -.82, 2, 4, 1.45),
        (fork, -.85, -.58, 5, 3, .12),
        ('editor_decals_moss_01', -10.3, -5.4, 3, 6, -.56),
        ('puddle', -8.6, -11.8, 3, 4, -.22),
        # A smaller fracture reaches the sand beside the mattress. The
        # exposed surface here is already above the main pavement.
        ('asphalt_crack_01', -2.42, -14.53, 2, 3, .46, .716, .179),
        ('editor_decals_moss', 3.7, 4.7, 4, 6, .86),
        ('puddle_rust_01', 1.8, 8.7, 3, 5, -.43),
        ('puddle_rust_02', 3.2, -2.2, 4, 3, -1.13),
        (fork, 5.5, -10.3, 5, 6, -.43),
        ('editor_decals_moss_01', 6.7, -7.05, 2, 4, 1.21),
        ('editor_decals_moss_01', 2.2, -6.0, 3, 4, 2.38),
        ('puddle', 10.8, -1.8, 3, 6, .18),
        (mat, 10.25, .92, 3, 6, 1.33),
        ('puddle_rust_02', 11.5, -8.3, 3, 3, .69),
        ('editor_decals_moss_03', 11.23, -11.53, 3, 3, .13, .691, .27),
        ('editor_decals_moss', 16.1, -6.9, 4, 5, .26),
        ('asphalt_crack', 20.7, -7.9, 4, 7, 1.2),
        (fork, 23.88, -8.37, 3, 5, .45),
    )

    def stain(index, material, x, z, width, length, yaw, top=.622, depth=.19):
        name = f'sinter_{index}'
        angles = slope if top > .65 else stamp
        return dict(stamp, name=name, full_name=ROOT + name, position=(x, top, z),
                    rotation=(-1.571, yaw, 0.), decal_width=width, decal_height=length,
                    decal_material='decals/' + material, decal_far_distance=depth,
                    clip_angle=angles['clip_angle'], alpha_angle=angles['alpha_angle'],
                    projection_on_skeleton_geometry=False, projection_on_particle_geometry=False)

    for index, spec in enumerate(stains):
        yield stain(index, *spec)
    # Sand rises sharply under the first hanging cluster on the west ramp.
    yield stain('ramp', 'editor_decals_moss_01', -26.06, 10.58, 2, 4, -.09, top=1.54, depth=.89)
    yield stain('wreck', fork, -23.8, 8.72, 2, 3, .87, top=1.08, depth=.53)
    # The upper sand is dry. Keep the projection below the suspended
    # hangers and above the old pavement at the foot of the bank.
    yield stain('strand', Bed.SILT.material, 3.42, -22.53, 5, 6, 0., top=3.91, depth=2.32)

    # Grit collects along the edges of the melt and underneath the
    # collapsed parts of the deck. A few fragments of torn print catch
    # against the old car wheels and the edges of the crate stacks.
    deposits = (
        ('leaves_01', -24.46, 8.29, 2, 2, .28, 1.11, .67),
        ('trash', -24.21, 12.98, 2, 2, -.45, 1.52, .91),
        ('puddle_rust_02', -18.60, 10.02, 2, 4, .56, .82, .42),
        ('trash_01', -20.12, 5.38, 2, 2, -1.42, .84, .48),
        ('leaves', -16.12, 1.96, 2, 2, .37),
        ('puddle_rust', -16.42, 14.43, 3, 4, 1.85, .89, .49),
        ('puddle_rust_02', -5.23, 14.4, 3, 4, -.74, .88, .53),
        ('trash', -13.49, .49, 2, 2, 1.64, .71, .25),
        ('leaves_02', -9.11, -1.70, 2, 3, -.48),
        ('puddle_rust_01', -10.35, -6.73, 3, 4, .17, .92, .57),
        ('papers_trash', -7.3, -13.94, 2, 2, -1.2),
        ('puddle_rust', .81, 10.0, 3, 4, 1.33, .83, .41),
        ('leaves_03', 7.94, 8.58, 3, 2, -.85, 1.12, .65),
        ('puddle_rust_02', 10.22, 6.39, 3, 5, .76, .99, .63),
        ('trash_01', 4.65, -14.62, 2, 2, 1.43, .81, .38),
        ('puddle_rust', 8.37, -14.31, 4, 5, 1.75, .90, .53),
        ('leaves', 14.36, .41, 2, 3, .64),
        ('puddle_rust_01', 16.65, -3.76, 3, 4, -.73, .91, .54),
        ('trash', 20.48, -9.6, 2, 2, -.52),
        ('leaves_02', 25.69, -10.34, 2, 2, .83, 1.03, .55),
        (mat, -19.71, 2.67, 3, 3, -.81, 1.53, 1.12),
        ('leaves_01', -10.2, 17.4, 2, 2, .53, 1.54, .99),
        (fork, -13.14, -10.29, 2, 4, -.14, 1.51, 1.11),
        (mat, 5.48, 9.91, 4, 2, .18, 1.52, 1.08),
        (fork, 16.19, 2.02, 2, 3, .46, 1.23, .79),
        ('puddle_rust_01', 15.2, -14.1, 3, 2, .74, .91, .54),
        ('leaves_03', -26.11, 12.02, 2, 2, -.8, 1.45, .78),
        ('leaves', 27.1, -11.65, 2, 2, .52, 1.24, .69),
        # Dry, branching stains beneath the broken crests at either threshold.
        (mat, -25.67, 9.02, 2, 3, -.93, 1.46, .92),
        (fork, 26.57, -10.47, 4, 3, .92, 1.34, .87),
    )
    for bay in BAYS:
        bed, width, length, yaw = POOLS[bay.name]
        yield stain('pool_' + bay.name, bed.material, bay.x, bay.z, width, length, yaw,
                    top=.643, depth=.17)

    for index, spec in enumerate(deposits):
        yield stain(f'drift_{index}', *spec)
