"""The things that stand on a map, as surfaces to draw, from its client project."""
import struct
import sys
from pathlib import Path

import numpy as np

from pictures import Surface, Texture, lit

SCRIPTS = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(SCRIPTS / 'gen-data-026g'), str(SCRIPTS / 'damage-calc/assets/maps/tools')]
import bincfg  # noqa: E402
from render_topdown import SKIP, chunks, leaves, place  # noqa: E402

DIFFUSE = ('texture_diffuse', 'texture_detail_0')
# Models stand in the picture or out of it whole: those farther than this from every camera are not read.
FAR_M = 250.0


class Materials:
    """The texture of each material, and below which alpha it is not drawn."""

    def __init__(self, archive):
        self.archive, self.materials, self.textures = archive, {}, {}

    def texture(self, name):
        if name not in self.textures:
            path = f'textures/{name}.dds'
            found = None
            if self.archive.has(path):
                try:
                    found = Texture(self.archive.read(path))
                except ValueError as why:
                    print(f'{path}: {why}', file=sys.stderr)
            self.textures[name] = found
        return self.textures[name]

    def get(self, name):
        """(texture, cut); None: it is not drawn (glass, glow, decals and the like)."""
        if name not in self.materials:
            self.materials[name] = self.read(name)
        return self.materials[name]

    def read(self, name):
        path = f'material_instances/{name}.material'
        if any(word in name.lower() for word in SKIP) or not self.archive.has(path):
            return None
        values = list(leaves(bincfg.parse(self.archive.read(path))))
        said = {key.split('.')[-2]: value for key, value in values if key.endswith('.value')}
        effect = str(next((value for key, value in values if key.endswith('effect_id')), '')).lower()
        if effect.startswith('forward') or any(word in effect for word in ('decal', 'glass', 'sky', 'particle')):
            return None
        colour = next((said[slot].strip() for slot in DIFFUSE if str(said.get(slot, '')).strip()), None)
        texture = colour and self.texture(colour)
        if not texture:
            return None
        cut = float(said.get('alpha_ref', 0.5)) * 255 if said.get('use_alpha_test') else None
        return texture, cut


def _model(archive, materials, name):
    """[(corners (n, 3, 3), uv, normals, texture, cut)] of one static model, where it was made."""
    base = f'models/{name}.model/'
    if not archive.has(base + 'settings'):
        print(f'no model {name}', file=sys.stderr)
        return []
    settings = bincfg.parse(archive.read(base + 'settings'))
    out = []
    for surface in settings.get('lod_hierrarchy', {}).get('LOD0', {}).get('surfaces', []):
        path = f'{base}render/{surface}/converted_model'
        material = settings.get('material_settings', {}).get(surface, {}).get('material_name', '')
        found = materials.get(material)
        if not found or not archive.has(path):
            continue
        parts = chunks(archive.read(path))
        count = struct.unpack_from('<I', parts[3])[0]
        if not count:
            continue
        stride = (len(parts[3]) - 4) // count
        raw = np.frombuffer(parts[3], np.uint8, count * stride, 4).reshape(count, stride)
        corners = raw[:, :12].copy().view('<f4').astype(np.float64)
        uv = raw[:, 24:28].copy().view('<f2').astype(np.float64)
        indices = struct.unpack_from('<I', parts[4])[0]
        kind = '<u4' if (len(parts[4]) - 4) // max(indices, 1) == 4 else '<u2'
        triangles = np.frombuffer(parts[4], kind, indices, 4).reshape(-1, 3).astype(np.int64)
        if triangles.size and triangles.max() < count:
            out.append((corners[triangles], uv[triangles], found[0], found[1]))
    return out


def _listed(value):
    return list(value.values()) if isinstance(value, dict) else list(value)


def things(archive, project):
    """The visuals of the project's map. A name such as `level_01/day_2-mission` is a project with a part of it
    switched on (crates/map-part): what the part drops leaves, and what it adds comes after."""
    base, _, part = project.partition('-')
    loaded = bincfg.parse(archive.read(f'projects/{base}/client_project'))
    listed = _listed(loaded['render_visuals'])
    if part:
        table = loaded['srp_parts'][part]
        dropped = _listed(table.get('drop', {}).get('render_visuals', []))
        listed = [thing for thing in listed
                  if not any(all(thing.get(key) == value for key, value in matcher.items()) for matcher in dropped)]
        listed += _listed(table.get('add', {}).get('render_visuals', []))
    return listed


def surfaces(archive, materials, project, eyes):
    """The surfaces of the project `project` that can be seen from any of `eyes`, those of one texture together."""
    models, together = {}, {}
    for thing in things(archive, project):
        name = thing['lib_name']
        if name not in models:
            models[name] = _model(archive, materials, name)
        for corners, uv, texture, cut in models[name]:
            placed = place(corners.reshape(-1, 3), thing)
            low, high = placed.min(0), placed.max(0)
            away = np.linalg.norm(np.maximum(np.maximum(low - eyes, eyes - high), 0), axis=1).min()
            if away > FAR_M:
                continue
            placed = placed.reshape(-1, 3, 3)
            normals = np.cross(placed[:, 1] - placed[:, 0], placed[:, 2] - placed[:, 0])
            light = np.repeat(lit(normals)[:, None], 3, 1)
            together.setdefault((texture, cut), []).append((placed, uv, light))
    return [Surface(*(np.concatenate(column) for column in zip(*parts)), texture, cut)
            for (texture, cut), parts in together.items()]
