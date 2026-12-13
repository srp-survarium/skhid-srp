"""python3 -m unittest discover -s srp-026g/scripts/weapon-camo (needs numpy and Pillow)."""
import io
import json
import os
import struct
import tempfile
import unittest

import numpy as np
from PIL import Image

import weapon_camo as w


def mesh(quads, bones=None):
    """A converted_model of 36-byte vertices (the bone after the position, the UV last) with one
    quad (two triangles) per (u0, v0, u1, v1), each quad's vertices on its bone."""
    verts, idx = [], []
    for q, (u0, v0, u1, v1) in enumerate(quads):
        n = len(verts)
        verts += [(u, v, bones[q] if bones else 0) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
        idx += [n, n + 1, n + 2, n, n + 2, n + 3]
    body = b''.join(bytes(12) + bytes([bone]) + bytes(15) + struct.pack('<2f', u, v) for u, v, bone in verts)
    out = struct.pack('<III', 3, 4 + len(body), len(verts)) + body
    return out + struct.pack('<III', 4, 4 + 2 * len(idx), len(idx)) + struct.pack('<%dH' % len(idx), *idx)


def corners(quads):
    if not quads:
        return np.zeros((0, 3, 2))
    uv, tris, _ = w.mesh(mesh(quads))
    return uv[tris]


class Test(unittest.TestCase):
    def test_dds_is_the_stock_layout_and_decodes(self):
        img = np.zeros((64, 64, 3), np.float32)
        img[:, :32] = (1, 0.5, 0)
        img[:, 32:] = (0, 1, 0.5)
        blob = w.dds_dxt1(img)
        flags, h, wd, linear, _, mips = struct.unpack_from('<6I', blob, 8)
        self.assertEqual((flags, h, wd, mips), (0xA100F, 64, 64, 5))
        self.assertEqual(linear, len(blob) - 128)          # the bytes after the header, one spare
        back = np.asarray(Image.open(io.BytesIO(blob)).convert('RGB'), np.float32) / 255
        self.assertLess(np.abs(back - img).max(), 0.05)

    def test_a_texel_a_painted_triangle_covers_is_painted(self):
        used = w.raster([(w.PAINTED, corners([(0.1, 0.1, 0.9, 0.5)])), (w.BARE, corners([(0.1, 0.4, 0.9, 0.9)]))], (64, 64))
        self.assertTrue((used[10, 8:56] == w.PAINTED).all() and (used[28, 8:56] == w.PAINTED).all())
        self.assertTrue((used[50, 8:56] == w.BARE).all() and not used[61].any())
        self.assertFalse(w.raster([], (64, 64)).any())

    def test_a_cartridges_texels_stay_bare_under_a_painted_triangle(self):
        # the rounds seen in a magazine are on the magazine's bone, drawn with a cartridge's texels
        used = w.raster([(w.CARTRIDGE, corners([(0.2, 0.2, 0.4, 0.4)])), (w.PAINTED, corners([(0.1, 0.1, 0.9, 0.9)]))], (64, 64))
        self.assertEqual((used[19, 19], used[40, 40]), (w.CARTRIDGE, w.PAINTED))
        self.assertFalse(w.spread(used, 6)[19, 19])

    def test_a_part_whole_uvs_away_lands_where_it_samples(self):
        used = w.raster([(w.PAINTED, corners([(-5.8, 10.1, -5.6, 10.5)]))], (64, 64))   # the TOZ-66 lays parts out so
        self.assertTrue(used[19, 19] and not used[40, 40])     # u 0.2..0.4, v 0.1..0.5

    def test_a_strip_tiling_past_the_texture_takes_no_parts_texels(self):
        used = w.raster([(w.PAINTED, corners([(0, 0.1, 3, 0.5)])), (w.BARE, corners([(0.5, 0.1, 0.9, 0.5)]))], (64, 64))
        self.assertTrue((used[10, :30] == w.PAINTED).all() and (used[10, 34:56] == w.BARE).all())

    def test_paint_spreads_into_unused_texels_not_onto_a_bare_part(self):
        used = w.raster([(w.PAINTED, corners([(0.25, 0.1, 0.5, 0.9)])), (w.BARE, corners([(0.5 + 3 / 64, 0.1, 0.75, 0.9)]))], (64, 64))
        paint = w.spread(used, 6)
        self.assertTrue(paint[30, 10:35].all() and not paint[30, 35:].any() and not paint[30, :9].any())
        a = w.aoac(np.full((64, 64, 3), 0.3, np.float32), used)
        self.assertTrue(np.allclose(a[30, 40:, 1], 1) and np.allclose(a[30, 40:, 2], 0.5) and np.allclose(a[30, 40:, 0], 1))
        self.assertTrue(np.allclose(a[30, 14:30, 1], 0, atol=0.01))

    def test_cartridges_are_the_triangles_on_their_bones(self):
        names = ['wpn', 'offset', 'zatvor', 'magazin', 'patron', 'bn_patron03', 'patron_lenta2', 'bn_patrontazh']
        pose = struct.pack('<H', len(names)) + b''.join(n.encode() + b'\0' + bytes(36) for n in names)
        self.assertEqual(w.bone_names(pose), names)
        uv, tris, bone = w.mesh(mesh([(0, 0, 1, 1)] * 8, bones=list(range(8))))
        self.assertEqual(w.cartridge_triangles(tris, bone, names).reshape(8, 2)[:, 0].tolist(),
                         [False, False, False, False, True, True, True, False])

    def test_a_bodys_surface_is_of_the_module_with_the_longest_name(self):
        with tempfile.TemporaryDirectory() as d:
            for model in ('muzzlebrakes/ak74_m24x15_muzzlebrake.model', 'forends_handguards/ak74_plastic_forend.model',
                          'assault/ak74.model'):
                os.makedirs(os.path.join(d, 'overlay', w.MODULES, model))
            json.dump({'guns': {'ak_74m': {'model': 'weapons/a', 'bare': 'weapons/a_bare'},
                                'ak_74m_paint': {'model': 'weapons/p', 'bare': 'weapons/p_bare'}},
                       'items': {'ak_74m': [1, 'ak_74m']}, 'paints': {'camo_own_ak_74m_paint': [2, 'ak_74m_paint']}},
                      open(os.path.join(d, 'modules-069d.json'), 'w'))
            bundle = w.Bundle(d, None)
            self.assertEqual(bundle.guns, [('weapons/a', 'weapons/a_bare')])
            self.assertEqual(bundle.module_kind('ak74_plastic_forend_ak_74m_stock_plastic_s'), w.FORENDS)
            self.assertEqual(bundle.module_kind('ak74_m24x15_muzzlebrake_ak_74m_s'), 'muzzlebrakes')
            self.assertIsNone(bundle.module_kind('ak_74m_s'))


if __name__ == '__main__':
    unittest.main()
