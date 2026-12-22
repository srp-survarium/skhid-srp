#!/usr/bin/env python3
"""Patch 350 (v011w_render): the ported 0.11 weathers render their atmosphere the 0.11 way
(srp-026g/docs/notes/v011-weather.md, README "The 0.11 weathers' fog").

    python check_v011w_render_026g.py <original survarium.exe> [--bloom]

--bloom runs only the bloom stage, also with the optional wide pyramid enabled at startup.

Runs the game's own code in the original exe and in the patched one (Unicorn), with
stage_atmosphere::execute's engine calls stubbed and recorded (res_effect::apply_pass,
backend::set_ps_constant, renderer_context::get_rt, stage_atmosphere::fill_surfaces,
environment_sun_direction):

- the geometry stage's fog (0x1A50E4 to apply_pass at 0x1A50FA): technique 5, as the original,
  before any project, with a project without the key, on the lobby's scene, and after the marked
  project's removal or destruction; 3 on the marked project's own scene;
- after its apply_pass (0x1A50FF to past the s_eye_ray_corner set at 0x1A5111): the original's one
  constant; on the marked scene the inscatter host first, (the project's distance, 1, 0, 0);
- the god rays' entry (0x1A5520): the original's body at once; in the geometry stage after a
  multiplicative pass, first the additive pass: apply_pass with technique 4, then
  to_sun_direction_parameter (the geometry pass keeps 0.11e's zenith vector),
  inscatter_parameters and s_eye_ray_corner (the context's +53A8h), get_rt(37h) and fill_surfaces
  with that target, no secondary and the flag 1 (as execute's 0x1A5111..0x1A512E); once: the next
  god rays without a new multiplicative pass draw nothing more; the sky stage's never; the body
  then runs as the original's, but for the sky stage on the marked scene with 0.11e's post, which
  returns at once (no mask, rays or apply: 0.11e draws its rays once a frame).
- effect_god_rays::compile (0x1D2A40), building and caching, twice each: techniques 0..2 the original's,
  3..5 their twins, 4 with ps god_rays_v011w; the god-rays pass's rays (0x1A55C7 to apply_pass at
  0x1A55D4): technique 1 before a marked project, on the lobby's scene, after the removal and for a
  profile without 0.11e's post, 4 on the marked scene with it; its apply over the frame (0x1A56EC):
  drawn (technique 2 at apply_pass 0x1A56F9) but on the marked scene with 0.11e's post, where it goes to
  the pass's end (0x1A5751), the stack as at the site.
- effect_atmospheric_scattering::compile (0x1D21F0), building and caching, twice each: the original's six
  techniques, then the six again, 6 and 7 with the pixel shaders make_mie_rayleigh_texture_v011w and
  atmosphere_v011w (all else as 0 and 1), 8..11 as 2..5;
- the sky stage's tables (0x1A4300's decision, run to its setne at 0x1A430F; 0x1A441D's apply, to its
  call at 0x1A4422) and sky (0x1A459D, to apply_pass at 0x1A45AA): the original's everywhere before a
  marked project and on the lobby's scene; on the marked scene technique 6 for the tables and 7 for the
  sky, and the tables remade (the decision's CL 1 though the ids are equal) whenever a frame's look is
  not the one they were made with, and not otherwise.
- effect_material_base::compile_begin (0x1CD0B0) to its begin_pass (0x1CD1BC), with patch 130's grass
  case on the same site: a pass of forward_volume_cone_base whose material config has srp_cone_v011w, at
  vertex input 1..6, begins with forward_volume_cone_base_v011w_<input>; every other family, input or
  config the original's PS; the VS and the configuration as the original's.
- effect_copy_image::compile (0x1D5130), building and caching, twice each: techniques 0..1 the original's,
  2..3 their twins, 2 with ps copy_image_v011w_026g; stage_postprocess::execute's gamma copy (0x1B2DA5 to
  apply_pass at 0x1B2DB5): technique 0 before a marked project, on the lobby's scene, after the removal and
  for a profile without 0.11e's post; 2 on the marked scene with it.
"""
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base
import check_rain_v021d_026g as rig
from check_rain_v021d_026g import (Machine, set_project, insert, remove, destroy, compile_stubs, run_compile, HEAP, RET,
                                   PROJECT, GAME_SCENE, RENDER_SCENE, LOBBY_SCENE, CONTEXT, VIEW, ATMOSPHERE)

EFFECT = HEAP + 0x380000
HOSTS = {"to_sun": HEAP + 0x390000, "inscatter": HEAP + 0x390100, "eye_ray": HEAP + 0x390200}
BACKEND, BACKEND_SLOT = HEAP + 0x3A0000, 0x2260490
TARGET = HEAP + 0x3B0000
APPLY_PASS, SET_PS_CONSTANT, GET_RT, FILL, SUN = 0x3D7230, 0x132A90, 0x11C1D0, 0x1A3690, 0x34E020
SUN_DIRECTION = (0.25, -0.5, 0.8)
EYE_RAY = (0.7, 0.4, 1.0)


def stubs(m, hosts=HOSTS):
    def constant(esp):
        host = m.emu.reg_read(UC_X86_REG_EAX)
        name = next((n for n, at in hosts.items() if at == host), hex(host))
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.r(esp + 4), 16)))
        return 4, ("constant", name, m.emu.reg_read(UC_X86_REG_EDI) == BACKEND, tuple(round(x, 5) for x in data))

    def get_rt(esp):
        m.w(m.emu.reg_read(UC_X86_REG_EAX), TARGET)
        return 4, ("get_rt", m.r(esp + 4) == CONTEXT, m.emu.reg_read(UC_X86_REG_ECX))

    m.stubs = {
        APPLY_PASS: lambda esp: (0, ("apply_pass", m.emu.reg_read(UC_X86_REG_EAX) == EFFECT, m.r(EFFECT + 0x5620))),
        SET_PS_CONSTANT: constant,
        GET_RT: get_rt,
        FILL: lambda esp: (16, ("fill", m.r(esp + 4) == ATMOSPHERE, m.r(esp + 8) == TARGET, m.r(esp + 12), m.r(esp + 16))),
    }


def stage(m, drawn, mode):
    m.w(ATMOSPHERE + 4, CONTEXT)
    m.w(ATMOSPHERE + 0x50, EFFECT)
    m.w(ATMOSPHERE + 0x6C, HOSTS["to_sun"])
    m.w(ATMOSPHERE + 0xA4, HOSTS["inscatter"])
    m.w(ATMOSPHERE + 0xA8, HOSTS["eye_ray"])
    m.w(ATMOSPHERE + 0xAC, mode)
    m.w(CONTEXT + 0x416C, drawn)
    m.w(CONTEXT + 0x4170, VIEW)
    m.emu.mem_write(CONTEXT + 0x53A8, struct.pack("<3f", *EYE_RAY))
    m.w(BACKEND_SLOT, BACKEND)


def fog(m, drawn):
    """The geometry fog's technique, then the constants set after its apply_pass."""
    stage(m, drawn, 1)
    m.w(EFFECT + 0x5620, 0)
    m.run(0x1A50E4, {0x1A50FA}, regs={UC_X86_REG_EBP: ATMOSPHERE})
    technique = m.r(EFFECT + 0x5620)
    m.events = []
    m.run(0x1A50FF, {0x1A5111}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_ESI: CONTEXT + 0x53A8})
    events, m.events = m.events, None
    return technique, events


def god_rays(m, drawn, mode):
    stage(m, drawn, mode)
    m.events = []
    where = rig.god_rays(m, drawn, mode)
    events, m.events = m.events, None
    return where, events


ORIGINAL_CONSTANTS = [("constant", "eye_ray", True, (0.7, 0.4, 1.0, 0.0))]

# A weather's profile as the edit list v011w-renderer-1.json writes it (the evening's tone values).
FILMIC = {"shoulder_strength": 0.05, "linear_strength": 7, "linear_angle": 0.3, "toe_strength": 6.2,
          "toe_numerator": 2, "toe_denominator": 0.02, "linear_white": 10000, "dark_desaturation_limit": 4.5}
PACKED = ((0.05, 7.0, 0.3, 6.2), (2.0, 0.02, 10000.0, 4.5))


def profile(distance):
    return {"inscatter_distance": distance, **FILMIC}


def add_pass(distance):
    to_sun = (0.0, 1.0, 0.0, 1.0)
    return [("apply_pass", True, 4), ("constant", "to_sun", True, to_sun),
            ("constant", "inscatter", True, (distance, 1.0, 0.0, 0.0)), ("constant", "eye_ray", True, EYE_RAY + (0.0,)),
            ("get_rt", True, 0x37), ("fill", True, True, 0, 1)]


def native(m, label):
    for drawn in (RENDER_SCENE, LOBBY_SCENE):
        assert fog(m, drawn) == (5, ORIGINAL_CONSTANTS), (label, hex(drawn), fog(m, drawn))
        for mode in (0, 1):
            assert god_rays(m, drawn, mode) == ("drawn", []), (label, hex(drawn), mode)


def check(stock, patched):
    for m in (stock, patched):
        stubs(m)
    native(stock, "the original")
    native(patched, "before any project")
    patched.w(GAME_SCENE + 4, RENDER_SCENE)               # the game scene's render scene (project.render_scene)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v021d": False})
    insert(patched, PROJECT)
    native(patched, "a project without the key")
    remove(patched, PROJECT)
    for distance, gone in ((200, remove), (300.0, destroy)):
        set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(distance)})
        insert(patched, PROJECT)
        assert fog(patched, LOBBY_SCENE) == (5, ORIGINAL_CONSTANTS), "the lobby's scene"
        assert god_rays(patched, LOBBY_SCENE, 1) == ("drawn", []), "the lobby's god rays"
        technique, events = fog(patched, RENDER_SCENE)
        assert technique == 3, technique
        assert events == [("constant", "inscatter", True, (float(distance), 1.0, 0.0, 0.0))] + ORIGINAL_CONSTANTS, events
        assert god_rays(patched, RENDER_SCENE, 0) == ("returned", []), "the sky stage draws no fog and no rays"
        assert god_rays(patched, RENDER_SCENE, 1) == ("drawn", add_pass(float(distance))), god_rays
        assert god_rays(patched, RENDER_SCENE, 1) == ("drawn", []), "the additive pass once"
        gone(patched, PROJECT)
        native(patched, "after the project's " + gone.__name__)
    print("  ok the geometry fog: technique 5 and the original's constants before a marked project, without the"
          " key, on the lobby's scene and after its removal or destruction; on the marked scene technique 3, its"
          " inscatter_parameters (200 and 300 m), then once, at the geometry stage's god rays, technique 4 with"
          " to_sun_direction_parameter, inscatter_parameters, s_eye_ray_corner, target 37h and fill_surfaces;"
          " the god rays' body after it as the original's")


# -- the scattering tables and the sky ----------------------------------------------------------------------

TARGETS_ID = 0x5150
FLAGS = HEAP + 0x3C0000                     # execute's [ebp+8]: its +18h and +19h the remake flags (0)


def check_probes(stock, patched):
    """Compile both probe shapes and drive the real loop hooks through a scene change."""
    for m in (stock, patched):
        compile_stubs(m)
    for start, shape, first in ((0x18C3B0, "sphere", 2), (0x18C7C0, "box", 8)):
        shader = f"environment_probe_{shape}_v011w"
        for caching in (0, 1):
            native = run_compile(stock, start, caching)
            assert len(native) == 2
            for _ in range(2):
                compiled = run_compile(patched, start, caching)
                assert len(compiled) == first + 2 and compiled[:2] == native
                for side in range(2):
                    expected = [(*e[:4], shader, e[5]) if e[0] == "begin_pass" else e for e in native[side]]
                    assert compiled[first + side] == expected, (shape, caching, side)
    for m in (stock, patched):
        m.stubs = {}

    m = patched
    draw, slot, probe = HEAP + 0x392000, HEAP + 0x393000, HEAP + 0x394000
    m.w(draw + 8, ATMOSPHERE)
    m.w(ATMOSPHERE + 4, CONTEXT)
    m.w(slot, probe)
    m.w(GAME_SCENE + 4, RENDER_SCENE)
    frame = bytearray(0x68)
    for offset, value in ((0x10, probe), (0x28, slot), (0x44, VIEW), (0x64, slot + 4)):
        struct.pack_into("<I", frame, offset, value)
    frame = bytes(frame)

    def verify(scene, sphere, box):
        m.w(CONTEXT + 0x416C, scene)
        for index, first in ((1, sphere), (9, box)):
            m.run(0x180B94, {0x180B9E}, regs={UC_X86_REG_EBP: draw, UC_X86_REG_EAX: slot}, frame=frame)
            for side in range(2):
                m.run(0x181109, {0x18110F}, regs={UC_X86_REG_EBP: draw, UC_X86_REG_EAX: EFFECT,
                                                 UC_X86_REG_ECX: side, UC_X86_REG_EDX: index}, frame=frame)
                assert m.r(EFFECT + 0x5620) == first + side
            m.run(0x181639, {0x181641}, regs={UC_X86_REG_EBP: draw}, frame=frame)

    verify(RENDER_SCENE, 0, 0)
    for gone in (remove, destroy):
        set_project(m, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
        insert(m, PROJECT)
        verify(RENDER_SCENE, 2, 8)
        verify(LOBBY_SCENE, 0, 0)
        verify(RENDER_SCENE, 2, 8)
        gone(m, PROJECT)
        verify(RENDER_SCENE, 0, 0)
    print("  ok alpha probe compiles and both passes for spheres and boxes, lobby, removal and destruction")


def check_composition(stock, patched):
    """Run each composition compiler and switch scenes on the same effect."""
    def variant(events, family):
        for event in events:
            if event[0] == "begin_pass":
                assert event[4] == "composition"
                yield (*event[:4], family, event[5])
            elif (event[0] == "set_texture" and event[2] == "t_sun_shadow_and_scattering"
                  and family == "composition_v044a"):
                yield (*event[:2], "t_sun_shadow", *event[3:])
            else:
                yield event

    def draw(m, scene):
        m.w(ATMOSPHERE + 4, CONTEXT)
        m.w(CONTEXT + 0x416C, scene)
        m.run(0x1A85B4, {0x1A85BE}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EAX: EFFECT})
        return m.r(EFFECT + 0x5620)

    for m in (stock, patched):
        compile_stubs(m)
    for effect in range(8):
        start = 0x1A9330 + 0x2A0 * effect
        for caching in (0, 1):
            native, = run_compile(stock, start, caching)
            expected = [native, list(variant(native, "composition_v044a")), list(variant(native, "composition_v011w"))]
            assert run_compile(patched, start, caching) == expected, (hex(start), caching)
    for m in (stock, patched):
        m.stubs = {}
        assert draw(m, RENDER_SCENE) == 0

    names = ("direct_translucency_color", "sun_dir_vs_normal_factor", "translucency_power",
             "rain_shadow_diffuse_multiplier")
    hosts = {name: HEAP + 0x390000 + 0x100 * i for i, name in enumerate(names)}
    m = patched
    stubs(m, hosts)
    string = HEAP + 0x390400

    def create(esp):
        m.w(string, 0)
        m.w(string + 4, m.r(esp + 4))
        m.emu.reg_write(UC_X86_REG_EAX, string)
        return 4, None

    def assign(esp):
        assert m.emu.reg_read(UC_X86_REG_EAX) == string
        m.w(m.emu.reg_read(UC_X86_REG_EDI), string)
        m.w(string, 1)
        return 0, None

    def register(esp):
        assert m.emu.reg_read(UC_X86_REG_EAX) == BACKEND
        assert m.r(m.r(esp + 4)) == string and m.r(esp + 8) == 0
        name = m.text(m.r(string + 4))
        m.emu.reg_write(UC_X86_REG_EAX, hosts[name])
        return 8, ("host", name)

    m.stubs.update({0xE0B50: create, 0x11170: assign, 0x3C8BC0: register, 0xE0AE0: lambda esp: (4, None)})
    m.w(BACKEND_SLOT, BACKEND)
    m.w(CONTEXT + 0x4170, VIEW)
    m.events = []
    m.run(0x1A77B7, {0x1A77BD}, regs={UC_X86_REG_ESI: ATMOSPHERE}, frame=bytes(16))
    assert m.events == [("host", name) for name in names], m.events

    def frame(scene, technique, sun):
        assert draw(m, scene) == technique
        m.emu.mem_write(VIEW + 0x118 + 0x48, struct.pack("<4f", sun[3], *sun[:3]))
        m.events = []
        m.run(0x1A85D6, {0x1A85DC}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EDI: BACKEND},
              frame=bytes(32))
        expected = {0: [], 1: [(1, 1, 1, 1), (1, 0, 0, 0), (1, 0, 0, 0), (0.85, 0, 0, 0)], 2: [sun]}
        assert m.events == [("constant", n, True, v) for n, v in zip(names, expected[technique])], m.events
        m.events = None

    m.w(GAME_SCENE + 4, RENDER_SCENE)
    london = dict(direct_translucency_r=1, direct_translucency_g=1, direct_translucency_b=1,
                  direct_translucency_intensity=1, sun_dir_vs_normal_factor=1, translucency_power=1,
                  rain_shadow_diffuse_multiplier=0.85)
    for root, technique, gone in (({"srp_renderer_v011w": profile(200)}, 2, remove),
                                  ({"srp_composition_v044a": london}, 1, remove),
                                  ({"srp_renderer_v011w": profile(300)}, 2, destroy)):
        set_project(patched, PROJECT, GAME_SCENE, root)
        insert(patched, PROJECT)
        frame(RENDER_SCENE, technique, (0.9, 0.3, 0.1, 0.75))
        frame(LOBBY_SCENE, 0, (1, 1, 1, 1))
        frame(RENDER_SCENE, technique, (0.4, 0.5, 0.7, 0))
        gone(patched, PROJECT)
        frame(RENDER_SCENE, 0, (0.3, 0.3, 0.3, 1))
    print("  ok all eight composition effects, building and caching, and Vostok, London and lobby scene switches")


def check_compile(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1D21F0, caching)
        pss = [next(e[4] for e in t if e[0] == "begin_pass") for t in native]
        assert pss[:2] == ["make_mie_rayleigh_texture", "atmosphere"] and len(native) == 6, pss
        for _ in range(2):
            ours = run_compile(patched, 0x1D21F0, caching)
            assert len(ours) == 12 and ours[:6] == native, len(ours)
            for twin, original, ps in ((6, 0, "make_mie_rayleigh_texture_v011w"), (7, 1, "atmosphere_v011w")):
                want = [("begin_pass", e[1], e[2], e[3], ps, e[5]) if e[0] == "begin_pass" else e for e in native[original]]
                assert ours[twin] == want, (twin, ours[twin][:2], want[:2])
            assert ours[8:] == native[2:], "2..5 again, unchanged"
        print(f"  ok effect_atmospheric_scattering::compile ({'caching' if caching else 'building'}): techniques 0..5"
              " the original's, 6..11 the six again, 6 with ps make_mie_rayleigh_texture_v011w and 7 with"
              " atmosphere_v011w, the same at a second compile")
    for m in (stock, patched):
        m.stubs = {}


def sky_stage(m, drawn):
    m.w(ATMOSPHERE + 4, CONTEXT)
    m.w(ATMOSPHERE + 0x50, EFFECT)
    m.w(ATMOSPHERE + 0xAC, 0)
    m.w(CONTEXT + 0x416C, drawn)
    m.w(CONTEXT + 0x4170, VIEW)
    m.emu.mem_write(FLAGS, bytes(0x40))


def remake(m, drawn):
    """The tables' decision with the ids equal: 1 when it remakes them."""
    sky_stage(m, drawn)
    m.w(VIEW + 0x1DE38, TARGETS_ID)
    m.run(0x1A4300, {0x1A430F}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_ESI: VIEW, UC_X86_REG_ECX: TARGETS_ID,
                                      UC_X86_REG_EAX: FLAGS})
    return m.emu.reg_read(UC_X86_REG_ECX) & 0xFF


def tables_technique(m, drawn):
    sky_stage(m, drawn)
    m.run(0x1A441D, {0x1A4422}, regs={UC_X86_REG_EBP: ATMOSPHERE})
    assert m.emu.reg_read(UC_X86_REG_EAX) == EFFECT, "EAX the stage's effect"
    return m.emu.reg_read(UC_X86_REG_ECX)


def sky_technique(m, drawn):
    sky_stage(m, drawn)
    m.w(EFFECT + 0x5620, 0)
    m.run(0x1A459D, {0x1A45AA}, regs={UC_X86_REG_EBP: ATMOSPHERE})
    assert m.emu.reg_read(UC_X86_REG_EAX) == EFFECT
    return m.r(EFFECT + 0x5620)


def check_sky(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert remake(m, drawn) == 0 and tables_technique(m, drawn) == 0 and sky_technique(m, drawn) == 1, label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
    insert(patched, PROJECT)
    assert tables_technique(patched, LOBBY_SCENE) == 0, "the lobby's tables"
    assert sky_technique(patched, LOBBY_SCENE) == 1, "the lobby's sky"
    assert remake(patched, LOBBY_SCENE) == 0, "the lobby's tables kept"
    assert remake(patched, RENDER_SCENE) == 1, "the marked scene remakes the lobby's tables"
    assert tables_technique(patched, RENDER_SCENE) == 6, "0.11e's tables"
    assert remake(patched, RENDER_SCENE) == 0, "0.11e's tables kept"
    assert sky_technique(patched, RENDER_SCENE) == 7, "0.11e's sky"
    assert remake(patched, LOBBY_SCENE) == 1, "the lobby remakes the 0.11 tables"
    assert tables_technique(patched, LOBBY_SCENE) == 0
    remove(patched, PROJECT)
    assert remake(patched, RENDER_SCENE) == 0 and tables_technique(patched, RENDER_SCENE) == 0
    assert sky_technique(patched, RENDER_SCENE) == 1, "removed"
    print("  ok the sky stage: technique 0 for the tables and 1 for the sky, as the original, before a marked project,"
          " on the lobby's scene and after the project's removal; on the marked scene 6 and 7; the tables remade"
          " when a frame's look differs from theirs (both ways), kept otherwise")


# -- the post ----------------------------------------------------------------------------------------------

POST_STAGE = HEAP + 0x3D0000
BLENDS = {0: HEAP + 0x3D1000, 2: HEAP + 0x3D2000, 3: HEAP + 0x3D3000}
FILMIC_HOSTS = {"filmic_0": HEAP + 0x3D4000, "filmic_1": HEAP + 0x3D4100}
POST_COMPILES = {
    "<0,0>": (0x1B51D0, "complex_post_process_blend_v011w_026g"),
    "<1,0>": (0x1B5440, "complex_post_process_blend_v011w_dof"),
    "<1,1>": (0x1B56B0, "complex_post_process_blend_v011w_bokeh"),
}


def check_post_compiles(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for name, (start, shader) in POST_COMPILES.items():
        for caching in (0, 1):
            native = run_compile(stock, start, caching)
            assert len(native) == 1, len(native)
            assert next(e[4] for e in native[0] if e[0] == "begin_pass") == "complex_post_process_blend"
            for _ in range(2):
                ours = run_compile(patched, start, caching)
                assert len(ours) == 4 and ours[0] == native[0], (name, len(ours))
                twin = [("begin_pass", e[1], e[2], e[3], shader, e[5]) if e[0] == "begin_pass"
                        else e for e in native[0]]
                first = next(i for i, e in enumerate(twin) if e[0] == "set_texture")
                twin.insert(first, ("set_texture", 0, "t_grain_noise", "engine/noise_64x64_v011w",
                                    (0, 0xFFFFFFFF, 0, 0x3F800000, 1)))
                assert ours[1] == twin, (name, ours[1][first], twin[first])
                weather = {"<0,0>": "filmic_weather", "<1,0>": "filmic_weather_dof",
                           "<1,1>": "filmic_weather_bokeh"}[name]
                for index, pixel in ((2, "filmic_blend"), (3, weather)):
                    expected = [(*e[:4], pixel, e[5]) if e[0] == "begin_pass" else e for e in ours[index - 2]]
                    assert ours[index] == expected, (name, index, caching)
        print(f"  ok effect_complex_post_process_blend{name}::compile (building, caching): its technique, then the"
              f" twin with ps {shader}, and both Filmic variants with the same states, twice")
    for m in (stock, patched):
        m.stubs = {}


def check_temporal(stock, patched):
    """The resolve, projection jitter and history copy must switch together."""
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native, = run_compile(stock, 0x1D6960, caching)
        # Patch 347 writes the alpha channel too (TAA_HISTORY_RGBA).
        native = [("write", 0x503BC, 1, 15) if e == ("write", 0x503BC, 1, 7) else e for e in native]
        # Patch 427 keeps the post colour on a plain UNORM target.
        assert any(e[0] == "set_texture" and e[2:4] == ("t_current_frame_color", "$user$albedo") for e in native)
        native = [(*e[:3], "$user$accum_ambient_lights", e[4]) if e[0] == "set_texture"
                  and e[2] == "t_current_frame_color" else e for e in native]
        # 0.11e's resolve, SMAA T2x's and the upscale, at every start.
        twins = [[(*e[:4], ps, e[5]) if e[0] == "begin_pass" else e for e in native]
                 for ps in ("temporal_antialiasing_v011w", "smaa_resolve", "temporal_upscale")]
        assert run_compile(patched, 0x1D6960, caching) == [native, *twins]
    for m in (stock, patched):
        m.stubs = {}

    def draw(m, scene, alpha):
        post_stage(m, scene)
        m.w(POST_STAGE + 0xE4, EFFECT)
        pair = struct.pack("<4f", 0.25, -0.25, -0.25, 0.25)
        _, sp = m.run(0x1BE560, {0x1BE568}, regs={UC_X86_REG_EBP: CONTEXT}, frame=bytes(0x18) + pair)
        offsets = m.emu.mem_read(sp + 0x18, len(pair))
        if alpha or m is stock:
            assert offsets == pair
        else:
            assert offsets[:8] == offsets[8:]
        m.run(0x1B2EC2, {0x1B2ECA}, regs={UC_X86_REG_EBP: POST_STAGE})
        assert m.emu.reg_read(UC_X86_REG_EAX) == EFFECT
        assert m.emu.reg_read(UC_X86_REG_ECX) == int(alpha)
        # Resolve before copying. The history state machine checks the pair.
        table, view, history = HEAP + 0x590000, HEAP + 0x600000, HEAP + 0x630000
        m.w(CONTEXT + 0x119C, table)
        m.w(CONTEXT + 0x4170, view)
        m.w(table + 0x225C, history)
        m.w(history + 0x1AC, history + 0x400)
        m.w(0x2260498, HEAP + 0x650000)
        m.w(view + 0x1DE08, m.r(view + 0x1DE08) + 1)
        m.run(0x1B2F19, {0x1B2F1F}, regs={UC_X86_REG_EBP: POST_STAGE})
        m.run(0x1B2F4A, {0x1B2F4F}, regs={UC_X86_REG_EBP: POST_STAGE})
        assert m.emu.reg_read(UC_X86_REG_ECX) == (0x0D if m is stock else 0x20 if alpha else 0x34)

    draw(stock, RENDER_SCENE, False)
    draw(patched, RENDER_SCENE, False)
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    for gone in (remove, destroy):
        set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
        insert(patched, PROJECT)
        draw(patched, RENDER_SCENE, True)
        draw(patched, LOBBY_SCENE, False)
        gone(patched, PROJECT)
        draw(patched, RENDER_SCENE, False)
    print("  ok temporal AA compiler, jitter, resolve and history across marked scene, lobby and unload")


def check_aberration(stock, patched):
    """Compile the last pass and follow the renderer's choice of effect and technique."""
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        for index in range(8):
            start = 0x1B5920 + 0x140 * index
            native, = run_compile(stock, start, caching)
            expected = [native]
            if index == 4:
                expected.append([(*e[:4], "aberration_v011w", e[5]) if e[0] == "begin_pass" else e for e in native])
            assert run_compile(patched, start, caching) == expected, index

    def draw(m, scene, alpha):
        post_stage(m, scene)
        m.stubs = {}
        for index in range(8):
            slot = 0x3A + index
            m.w(POST_STAGE + 4 * slot, EFFECT + index * 0x100)
            m.run(0x1B33E8, {0x1B33EE}, regs={UC_X86_REG_EDX: slot, UC_X86_REG_EBP: POST_STAGE})
            assert m.emu.reg_read(UC_X86_REG_EAX) == EFFECT + index * 0x100
            assert m.emu.reg_read(UC_X86_REG_ECX) == int(alpha and index == 4)

    draw(stock, RENDER_SCENE, False)
    draw(patched, RENDER_SCENE, False)
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    for gone in (remove, destroy):
        set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
        insert(patched, PROJECT)
        draw(patched, RENDER_SCENE, True)
        draw(patched, LOBBY_SCENE, False)
        gone(patched, PROJECT)
        draw(patched, RENDER_SCENE, False)
    print("  ok all eight final effects, radial aberration only on the marked scene, lobby and unload")


def post_stage(m, drawn):
    m.w(CONTEXT + 0x4170, VIEW)
    m.w(POST_STAGE + 4, CONTEXT)
    for index, effect in BLENDS.items():
        m.w(POST_STAGE + 0xA4 + 4 * index, effect)
    m.w(POST_STAGE + 0xA8, 0)
    m.w(POST_STAGE + 0x344, FILMIC_HOSTS["filmic_0"])
    m.w(POST_STAGE + 0x348, FILMIC_HOSTS["filmic_1"])
    m.w(CONTEXT + 0x416C, drawn)
    m.w(BACKEND_SLOT, BACKEND)


def blend_apply(m, drawn, index, quality=3, grain=1):
    post_stage(m, drawn)
    options = HEAP + 0x392000
    m.w(0x2260498, options)
    m.w(options + 0xDC, quality)
    frame = bytearray(0x400)
    struct.pack_into("<4f", frame, 0x68, 0.25, 0.75, 0.06, 1.0)
    struct.pack_into("<If", frame, 0x318, grain, 0.09)
    _, sp = m.run(0x1B2A35, {0x1B2A3E}, regs={UC_X86_REG_EBP: POST_STAGE, UC_X86_REG_EAX: index}, frame=bytes(frame))
    if m.emu.reg_read(UC_X86_REG_ECX) in (1, 3):
        struct.pack_into("<f", frame, 0x70, 0.09 if grain and quality else 0.0)
        frame[0x318] = 0
        frame[0x324] = 1
    assert m.emu.mem_read(sp, len(frame)) == frame, "phase, scale, vignette and last pass"
    assert m.emu.reg_read(UC_X86_REG_EAX) == BLENDS[index], "EAX the blend of the index"
    return m.emu.reg_read(UC_X86_REG_ECX)


def blend_constants(m, drawn):
    post_stage(m, drawn)
    def constant(esp):
        host = m.emu.reg_read(UC_X86_REG_EAX)
        name = next((n for n, at in FILMIC_HOSTS.items() if at == host), hex(host))
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.r(esp + 4), 16)))
        return 4, (name, m.emu.reg_read(UC_X86_REG_EDI) == BACKEND, tuple(round(x, 5) for x in data))
    m.stubs = {SET_PS_CONSTANT: constant}
    m.events = []
    m.emu.mem_write(POST_STAGE + 0x314, struct.pack("<I", 0x31431431))
    m.run(0x1B2C13, {0x1B2C19}, regs={UC_X86_REG_EBP: POST_STAGE})
    assert m.emu.reg_read(UC_X86_REG_EAX) == 0x31431431, "the replayed mov eax,[ebp+314h]"
    events, m.events, m.stubs = m.events, None, {}
    return events


def check_post(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert all(blend_apply(m, drawn, i) == 0 for i in BLENDS), label
            assert blend_constants(m, drawn) == [], label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
    insert(patched, PROJECT)
    assert all(blend_apply(patched, LOBBY_SCENE, i) == 0 for i in BLENDS), "the lobby's post"
    assert blend_constants(patched, LOBBY_SCENE) == [], "the lobby's constants"
    assert all(blend_apply(patched, RENDER_SCENE, i) == 1 for i in BLENDS), "0.11e's post on the marked scene"
    for quality, enabled in ((0, 1), (2, 0), (1, 1)):
        assert blend_apply(patched, RENDER_SCENE, 0, quality, enabled) == 1
    rounded = tuple(tuple(round(x, 5) for x in p) for p in PACKED)
    assert blend_constants(patched, RENDER_SCENE) == [("filmic_0", True, rounded[0]), ("filmic_1", True, rounded[1])]
    remove(patched, PROJECT)
    assert all(blend_apply(patched, RENDER_SCENE, i) == 0 for i in BLENDS) and blend_constants(patched, RENDER_SCENE) == []
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 300}})
    insert(patched, PROJECT)
    assert all(blend_apply(patched, RENDER_SCENE, i) == 0 for i in BLENDS), "a profile without the curve: 0.26g's post"
    assert blend_constants(patched, RENDER_SCENE) == []
    remove(patched, PROJECT)
    print("  ok the post: technique 0 of the blend of each index (0, 2, 3) and no constant of ours before a marked"
          " project, on the lobby's scene, after the project's removal and for a profile without the curve; on"
          " the marked scene technique 1 and filmic_tonemap_packed_parameters_0/1 the profile's, packed as 0.11e")


# -- the skylight ------------------------------------------------------------------------------------------

AMBIENT = HEAP + 0x3E0000
SKYLIGHT_EFFECT = HEAP + 0x3E1000
SKY_HOSTS = [HEAP + 0x3E2000 + 0x100 * k for k in range(8)]
SKY_EYE_HOST = HEAP + 0x3E2800
SET_VS_CONSTANT = 0x14AE40
SIDE = [0.509804, 0.529412, 0.564706]
SKY = {"skylight_light": [0.32, 0.39, 0.5], "skylight_lower": 0, "skylight_upper": 5, "skylight_power": 0.1,
       "environment_skycolor_x": SIDE, "environment_skycolor_minus_x": SIDE, "environment_skycolor_z": SIDE,
       "environment_skycolor_minus_z": SIDE, "environment_skycolor_up": [1, 1, 1],
       "environment_skycolor_down": [1, 1, 1], "sun_tint": [0.25, 0.5, 1.0]}


def check_skylight_compile(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1CF370, caching)
        assert [next(e[4] for e in t if e[0] == "begin_pass") for t in native] == ["skylight", "skylight"]
        for _ in range(2):
            ours = run_compile(patched, 0x1CF370, caching)
            assert len(ours) == 4 and ours[:2] == native, len(ours)
            for twin, original in ((2, 0), (3, 1)):
                want = [("begin_pass", e[1], e[2], e[3], "skylight_v011w", e[5]) if e[0] == "begin_pass" else e
                        for e in native[original]]
                assert ours[twin] == want, twin
    for m in (stock, patched):
        m.stubs = {}
    print("  ok effect_skylight::compile (building, caching): techniques 0..1 the original's, 2..3 their twins with"
          " ps skylight_v011w (0.11e noise, all other textures and states unchanged), twice")


def ambient_stage(m, drawn):
    m.w(AMBIENT + 4, CONTEXT)
    m.w(AMBIENT + 0x58, SKYLIGHT_EFFECT)
    m.w(AMBIENT + 0xF0, SKY_EYE_HOST)
    for k, host in enumerate(SKY_HOSTS):
        m.w(AMBIENT + 0x114 + 4 * k, host)
    m.w(CONTEXT + 0x416C, drawn)
    m.w(CONTEXT + 0x4170, VIEW)
    m.emu.mem_write(CONTEXT + 0x53A8, struct.pack("<3f", *EYE_RAY))
    m.emu.mem_write(VIEW + 0x118 + 0x48, struct.pack("<f", 2.0))
    m.w(BACKEND_SLOT, BACKEND)


def skylight_gate(m, drawn):
    """Where execute goes from its skylight gate: "render" the call, "skip" past it."""
    ambient_stage(m, drawn)
    m.emu.mem_write(AMBIENT + 0xE4, b"\x00")             # as the constructor leaves it, for good
    at, _ = m.run(0x18275F, {0x182768, 0x18276F}, regs={UC_X86_REG_ESI: AMBIENT})
    return {0x182768: "render", 0x18276F: "skip"}[at]


def skylight_technique(m, drawn):
    ambient_stage(m, drawn)
    m.w(SKYLIGHT_EFFECT + 0x5620, 0)
    m.run(0x18245C, {0x182469}, regs={UC_X86_REG_ESI: AMBIENT})
    assert m.emu.reg_read(UC_X86_REG_EAX) == SKYLIGHT_EFFECT
    return m.r(SKYLIGHT_EFFECT + 0x5620)


def skylight_constants(m, drawn):
    """The constants set before the skylight's fill, and its default-depth flag (pushed 1 at 0x1824AD)."""
    ambient_stage(m, drawn)
    names = {host: f"skylight_parameters{k}" for k, host in enumerate(SKY_HOSTS)}
    names[SKY_EYE_HOST] = "s_eye_ray_corner"

    def ps(esp):
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.r(esp + 4), 16)))
        return 4, ("ps", names.get(m.emu.reg_read(UC_X86_REG_EAX)), m.emu.reg_read(UC_X86_REG_EDI) == BACKEND,
                   tuple(round(x, 5) for x in data))

    def vs(esp):
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.emu.reg_read(UC_X86_REG_EAX), 16)))
        return 4, ("vs", names.get(m.r(esp + 4)), m.emu.reg_read(UC_X86_REG_ESI) == BACKEND,
                   tuple(round(x, 5) for x in data))

    def sun(esp):
        out = m.emu.reg_read(UC_X86_REG_ESI)
        m.emu.mem_write(out, struct.pack("<3f", *SUN_DIRECTION))
        m.emu.reg_write(UC_X86_REG_EAX, out)
        return 0, None

    m.stubs = {SET_PS_CONSTANT: ps, SET_VS_CONSTANT: vs, SUN: sun}
    m.events = []
    _, sp = m.run(0x1824D3, {0x1824DC}, regs={UC_X86_REG_ESI: AMBIENT}, stack=(0, 0, 0, 0, 1))
    assert m.emu.reg_read(UC_X86_REG_ESI) == CONTEXT, "mov esi,[esi+4] replayed"
    events, m.events, m.stubs = m.events, None, {}
    return events, m.r(sp + 0x10)


def expected_skylight():
    r = lambda v: tuple(round(x, 5) for x in v)
    plus_y = [1.0, 1.0, 1.0]
    p = [(0.32, 0.39, 0.5, 0.0), (0.0, 5.0, 0.1, 0.0), (*SIDE, SIDE[0]), (*SIDE, SIDE[1]), (1.0, 1.0, 1.0, SIDE[2]),
         (*SIDE, plus_y[0]), (*SUN_DIRECTION, plus_y[1]), (0.5, 1.0, 2.0, plus_y[2])]
    return ([("ps", f"skylight_parameters{k}", True, r(v)) for k, v in enumerate(p)]
            + [("vs", "skylight_parameters6", True, r(p[6])), ("ps", "s_eye_ray_corner", True, r(EYE_RAY + (0.0,)))])


def check_skylight(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert skylight_gate(m, drawn) == "skip", label
            assert skylight_technique(m, drawn) == 1 and skylight_constants(m, drawn) == ([], 1), label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 200, **SKY}})
    insert(patched, PROJECT)
    assert skylight_gate(patched, LOBBY_SCENE) == "skip"
    assert skylight_technique(patched, LOBBY_SCENE) == 1 and skylight_constants(patched, LOBBY_SCENE) == ([], 1)
    assert skylight_gate(patched, RENDER_SCENE) == "render", "the marked scene draws the skylight"
    assert skylight_technique(patched, RENDER_SCENE) == 3, "0.11e's skylight"
    assert skylight_constants(patched, RENDER_SCENE) == (expected_skylight(), 0), \
        "0.11e's constants, the fill without the default depth-stencil"
    remove(patched, PROJECT)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 200}})
    insert(patched, PROJECT)
    assert skylight_gate(patched, RENDER_SCENE) == "skip", "a profile without the skylight: 0.26g's (none)"
    assert skylight_technique(patched, RENDER_SCENE) == 1 and skylight_constants(patched, RENDER_SCENE) == ([], 1), \
        "a profile without the skylight: 0.26g's"
    remove(patched, PROJECT)
    assert skylight_technique(patched, RENDER_SCENE) == 1
    print("  ok the skylight: 0.26g's gate skips it (its +E4h never set) and technique 1 with no constant of ours"
          " before a marked project, on the lobby's scene,"
          " for a profile without the skylight and after the removal; on the marked scene drawn, technique 3 and"
          " skylight_parameters0..7 packed as 0.11e (the sun's direction and its tinted intensity), 6 to the"
          " vertex shader too, s_eye_ray_corner, and its fill without the default depth-stencil")


# -- the clouds --------------------------------------------------------------------------------------------

CLOUD_COMPILES = {"<0,0>": 0x1A5760, "<1,0>": 0x1A6170, "<0,1>": 0x1A65F0, "<1,1>": 0x1A6A60}
ENVIRONMENT = HEAP + 0x3F1000
CLOUD_HOSTS = {"sky_clouds_parameters0": HEAP + 0x3F2000, "sky_clouds_parameters1": HEAP + 0x3F2100}
CLOUDS = {"clouds_color": [2.2955, 1.3838, 0.7473], "clouds_u_tile": 1, "clouds_fog_power": 10,
          "clouds_fog_up_limit": 0.15}


def check_clouds_compile(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    twin_ps = {0: "atmosphere_clouds_alpha_blend_v011w", 1: "atmosphere_clouds_modulate_v011w"}
    for name, start in CLOUD_COMPILES.items():
        for caching in (0, 1):
            native = run_compile(stock, start, caching)
            assert [next(e[4] for e in t if e[0] == "begin_pass") for t in native] == \
                ["atmosphere_clouds", "atmosphere_clouds", "atmosphere_clouds_lighting"], name
            for _ in range(2):
                ours = run_compile(patched, start, caching)
                assert len(ours) == 6 and ours[:3] == native, (name, len(ours))
                for original in range(3):
                    ps = twin_ps.get(original)
                    want = [("begin_pass", e[1], e[2], e[3], ps, e[5]) if e[0] == "begin_pass" and ps else e
                            for e in native[original]]
                    assert ours[3 + original] == want, (name, original)
        print(f"  ok effect_atmosphere_clouds{name}::compile (building, caching): techniques 0..2 the original's,"
              " 3..5 their twins, 3 with ps atmosphere_clouds_alpha_blend_v011w and 4 with"
              " atmosphere_clouds_modulate_v011w (0.11e noise, all other textures and states unchanged), twice")
    for m in (stock, patched):
        m.stubs = {}


def cloud_stage(m, drawn):
    m.w(ATMOSPHERE + 4, CONTEXT)
    m.w(ATMOSPHERE + 0x80, CLOUD_HOSTS["sky_clouds_parameters0"])
    m.w(ATMOSPHERE + 0x84, CLOUD_HOSTS["sky_clouds_parameters1"])
    m.w(CONTEXT + 0x416C, drawn)
    m.w(CONTEXT + 0x4170, VIEW)
    m.w(BACKEND_SLOT, BACKEND)


CLOUD_EFFECTS = [HEAP + 0x3F0000 + 0x100 * i for i in range(4)]


def cloud_technique(m, drawn, mode, index=1):
    """The effect and technique the clouds' pass applies for the environment's blend mode."""
    cloud_stage(m, drawn)
    for i, effect in enumerate(CLOUD_EFFECTS):
        m.w(ATMOSPHERE + 0x40 + 4 * i, effect)
    m.w(ENVIRONMENT + 0xE8, mode)
    m.run(0x1A4E85, {0x1A4E98}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EBX: ENVIRONMENT,
                                      UC_X86_REG_EDI: index % 2, UC_X86_REG_EDX: index // 2})
    assert m.emu.reg_read(UC_X86_REG_EAX) == CLOUD_EFFECTS[index], "the effect of the index"
    return m.emu.reg_read(UC_X86_REG_ECX)


def cloud_constants(m, drawn):
    cloud_stage(m, drawn)
    def constant(esp):
        host = m.emu.reg_read(UC_X86_REG_EAX)
        name = next((n for n, at in CLOUD_HOSTS.items() if at == host), hex(host))
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.r(esp + 4), 16)))
        return 4, (name, m.emu.reg_read(UC_X86_REG_EDI) == BACKEND, tuple(round(x, 5) for x in data))
    m.stubs = {SET_PS_CONSTANT: constant}
    m.events = []
    m.w(ATMOSPHERE + 0x8C, 0x8C8C8C8C)
    m.run(0x1A503D, {0x1A5043}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EBX: ENVIRONMENT})
    assert m.emu.reg_read(UC_X86_REG_EAX) == 0x8C8C8C8C, "the replayed mov eax,[ebp+8Ch]"
    events, m.events, m.stubs = m.events, None, {}
    return events


def check_clouds(stock, patched):
    def native(m, drawn):
        return cloud_technique(m, drawn, 1) == 0 and cloud_technique(m, drawn, 0) == 1 and cloud_constants(m, drawn) == []
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert native(m, drawn), label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 200, **CLOUDS}})
    insert(patched, PROJECT)
    assert native(patched, LOBBY_SCENE), "the lobby's clouds"
    assert all(cloud_technique(patched, RENDER_SCENE, 1, i) == 3 for i in range(4)), "0.11e's alpha-blended clouds"
    assert all(cloud_technique(patched, RENDER_SCENE, 0, i) == 4 for i in range(4)), "0.11e's modulating clouds"
    r = lambda v: tuple(round(x, 5) for x in v)
    assert cloud_constants(patched, RENDER_SCENE) == [
        ("sky_clouds_parameters0", True, r((2.2955, 1.3838, 0.7473, 1.0))),
        ("sky_clouds_parameters1", True, r((10.0, 0.15, 0.0, 0.0)))]
    remove(patched, PROJECT)
    assert native(patched, RENDER_SCENE), "after the removal"
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 200}})
    insert(patched, PROJECT)
    assert native(patched, RENDER_SCENE), "a profile without the clouds: 0.26g's"
    remove(patched, PROJECT)
    print("  ok the clouds: technique 0 (blend mode 1) or 1 (mode 0) and no constant of ours before a marked project,"
          " on the lobby's scene, after the removal and for a profile without the clouds; on the marked scene 3 or 4"
          " and sky_clouds_parameters0/1 the profile's, as 0.11e sets them")


SCATTERING_HOST = HEAP + 0x3F3000
MULTIPLIERS = (1.8, 20.0, 1.5, 2.0)


def tables_constants(m, drawn):
    """The constants of ours set after the tables pass's own."""
    sky_stage(m, drawn)
    m.w(ATMOSPHERE + 0x70, SCATTERING_HOST)
    m.w(BACKEND_SLOT, BACKEND)
    m.emu.mem_write(ENVIRONMENT + 0xB8, struct.pack("<4f", *MULTIPLIERS))
    def constant(esp):
        host = m.emu.reg_read(UC_X86_REG_EAX)
        data = struct.unpack("<4f", bytes(m.emu.mem_read(m.r(esp + 4), 16)))
        return 4, (host == SCATTERING_HOST, m.emu.reg_read(UC_X86_REG_EDI) == BACKEND, tuple(round(x, 5) for x in data))
    m.stubs = {SET_PS_CONSTANT: constant}
    m.events = []
    m.run(0x1A44AC, {0x1A44B1}, regs={UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EBX: ENVIRONMENT})
    events, m.events, m.stubs = m.events, None, {}
    return events


def check_tables_constants(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert tables_constants(m, drawn) == [], label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 200}})
    insert(patched, PROJECT)
    assert tables_constants(patched, LOBBY_SCENE) == [], "the lobby's tables"
    assert tables_constants(patched, RENDER_SCENE) == [(True, True, MULTIPLIERS)], "0.11e's four multipliers"
    remove(patched, PROJECT)
    assert tables_constants(patched, RENDER_SCENE) == []
    print("  ok the scattering tables' constant: 0.26g's alone before a marked project, on the lobby's scene and after"
          " the removal; on the marked scene atmosphere_rayleigh_mie_parameters = the environment's rayleighSun,"
          " mieSun, rayleighPi and miePi (0.26g sends the sun's intensity first)")


COPY_EFFECT = HEAP + 0x3F1000


def check_occlusion(stock, patched):
    """Compile both quality tiers. Exercise the enabled and disabled draws across project changes."""
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1CE5D0, caching)
        assert len(native) == 2
        for _ in range(2):
            tech = run_compile(patched, 0x1CE5D0, caching)
            assert tech[:2] == native and len(tech) == 8
            for i, name in enumerate(("ssao_contact", "ssao_contact_hq",
                                      "ssao_accumulation_hq_v011w", "ssao_accumulation_hq_v011w",
                                      "horizon_ao", "horizon_ao_bent")):
                expected = [(*e[:4], name, *e[5:]) if e[0] == "begin_pass" else e for e in native[i % 2]]
                assert tech[i + 2] == expected, tech[i + 2]
    for m in (stock, patched):
        m.stubs = {}

    def execute(m, scene, base, clear):
        m.w(ATMOSPHERE + 4, CONTEXT)
        m.w(CONTEXT + 0x416C, scene)
        m.w(CONTEXT + 0x4170, VIEW)
        m.w(VIEW + 0x28C, 0x3FC00000)  # 1.5 m
        for chosen in (0, 1):
            m.run(0x17DA44, {0x17DA4A}, regs={UC_X86_REG_EAX: EFFECT, UC_X86_REG_ECX: chosen,
                                            UC_X86_REG_EBP: ATMOSPHERE, UC_X86_REG_EDI: VIEW})
            assert m.r(EFFECT + 0x5620) == base + chosen
        _, sp = m.run(0x17D860, {0x17D865}, regs={UC_X86_REG_EDI: ATMOSPHERE, UC_X86_REG_ESI: BACKEND,
                                                 UC_X86_REG_EAX: 255}, frame=bytes(12))
        assert m.emu.reg_read(UC_X86_REG_ESP) == sp + 4
        assert (m.r(sp + 4), m.r(sp + 8)) == (BACKEND, clear)

    execute(stock, RENDER_SCENE, 0, 255)
    execute(patched, RENDER_SCENE, 2, 255)
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    for gone in (remove, destroy):
        set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(300)})
        insert(patched, PROJECT)
        execute(patched, RENDER_SCENE, 4, 102)
        execute(patched, LOBBY_SCENE, 2, 255)
        gone(patched, PROJECT)
        execute(patched, RENDER_SCENE, 2, 255)
    print("  ok SSAO compile, both qualities, neutral clear, lobby, removal and destruction")


def check_bloom(stock, patched, wide=False, apply=None):
    """Run the actual effect compiler and execute through the final flare draw."""
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1D49A0, caching)
        assert len(native) == 3
        for _ in range(2):
            tech = run_compile(patched, 0x1D49A0, caching)
            assert tech[:3] == native and len(tech) == 19
            assert [next(e[4] for e in t if e[0] == "begin_pass") for t in tech[3:6]] == [
                "gather_bloom_v011w", "lens_flares_v011w", "bloom_combine_v011w"]
            bindings = [[e[2:4] for e in t if e[0] == "set_texture"] for t in tech]
            assert bindings[3] == [("t_frame_color", "$user$generic0"), ("t_frame_luminance", "$user$frame_luminance")]
            assert bindings[4] == [("t_blurred_frame_bloom_only_color", "$user$bloom_temp_4x")]
            assert bindings[5] == bindings[2]
            names = ["first", "gather", "tent"] + ["down"] * 5 + ["up"] * 5
            assert [next(e[4] for e in t if e[0] == "begin_pass") for t in tech[6:]] == [
                "wide_bloom_" + name for name in names]
            inputs = ["generic0", "bright_pixels_2x", "bloom_4x"]
            inputs += [f"bloom_temp_{x}x" for x in (4, 8, 16, 32, 64)]
            expect = [[("t_frame_color", "$user$" + x)] for x in inputs]
            expect += [[("t_frame_color", f"$user$bloom_{2*x}x"), ("t_fine", f"$user$bloom_temp_{x}x")]
                       for x in (64, 32, 16, 8, 4)]
            assert bindings[6:] == expect, bindings[6:]
    for m in (stock, patched):
        m.stubs = {}

    hosts = {"bloom_parameters": HEAP + 0x390000, "bloom_parameters1": HEAP + 0x390100,
             "lens_flares_parameters": HEAP + 0x390200}

    def execute(m, scene, alpha, flare=False, long=False):
        post_stage(m, scene)
        m.w(POST_STAGE + 0x74, EFFECT)
        m.w(POST_STAGE + 0x318, hosts["bloom_parameters"])
        m.w(POST_STAGE + 0x31C, hosts["bloom_parameters1"])
        m.w(POST_STAGE + 0x16C, hosts["lens_flares_parameters"])
        regs = {UC_X86_REG_EBP: POST_STAGE}
        pyramid = wide and m is patched and not alpha
        if not alpha and not pyramid:
            for start, end in [(0x1B2521, 0x1B2526), (0x1B290C, 0x1B2911), (0x1B2705, 0x1B270A)]:
                stop, _ = m.run(start, {end, 0x1B2742, 0x1B267F, 0x1B29BF}, regs=regs)
                assert stop == end
            return
        frame = bytearray(0x400)
        frame[0x17] = int(alpha or long)
        regs[UC_X86_REG_EBX] = int(flare)
        m.w(POST_STAGE + 0xD0, EFFECT)
        struct.pack_into("<f", frame, 0x33C, 0.6)
        struct.pack_into("<f", frame, 0x314, 0.5)
        struct.pack_into("<fI3f", frame, 0x340, 0.3, 3, 0.8, 0.7, 1.0)
        stubs(m, hosts)
        reg = m.emu.reg_read

        def get_target(esp):
            assert m.r(esp + 4) == CONTEXT
            m.w(reg(UC_X86_REG_EAX), TARGET + reg(UC_X86_REG_ECX))
            return 4, None

        def mask(esp):
            m.w(reg(UC_X86_REG_EAX), TARGET)
            return 0, None

        m.stubs.update({
            GET_RT: get_target, 0x1392E0: get_target,
            0x141240: lambda sp: (8, ("copy", m.r(sp + 8) - TARGET, m.r(sp + 4) - TARGET)),
            0x1B10E0: lambda sp: (4, ("fill", m.r(sp + 4) - TARGET)),
            0x141310: lambda sp: (12, ("blur", m.r(sp + 8) - TARGET, m.r(sp + 12) - TARGET, reg(UC_X86_REG_EAX))),
            0x141700: lambda sp: (16, ("downsample", m.r(sp + 12) - TARGET, m.r(sp + 8) - TARGET)),
            0x15ED10: mask, 0x1191A0: lambda sp: (0, None),
            0x11B630: lambda sp: (0, ("mask", m.text(reg(UC_X86_REG_ECX)), reg(UC_X86_REG_EAX) == TARGET)),
        })
        m.events = []
        _, sp = m.run(0x1B2521, {0x1B29CE}, regs=regs, frame=bytes(frame))
        events, m.events = m.events, None
        m.stubs = {}
        assert reg(UC_X86_REG_ESP) == sp
        if pyramid:
            expected = [("apply_pass", True, 6), ("fill", 38), ("apply_pass", True, 7),
                        ("constant", "bloom_parameters", True, (0.6, 1, 0, 0)),
                        ("constant", "bloom_parameters1", True, (0.8, 0.7, 1, 1)), ("fill", 40)]
            mask_event = [("mask", "t_lensdirt", True)] if long else []
            if flare:
                expected.extend([("apply_pass", True, int(long)), *mask_event,
                                 ("constant", "lens_flares_parameters", True, (0.5, 0, 0, 0)),
                                 ("fill", 46), ("copy", 46, 40)])
            passes = range(8, 19) if long else [8, 9, 10, 17, 18]
            targets = [46, 47, 48, 49, 50, 45, 44, 43, 42, 41, 40] if long else [46, 47, 42, 41, 40]
            for technique, target in zip(passes, targets, strict=True):
                expected.extend([("apply_pass", True, technique), ("fill", target)])
            expected.extend([("apply_pass", True, 2 if long else 1), *mask_event, ("fill", 39)])
            assert events == expected, (flare, long, events)
            return
        expected = [("apply_pass", True, 3), ("constant", "bloom_parameters", True, (0.3, 1, 0, 0)),
                    ("constant", "bloom_parameters1", True, (0.8, 0.7, 1, 1)), ("fill", 0x28)]
        for level in range(0x28, 0x2D):
            if level != 0x28:
                expected.append(("downsample", level - 1, level))
            expected.append(("blur", level, level + 6, 3))
        expected.extend([("apply_pass", True, 5), ("fill", 0x2E), ("apply_pass", True, 4),
                         ("mask", "t_lensdirt", True), ("constant", "lens_flares_parameters", True, (0.5, 0, 0, 0)), ("fill", 0x27)])
        assert events == expected, events

    execute(stock, RENDER_SCENE, False)
    execute(patched, RENDER_SCENE, False)
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    if apply:
        # Without reloading either the executable or the effect. First
        # gather wide, Apply while the flare still uses its output, and
        # finish the original blur before changing paths on the next draw.
        from unicorn import UC_HOOK_CODE
        apply("1")
        wide = True
        pending = ["0"]
        hook = patched.emu.hook_add(UC_HOOK_CODE, lambda *_: apply(pending.pop()),
                                    begin=0x1B2666, end=0x1B2666)
        execute(patched, RENDER_SCENE, False, flare=True, long=True)
        patched.emu.hook_del(hook)
        assert not pending
        wide = False
        execute(patched, RENDER_SCENE, False)
        apply("1")
        wide = True
    if wide:
        for long in (False, True):
            for flare in (False, True):
                execute(patched, RENDER_SCENE, False, flare, long)
        # With startup's logging state, project.insert can try the log directory.
        def windows(slot, offset, pop, value):
            def result(_):
                patched.emu.reg_write(UC_X86_REG_EAX, value)
                return pop, None
            patched.w(slot, rig.STUBS + offset)
            patched.stubs[rig.STUBS + offset] = result

        windows(0x870220, 0x30, 8, 0)            # CreateDirectoryA
        windows(0x870238, 0x40, 8, 0xFFFFFFFF)   # FindFirstFileA
        windows(0x870228, 0x50, 4, 0)            # FindClose
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(300)})
    insert(patched, PROJECT)
    execute(patched, RENDER_SCENE, True)
    execute(patched, LOBBY_SCENE, False)
    remove(patched, PROJECT)
    execute(patched, RENDER_SCENE, False)
    print("  ok full-frame bloom gather, five blur levels, combine, masked lens flare, lobby and removal")


def chooser(ui, render, span, name):
    """Run real Settings callbacks on the UI machine. Transfer only writes
    to shared arena data, keeping any in-flight renderer state intact."""
    start, size = span

    def apply(value):
        before = ui.emu.mem_read(start, size)
        answer, saves = ui.callback(name, value)
        assert saves == 1 and answer[0][2][2] == value, (saves, answer)
        after = ui.emu.mem_read(start, size)
        for i, (a, b) in enumerate(zip(before, after)):
            if a != b:
                render.emu.mem_write(start + i, bytes([b]))

    return apply


def check_wide_bloom(original, built):
    import check_hud_options_026g as options
    start, size = next((base.IMAGE_BASE + rva, vsize)
                       for name, rva, vsize, *_ in base.Headers(built).sections(built)
                       if name == base.ARENA_DATA_NAME)
    ui = options.Run(built)
    ui.windows_world()
    ui.start()
    draw = Machine(built)
    apply = chooser(ui, draw, (start, size), "srp_wide_bloom")
    check_bloom(Machine(original), draw, apply=apply)
    startup = options.Run(built)
    kept, _ = startup.process_start(user_cfg=b"srp_wide_bloom on\r\n")
    assert kept
    patched = Machine(built)
    patched.emu.mem_write(start, bytes(startup.emu.mem_read(start, size)))
    check_bloom(Machine(original), patched, wide=True)
    print("  ok wide bloom at startup and live, Apply between gather and blur, both compilers, both chains, lens flares and 0.11e fallback")


def check_motion(stock, patched):
    """Compile the real four-technique effect, then exercise the full-resolution copy and draw."""
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1D61E0, caching)
        assert len(native) == 4
        expected = []
        for e in native[0]:
            if e[0] == "begin_pass":
                e = (*e[:4], "motion_blur_v011w", e[5])
            elif e[0] == "set_texture" and e[2] == "t_frame_color":
                assert e[3] == "$user$present_downsampled"
                e = (*e[:3], "$user$accum_ambient_lights", e[4])
            expected.append(e)
        for _ in range(2):
            assert run_compile(patched, 0x1D61E0, caching) == native + [expected]
    for m in (stock, patched):
        m.stubs = {}

    def draw(m, scene, alpha):
        post_stage(m, scene)
        m.w(POST_STAGE + 0xD4, EFFECT)
        targets, scratch, present = HEAP + 0x420000, HEAP + 0x430000, HEAP + 0x431000
        device, immediate, vtable = HEAP + 0x440000, HEAP + 0x441000, HEAP + 0x442000
        m.w(CONTEXT + 0x119C, targets)
        m.w(targets + 0x149C, scratch)
        m.w(targets + 0x211C, present)
        m.w(scratch + 0x1AC, scratch + 0x400)
        m.w(present + 0x1AC, present + 0x400)
        m.w(0x2260478, device)
        m.w(device + 0x180, immediate)
        m.w(immediate, vtable)
        m.w(vtable + 0xBC, RET + 0x100)
        copies = []

        def copy(esp):
            copies.append(tuple(m.r(esp + i) for i in (4, 8, 12)))
            return 12, None

        m.stubs = {RET + 0x100: copy}
        stop, _ = m.run(0x1B2FB9, {0x1B2FBE, 0x1B2FE6}, regs={UC_X86_REG_EBP: POST_STAGE})
        assert stop == (0x1B2FE6 if alpha else 0x1B2FBE)
        assert copies == ([(immediate, scratch + 0x400, present + 0x400)] if alpha else [])
        m.stubs = {}
        m.run(0x1B2FF0, {0x1B2FFE}, regs={UC_X86_REG_EBP: POST_STAGE})
        assert m.emu.reg_read(UC_X86_REG_EAX) == EFFECT
        assert m.emu.reg_read(UC_X86_REG_ECX) == (4 if alpha else 0)
        m.run(0x1B306A, {0x1B306F}, regs={UC_X86_REG_EBP: POST_STAGE})
        assert m.emu.reg_read(UC_X86_REG_ECX) == (0x34 if alpha else 0xE)
        options = HEAP + 0x392000
        for quality in (1, 2, 3):
            m.w(options + 0xDC, quality)
            stop, _ = m.run(0x1B307F, {0x1B308C, 0x1B3114, 0x1B31E5},
                            regs={UC_X86_REG_EBP: POST_STAGE, UC_X86_REG_EDX: options})
            assert stop == (0x1B31E5 if alpha else 0x1B3114 if quality == 1 else 0x1B308C)

    draw(stock, RENDER_SCENE, False)
    draw(patched, RENDER_SCENE, False)
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(300)})
    insert(patched, PROJECT)
    draw(patched, RENDER_SCENE, True)
    draw(patched, LOBBY_SCENE, False)
    remove(patched, PROJECT)
    draw(patched, RENDER_SCENE, False)
    print("  ok full-size motion input, single draw into present at every post quality, stock lobby and removal")


def check_copy_compile(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1D5130, caching)
        assert [next(e[4] for e in t if e[0] == "begin_pass") for t in native] == ["copy_image", "copy_image_simple"]
        for _ in range(2):
            ours = run_compile(patched, 0x1D5130, caching)
            assert len(ours) == 4 and ours[:2] == native, len(ours)
            want = [("begin_pass", e[1], e[2], e[3], "copy_image_v011w_026g", e[5]) if e[0] == "begin_pass" else e
                    for e in native[0]]
            assert ours[2] == want and ours[3] == native[1]
    for m in (stock, patched):
        m.stubs = {}
    print("  ok effect_copy_image::compile (building, caching): techniques 0..1 the original's, 2..3 their twins,"
          " 2 with ps copy_image_v011w_026g (every state the same), twice")


def copy_technique(m, drawn):
    post_stage(m, drawn)
    m.w(POST_STAGE + 0xB4, COPY_EFFECT)
    m.w(COPY_EFFECT + 0x5620, 7)
    m.run(0x1B2DA5, {0x1B2DB5}, regs={UC_X86_REG_EBP: POST_STAGE})
    assert m.emu.reg_read(UC_X86_REG_EAX) == COPY_EFFECT
    return m.r(COPY_EFFECT + 0x5620)


def check_copy(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert copy_technique(m, drawn) == 0, label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(300)})
    insert(patched, PROJECT)
    assert copy_technique(patched, LOBBY_SCENE) == 0, "the lobby's frame"
    assert copy_technique(patched, RENDER_SCENE) == 2, "0.11e's gamma copy on the marked scene"
    remove(patched, PROJECT)
    assert copy_technique(patched, RENDER_SCENE) == 0, "removed"
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 300}})
    insert(patched, PROJECT)
    assert copy_technique(patched, RENDER_SCENE) == 0, "a profile without 0.11e's post"
    remove(patched, PROJECT)
    print("  ok the post stage's gamma copy: technique 0 before a marked project, on the lobby's scene, after the"
          " removal and for a profile without 0.11e's post; on the marked scene with it technique 2")


def check_god_rays_compile(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (0, 1):
        native = run_compile(stock, 0x1D2A40, caching)
        assert ([next(e[4] for e in t if e[0] == "begin_pass") for t in native]
                == ["god_rays_mask", "god_rays", "god_rays_apply"]), native
        for _ in range(2):
            ours = run_compile(patched, 0x1D2A40, caching)
            assert len(ours) == 6 and ours[:3] == native, len(ours)
            want = [("begin_pass", e[1], e[2], e[3], "god_rays_v011w", e[5]) if e[0] == "begin_pass" else e
                    for e in native[1]]
            assert ours[3] == native[0] and ours[4] == want and ours[5] == native[2]
    for m in (stock, patched):
        m.stubs = {}
    print("  ok effect_god_rays::compile (building, caching): techniques 0..2 the original's, 3..5 their twins,"
          " 4 with ps god_rays_v011w (every state the same), twice")


GOD_RAYS_EFFECT = HEAP + 0x3D0000


def god_rays_rays(m, drawn):
    stage(m, drawn, 1)
    m.w(ATMOSPHERE + 0x54, GOD_RAYS_EFFECT)
    m.w(GOD_RAYS_EFFECT + 0x5620, 7)
    m.stubs = {}
    m.run(0x1A55C7, {0x1A55D4}, regs={UC_X86_REG_EBX: ATMOSPHERE})
    assert m.emu.reg_read(UC_X86_REG_EAX) == GOD_RAYS_EFFECT
    return m.r(GOD_RAYS_EFFECT + 0x5620)


def god_rays_apply(m, drawn):
    stage(m, drawn, 1)
    m.w(ATMOSPHERE + 0x54, GOD_RAYS_EFFECT)
    m.w(GOD_RAYS_EFFECT + 0x5620, 7)
    m.stubs = {}
    at, sp = m.run(0x1A56EC, {0x1A56F9, 0x1A5751}, regs={UC_X86_REG_EBX: ATMOSPHERE})
    assert m.emu.reg_read(UC_X86_REG_ESP) == sp, "the stack as at the site"
    if at == 0x1A56F9:
        assert m.emu.reg_read(UC_X86_REG_EAX) == GOD_RAYS_EFFECT
        return ("applied", m.r(GOD_RAYS_EFFECT + 0x5620))
    return ("skipped", None)


def check_god_rays(stock, patched):
    for m, label in ((stock, "the original"), (patched, "before any project")):
        for drawn in (RENDER_SCENE, LOBBY_SCENE):
            assert god_rays_rays(m, drawn) == 1, label
            assert god_rays_apply(m, drawn) == ("applied", 2), label
    patched.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(300)})
    insert(patched, PROJECT)
    assert god_rays_rays(patched, LOBBY_SCENE) == 1, "the lobby's frame"
    assert god_rays_apply(patched, LOBBY_SCENE) == ("applied", 2), "the lobby's frame"
    assert god_rays_rays(patched, RENDER_SCENE) == 4, "0.11e's rays on the marked scene"
    assert god_rays_apply(patched, RENDER_SCENE) == ("skipped", None), "no apply over the frame on the marked scene"
    remove(patched, PROJECT)
    assert god_rays_rays(patched, RENDER_SCENE) == 1, "removed"
    assert god_rays_apply(patched, RENDER_SCENE) == ("applied", 2), "removed"
    set_project(patched, PROJECT, GAME_SCENE, {"srp_renderer_v011w": {"inscatter_distance": 300}})
    insert(patched, PROJECT)
    assert god_rays_rays(patched, RENDER_SCENE) == 1, "a profile without 0.11e's post"
    assert god_rays_apply(patched, RENDER_SCENE) == ("applied", 2), "a profile without 0.11e's post"
    remove(patched, PROJECT)
    print("  ok the god-rays pass: technique 1 for the rays and their apply over the frame before a marked project,"
          " on the lobby's scene, after the removal and for a profile without 0.11e's post; on the marked scene with"
          " it technique 4 and no apply (the pass's end, the stack as at the site)")


def cone_pass(m, ps, vertex_input, config):
    """compile_begin to its begin_pass: (the VS in EAX, the PS pushed for it, the configuration)."""
    emu = m.emu
    emu.mem_write(rig.COMPILER, bytes(rig.COMPILER_SIZE))
    emu.mem_write(rig.COMPILER + 0x61F4C, b"\x01")
    emu.mem_write(rig.SHADER_CONFIG, bytes(range(0x10, 0x20)))
    emu.mem_write(rig.MATERIAL_OPTIONS, struct.pack("<BxxxiIi", vertex_input, -1, 0, -1))
    emu.mem_write(rig.CFG, rig.relocated_config(config, rig.CFG))
    m.run(0x1CD0B0, {0x1CD1BC}, stack=(RET, m.name("vertex_base"), m.name(ps), rig.COMPILER, rig.SHADER_CONFIG,
                                       rig.CFG, rig.MATERIAL_OPTIONS))
    esp = emu.reg_read(rig.UC_X86_REG_ESP)
    return (m.text(emu.reg_read(UC_X86_REG_EAX)), m.text(m.r(esp + 8)), bytes(emu.mem_read(rig.SHADER_CONFIG, 16)))


def check_cones(stock, patched):
    marked = {"srp_cone_v011w": {"value": True, "is_model_parameter": False}, "use_tdiffuse": {"value": True}}
    cases = 0
    for ps in ("forward_volume_cone_base", "forward_volume_sphere_base", "forward_base"):
        for vertex_input in (0, 1, 2, 3, 4, 5, 6, 7, 8, 0x0B, 14, 0xC1):
            for config in (marked, {"use_tdiffuse": {"value": True}}, {}):
                native = cone_pass(stock, ps, vertex_input, config)
                ours = cone_pass(patched, ps, vertex_input, config)
                assert native[:2] == ("vertex_base", ps), native
                n = vertex_input & 0x3F
                twin = ps == "forward_volume_cone_base" and 1 <= n <= 6 and config is marked
                assert ours == (native[0], f"{ps}_v011w_{n}" if twin else ps, native[2]), (ps, vertex_input, ours)
                cases += 1
    print(f"  ok compile_begin's begin_pass: a marked forward_volume_cone_base pass at input 1..6 takes"
          f" forward_volume_cone_base_v011w_<input>, every other ({cases} cases) the original's PS; the VS and"
          f" the configuration as the original's")


def main():
    if len(sys.argv) != 2 and not (len(sys.argv) == 3 and sys.argv[2] == "--bloom"):
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    if len(sys.argv) == 3:
        check_wide_bloom(original, bytes(built))
        return
    print("patch 350 (v011w_render), original and patched exe")
    stock, patched = Machine(original), Machine(bytes(built))
    check(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_probes(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_composition(stock, patched)
    check_compile(stock, patched)
    check_sky(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_post_compiles(stock, patched)
    check_post(stock, patched)
    check_temporal(stock, patched)
    check_aberration(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_skylight_compile(stock, patched)
    check_skylight(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_clouds_compile(stock, patched)
    check_clouds(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_tables_constants(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_cones(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_copy_compile(stock, patched)
    check_copy(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_god_rays_compile(stock, patched)
    check_god_rays(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_motion(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_bloom(stock, patched)
    stock, patched = Machine(original), Machine(bytes(built))
    check_occlusion(stock, patched)


if __name__ == "__main__":
    main()
