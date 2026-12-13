"""Render the Bundeswehr pack straight on, like the stock Paratrooper and Big backpacks."""
from math import radians
from pathlib import Path
import sys

import bpy
from mathutils import Vector

scene = bpy.context.scene
bag = scene.objects['Gebirgsrucksack • 35 L']
for obj in scene.objects:
    if obj.type == 'MESH':
        obj.hide_render = obj != bag

# Look down just two degrees so both straps sit behind the flap.
camera = scene.camera
camera.data.type = 'ORTHO'
camera.rotation_euler = (radians(88), 0, 0)
rotation = camera.rotation_euler.to_quaternion()
view = rotation.inverted().to_matrix().to_4x4() @ bag.matrix_world
points = [view @ vertex.co for vertex in bag.data.vertices]
low, high = (Vector(fn(axis) for axis in zip(*points)) for fn in (min, max))
centre = rotation @ ((high + low) / 2)
camera.location = centre + rotation @ Vector((0, 0, 2))
camera.data.ortho_scale = max((high - low).xy) * 1.05

# A small key from the upper right picks out the flap and buckles at 81 px.
# Leave the scene's rear light on the straps and keep the pockets in shadow.
for name, position, power, size in (
    ('Daylight', (1.55, -1.22, 2.38), 112, 0.4),
    ('Bounce', (-1.2, -1.1, 1.6), 17, 1.35),
    ('Edge', (-1.1, 0.24, 1.85), 71, 0.47),
):
    light = scene.objects[name]
    light.location = position
    light.rotation_euler = (centre - light.location).to_track_quat('-Z', 'Y').to_euler()
    light.data.energy = power
    light.data.size = size
scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value = 0.22
bag.active_material.node_tree.nodes['Principled BSDF'].inputs['Specular IOR Level'].default_value = 0.32
scene.view_settings.look = 'AgX - Very High Contrast'
scene.view_settings.exposure = -0.1

scene.render.film_transparent = True
scene.render.resolution_percentage = 100
scene.render.resolution_x = scene.render.resolution_y = 512
scene.cycles.samples = 32
scene.render.image_settings.file_format = 'PNG'
scene.render.image_settings.color_mode = 'RGBA'
scene.render.filepath = str(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
bpy.ops.render.render(write_still=True)
