"""A small textured renderer in numpy, without a window or a GPU: triangles of textured surfaces seen by one camera."""
import math
import struct

import numpy as np
from PIL import Image

NEAR_M = 0.1
# Textures are read from the first mip that is no wider than this.
TEXTURE_AT_MOST = 512
# Pixels of triangles' boxes worked on at a time.
PORTION = 2_000_000
SUN = np.array([-0.45, 0.75, 0.48])
SUN = SUN / np.linalg.norm(SUN)
SKY_HIGH, SKY_LOW = np.array([128.0, 142.0, 158.0]), np.array([176.0, 180.0, 180.0])
FOG_FROM_M, FOG_ALL_M = 60.0, 500.0


def _blocks(data, width, height, kind):
    """One mip of a DXT1, DXT3 or DXT5 picture as RGBA bytes."""
    wide, high = max(1, (width + 3) // 4), max(1, (height + 3) // 4)
    step = 8 if kind == b'DXT1' else 16
    blocks = np.frombuffer(data, np.uint8, wide * high * step).reshape(-1, step)
    colour = blocks[:, step - 8:]
    first = colour[:, 0].astype(np.int32) | colour[:, 1].astype(np.int32) << 8
    second = colour[:, 2].astype(np.int32) | colour[:, 3].astype(np.int32) << 8

    def rgb(value):
        return np.stack([(value >> 11 & 31) * 255 / 31, (value >> 5 & 63) * 255 / 63, (value & 31) * 255 / 31], 1)

    a, b = rgb(first), rgb(second)
    four = (first > second)[:, None] | (kind != b'DXT1')
    palette = np.stack([a, b, np.where(four, (2 * a + b) / 3, (a + b) / 2), np.where(four, (a + 2 * b) / 3, 0)], 1)
    bits = colour[:, 4:8].copy().view('<u4')[:, 0]
    index = (bits[:, None] >> (2 * np.arange(16, dtype=np.uint32))) & 3
    out = np.empty((len(blocks), 16, 4), np.float32)
    rows = np.arange(len(blocks))[:, None]
    out[..., :3] = palette[rows, index]
    out[..., 3] = 255
    if kind == b'DXT5':
        low, top = blocks[:, 0].astype(float), blocks[:, 1].astype(float)
        steps = [low, top]
        for k in range(1, 7):
            six = ((5 - k) * low + k * top) / 5 if k < 5 else np.full_like(low, 0 if k == 5 else 255)
            steps.append(np.where(low > top, ((7 - k) * low + k * top) / 7, six))
        six_bytes = np.zeros((len(blocks), 8), np.uint8)
        six_bytes[:, :6] = blocks[:, 2:8]
        alpha = six_bytes.view('<u8')[:, 0]
        out[..., 3] = np.stack(steps, 1)[rows, ((alpha[:, None] >> (3 * np.arange(16, dtype=np.uint64))) & 7).astype(int)]
    elif kind == b'DXT3':
        alpha = blocks[:, :8].copy().view('<u8')[:, 0]
        out[..., 3] = ((alpha[:, None] >> (4 * np.arange(16, dtype=np.uint64))) & 15) * 17
    elif kind == b'DXT1':
        out[..., 3] = np.where(four | (index != 3), 255, 0)
    image = out.reshape(high, wide, 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(high * 4, wide * 4, 4)
    return np.rint(image[:height, :width]).astype(np.uint8)


class Texture:
    def __init__(self, data):
        height, width = struct.unpack_from('<II', data, 12)
        count = max(1, struct.unpack_from('<I', data, 28)[0])
        kind = data[84:88]
        if kind not in (b'DXT1', b'DXT3', b'DXT5'):
            raise ValueError(f'a picture of kind {kind}')
        self.levels, at = [], 128
        for level in range(count):
            size = max(1, (width + 3) // 4) * max(1, (height + 3) // 4) * (8 if kind == b'DXT1' else 16)
            if max(width, height) <= TEXTURE_AT_MOST or level == count - 1:
                self.levels.append(_blocks(data[at:at + size], width, height, kind))
            at += size
            width, height = max(1, width // 2), max(1, height // 2)

    def sample(self, uv, texels_a_pixel):
        """RGBA at `uv`, where a pixel covers so many texels of the first level."""
        out = np.empty((len(uv), 4), np.float32)
        level = np.log2(np.maximum(texels_a_pixel, 1))
        level = np.clip(np.round(level), 0, len(self.levels) - 1).astype(np.int8)
        for one in np.unique(level):
            here = level == one
            image = self.levels[one]
            height, width = image.shape[:2]
            x, y = uv[here, 0] * width - 0.5, uv[here, 1] * height - 0.5
            x0, y0 = np.floor(x).astype(np.int32), np.floor(y).astype(np.int32)
            fx, fy = (x - x0)[:, None], (y - y0)[:, None]
            at = lambda a, b: image[b % height, a % width]
            top = at(x0, y0) * (1 - fx) + at(x0 + 1, y0) * fx
            low = at(x0, y0 + 1) * (1 - fx) + at(x0 + 1, y0 + 1) * fx
            out[here] = top * (1 - fy) + low * fy
        return out


class Surface:
    """Triangles that show one texture: corners (n, 3, 3), their uv (n, 3, 2) and light (n, 3), and below which
    alpha nothing is drawn (None: all of it is)."""

    def __init__(self, corners, uv, light, texture, cut=None):
        self.corners, self.uv, self.light, self.texture, self.cut = corners, uv, light, texture, cut


def lit(normals):
    """The light of surfaces with these normals, 0 to about 1. Either side of a thin thing is lit alike."""
    normals = normals / np.maximum(np.linalg.norm(normals, axis=-1, keepdims=True), 1e-12)
    return 0.55 + 0.12 * np.abs(normals[..., 1]) + 0.45 * np.abs(normals @ SUN)


class Camera:
    """A camera at `eye` that looks along `forward` with a level horizon; `fov` is the angle of the picture's height."""

    def __init__(self, eye, forward, fov, width, height):
        self.eye = np.array(eye, float)
        ahead = np.array(forward, float)
        ahead /= np.linalg.norm(ahead)
        right = np.array([ahead[2], 0.0, -ahead[0]])
        right /= max(np.linalg.norm(right), 1e-9)
        self.turn = np.array([right, np.cross(ahead, right), ahead])
        self.width, self.height = width, height
        self.focal = height / 2 / math.tan(math.radians(fov) / 2)

    def seen(self, surface):
        """The surface's triangles before the near plane, in the camera's frame, with their uv and light; those that
        cross the plane are cut at it."""
        corners = (surface.corners - self.eye) @ self.turn.T
        z = corners[..., 2]
        reach_x = self.width / 2 / self.focal
        reach_y = self.height / 2 / self.focal
        x, y = corners[..., 0], corners[..., 1]
        outside = ((z < NEAR_M).all(1) | (x < -z * reach_x).all(1) | (x > z * reach_x).all(1)
                   | (y < -z * reach_y).all(1) | (y > z * reach_y).all(1))
        keep = ~outside
        corners, z = corners[keep], z[keep]
        data = np.concatenate([corners, surface.uv[keep], surface.light[keep][..., None]], 2)
        ahead = z >= NEAR_M
        whole = ahead.all(1)
        parts = [data[whole]]
        for triangle, is_ahead in zip(data[~whole], ahead[~whole]):
            ring = []
            for at in range(3):
                here, after = triangle[at], triangle[(at + 1) % 3]
                if is_ahead[at]:
                    ring.append(here)
                if is_ahead[at] != is_ahead[(at + 1) % 3]:
                    share = (NEAR_M - here[2]) / (after[2] - here[2])
                    ring.append(here + (after - here) * share)
            parts.extend(np.array([[ring[0], ring[k], ring[k + 1]]]) for k in range(1, len(ring) - 1))
        return np.concatenate(parts) if parts else data

    def on_screen(self, corners):
        x = corners[..., 0] / corners[..., 2] * self.focal + self.width / 2
        y = self.height / 2 - corners[..., 1] / corners[..., 2] * self.focal
        return np.stack([x, y], -1)


def _samples(width, points, boxes):
    """For each triangle of `points` (n, 3, 2) the pixels of its box that it covers: pixel, triangle, two weights."""
    low, size = boxes
    counts = size[:, 0] * size[:, 1]
    triangle = np.repeat(np.arange(len(points), dtype=np.int32), counts)
    nth = np.arange(len(triangle)) - np.repeat(np.cumsum(counts) - counts, counts)
    wide = size[triangle, 0]
    x = low[triangle, 0] + nth % wide
    y = low[triangle, 1] + nth // wide
    p = points[triangle]
    px, py = x + 0.5 - p[:, 2, 0], y + 0.5 - p[:, 2, 1]
    a, b = p[:, 0] - p[:, 2], p[:, 1] - p[:, 2]
    area = a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
    u = (px * b[:, 1] - py * b[:, 0]) / area
    v = (py * a[:, 0] - px * a[:, 1]) / area
    inside = (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
    return (y * width + x)[inside], triangle[inside], u[inside], v[inside]


def draw(camera, surfaces):
    """The picture of these surfaces, over a plain sky."""
    width, height = camera.width, camera.height
    depth = np.full(width * height, np.inf)
    colour = np.empty((width * height, 3), np.float32)
    colour[:] = np.repeat(np.linspace(0, 1, height)[:, None], width, 0).reshape(-1, 1) * (SKY_LOW - SKY_HIGH) + SKY_HIGH
    for surface in surfaces:
        data = camera.seen(surface)
        if not len(data):
            continue
        points = camera.on_screen(data[..., :3])
        low = np.clip(np.floor(points.min(1)), 0, [width, height]).astype(np.int64)
        high = np.clip(np.ceil(points.max(1)), 0, [width, height]).astype(np.int64)
        size = high - low
        a, b = points[:, 0] - points[:, 2], points[:, 1] - points[:, 2]
        area = np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0])
        keep = (size > 0).all(1) & (area > 1e-9)
        data, points, low, size, area = data[keep], points[keep], low[keep], size[keep], area[keep]
        if not len(data):
            continue
        texels = None
        if surface.texture:
            tall, wide = surface.texture.levels[0].shape[:2]
            a, b = (data[:, 0, 3:5] - data[:, 2, 3:5]) * [wide, tall], (data[:, 1, 3:5] - data[:, 2, 3:5]) * [wide, tall]
            texels = np.sqrt(np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]) / area)
        portion = np.cumsum(size[:, 0] * size[:, 1]) // PORTION
        for one in np.unique(portion):
            here = np.nonzero(portion == one)[0]
            pixel, triangle, u, v = _samples(width, points[here], (low[here], size[here]))
            if not len(pixel):
                continue
            triangle = here[triangle]
            z = data[triangle, :, 2]
            w = 1 - u - v
            far = 1 / (u / z[:, 0] + v / z[:, 1] + w / z[:, 2])
            near_enough = far < depth[pixel]
            pixel, triangle, u, v, w, far, z = (q[near_enough] for q in (pixel, triangle, u, v, w, far, z))
            weights = np.stack([u / z[:, 0], v / z[:, 1], w / z[:, 2]], 1) * far[:, None]
            if surface.cut is not None and surface.texture:
                uv = (data[triangle, :, 3:5] * weights[..., None]).sum(1)
                solid = surface.texture.sample(uv, texels[triangle])[:, 3] >= surface.cut
                pixel, triangle, far, weights = pixel[solid], triangle[solid], far[solid], weights[solid]
            order = np.lexsort((far, pixel))
            first = np.ones(len(order), bool)
            first[1:] = pixel[order][1:] != pixel[order][:-1]
            order = order[first]
            pixel, triangle, far, weights = pixel[order], triangle[order], far[order], weights[order]
            depth[pixel] = far
            light = (data[triangle, :, 5] * weights).sum(1)
            if surface.texture:
                uv = (data[triangle, :, 3:5] * weights[..., None]).sum(1)
                base = surface.texture.sample(uv, texels[triangle])[:, :3]
            else:
                base = np.full((len(pixel), 3), 128.0)
            colour[pixel] = base * light[:, None]
    fog = np.clip((depth - FOG_FROM_M) / (FOG_ALL_M - FOG_FROM_M), 0, 0.85)
    fog[~np.isfinite(depth)] = 0
    colour += (SKY_LOW - colour) * fog[:, None].astype(np.float32)
    return Image.fromarray(np.clip(colour, 0, 255).astype(np.uint8).reshape(height, width, 3))
