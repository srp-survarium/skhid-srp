"""The one-layer transparency resolve rebuilt at every row (#4472): the two olta_blend programs of the
pack vostok-glass, which vostok_glass_pack.py builds.

A use_olta material (the see-through G-buffer glass: windows, flasks, lamp glass) is kept on odd rows;
the even rows show what is behind it, and olta_blend mixes the two (renderer-026g.md 9.3). The game's
programs give both rows of a pair one value: the glass and the room at half the rows, in two-row steps
fixed to the screen, horizontal lines across the glass. sm_4_0/olta_blend.ps keeps each row's own layer
and takes the other from that layer's rows around it. _0 (r_shading_quality 0) keeps the room as sharp
as the game's _0, _3 as soft as its _3. Needs Wine and fxc (fxc.sh) and dbgrab.
"""
import hashlib
from pathlib import Path
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
STOCK_DB_SHA = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
FAMILY = 'shaders/sm_4_0/olta_blend.ps/'
PROGRAMS = {  # key: (the game's blob, ROOM_BLUR)
    '_0' + '_' * 65: ('b52042290f88cff58dad5dbc5957a3f5e926a51da53bf65d969b6cd4e474d79f', 0),
    '_3' + '_' * 65: ('1c4abeb965a03a3771c9f1a848a67624d8e0bda3d182a2e0bfe56b6abe71be71', 1),
}


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', chr(92))


def olta_programs(db, dbgrab, work):
    """{path: (resource, the game's sha256)} of both programs, compiled in `work` (a new folder)."""
    work.mkdir()
    subprocess.run([dbgrab, db, 'get', FAMILY, work], check=True, stdout=subprocess.DEVNULL)
    files = {}
    for key, (digest, blur) in PROGRAMS.items():
        stock = (work / (FAMILY + key).replace('/', '__')).read_bytes()
        header = 4 + 264 * struct.unpack_from('<I', stock)[0]
        if hashlib.sha256(stock).hexdigest() != digest or stock[header:header + 4] != b'DXBC':
            sys.exit(f'{FAMILY}{key} is not the game\'s')
        compiled = work / f'{blur}.dxbc'
        subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                        '/D', f'ROOM_BLUR={blur}', '/Fo', windows(compiled), windows(HERE / 'sm_4_0/olta_blend.ps')],
                       check=True, stdout=subprocess.DEVNULL)
        files[FAMILY + key] = (stock[:header] + compiled.read_bytes(), digest)
    return files
