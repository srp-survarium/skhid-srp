#!/usr/bin/env python3
"""What tools/checks/skin_scattering.c draws, and with what. Run under tools/dev.

    skin_scattering_pairs.py <new pack's files> <replaced files> <work folder>

<work folder>/pairs lists, for each program of the new pack, a vertex program that writes what it
reads, the program it replaces and itself. A vertex program is compiled (fxc, as the game's own) from
a source written here from the pixel program's input signature: the same semantics in the same order
with the same component counts, so fxc packs them into the same registers; each output is the first
components of one vertex attribute (ATTR<n>), the position is the vertex's.

<work folder>/dxvk gets d3d11.dll and dxgi.dll: the 32-bit ones players' games load with the Vulkan
renderer, from the release archive client-patches/make_client_026g.py pins (its version, its sha256 and
each DLL's are read from that file), in that script's cache or downloaded into it.
"""
import hashlib
import io
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tarfile
import urllib.request

HERE = Path(__file__).resolve().parent
FXC = HERE.parent.parent / 'srp-026g/shaders/fxc.sh'
CLIENT = HERE.parent.parent / 'srp-026g/client-patches/make_client_026g.py'


def windows(path):
    return 'Z:' + str(path.resolve()).replace('/', '\\')


def inputs(blob):
    """[(semantic, index, component count)] of a game blob's pixel program."""
    dxbc = blob[4 + 264 * struct.unpack_from('<I', blob)[0]:]
    count, = struct.unpack_from('<I', dxbc, 28)
    for at in struct.unpack_from(f'<{count}I', dxbc, 32):
        if dxbc[at:at + 4] == b'ISGN':
            data = dxbc[at + 8:at + 8 + struct.unpack_from('<I', dxbc, at + 4)[0]]
            elements = []
            for i in range(struct.unpack_from('<I', data)[0]):
                name, index = struct.unpack_from('<2I', data, 8 + 24 * i)
                elements.append((data[name:data.index(b'\0', name)].decode(), index, data[8 + 24 * i + 20].bit_count()))
            return elements
    sys.exit('a program without an input signature')


def vertex_source(elements):
    position = [i for i, (name, _, _) in enumerate(elements) if name == 'SV_Position']
    attributes = [i for i in range(len(elements)) if i not in position]
    lines = ['struct vertex { float4 position : POSITION;']
    lines += [f'\tfloat4 a{n} : ATTR{n};' for n in range(len(attributes))]
    lines += ['};', 'struct pixel {']
    lines += [f'\tfloat{count if count > 1 else ""} e{i} : {name}{index};' for i, (name, index, count) in enumerate(elements)]
    lines += ['};', 'pixel main( vertex input )', '{', '\tpixel output;']
    lines += [f'\toutput.e{i} = input.position;' for i in position]
    lines += [f'\toutput.e{i} = input.a{n}.{"xyzw"[:elements[i][2]]};' for n, i in enumerate(attributes)]
    return '\n'.join(lines + ['\treturn output;', '}', ''])


def dxvk(folder):
    """The pinned version, its two DLLs written into `folder`."""
    pins = CLIENT.read_text()
    version = re.search(r'^DXVK_VERSION = "([^"]+)"$', pins, re.M)[1]
    digest = re.search(r'^DXVK_SHA256 = "([0-9a-f]{64})"$', pins, re.M)[1]
    dlls = dict(re.findall(r'^    "(d3d11\.dll|dxgi\.dll)": "([0-9a-f]{64})",$', pins, re.M))
    if len(dlls) != 2:
        sys.exit(f'{CLIENT.name} does not pin d3d11.dll and dxgi.dll')
    cache = Path(os.environ.get('XDG_CACHE_HOME') or Path.home() / '.cache', 'skhid', f'dxvk-{version}.tar.gz')
    if not cache.is_file():
        url = f'https://github.com/doitsujin/dxvk/releases/download/v{version}/dxvk-{version}.tar.gz'
        print(f'downloading {url}')
        with urllib.request.urlopen(url, timeout=120) as answer:
            data = answer.read()
        cache.parent.mkdir(parents=True, exist_ok=True)
        part = cache.with_suffix('.part')
        part.write_bytes(data)
        part.replace(cache)
    data = cache.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        sys.exit(f'{cache} is not the pinned DXVK {version} archive')
    folder.mkdir()
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        for name, pinned in dlls.items():
            dll = archive.extractfile(f'dxvk-{version}/x32/{name}').read()
            if hashlib.sha256(dll).hexdigest() != pinned:
                sys.exit(f'{cache}: x32/{name} is not the pinned file')
            (folder / name).write_bytes(dll)
    return version


def main():
    new, old, work = (Path(arg).resolve() for arg in sys.argv[1:4])
    sources, pairs = {}, []
    for program in sorted(path for path in new.rglob('*') if path.is_file()):
        number = sources.setdefault(vertex_source(inputs(program.read_bytes())), len(sources))
        pairs.append(f'{work / f"{number}.vs"} {old / program.relative_to(new)} {program}\n')
    for source, number in sources.items():
        (work / f'{number}.hlsl').write_text(source)
        run = subprocess.run([FXC, '/nologo', '/T', 'vs_4_0', '/E', 'main', '/Fo', windows(work / f'{number}.vs'),
                              windows(work / f'{number}.hlsl')], capture_output=True, text=True)
        if run.returncode:
            sys.exit(run.stdout + run.stderr)
    (work / 'pairs').write_text(''.join(pairs))
    print(f'{len(pairs)} pairs, {len(sources)} vertex programs, DXVK {dxvk(work / "dxvk")}')


if __name__ == '__main__':
    main()
