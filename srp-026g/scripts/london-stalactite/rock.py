"""Static calcite in the two London parking bodies. Coordinates are metres, Y up."""
from dataclasses import dataclass, field
import struct

import abutment
import bloom
import canopy
import capillaries
import drapery
import escarpment
from garage import Growth
from lift_collision import STONE
import reliquary
import shore
import terraces
import thresholds
import vault


@dataclass
class Skin:
    vertices: list = field(default_factory=list)
    faces: list = field(default_factory=list)

    def add(self, group, surface):
        # The visual transform is stored separately from its local vertices.
        # Weld the duplicate UV seam, facets and cap to their original edges.
        x, z = struct.unpack('<2f', struct.pack('<2f', group.x, group.z))
        ids = {}
        # Two distinct stations on a tiny return can coincide at world
        # float precision. Weld after that conversion, before indexing.
        mapped = []
        for u, y, v in surface.points:
            p = struct.unpack('<3f', struct.pack('<3f', x+u, y, z+v))
            mapped.append(ids.setdefault(p, len(self.vertices)+len(ids)))
        self.vertices.extend(ids)
        indices = iter(mapped[i] for i in surface.indices)
        for a, b, c in zip(indices, indices, indices, strict=True):
            if a != b and b != c and c != a:
                self.faces.append((a, b, c))

    def append(self, body, material):
        start = len(body.vertices)
        body.vertices.extend(self.vertices)
        body.extend([(start+a, start+b, start+c) for a, b, c in self.faces], material)


@dataclass
class Solids:
    shot: Skin = field(default_factory=Skin)
    walker: Skin = field(default_factory=Skin)

    def shots(self, body):
        self.shot.append(body, STONE)

    def walkers(self, body):
        self.walker.append(body, 'wcoll_wall')


def solids(formations, surface_type):
    class Contact(surface_type):
        sheet_end = None

        def vertex(self, point, *frame):
            self.points.append(point)

        def rings(self, rows, *args, **kwargs):
            # Flags append a fringe of loose straws after stitching the
            # lower edge. Keep only the continuous sheet in both bodies.
            if self.points and self.sheet_end is None and isinstance(shape, drapery.Flag):
                self.sheet_end = len(self.points), len(self.indices)
            # Contact meshes have no texture seam. Coarser walking rows
            # can use a different number of stations than their visuals.
            kwargs.pop('profile_uv', None)
            super().rings(rows, *args, **kwargs)

    class Scales(Contact):
        def grow(self, g, lod, **kwargs):
            # Individual roots on the pipe collar and drum spill have a
            # radius of 51 mm or less. Keep their longest teeth for shots
            # only. Neither has a solid bridge across the metal.
            if abs(g.length) >= .148:
                super().grow(g, lod, **kwargs)

    class Footing(Contact):
        def rings(self, rows, *args, **kwargs):
            # Keep corners and the change in slope at the foot, but roll
            # off the little ridges where the player brushes the pier.
            def smooth(ring):
                for i, p in enumerate(ring):
                    a, b = ring[i-1], ring[(i+1) % len(ring)]
                    yield tuple(.76*v+.12*(s+t) for v, s, t in zip(p, a, b, strict=True))
            super().rings([list(smooth(row)) for row in rows], *args, **kwargs)

    class Shoulder(Contact):
        def rings(self, rows, profile, *args, **kwargs):
            # Keep the actual bases and first knuckles, then cap before
            # the hooked tips and the turned-back lips of hollow cups.
            super().rings(rows[:3], profile[:3], *args, **kwargs)

    result = Solids()

    def lobe(surface, piece, lod):
        piece.grow(surface, lod)

    def draw(lod, surface):
        grow(surface, shape, lod)
        if surface.sheet_end is not None:
            count, end = surface.sheet_end
            del surface.points[count:], surface.indices[end:]
        return surface

    def both(lod, shift=0j, height=0., *, walker_lod=None):
        face = draw(lod, Contact())
        result.shot.add(group, face)
        if walker_lod is not None:
            face = draw(walker_lod, Contact())
        face.points = [(x+shift.real, y+height, z+shift.imag) for x, y, z in face.points]
        result.walker.add(group, face)

    for group in formations:
        grow = group.grow
        for shape in group.shapes:
            if isinstance(shape, escarpment.Wall):
                face = Contact()
                shape.contact(face)
                result.shot.add(group, face)
                shift = -.036j*shape.along
                face.points = [(x+shift.real, y+.026, z+shift.imag) for x, y, z in face.points]
                result.walker.add(group, face)
            elif isinstance(shape, drapery.Mantle):
                # The concrete post still supplies the square core. Sample
                # its own eroded face, foot, waist, paint recess and capital.
                result.shot.add(group, draw(0, Contact()))
                face = draw(1, Footing())
                cx, cz = shape.centre.real, shape.centre.imag
                face.points = [(cx+.924*(x-cx), y, cz+.924*(z-cz)) for x, y, z in face.points]
                result.walker.add(group, face)
            elif isinstance(shape, (drapery.Cascade, drapery.Curtain)):
                # Recess the contact into the wall. Retain the actual lift
                # breaks, bowed runs and relieved banks by the spawn points.
                opening = isinstance(shape, drapery.Curtain) and shape.crosses_opening
                both(1, -.036j*shape.along, walker_lod=None if opening else 2)
            elif isinstance(shape, drapery.Flag):
                both(1, height=.025, walker_lod=2)
            elif isinstance(shape, drapery.Pipe):
                if shape.drop >= 1.55 and shape.width >= .145 and shape.thickness >= .078:
                    both(1, height=.049)
            elif isinstance(shape, thresholds.Curtain):
                # The sloping entrances have surveyed headroom at each
                # section. Retain all the path knots and lift the player
                # skin slightly off the lowest chips.
                both(1, height=.057, walker_lod=2)
            elif isinstance(shape, thresholds.Fold):
                if shape.span > .089 and shape.top-shape.foot > .54:
                    both(1, height=.045)
            elif isinstance(shape, canopy.Curtain):
                if shape.depth > .78:
                    both(1, height=.04, walker_lod=2)
            elif isinstance(shape, vault.Tooth) and shape.radius >= .155:
                # The opening at the moving leaves already has a fitted
                # mesh. Do not put an approximate hull across its edge.
                if not vault._at_lift(shape.center+shape.origin, 1.6*shape.radius+abs(shape.reach)):
                    both(1, height=.05)
            elif isinstance(shape, abutment.Shell) and max(h for _, _, h in shape.trace) >= .185:
                both(1, height=-.028)
            elif isinstance(shape, shore.Sill) and shape.bath.rise >= .23:
                both(1, height=-.029)
            elif isinstance(shape, Growth) and not group.name.startswith('seat_'):
                if shape.length >= .89 and shape.radius >= .148 and shape.radius*shape.aspect >= .086:
                    both(1, height=.045)
                elif shape.length <= -.185 and shape.radius >= .071:
                    result.shot.add(group, draw(1, Contact()))
                    result.walker.add(group, draw(1, Shoulder()))
            elif isinstance(shape, terraces.Dam):
                reach = abs(shape.span)+abs(shape.sweep)+abs(shape.depth)
                if shape.height >= .275 and not terraces.at_search(shape.center, reach):
                    both(1, height=-.035)
            elif isinstance(shape, terraces.Gour):
                if (shape.order < 4 and shape.rise >= .24 and
                        not terraces.at_search(shape.center, abs(shape.major))):
                    both(1, height=-.033)
            elif isinstance(shape, reliquary.Sheet):
                # These are the broad outer flanks of the two standing
                # alcoves only. Leave their search rays and sockets alone.
                result.walker.add(group, draw(1, Contact()))
            elif group.name in ('works_collar', 'works_spill'):
                result.shot.add(group, draw(1, Scales()))

        grow = lobe
        for shape in group.lobes:
            if isinstance(shape, (bloom.Spar, bloom.Lobe)) and shape.radius >= .115:
                both(1, height=.039)
            elif isinstance(shape, capillaries.Frost) and shape.rise >= .23 and shape.width >= .05:
                result.shot.add(group, draw(1, Contact()))
                result.walker.add(group, draw(1, Shoulder()))
    return result
