"""Traces of people sheltering in the draughts and behind the lift walls."""
from math import dist

from garage import ROOT, SCHOOL


def visuals():
    # Render instances only. Keep the floor passable and the charge point clear.
    def prop(model, position, rotation, scale=(1., 1., 1.)):
        return dict(lib_name='props/' + model, visual_name='props/' + model,
                    position=position, rotation=rotation, scale=scale)

    # West. An empty can lies beside the rest area.
    # The sand slopes up toward the ramp and has begun to bury the sack.
    yield prop('kitchen/can', (-24.555, 1.008, 11.514), (2.458, .815, -.932), (1.33,)*3)
    yield prop('bag/sandbag1', (-23.80, .938, 11.81), (-.133, -.385, .05))

    # North. A listening post tucked into the crook between two cargo cases.
    # Turn the gauges out into the passage. The little receiver has fallen over.
    yield prop('electric/oscilograf_01', (-11.253, .58, 12.305), (0., 1.56, 0.), (.875,)*3)
    yield prop('electric/radio', (-10.542, .604, 13.035), (-1.571, -.65, 0.))
    yield prop('electric/cable_hank_red', (-11.102, .58, 12.746), (0., -.613, 0.), (.236,)*3)

    # Two masks mark the quarantine rooms. The worn mattress is almost
    # flat under the sleeper. A shipping case serves as the bedside table.
    yield prop('furniture/mattress_01', (-4.54, .577, -12.398), (0., -.34, 0.), (.876, .365, .89))
    yield prop('box/woodbox_small', (-5.893, .592, -12.545), (0., -.322, 0.))
    yield prop('furniture/bottle', (-5.959, .892, -12.526), (0., .639, 0.), (.73, .73, .73))
    yield prop('kitchen/pitcher_01', (-5.473, .586, -12.684), (0., -1.172, 0.))
    yield prop('furniture/bottle', (-5.055, .723, .208), (-1.571, -1.198, 0.))

    # East. A spent oxygen bottle has rolled clear of the car. A collapsed
    # sandbag line with its shovel still there, on the way out past the cases.
    yield prop('kitchen/oxygen_cylinder', (15.018, .741, -7.412), (-1.571, -1.79, 0.))
    yield prop('bag/sandbag1', (22.687, .717, -10.97), (0., -.273, 0.))
    yield prop('bag/sandbag1', (23.685, .706, -10.97), (.052, .314, -.068), (.93,)*3)
    yield prop('tool/shovel_01', (23.427, .624, -10.581), (-1.571, -1.087, 0.), (.944,)*3)


# Floor debris now has physical folds and edges in supplies.py. Very
# shallow projections on these four sites disappeared on camera movement.
# The two respirator stencils predate the calcite. On the split leaves
# of the lift each half has moved sideways with the metal beneath it.
MARKS = (
    ('lift_mask_left', 'graffiti/sign_03', (-4.610, 1.968, .672), (0., .123, -.027), 1, 1, .205),
    ('lift_mask_right', 'graffiti/sign_03', (-4.087, 1.968, .738), (0., .123, .021), 1, 1, .205),
    ('service_mask', 'graffiti/sign_03', (-4.225, 2.013, -11.591), (0., -.342, 0.), 1, 1, .19),
)


def objects(stock, packs):
    import bcw
    base = bcw.load(stock / SCHOOL)['client_objects']
    stamp = next(o for o in base if o.get('decal_material') == 'decals/puddle_rust' and o['clip_angle'] > 0)
    for name, material, position, rotation, width, height, depth in MARKS:
        yield dict(stamp, name=name, full_name=ROOT + name, position=position, rotation=rotation,
                   decal_material='decals/' + material, decal_width=width, decal_height=height,
                   decal_far_distance=depth, projection_on_skeleton_geometry=False,
                   projection_on_particle_geometry=False)


def check_props(render_visuals, props):
    for prop in props:
        model = prop['lib_name']
        placed, = [v for v in render_visuals if v['lib_name'] == model and dist(v['position'], prop['position']) < .001]
        assert placed['visual_name'] == model
        assert dist(placed['rotation'], prop['rotation']) < .001 and dist(placed['scale'], prop['scale']) < .001


def check_project(render_visuals, by_name):
    check_props(render_visuals, visuals())
    for name, material, position, rotation, width, height, depth in MARKS:
        mark = by_name[ROOT + name]
        assert mark['game_object_type'] == 'decal' and mark['decal_material'] == 'decals/' + material
        assert (mark['decal_width'], mark['decal_height']) == (width, height)
        assert abs(mark['decal_far_distance'] - depth) < .001
        assert dist(mark['position'], position) < .001 and dist(mark['rotation'], rotation) < .001
        assert not mark['projection_on_skeleton_geometry'] and not mark['projection_on_particle_geometry']
