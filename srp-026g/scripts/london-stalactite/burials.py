"""Last shelter. Render-only remains on the shared London garage geometry."""
from dataclasses import dataclass
from math import dist


@dataclass(frozen=True)
class Site:
    name: str
    model: str
    position: tuple[float, float, float]
    rotation: tuple[float, float, float]


def sites():
    # The seated figures face local -Z. The prone figures have heads at +Z.
    # The offsets include the gap between each model pivot and its lowest bone.
    stock = 'character/human/static/remains/'
    return (
        # Resting beside the water depot. Pitch and roll
        # follow the slope under the forearm, pelvis and trailing heel.
        Site('west', 'level/09/srp/remains_resting',
             (-23.10, .762, 10.60), (.191, 1.22, -.150)),
        # The radio operator slumps against the packing case.
        Site('cargo', stock + 'srp_skeleton_sitting1_bare',
             (-11.058, .567, 13.66), (0., 1.5976, 0.)),
        # The back rests against the narrow wall beside the lift. Turn
        # the face towards the passage, one boot embedded in travertine.
        Site('hub', stock + 'skeleton_sitting2',
             (-3.12, .558, .258), (0., -.23, 0.)),
        # On the thin mattress by the service door, hands under the chin.
        Site('south', 'level/09/srp/remains_curled',
             (-4.40, .612, -12.32), (0., 1.262, 0.)),
        # Two more resting places, beside the car and the sandbags.
        Site('wreck', stock + 'skeleton_lying1',
             (14.84, .562, -8.64), (0., -1.0, 0.)),
        Site('east', stock + 'skeleton_lying2',
             (22.52, .561, -10.11), (0., -1.85, 0.)),
    )


def visuals():
    for site in sites():
        yield dict(lib_name=site.model, visual_name=site.model, position=site.position,
                   rotation=site.rotation, scale=(1., 1., 1.))


def check_project(visuals):
    # All six transforms assume the slab's local coordinates are world metres.
    slab, = [v for v in visuals if v['lib_name'].endswith('/the_gherkin/parking')]
    assert tuple(slab['position']) == tuple(slab['rotation']) == (0., 0., 0.)
    assert tuple(slab['scale']) == (1., 1., 1.)
    for site in sites():
        body, = [v for v in visuals if v['lib_name'] == site.model]
        assert body['visual_name'] == site.model
        assert dist(body['position'], site.position) < .001, site.name
        assert dist(body['rotation'], site.rotation) < .001, site.name
        assert tuple(body['scale']) == (1., 1., 1.), site.name
