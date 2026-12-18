"""Narrow shafts broken by the calcite overhangs, crates and wrecks."""
from dataclasses import dataclass
from math import atan2, cos, dist, hypot, sin

import bcw
from bloom import satellite, throat
import canopy
import lift
from garage import BAYS, ROOT, SCHOOL
from spectrum import Deposit


PATH = ROOT + 'raking/'


@dataclass(frozen=True)
class Reflection:
    source: Deposit
    phase: float


@dataclass(frozen=True)
class Shaft:
    name: str
    source: tuple[float, float, float]
    target: tuple[float, float, float]
    color: tuple[float, float, float]
    intensity: float
    reach: float
    inner: float
    outer: float
    attenuation: int
    reflection: Reflection | None = None

    def light(self, template):
        x, y, z = (t-s for s, t in zip(self.source, self.target, strict=True))
        # A stock London spot with zero rotation points down. In the
        # engine's row-vector convention, keep Y zero and tilt -Y in X,Z.
        rotation = (atan2(z, hypot(x, y)), 0., atan2(-x, -y))
        # Cones use full angles. The shader's attenuation radius is
        # reach / sin(outer / 2), hence the higher power on shallow rays.
        # Each spot requests one 256-square dynamic map (renderer §4.3).
        cycle = self.reflection
        curve = cycle.source.ramp(self.color, cycle.phase) if cycle else {}
        return dict(template, name=self.name, full_name=PATH + self.name,
                    position=self.source, rotation=rotation, color=self.color,
                    intensity=self.intensity, range=self.reach, attenuation_power=self.attenuation,
                    spot_umbra_angle=self.inner, spot_penumbra_angle=self.outer,
                    spot_falloff=1.89, is_cast_shadow=True, static_shadows=False,
                    shadow_map_size_index=2, shadow_transparency=0, **curve)


def shafts():
    # Daylight skims below the broken slab on opposite banks. The western
    # shaft crosses the driver's side of the car. Crates split the eastern
    # one along the line of the fallen people and the barricade.
    yield Shaft('west', (-29.2, 3.98, 12.9), (-21.37, 1.02, 10.96),
                (.96, .86, .74), .231, 11.6, .14, .51, 6)
    yield Shaft('east', (29.7, 3.61, -10.65), (22.52, .68, -9.83),
                (.91, .86, .73), .243, 10.4, .21, .63, 6)

    # Light escapes from the open septa underneath the two cracks.
    # Direct it back up the serrations, grazing the folded side walls.
    yield Shaft('west_septum', (-28.49, 4.38, 12.64), (-28.83, 4.73, 13.87),
                (.42, .84, .93), .32, 2.26, .33, 1.27, 4, Reflection(Deposit.ICE, .10))
    yield Shaft('east_septum', (30.48, 4.41, -13.13), (29.12, 4.76, -13.58),
                (.95, .75, .48), .49, 2.64, .29, 1.20, 4, Reflection(Deposit.HONEY, .32))

    # From the last stretch of open ramp the broken header, the paint at
    # no. 19 and the slipped pipe each catch a different part of the sky.
    # Keep the space behind the beam dark around the distant growth.
    yield Shaft('plaster', (20.88, 2.71, -9.17), (18.12, 3.51, -8.34),
                (.96, .94, .91), .73, 4.8, .38, 1.11, 4)
    yield Shaft('stripe', (21.46, 2.77, -9.37), (15.08, 2.39, -6.79),
                (.88, .85, .75), .178, 8.53, .088, .51, 6)
    yield Shaft('iron', (21.56, 2.59, -8.61), (19.92, 3.25, -4.25),
                (.94, .86, .79), .228, 6.28, .16, .64, 5)

    # The amber pocket beside the hazard stripe shines obliquely up the
    # fracture. The two broken ledges cut the beam between the teeth.
    yield Shaft('rind', (17.67, 2.03, -13.65), (17.11, 3.22, -16.06),
                (.98, .79, .53), .57, 4.65, .21, 1.07, 4, Reflection(Deposit.HONEY, .06))

    # Cooler broken reflections from the hanging mineral. A thin shadow
    # falls across the mattress and another under the wheel rim.
    tips = {name: satellite(name, x, z).tip() for name, x, z, _ in canopy.groups()}
    x, y, z = tips['road']
    # Graze the shoulder and catch the top of the water bottle. The
    # footprint is broken by the ribs. Leave the walking lane in shadow.
    yield Shaft('door', (x, y-.16, z), (-5.07, .79, -12.47),
                (.52, .79, .85), .135, 4.35, .11, .57, 8, Reflection(Deposit.OPAL, 0.))
    x, y, z = tips['roost']
    # Graze the exposed wheel and the cylinder. Reserve the middle of
    # the bonnet for the much brighter light of an actual Sponge.
    yield Shaft('wreck', (x, y-.19, z), (15.08, .68, -8.30),
                (.57, .83, .87), .237, 8.6, .10, .45, 7, Reflection(Deposit.OPAL, .18))

    # Two distinct planes in the north aisle. The first ray just misses
    # the projecting corner of the upper case. Its penumbra is cut in two
    # by the slats. A cross-light rakes the pearls on the middle terrace.
    x, y, z = tips['wcoil']
    yield Shaft('cargo', (x, y-.235, z), (-11.55, 1.49, 14.45),
                (.49, .85, .94), .29, 8.3, .15, .69, 12, Reflection(Deposit.ICE, .34))
    x, y, z = tips['rib']
    yield Shaft('pearls', (x, y-.235, z), (-6.91, 1.21, 17.46),
                (.39, .87, .92), .40, 8.2, .19, .87, 6, Reflection(Deposit.ICE, .06))
    # The active seam above the third pool casts a low reflection back
    # along the ledges. The black tubes and the gap between them stay dark.
    yield Shaft('shelf', (-3.25, 3.64, 19.71), (-6.06, 2.85, 20.25),
                (.42, .84, .93), .43, 5.28, .22, 1.14, 5, Reflection(Deposit.ICE, .24))

    # The wet edge below 05 reflects along the waterline in the sand,
    # skimming the underside of the far iron bracket. The extra height
    # clears the first fold of silt which would otherwise mask the slope.
    yield Shaft('drift', (4.74, 2.08, -19.46), (2.54, 3.8, -25.27),
                (.55, .81, .84), .61, 7.36, .11, .62, 7, Reflection(Deposit.OPAL, .54))

    # From behind the eastern storage rack, catch the pan and the
    # mineral lip of the lower case, leaving the adjacent pillar dark.
    x, y, z = tips['vault']
    yield Shaft('pan', (x, y-.235, z), (8.47, 1.78, -2.62),
                (.54, .9, .88), .265, 7.4, .18, .86, 7, Reflection(Deposit.ICE, .27))
    # The upper crate shades the lower axle. Let the penumbra clear the
    # last slat to skim the high wheel and the diagonal below it.
    yield Shaft('stores', (7.70, 2.69, 2.06), (5.92, 1.95, 6.12),
                (.54, .77, .83), .152, 8.95, .14, .62, 6, Reflection(Deposit.ICE, .36))

    # The first window of the stranded car catches the last daylight.
    # The second picks up the blue seep in the underside of the roof.
    tips = {name: (x, y-.15, z) for name, x, y, z in canopy.lanterns()}
    yield Shaft('salt', tips['salt'], (-21.34, 1.38, 9.02),
                (.36, .86, .97), .44, 6., .22, .97, 6, Reflection(Deposit.ICE, .08))
    yield Shaft('rift35', tips['frost35'], (-16.4, 1.60, -5.70),
                (.32, .82, .97), .48, 5.6, .23, .98, 6, Reflection(Deposit.ICE, .46))
    # One exposed tooth above the ward wreck faces the bank. Pick up
    # the broken wet face under the highest stranded chalk, past the car.
    yield Shaft('strand', tips['spray'], (-5.916, 2.45, -20.233),
                (.48, .79, .84), .174, 4.68, .10, .66, 7, Reflection(Deposit.OPAL, .34))

    # Two opposing sources seen through the same fluted rim. As one
    # wanes the shadows of the teeth pass across one another like fingers.
    x, y, z = throat(next(b for b in BAYS if b.name == 'crossing')).tip()
    yield Shaft('cistern', (x, y-.02, z), (7.25, .62, -9.45),
                (.33, .97, .68), .40, 4.1, .31, 1.14, 5, Reflection(Deposit.CORE, 0.))
    yield Shaft('return', (x+.62, y+.24, z-.32), (5.17, .62, -8.67),
                (.28, .71, .86), .32, 3.9, .19, .96, 5, Reflection(Deposit.CORE, .48))

    # Light from below catches both the hanging tooth at the back
    # of the well and the wet return of the right-hand leaf.
    yield Shaft('lift', lift.world(.08, 10.64, 1.15), lift.world(-.08, 15.46, .628),
                (.26, .79, 1.), .94, 5.7, .19, .512, 8, Reflection(Deposit.ICE, .18))
    # Cross the opening to graze the left-hand needles. Keep even
    # the bottom of the penumbra above the carpet.
    yield Shaft('sill', lift.world(.169, 14.392, .209), lift.world(-.118, 14.496, -.127),
                (.35, .9, .92), .76, .815, .192, 1.075, 6, Reflection(Deposit.CORE, .32))
    # From the face of the rear tooth, clear the tall column on the
    # left. The right leaf and broken tips cut a slot across the pile.
    yield Shaft('keyhole', lift.world(-.222, 14.849, 1.167), lift.world(.122, lift.SILL, -.524),
                (.26, .826, .974), 1.08, 4.12, .126, .515, 15, Reflection(Deposit.ICE, .18))
    # Light caught under the right-hand tooth grazes the other leaf
    # and throws the shadow of the longest needle across its return.
    yield Shaft('drain', lift.world(.191, 2.803, -.073), lift.world(-.44, 1.295, .207),
                (.27, .785, .99), .89, 2.035, .10, .754, 7, Reflection(Deposit.ICE, .49))
    # The wet edge throws a broken reflection past the left steel return
    # and towards the mouth of the fallen bottle.
    yield Shaft('apron', lift.world(-.187, 1.75, .222), lift.world(-.252, .589, -.406),
                (.31, .825, .896), .756, 2.71, .107, .638, 10, Reflection(Deposit.CORE, .32))


def reflections(template):
    """Local indirect light under the illuminated shelves, in packed ABGR."""
    for label, x, y, z in canopy.lanterns():
        name = 'seep_' + label
        color, radius, intensity = {
            'frost35': (0xffc7b377, 2.90, 1.51),
            'spire': (0xffafa484, 1.66, 1.26),
            'spray': (0xffb3aa8b, 1.46, 1.18),
            'salt': (0xffd5bd71, 2.34, 1.37),
        }.get(label, (0xffbcad7a, 2.18, 1.32))
        yield dict(template, name=name, full_name=ROOT + name,
                   position=(x, y-.18, z), color=color - 2**32,
                   radius=radius, intensity=intensity, affect_specular=True)
    for label, point, color, radius, intensity in (
            ('lip_west', (-28.31, 2.77, 14.30), 0xffddc875, 2.45, 1.58),
            ('lip_east', (29.78, 2.19, -12.88), 0xff66addb, 2.15, 1.49),
            ('cleft', (32.82, 4.23, -10.18), 0xff73beef, 1.86, 1.55),
            ('shelf', (-6.94, 1.97, 16.98), 0xffdcbc70, 1.61, 1.41),
            ('rail', (-3.25, 3.57, 20.14), 0xffe6c076, 1.89, 1.31),
            ('drain', (1.66, 1.90, -16.62), 0xffb09e73, 1.25, 1.19),
            ('gour', (18.50, 2.38, .35), 0xffd8be62, 1.79, 1.45),
            ('slope', (-17.07, 2.52, -4.34), 0xffccb35d, 1.53, 1.28),
            ('radio', (-10.76, 1.05, 13.87), 0xffd9ce95, 1.35, 1.52),
            ('hub', (-3.17, 1.00, .24), 0xffdbcd91, 1.46, 1.54),
            # The shallow spill starts in the two broken cups against
            # the closed doors. Keep its reflection inside the fork.
            ('sill', (1.727, .82, -3.952), 0xffdec57c, 1.27, 1.18),
            ('oxygen', (14.69, .975, -8.19), 0xffded392, 1.32, 1.47),
            ('check', (22.34, .94, -10.31), 0xffb0b77e, 1.06, 1.36),
            # Wet front of the splintered barricade and the buried return
            # of the paired water canisters. Seven centimetres clear of wood.
            ('return', (26.858, 1.183, -8.742), 0xff7cadd4, .86, 1.21),
            ('cans', (23.513, 1.301, -11.599), 0xff96c2df, .86, 1.49),
            ('joint', (19.81, 3.04, -4.48), 0xffbac3d9, 1.24, 1.19),
            ('spill', (18.77, 1.13, -5.86), 0xffacbccb, 1.54, 1.37),
            ('number', (18.43, 3.28, -.96), 0xff7c9db1, 1.77, 1.04),
            ('flange', (8.02, 3.53, 2.24), 0xffada581, 1.85, 1.24),
            ('hood', (-14.944, 2.77, 5.202), 0xffb9b395, 1.15, 1.22),
            ('cut', (-18.15, 2.73, -1.87), 0xffccbc85, 1.56, 1.34)):
        name = 'seep_' + label
        yield dict(template, name=name, full_name=ROOT + name, position=point,
                   color=color - 2**32, radius=radius, intensity=intensity, affect_specular=True)


def objects(stock, packs):
    school = bcw.load(stock / SCHOOL)['client_objects']
    template = next(o for o in school if o['lib_name'] == 'spot_light' and o['is_cast_shadow'])
    for shaft in shafts():
        yield shaft.light(template)


def check_project(by_name):
    expected = {PATH + s.name: s for s in shafts()}
    assert {name for name in by_name if name.startswith(PATH)} == expected.keys()
    for name, shaft in expected.items():
        light = by_name[name]
        assert light['lib_name'] == 'spot_light' and light['light_type'] == 1
        assert light['enabled'] and light['is_light_animated'] == (shaft.reflection is not None)
        if shaft.reflection:
            assert abs(light['light_animation_length']*shaft.reflection.source.frequency - 1.) < .001
            keys = light['color_curve']['source']['data']['ramp']
            expect = shaft.light({})['color_curve']['source']['data']['ramp']
            assert keys.keys() == expect.keys() and keys['key0']['value'] == keys['key12']['value']
            for k, point in keys.items():
                assert abs(point['key'] - expect[k]['key']) < .001
                assert dist(point['value'], expect[k]['value']) < .001
        assert light['is_cast_shadow'] and not light['static_shadows']
        assert light['shadow_map_size_index'] == 2 and light['shadow_transparency'] == 0
        assert 0 < light['spot_umbra_angle'] < light['spot_penumbra_angle'] < 1.6
        assert dist(light['position'], shaft.source) < .001
        pitch, yaw, roll = light['rotation']
        length = dist(light['position'], shaft.target)
        assert yaw == 0 and length < light['range']
        axis = (-cos(pitch)*sin(roll), -cos(pitch)*cos(roll), sin(pitch))
        hit = tuple(p + length*v for p, v in zip(light['position'], axis, strict=True))
        assert dist(hit, shaft.target) < .001
    for light in reflections({}):
        stored = by_name[light['full_name']]
        assert stored['geometry'] == 0 and stored['dot_normal'] and stored['affect_specular']
        assert dist(stored['position'], light['position']) < .001
        assert stored['color'] == light['color'] and abs(stored['radius'] - light['radius']) < .001
