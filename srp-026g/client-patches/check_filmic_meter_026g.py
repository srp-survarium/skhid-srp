#!/usr/bin/env python3
"""Run the launch choice and the meter and post compilers in the patched 0.26g image."""
from pathlib import Path
import sys

import patch_026g as base
import check_hud_options_026g as options
from check_rain_v021d_026g import Machine, compile_stubs, run_compile
from check_v011w_render_026g import POST_COMPILES, check_post_compiles


def launch(built, config):
    run = options.Run(built)
    kept, _ = run.process_start(user_cfg=config)
    assert kept
    m = Machine(built)
    for name, rva, vsize, *_ in base.Headers(built).sections(built):
        if name == base.ARENA_DATA_NAME:
            at = base.IMAGE_BASE + rva
            m.emu.mem_write(at, bytes(run.emu.mem_read(at, vsize)))
            return m
    raise AssertionError("missing arena data")


def compare(reference, trial, filmic):
    for m in (reference, trial):
        compile_stubs(m)
    alternatives = {
        'complex_post_process_blend': 'filmic_blend',
        'complex_post_process_blend_v011w_026g': 'filmic_weather',
        'complex_post_process_blend_v011w_dof': 'filmic_weather_dof',
        'complex_post_process_blend_v011w_bokeh': 'filmic_weather_bokeh',
        'gather_luminance': 'filmic_histogram',
    }
    for caching in [0, 1]:
        seen = set()
        for start in [0x1D4C90, *(address for address, _ in POST_COMPILES.values())]:
            classic = run_compile(reference, start, caching)
            if start == 0x1D4C90:
                assert [e[4] for t in classic for e in t if e[0] == 'begin_pass'] == [
                    'gather_log_luminance', 'gather_luminance', 'gather_exp_luminance']
            expected = []
            for technique in classic:
                calls = []
                for e in technique:
                    if e[0] == 'begin_pass':
                        seen.add(e[4])
                        if filmic:
                            e = (*e[:4], alternatives.get(e[4], e[4]), e[5])
                    calls.append(e)
                expected.append(calls)
            for _ in range(2):
                assert run_compile(trial, start, caching) == expected, (hex(start), caching, filmic)
        assert alternatives.keys() <= seen


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    built = bytes(built)
    check_post_compiles(Machine(original), Machine(built))
    reference = Machine(built)
    for config in [b"", b"srp_tone_mapping classic\r\n", b"srp_tone_mapping unknown\r\n",
                   b"srp_tone_mapping filmic\r\n"]:
        compare(reference, launch(built, config), b"filmic" in config)
    print("  ok startup, all three DOF configurations, weather and luminance on both compiler paths")


if __name__ == "__main__":
    main()
