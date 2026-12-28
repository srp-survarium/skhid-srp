"""make_fog_pack.py STOCK_DB ORIGINAL_DB OUT: the pack v011e-radar-fog, 0.11e's atmosphere programs for exe patch
v011w_render: its additive geometry fog in 0.26g's own additive fog program, and its scattering tables,
sky, skylight, probes, SSAO, clouds, god rays, bloom, lens flares, post, aberration, temporal AA and motion blur as the twin families the patch compiles (make_mie_rayleigh_texture_v011w,
atmosphere_v011w, skylight_v011w, atmosphere_clouds_alpha_blend_v011w, atmosphere_clouds_modulate_v011w,
environment_probe_sphere_v011w, environment_probe_box_v011w, ssao_accumulation_low_v011w, ssao_accumulation_hq_v011w,
god_rays_v011w, gather_bloom_v011w, bloom_combine_v011w, lens_flares_v011w,
aberration_v011w, temporal_antialiasing_v011w, motion_blur_v011w and the plain, DOF and
textured bokeh forms of complex_post_process_blend_v011w on 0.26g's inputs, under the plain key);
its gamma copy (copy_image_v011w_026g, pow(x, 1/(2.2*gamma)) where 0.26g's copy is sRGB-like); and 0.11e's light cones: its forward_volume_cone_base for vertex inputs 1..6 (forward_volume_cone_base_v011w_<n>,
which the patch gives a marked cone material's passes) and the falloff its cones read and 0.26g has none of,
textures/fx/sphere_falloff (from ORIGINAL_DB, 0.11e's resources.db; 0.26g's effect binds it by that name);
and the rain's wet surfaces: 0.11e's wet program (wet_sufrace_normal_modify_v011w, the twin exe patch 130 compiles
in effect_wet_surface) and the three textures it reads, 0.11e's puddle rings, rain streams and flowing water normals
(textures/ported/v011w/engine/, which that twin binds; 0.26g's of the same names differ).

0.11e fogs the geometry in two passes of its effect_atmospheric_scattering: technique 6 multiplies the
frame by 1 - min(depth, D) * 0.1 / D (`atmospheric_scattering_on_geometry_mul.ps`), technique 7 adds the
in-scattered light read from the Rayleigh and Mie tables (`..._add.ps`), D the weather's
`atmosphere_inscatter_distance`. 0.26g compiles the same two techniques (3 and 4) but draws one pass of
its own (5, `..._temporary.ps`); exe patch v011w_render draws 3 and 4 on a 0.11 weather's scene.
0.26g's multiplicative program is 0.11e's with 0.26g's constant layout; its additive one is another
equation, and so are its tables and sky. This pack gives 0.26g's additive file 0.11e's program and adds
0.11e's tables and sky as new families, all compiled from source for 0.26g's layout
(srp-026g/shaders/v011w.sh build; `v011w.sh check` proves the sources are 0.11e's, byte for byte).
Nothing else draws technique 4, and only the patch's twin techniques name the new families, so no other
map changes. Needs what v011w.sh needs (Wine, fxc, dbgrab).
"""
import hashlib, json, os, subprocess, sys, tempfile
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

REPO = Path(__file__).resolve().parents[3]
SHADERS = REPO / 'srp-026g/shaders'
STOCK_DB_SHA = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
STOCK_SHA = 'd9334ae5a9c103f5a9b0569d2bb7f5d26705ce68451e02efc503b8d84a952a8a'   # 0.26g's add.ps file
DONOR_TEXTURES = {
    'textures/engine/noise_64x64.dds': 'ffb8e574b8b4529f025d9c320e27cf1bf84e7e8f0995249f72ffff09b1e739b1',
    'textures/engine/noise_64x64.options': '068bad0e3a75fd45b4185b1d38c441ebbf8e38a8580e7ea8e9aa5ac5d6980291',
    'textures/fx/sphere_falloff.dds': '7cb7da5821e77a34e0b0f579ad08c169f20a392b5459d26a154632b49ba8413f',
    'textures/fx/sphere_falloff.options': '382274d7d0b81c72a86a2a1e88d74f8c457329b92d1fa4786ef5aa3571f11d27',
    'textures/engine/rain_puddle_rings.dds': '502dfd5c4314a6105c8e572d1ccd9bf0d512fac3b1174afdf28e62e0613eb85d',
    'textures/engine/rain_puddle_rings.options': '66fcabcb8ca36c96a55dc48736c4e5704b454e27a52a90d7fb1402ecccb5004a',
    'textures/engine/rain_stream.dds': '56d8e837b754340b230b8edfca9a842e4e53121af421c4d8afdf0b903cd77b3d',
    'textures/engine/rain_stream.options': '7b2180b296626209c22535d5320dac7c503e85975437364d2482ef518e9a9e75',
    'textures/engine/water_flowing_nmap.dds': 'e4598e0c0a9251e6ac309ca5258bd47be7fce4de72b761eb1e1a35b2e4e2956f',
    'textures/engine/water_flowing_nmap.options': '4bf4c539aae9372a14c07e0a998d2ef57edd88969a45ff3226a2a632f39f2a38',
}
# Where the pack puts each: the stock last pass and wet pass still use 0.26g's on every other map.
DONOR_PATHS = {
    'textures/engine/noise_64x64.': 'textures/engine/noise_64x64_v011w.',
    'textures/engine/rain_puddle_rings.': 'textures/ported/v011w/engine/rain_puddle_rings.',
    'textures/engine/rain_stream.': 'textures/ported/v011w/engine/rain_stream.',
    'textures/engine/water_flowing_nmap.': 'textures/ported/v011w/engine/water_flowing_nmap.',
}


def main():
    stock_db, original_db, out = map(Path, sys.argv[1:4])
    assert not out.exists(), 'the output folder must be new'
    dbgrab = os.environ.get('DBGRAB', str(REPO / 'tools/re-kit/common/dbgrab/target/release/dbgrab'))
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([dbgrab, str(stock_db), 'get', 'atmospheric_scattering_on_geometry_add.ps/', f'{tmp}/stock'],
                       check=True, stdout=subprocess.DEVNULL)
        [stock] = Path(tmp, 'stock').iterdir()
        assert hashlib.sha256(stock.read_bytes()).hexdigest() == STOCK_SHA, 'not 0.26g\'s additive fog program'

        def build(*args):
            lines = subprocess.run([str(SHADERS / 'v011w.sh'), 'build', str(stock_db), f'{tmp}/built', *args],
                                   check=True, capture_output=True, text=True).stdout.split()
            return [Path(line).relative_to(f'{tmp}/built').as_posix() for line in lines]
        [path] = build()
        twins = (build('--twin', 'make_mie_rayleigh_texture', 'atmosphere', 'skylight') + build('--post-twin')
                 + build('--twin-of', 'atmosphere_clouds', 'atmosphere_clouds_alpha_blend', 'atmosphere_clouds_modulate')
                 + build('--twin-of', 'environment_probe_lighting', 'environment_probe_sphere', 'environment_probe_box')
                 + build('--twin-of', 'ssao_hemisphere_stable_radius', 'ssao_accumulation_low', 'ssao_accumulation_hq')
                 + build('--twin-of', 'god_rays', 'god_rays')
                 + build('--twin-of', 'gather_bloom', 'gather_bloom')
                 + build('--twin-of', 'bloom_combine', 'bloom_combine')
                 + build('--twin-of', 'lens_flares', 'lens_flares')
                 + build('--twin-of', 'motion_blur', 'motion_blur')
                 + build('--twin-of', 'aberration', 'aberration')
                 + build('--twin-of', 'temporal_antialiasing', 'temporal_antialiasing')
                 + build('--twin-of', 'wet_surface', 'wet_sufrace_normal_modify')
                 + build('--cone') + build('--copy'))
        for name in [path, *twins]:
            (out / 'files' / name).parent.mkdir(parents=True, exist_ok=True)
            (out / 'files' / name).write_bytes(Path(tmp, 'built', name).read_bytes())
        for name, digest in DONOR_TEXTURES.items():
            subprocess.run([dbgrab, str(original_db), 'get', name, f'{tmp}/original'], check=True, stdout=subprocess.DEVNULL)
            data = Path(tmp, 'original', name.replace('/', '__')).read_bytes()
            assert hashlib.sha256(data).hexdigest() == digest, f'not 0.11e\'s {name}'
            dest = next((name.replace(prefix, to) for prefix, to in DONOR_PATHS.items() if name.startswith(prefix)), name)
            (out / 'files' / dest).parent.mkdir(parents=True, exist_ok=True)
            (out / 'files' / dest).write_bytes(data)
            twins.append(dest)
    pack = {
        'format_version': 1, 'id': 'v011e-radar-fog', 'version': '20', 'target_build': '0.26g',
        'description': "0.11e's atmosphere for exe patch v011w_render: its additive geometry fog in 0.26g's own "
                       "additive fog program (technique 4 of effect_atmospheric_scattering, which only the patch "
                       "draws), its scattering tables, sky, skylight, probes, SSAO, clouds, god rays, bloom, lens flares, post, aberration, temporal AA and motion blur as the twin families the patch compiles, "
                       "its light cones (their program for vertex inputs 1 to 6 and textures/fx/sphere_falloff), "
                       "and its rain's wet surfaces (the wet program exe patch 130 twins and its puddle rings, rain "
                       "streams and flowing water normals)",
        'requires': [], 'base_db_sha256': STOCK_DB_SHA,
        'operations': [{'op': 'replace_file', 'path': path, 'base_sha256': STOCK_SHA}]
                      + [{'op': 'add_file', 'path': name} for name in twins],
        'server': None,
        'notes': ['Built by srp-026g/scripts/v011-weather/make_fog_pack.py: 0.11e\'s programs compiled from '
                  'srp-026g/shaders/v011w/ for 0.26g\'s layout (v011w.sh build), each after the include records '
                  'of the 0.26g blob it replaces or twins.'],
    }
    (out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(out)
    print(hashlib.sha256((out / 'pack.json').read_bytes()).hexdigest(), out)


if __name__ == '__main__':
    main()
