#!/usr/bin/env python3
"""Check patch 424 with fxc, its reflection, and the installed cook in Unicorn.

    python3 check_shader_model_026g.py <original survarium.exe>
"""
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from unicorn.x86_const import UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP

import patch_026g as base
from check_rain_v021d_026g import HEAP, Machine

SHADERS = Path(__file__).resolve().parents[1] / "shaders"
sys.path.insert(0, str(SHADERS))
from shader_models import pair

DEVICE = HEAP + 0x480000
COOK = HEAP + 0x481000
SOURCE = HEAP + 0x482000
FILE = HEAP + 0x490000

VERTEX = """
cbuffer View { float4x4 projection; }
float4 main(float4 position : POSITION) : SV_Position {
    return mul(projection, position);
}
"""
PIXEL = """
Texture2D t_position;
SamplerState s_position;
float4 main(float2 uv : TEXCOORD0) : SV_Target {
#if MODEL == 5
    return t_position.GatherRed(s_position, uv);
#else
    return t_position.SampleLevel(s_position, uv, 0).xxxx;
#endif
}
"""


def win(p):
    return 'Z:' + str(p.resolve()).replace('/', '\\')


def fxc(tmp, stage, version, source):
    src = tmp / f'{stage}.hlsl'
    out = tmp / f'{stage}{version}.dxbc'
    src.write_text(source)
    subprocess.run([SHADERS / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/WX', '/T', f'{stage}_{version}_0',
                    '/D', f'MODEL={version}', '/Fo', win(out), win(src)], check=True)
    return out.read_bytes()


def loaded(m, code, includes, level):
    file = struct.pack('<I', includes) + bytes(264*includes) + code
    m.emu.mem_write(FILE, file)
    m.w(COOK + 12, SOURCE)
    m.w(0x2260478, DEVICE if level else 0)
    m.w(DEVICE + 0x124, level)
    # From the return of the managed file view at 0x3DCA64 through the
    # native prefix calculation, the installed hook and BOTH source stores.
    _, sp = m.run(0x3DCA69, {0x3DCA92}, {ESI: COOK}, stack=[0]*8 + [FILE, len(file)])
    assert m.emu.reg_read(ESP) == sp
    assert bytes(m.emu.mem_read(FILE, len(file))) == file
    at, size = m.r(SOURCE + 0x120), m.r(SOURCE + 0x12C)
    assert FILE <= at and at + size == FILE + len(file)
    return bytes(m.emu.mem_read(at, size))


def check(m, tmp):
    pairs = {}
    for stage, source in [('vs', VERTEX), ('ps', PIXEL)]:
        four, five = (fxc(tmp, stage, model, source) for model in (4, 5))
        pairs[stage] = four, five
        dual = pair(four, five)
        # fxc must still recognize the whole file as the original SM4.
        out = tmp / 'dual.dxbc'
        out.write_bytes(dual)
        listing = subprocess.check_output([SHADERS / 'fxc.sh', '/nologo', '/dumpbin', win(out)])
        assert f'{stage}_4_0'.encode() in listing
        for includes in [0, 3]:
            for level in [0, 0x9300, 0xA000, 0xA100, 0xB000, 0xB100]:
                assert loaded(m, dual, includes, level) == (five if level >= 0xB000 else dual)
                assert loaded(m, four, includes, level) == four
            for other in (dual.replace(b'SRP5', b'ABCD'), dual[:-4], dual + bytes(4)):
                assert loaded(m, other, includes, 0xB000) == other

    changed = fxc(tmp, 'ps', 5, PIXEL.replace('t_position', 't_other'))
    for wrong in [pairs['vs'][1], changed]:
        try:
            pair(pairs['ps'][0], wrong)
        except ValueError:
            continue
        raise AssertionError('unmatched alternative')
    print('shader_model: vertex and pixel, empty and three includes, six device states, '
          'plain, paired, truncated, unmarked and mismatched programs passed')


def main():
    original = Path(sys.argv[1]).read_bytes()
    code = Path(base.default_bin("section")).read_bytes()
    built, _ = base.build(original, "section", code, None, Path(base.late_join_bin()).read_bytes())
    with tempfile.TemporaryDirectory() as work:
        check(Machine(bytes(built)), Path(work))


if __name__ == '__main__':
    main()
