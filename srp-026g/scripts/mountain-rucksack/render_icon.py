"""Render the inventory portrait from BW35-fitted.blend with its original maps and lights."""
from pathlib import Path
import sys

import bpy
from mathutils import Vector

scene = bpy.context.scene
bag = scene.objects['Gebirgsrucksack • 35 L']
for obj in scene.objects:
    if obj.type == 'MESH':
        obj.hide_render = obj != bag

# Keep the three-quarter angle of the worn view. Frame just the pack, including loose webbing.
camera = scene.camera
camera.data.type = 'ORTHO'
rotation = camera.rotation_euler.to_quaternion()
view = rotation.inverted().to_matrix().to_4x4() @ bag.matrix_world
points = [view @ vertex.co for vertex in bag.data.vertices]
low, high = (Vector(fn(axis) for axis in zip(*points)) for fn in (min, max))
camera.location = rotation @ ((high + low) / 2 + Vector((0, 0, 2)))
camera.data.ortho_scale = max((high - low).xy) * 1.05

scene.render.film_transparent = True
scene.render.resolution_percentage = 100
scene.render.resolution_x = scene.render.resolution_y = 512
scene.cycles.samples = 32
scene.view_settings.exposure += 0.6
scene.render.image_settings.file_format = 'PNG'
scene.render.image_settings.color_mode = 'RGBA'
scene.render.filepath = str(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
bpy.ops.render.render(write_still=True)
