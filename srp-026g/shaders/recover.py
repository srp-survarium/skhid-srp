#!/usr/bin/env python3
"""Recover the HLSL of shipped shaders: compile a source for every shipped permutation of a family with
the game's compiler and compare it with the shipped bytecode. Works on any build's resources.db (0.10b
to 0.26g); run it under tools/dev (python3, Wine).

  recover.py verify <db>                               check the complete 0.26g reference build
  recover.py perms <db> <family>                       the permutations, their /D and include records
  recover.py listing <db> <family> [<permutation>]     fxc's disassembly of a shipped blob
  recover.py check <db> <family> <source> [options]    compile and compare every permutation
  recover.py inventory <db> <out.tsv> [label=dir ...]  every family, and how each source tree's file of its
                                                       name compiles as it is
  recover.py builds <db> <other db> ...                per family, how many permutations' bytecode the
                                                       other builds ship too
  recover.py registry <db>                             the define slots of the permutation names
  recover.py vary <db> <family> <template> [--as <file>] [--perm P ...]
                                                       compile every combination of a template's
                                                       alternatives and rank them by distance to the
                                                       shipped blobs (below)
  recover.py tables <db> [--build 0.21d=<db> ...] [--vostok <dir>]
                                                       rewrite families.tsv (and families-021d.tsv with
                                                       0.21d's db) from the harness: never edit them by hand

<family> is `<name>.<ps|vs|gs>` (`copy_image.ps`). check's options: --perm P (repeatable, else all),
--define NAME=VALUE (repeatable, added to every compile), --diffs N (disassembly diffs shown, default 1),
--jobs N (fxc runs at once, at most 4), --over DIR (below). Exit status of check: 0 when every
permutation is identical.

A tree may be layered: `--over DIR` (check, vary) compiles the source in a copy of DIR with the
source's own folder copied over it, so the folder's files take precedence and the rest is DIR's (the
0.21d overlay `stock-021d/sm_4_0/` over `stock/sm_4_0/`; the source need not exist in the folder, only
in DIR). inventory's `label=dir:base` is the same.

A shipped blob is `shaders/sm_4_0/<family>/<permutation>`: a u32 count, that many include records (260
bytes of path, a u32 mtime, in the order fxc opened the files), the DXBC. The permutation name has one
slot per macro of the engine's list (ORDERS, read from each build's exe): the macro's decimal value when
`shaders/masks` lists it for the family, `_` otherwise. The list that fits is chosen by the db itself
(`registry`); a compile gets the family's listed macros, with their values, as /D, in slot order.

Verdicts per permutation:
  identical   the DXBC is byte for byte the shipped one (container checksum included)
  close       same declarations, signatures, reflection and opcode counts. Operands (including float
              constants) can differ. This is a search hint only.
  differs     anything else: the instruction counts and the first differing line of the disassemblies
  error       fxc refused the source
fxc runs are cached by everything they read (the compiler, the flags, the defines, the source and every
file it includes) in ~/.cache/skhid-shader-recover (SHADER_RECOVER_CACHE). A run that gives no result in
SHADER_RECOVER_TIMEOUT seconds (300) is killed and tried once more.
"""
import argparse
import collections
import concurrent.futures
import difflib
import functools
import hashlib
import importlib.util
import os
from pathlib import Path
import re
import shutil
import signal
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROFILES = {'ps': 'ps_4_0', 'vs': 'vs_4_0', 'gs': 'gs_4_0'}
FLAGS = ['/nologo', '/Zpr', '/O3', '/E', 'main']
RECORD = 264
CACHE = Path(os.environ.get('SHADER_RECOVER_CACHE', Path.home() / '.cache/skhid-shader-recover'))
FXC_TIMEOUT = int(os.environ.get('SHADER_RECOVER_TIMEOUT', 300))


def windows(path):
    return 'Z:' + str(Path(path).resolve()).replace('/', '\\')


def repo_root():
    common = subprocess.check_output(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
                                     cwd=HERE, text=True).strip()
    return Path(common).parent


LAYERED = {}


def layered(*dirs):
    """One folder holding the files of `dirs`, the first's taking precedence (a copy made once per run,
    removed at exit): an overlay of a few files over a whole tree compiles as one folder."""
    dirs = tuple(Path(d).resolve() for d in dirs)
    if len(dirs) == 1:
        return dirs[0]
    if dirs not in LAYERED:
        import atexit
        merged = Path(tempfile.mkdtemp(prefix='recover-layered-'))
        atexit.register(shutil.rmtree, merged, True)
        for d in reversed(dirs):
            shutil.copytree(d, merged, dirs_exist_ok=True)
        LAYERED[dirs] = merged
    return LAYERED[dirs]


def tree_dirs(spec):
    """`dir` or `dir:base[:base ...]` as the folder to compile in."""
    return layered(*spec.split(':'))


def load_bcw():
    spec = importlib.util.spec_from_file_location('bcw', HERE.parent / 'scripts/research-mode/bcw.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ---- the archive -------------------------------------------------------------------------------------

class Db:
    """A resources.db read with dbgrab (tools/re-kit/common/dbgrab; DBGRAB overrides)."""

    def __init__(self, path):
        self.path = Path(path)
        self.dbgrab = os.environ.get('DBGRAB', repo_root() / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
        if not Path(self.dbgrab).exists():
            sys.exit(f'no dbgrab at {self.dbgrab}: cargo build --release in tools/re-kit/common/dbgrab, or set DBGRAB')
        listing = subprocess.check_output([self.dbgrab, self.path, 'list', 'shaders/'], text=True)
        self.families = collections.defaultdict(list)
        for line in listing.splitlines():
            parts = line.split('\t')[0].split('/')
            if len(parts) == 4 and parts[1] == 'sm_4_0':
                self.families[parts[2]].append(parts[3])
        for perms in self.families.values():
            perms.sort()
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([self.dbgrab, self.path, 'get', 'shaders/masks', tmp], check=True, stdout=subprocess.DEVNULL)
            masks = load_bcw().load(str(Path(tmp) / 'shaders__masks'))
        self.masks = {f'{name}.{ext}': list(names) for name, table in masks.items() for ext, names in table.items()}

    @functools.cached_property
    def registry(self):
        return Registry(self.families, self.masks)

    def blobs(self, families):
        """{family: {permutation: Blob}} for the given families, read in one pass."""
        out, wanted = collections.defaultdict(dict), set(families)
        prefix = f'shaders/sm_4_0/{families[0]}/' if len(wanted) == 1 else 'shaders/sm_4_0/'
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([self.dbgrab, self.path, 'get', prefix, tmp], check=True, stdout=subprocess.DEVNULL)
            for entry in os.scandir(tmp):
                _, _, family, perm = entry.name.split('__', 3)
                if family in wanted:
                    out[family][perm] = Blob(Path(entry.path).read_bytes())
        return out


class Blob:
    def __init__(self, data):
        count, = struct.unpack_from('<I', data)
        self.includes = []
        for i in range(count):
            at = 4 + RECORD * i
            self.includes.append((data[at:at + 260].split(b'\0')[0].decode('latin1'),
                                  struct.unpack_from('<I', data, at + 260)[0]))
        self.dxbc = Dxbc(data[4 + RECORD * count:])


class Dxbc:
    def __init__(self, data):
        assert data[:4] == b'DXBC', 'not a DXBC container'
        self.data = data
        count, = struct.unpack_from('<I', data, 28)
        self.chunks = {}
        for at in struct.unpack_from(f'<{count}I', data, 32):
            size, = struct.unpack_from('<I', data, at + 4)
            self.chunks[data[at:at + 4].decode('latin1')] = data[at + 8:at + 8 + size]
        self.sha = hashlib.sha256(data).hexdigest()

    def instructions(self):
        """The SHDR tokens, split into (declarations, instructions), each a list of token tuples."""
        shdr = self.chunks.get('SHDR') or self.chunks.get('SHEX', b'')
        words = struct.unpack_from(f'<{len(shdr) // 4}I', shdr)
        decls, code, at = [], [], 2
        while at < len(words):
            opcode = words[at] & 0x7FF
            length = words[at + 1] if opcode == 0x35 else (words[at] >> 24) & 0x7F
            length = max(length, 1)
            (decls if opcode == 0x35 or 0x58 <= opcode <= 0x6A else code).append(words[at:at + length])
            at += length
        return decls, code

    def signature(self, chunk):
        """'NAME<index>@v<register>' of each element of ISGN or OSGN."""
        data = self.chunks.get(chunk, b'')
        if not data:
            return []
        count, = struct.unpack_from('<I', data)
        out = []
        for i in range(count):
            name, index, _, _, register = struct.unpack_from('<5I', data, 8 + 24 * i)
            out.append(f'{data[name:data.index(b"\0", name)].decode()}{index}@{register}')
        return out

    def instruction_count(self):
        stat = self.chunks.get('STAT')
        return struct.unpack_from('<I', stat)[0] if stat else len(self.instructions()[1])


# ---- the permutation names ---------------------------------------------------------------------------

# The engine's macro lists, by build: fill_shader_macro_list appends the five option globals (the
# render_cc list at options+0; their slots are the masks' own evidence, the same in both builds), then
# fill_shader_configuration_macros its 62 in the order below (the macro names it pushes).
GLOBALS = 'PARTICLE_QUALITY SHADING_QUALITY POST_PROCESS_QUALITY LIGHTING_QUALITY SHADOWMAP_QUALITY'
ORDERS = {
    # 0x3C9B40 / 0x3C9B80; the vertex input type through its own helper 0x3C9730, after the light type.
    '0.26g': (GLOBALS, '''TDIFFUSE TNORMAL TDETAIL_NORMAL ALPHA_TEST VERTEX_ALPHA_TEST PARALLAX TRANSLUCENCY
        TSPECULAR_COLOR TFRESNEL TROUGHNESS EMISSIVE TDETAIL USE_SUBUV TTRANSPARENCY REFLECTION
        USE_GRASS_FRESNEL_EFFECT LIGHT_TYPE VERTEX_INPUT_TYPE USE_BOKEH_DOF USE_BOKEH_IMAGE VARIATION_MASK
        SHADOWED_LIGHT TALPHABLENDED_DIFFUSE TALPHABLENDED_NORMAL NUM_USED_TERRAIN_LAYERS USED_TERRAIN_HEIGHT_MASK
        LOD_INDEX USE_SPECULAR_LIGHTING USE_INSTANCING VERTEX_BLENDED_TECHNIQUE VERTEX_BLENDED_TILED_MASK
        ALPHA_TEST_CONSIDER_VERTEX_BLEND VERTEX_BLENDED_NORMAL VERTEX_BLENDED_SPECULAR USE_INDIRECT_SPECULAR
        USE_IMAGE_GRAIN ENV_PROBE_GEOMETRY_TYPE USE_DIFFUSE_MASKED_COLOR USE_DIFFUSE_MASKED_COLOR_BY_HUE
        USE_UV_SCROLLING USE_NORMAL_WAVES USE_FUZZINESS TERRAIN_BLEND_MODE USE_SOFT_EDGES USE_THICKNESS_MAP
        USE_SUBSURFACE_SCATTERING_MASK_MAP USE_DISPLACEMENT USE_OLTA WIND_MOTION DECAL_MATERIAL DECAL_TYPE
        POST_PROCESS_BLUR_KERNEL TANISOTROPIC_DIRECTION ANISOTROPIC_MATERIAL USE_AO_TEXTURE
        USE_ORGANIC_SCATTERING_AMOUNT_MASK USE_ORGANIC_SCATTERING_DEPTH_TEXTURE
        USE_ORGANIC_BACK_ILLUMINATION_TEXTURE USE_ORGANIC_SUBDERMAL_TEXTURE SEQUENCE REFLECTION_MASK
        LOCAL_REFLECTIONS'''),
    # 0.21d (its PDB's exe): the configuration names pushed from 0x2710BA to 0x271676.
    '0.21d': (GLOBALS, '''TDIFFUSE TNORMAL TDETAIL_NORMAL ALPHA_TEST VERTEX_ALPHA_TEST PARALLAX TRANSLUCENCY
        TSPECULAR_COLOR TFRESNEL TROUGHNESS EMISSIVE TDIFFUSE_POWER TDETAIL USE_SUBUV TTRANSPARENCY REFLECTION
        USE_GRASS_FRESNEL_EFFECT LIGHT_TYPE VERTEX_INPUT_TYPE USE_BOKEH_DOF USE_BOKEH_IMAGE VARIATION_MASK
        SHADOWED_LIGHT TALPHABLENDED_DIFFUSE TALPHABLENDED_NORMAL NUM_USED_TERRAIN_LAYERS USED_TERRAIN_HEIGHT_MASK
        LOD_INDEX USE_SPECULAR_LIGHTING USE_INSTANCING VERTEX_BLENDED_DIFFUSE VERTEX_BLENDED_MASK
        VERTEX_BLENDED_NORMAL VERTEX_BLENDED_SPECULAR USE_INDIRECT_SPECULAR USE_IMAGE_GRAIN
        ENV_PROBE_GEOMETRY_TYPE USE_DIFFUSE_MASKED_COLOR USE_DIFFUSE_MASKED_COLOR_BY_HUE USE_UV_SCROLLING
        USE_NORMAL_WAVES USE_FUZZINESS TERRAIN_BLEND_MODE USE_SOFT_EDGES USE_THICKNESS_MAP
        USE_SUBSURFACE_SCATTERING_MASK_MAP USE_DISPLACEMENT USE_OLTA WIND_MOTION DECAL_MATERIAL DECAL_TYPE
        POST_PROCESS_BLUR_KERNEL TANISOTROPIC_DIRECTION ANISOTROPIC_MATERIAL USE_AO_TEXTURE
        USE_ORGANIC_SCATTERING_AMOUNT_MASK USE_ORGANIC_SCATTERING_DEPTH_TEXTURE
        USE_ORGANIC_BACK_ILLUMINATION_TEXTURE USE_ORGANIC_SUBDERMAL_TEXTURE SEQUENCE REFLECTION_MASK
        LOCAL_REFLECTIONS'''),
}
ORDERS = {build: ['GLOBAL_' + n for n in g.split()] + ['CONFIG_' + n for n in c.split()]
          for build, (g, c) in ORDERS.items()}
# 0.10b (and 0.1.1a, b): vostok's scripts/vostok/shaders/registry.py, recovered from its engine source
# (options.cpp's render_cc chain, shader_macros.cpp) and proven by all 3,402 of its blobs.
ORDERS['0.10b'] = ['GLOBAL_' + n for n in '''SHADING_QUALITY POST_PROCESS_QUALITY LIGHTING_QUALITY
    USE_VEGETATION_TRAMPLE USE_POISSON_DISC_SHADOW_FILTER USE_SCREENSPACE_REFLECTIONS_MASK
    UPDATE_SHADOWS_EVERY_FRAME USE_16BIT_RT SSAO_NUM_SAMPLES NUM_MAX_LIGHT_INSTANCES CASCADED_SHADOW_MAP_SIZE
    USE_GOD_RAYS SHADOWMAP_QUALITY SPOT_SHADOWMAP_SIZE SHADOWMAP_SIZE ORGANIC_IRRADIANCE_TEXTURE_SIZE
    ALLOW_STEEPPARALLAX MASTER_GOLD'''.split()] + ['CONFIG_' + n for n in '''TDIFFUSE TNORMAL TDETAIL_NORMAL
    ALPHA_TEST PARALLAX TRANSLUCENCY TSPECULAR_COLOR TFRESNEL TROUGHNESS EMISSIVE TDIFFUSE_POWER TDETAIL USE_SUBUV
    TTRANSPARENCY REFLECTION USE_GRASS_FRESNEL_EFFECT LIGHT_TYPE VERTEX_INPUT_TYPE USE_BOKEH_DOF USE_BOKEH_IMAGE
    VARIATION_MASK SHADOWED_LIGHT TALPHABLENDED_DIFFUSE TALPHABLENDED_NORMAL USE_BOUND_NORMALS
    USE_UP_DIRECTIONAL_NORMALS USE_DIFFUSE_AS_SPECULAR NUM_USED_TERRAIN_LAYERS USED_TERRAIN_HEIGHT_MASK LOD_INDEX
    USE_SPECULAR_LIGHTING VERTEX_BLENDED_DIFFUSE VERTEX_BLENDED_MASK VERTEX_BLENDED_NORMAL VERTEX_BLENDED_SPECULAR
    USE_INDIRECT_SPECULAR USE_IMAGE_GRAIN ENV_PROBE_CLIP_BY_NORMAL ENV_PROBE_WITH_SHADOWS ENV_PROBE_GEOMETRY_TYPE
    USE_DIFFUSE_MASKED_COLOR USE_DIFFUSE_MASKED_COLOR_BY_HUE USE_UV_SCROLLING USE_NORMAL_WAVES USE_FUZZINESS
    TERRAIN_BLEND_MODE USE_SOFT_EDGES USE_THICKNESS_MAP USE_SUBSURFACE_SCATTERING_MASK_MAP USE_OLTA WIND_MOTION
    DECAL_MATERIAL DECAL_TYPE POST_PROCESS_BLUR_KERNEL TANISOTROPIC_DIRECTION ANISOTROPIC_MATERIAL USE_AO_TEXTURE
    USE_ORGANIC_SCATTERING_AMOUNT_MASK USE_ORGANIC_SCATTERING_DEPTH_TEXTURE USE_ORGANIC_BACK_ILLUMINATION_TEXTURE
    USE_ORGANIC_SUBDERMAL_TEXTURE SEQUENCE REFLECTION_MASK LOCAL_REFLECTIONS'''.split()]


DECIMAL = re.compile(r'-?(0|[1-9][0-9]*)')


class Registry:
    """The macro of each slot of the permutation names. The db fixes a masked macro's slot when the
    families' names of minimal length (every value one digit) leave it one; the engine's list of the
    build (ORDERS) names every slot, and the one taken is the list that agrees with every slot the db
    fixes and parses every permutation name of the db."""

    def __init__(self, families, masks):
        self.masks, self.families = masks, families
        self.length = min(len(p) for perms in families.values() for p in perms)
        self.fixed = solve_slots(families, masks, self.length)
        tried = []
        for build, order in ORDERS.items():
            if len(order) != self.length or any(order[s] != n for n, s in self.fixed.items()):
                tried.append(f'{build}: disagrees with the slots the db fixes')
                continue
            self.build, self.order, self.cache = build, order, {}
            bad = sum(1 for f, perms in families.items() for p in perms if self.parse(f)[p] is None)
            if not bad:
                break
            tried.append(f'{build}: {bad} names do not parse')
        else:
            raise SystemExit('no known macro list fits this db (' + '; '.join(tried) + ')')
        self.unregistered = sorted({n for names in masks.values() for n in names} - set(self.order))

    def parse(self, family):
        """{perm: [(macro, value)] or None}; a digit run over several slots is cut into decimals, and when
        it can be cut several ways, into the values the family's other names show for those macros."""
        if family in self.cache:
            return self.cache[family]
        listed = set(self.masks.get(family, []))
        readings = {p: self.readings(p, listed) for p in self.families[family]}
        seen = collections.defaultdict(set)
        for options in readings.values():
            if len(options) == 1:
                for name, value in options[0]:
                    seen[name].add(value)
        out = {}
        for perm, options in readings.items():
            if len(options) > 1:
                options = [o for o in options if all(v in seen[n] for n, v in o)]
            out[perm] = options[0] if len(options) == 1 else None
        self.cache[family] = out
        return out

    def readings(self, perm, listed):
        """Every way the name reads as values of the listed macros, in slot order."""
        states = [(0, ())]
        for name in self.order:
            following = []
            for at, values in states:
                if name not in listed:
                    if perm.startswith('_', at):
                        following.append((at + 1, values))
                    continue
                for end in range(at + 1, min(len(perm), at + 12) + 1):
                    if DECIMAL.fullmatch(perm, at, end):
                        following.append((end, values + ((name, perm[at:end]),)))
            states = following
        return [list(values) for at, values in states if at == len(perm)]

    def defines(self, family, perm):
        """[(macro, value)] of one permutation name, in slot order."""
        reading = self.parse(family)[perm]
        if reading is None:
            raise ValueError(f'{family}/{perm}: does not parse')
        return reading


def solve_slots(families, masks, length):
    """{macro: slot} for the macros whose slot the db leaves one choice: a family's names of minimal
    length hold its masked macros' values on the slots with digits."""
    candidates, groups = {}, []
    for family, perms in families.items():
        names = masks.get(family, [])
        short = [p for p in perms if len(p) == length]
        if not names or not short:
            continue
        slots = frozenset(i for p in short for i, c in enumerate(p) if c != '_')
        groups.append((names, slots))
        for name in names:
            candidates[name] = candidates.get(name, set(range(length))) & slots
    changed = True
    while changed:
        changed = False
        for name, slots in candidates.items():
            if len(slots) == 1:
                for other, theirs in candidates.items():
                    if other != name and slots & theirs:
                        theirs -= slots
                        changed = True
        for names, slots in groups:
            for slot in slots:
                takers = [n for n in names if slot in candidates[n]]
                if len(takers) == 1 and candidates[takers[0]] != {slot}:
                    candidates[takers[0]] = {slot}
                    changed = True
    return {n: next(iter(s)) for n, s in candidates.items() if len(s) == 1}


# ---- the compiler ------------------------------------------------------------------------------------

def compiler_dir():
    path = os.environ.get('DXSDK_SHADER_COMPILER')
    if not path:
        path = subprocess.check_output(['nix', 'build', '-f', HERE / 'fxc.nix', '--no-link', '--print-out-paths'],
                                       text=True).strip() + '/bin'
        os.environ['DXSDK_SHADER_COMPILER'] = path
    return Path(path)


INCLUDE = re.compile(rb'^\s*#\s*include\s*"([^"]+)"', re.M)


def closure(source):
    """Every file the source can include (quoted includes, relative to the including file), for the cache key."""
    seen, todo = {}, [Path(source).resolve()]
    while todo:
        path = todo.pop()
        if path in seen or not path.exists():
            continue
        seen[path] = path.read_bytes()
        todo += [(path.parent / m.decode('latin1')).resolve() for m in INCLUDE.findall(seen[path])]
    return seen


LISTING_HEADER = re.compile(r'Generated by|fxc /nologo|Z:\\')


def run_fxc(args):
    """(exit status, output) of one fxc run. The output goes to a file, not a pipe: a Wine child that
    keeps fxc's descriptors open does not hold the run up. A run past FXC_TIMEOUT seconds
    (SHADER_RECOVER_TIMEOUT) is killed with its process group and tried once more."""
    for attempt in (1, 2):
        with tempfile.TemporaryFile('w+', errors='replace') as log:
            process = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            try:
                status = process.wait(FXC_TIMEOUT)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                process.wait()
                print(f'fxc: no result in {FXC_TIMEOUT} s, killed (run {attempt} of 2)', file=sys.stderr)
                continue
            log.seek(0)
            return status, log.read()
    raise RuntimeError(f'fxc timed out twice: {" ".join(map(str, args))}')


def cache_bytes(path, data):
    """Make complete results visible atomically, even with concurrent runs or a full filesystem."""
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        try:
            f.write(data)
            f.close()
            os.replace(f.name, path)
        finally:
            Path(f.name).unlink(missing_ok=True)


def complete(data):
    return len(data) >= 32 and data[:4] == b'DXBC' and struct.unpack_from('<I', data, 24)[0] == len(data)


class Fxc:
    def __init__(self, jobs):
        self.jobs = min(jobs, 4)
        self.dir = compiler_dir()
        self.fxc = HERE / 'fxc.sh'
        ident = hashlib.sha256()
        for name in ('fxc.exe', 'D3DCompiler_43.dll'):
            ident.update((self.dir / name).read_bytes())
        self.ident = ident.hexdigest()
        (CACHE / 'dxbc').mkdir(parents=True, exist_ok=True)
        (CACHE / 'asm').mkdir(parents=True, exist_ok=True)

    @staticmethod
    def source_key(source):
        files = closure(source)
        root = Path(source).resolve().parent
        return b''.join(os.path.relpath(path, root).encode() + b'\0' + hashlib.sha256(files[path]).digest()
                        for path in sorted(files))

    def key(self, source, profile, defines, source_key=None):
        h = hashlib.sha256(self.ident.encode())
        h.update(repr((FLAGS, profile, defines)).encode())
        h.update(self.source_key(source) if source_key is None else source_key)
        return h.hexdigest()

    def compile(self, source, profile, defines, source_key=None):
        """(Dxbc, None) or (None, the compiler's errors)."""
        key = self.key(source, profile, defines, source_key)
        done, failed = CACHE / 'dxbc' / key, CACHE / 'dxbc' / (key + '.err')
        if done.exists():
            data = done.read_bytes()
            if complete(data):
                return Dxbc(data), None
        if failed.exists() and (errors := failed.read_text()):
            return None, errors
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / 'out.dxbc'
            args = [self.fxc] + FLAGS + ['/T', profile]
            for name, value in defines:
                args += ['/D', f'{name}={value}']
            status, output = run_fxc(args + ['/Fo', windows(out), windows(source)])
            if status or not out.exists():
                errors = '\n'.join(l for l in output.splitlines() if 'error' in l)
                if errors:
                    cache_bytes(failed, errors.encode())
                return None, errors or output[-2000:]
            data = out.read_bytes()
            if not complete(data):
                raise RuntimeError(f'fxc wrote incomplete bytecode for {source} ({len(data)} bytes)')
            dxbc = Dxbc(data)
            cache_bytes(done, data)
        return dxbc, None

    def disassembly(self, dxbc):
        """fxc's listing of a container: reflection, signatures and code, without fxc's own header."""
        path = CACHE / 'asm' / dxbc.sha
        if not path.exists():
            with tempfile.TemporaryDirectory() as tmp:
                blob, listing = Path(tmp) / 'in.dxbc', Path(tmp) / 'out.asm'
                blob.write_bytes(dxbc.data)
                status, output = run_fxc([self.fxc, '/nologo', '/dumpbin', '/Fc', windows(listing), windows(blob)])
                if status:
                    raise RuntimeError(f'fxc /dumpbin failed: {output[-2000:]}')
                cache_bytes(path, listing.read_text(errors='replace').encode())
        return [l.rstrip() for l in path.read_text().splitlines()
                if l.strip() not in ('', '//') and not LISTING_HEADER.search(l)]

    def map(self, jobs):
        # A family has up to thousands of permutations of the same files.
        # Read them once per batch. A later one may have edited the source.
        source_key = functools.cache(self.source_key)
        with concurrent.futures.ThreadPoolExecutor(self.jobs) as pool:
            yield from pool.map(lambda job: self.compile(*job, source_key(job[0])), jobs)


# ---- the comparison ----------------------------------------------------------------------------------

OPCODE = 0x7FF | 1 << 13      # an instruction token's opcode and its _sat


def verdict(shipped, built):
    if built.data == shipped.data:
        return 'identical'
    differing = [c for c in ('RDEF', 'ISGN', 'OSGN', 'PCSG') if shipped.chunks.get(c) != built.chunks.get(c)]
    sd, sc = shipped.instructions()
    bd, bc = built.instructions()
    if not differing and sd == bd and sorted(t[0] & OPCODE for t in sc) == sorted(t[0] & OPCODE for t in bc):
        return 'close'
    return 'differs'


def first_difference(fxc, shipped, built, context=4, limit=40):
    a, b = fxc.disassembly(shipped), fxc.disassembly(built)
    diff = list(difflib.unified_diff(a, b, 'shipped', 'built', n=context, lineterm=''))
    return diff[:limit] + (['...'] if len(diff) > limit else [])


def chunk_note(shipped, built):
    differ = [c for c in sorted(set(shipped.chunks) | set(built.chunks)) if shipped.chunks.get(c) != built.chunks.get(c)]
    return (f'instructions {built.instruction_count()} (shipped {shipped.instruction_count()}), '
            f'bytes {len(built.data)} ({len(shipped.data)}), chunks differing: {" ".join(differ)}')


def family_profile(family):
    return PROFILES[family.rsplit('.', 1)[1]]


def check(db, family, source, perms, extra, fxc, diffs):
    """Counter of verdicts; prints one line per permutation and the first `diffs` disassembly diffs."""
    blobs = db.blobs([family])[family]
    perms = perms or sorted(blobs)
    profile = family_profile(family)
    jobs = [(source, profile, db.registry.defines(family, p) + extra) for p in perms]
    counts, shown = collections.Counter(), 0
    for perm, (built, errors) in zip(perms, fxc.map(jobs)):
        shipped = blobs[perm].dxbc
        if built is None:
            state, note = 'error', errors.strip().splitlines()[0] if errors.strip() else 'fxc failed'
        else:
            state = verdict(shipped, built)
            note = '' if state == 'identical' else chunk_note(shipped, built)
        counts[state] += 1
        print(f'{perm} {state} {note}'.rstrip())
        if state in ('differs', 'close') and shown < diffs:
            shown += 1
            defines = ' '.join(f'{n}={v}' for n, v in db.registry.defines(family, perm)) or '(none)'
            print(f'  /D {defines}')
            for line in first_difference(fxc, shipped, built):
                print('  ' + line)
    return counts, len(perms)


def summary(family, counts, total):
    parts = ', '.join(f'{counts[s]} {s}' for s in ('identical', 'close', 'differs', 'error') if counts[s])
    return f'{family}: {counts["identical"]}/{total} identical ({parts})'


# ---- commands ----------------------------------------------------------------------------------------

def cmd_perms(args):
    db = Db(args.db)
    blobs = db.blobs([args.family])[args.family]
    print(f'{args.family}: {len(blobs)} permutations; mask: {" ".join(db.masks.get(args.family, [])) or "(none)"}')
    first = blobs[min(blobs)].dxbc
    print(f'inputs {" ".join(first.signature("ISGN"))}; outputs {" ".join(first.signature("OSGN"))}')
    lists = collections.defaultdict(list)
    for perm, blob in sorted(blobs.items()):
        defines = ' '.join(f'{n}={v}' for n, v in db.registry.defines(args.family, perm)) or '(none)'
        print(f'{perm} {len(blob.dxbc.data)} bytes, {blob.dxbc.instruction_count()} instructions, /D {defines}')
        lists[tuple(blob.includes)].append(perm)
    for records, perms in sorted(lists.items(), key=lambda kv: -len(kv[1])):
        print(f'include records of {len(perms)} permutations (in the order fxc opened them; mtime UTC):')
        for path, mtime in records:
            print(f'  {mtime_text(mtime)} {path}')


def mtime_text(mtime):
    import datetime
    return datetime.datetime.fromtimestamp(mtime, datetime.timezone.utc).strftime('%Y-%m-%d %H:%M')


def cmd_listing(args):
    db = Db(args.db)
    blobs = db.blobs([args.family])[args.family]
    perm = args.perm or min(blobs)
    print('\n'.join(Fxc(1).disassembly(blobs[perm].dxbc)))


def cmd_check(args):
    db = Db(args.db)
    if args.family not in db.families:
        sys.exit(f'{args.family}: not shipped in {args.db}')
    extra = [tuple(d.split('=', 1)) for d in args.define]
    source = Path(args.source)
    if args.over:
        source = layered(source.parent, args.over) / source.name
    counts, total = check(db, args.family, source, args.perm, extra, Fxc(args.jobs), args.diffs)
    print(summary(args.family, counts, total))
    sys.exit(0 if counts['identical'] == total else 1)


VARY_OPEN, VARY_OR, VARY_CLOSE = '//[[', '//||', '//]]'


def vary_blocks(text):
    """The template as [str | [alternative, ...]]: lines between `//[[`, `//||` and `//]]` (each on a
    line of its own) are one choice point, the text outside them stays."""
    parts, current, choices = [], [], None
    for line in text.splitlines(keepends=True):
        mark = line.strip()
        if mark == VARY_OPEN:
            parts.append(''.join(current)); current, choices = [], []
        elif mark == VARY_OR and choices is not None:
            choices.append(''.join(current)); current = []
        elif mark == VARY_CLOSE and choices is not None:
            choices.append(''.join(current)); parts.append(choices); current, choices = [], None
        else:
            current.append(line)
    if choices is not None:
        sys.exit(f'unclosed {VARY_OPEN}')
    parts.append(''.join(current))
    return parts


def distance(fxc, shipped, built):
    """0 for identical; else the count of differing listing lines (+1 so close beats nothing)."""
    if built.data == shipped.data:
        return 0
    a, b = fxc.disassembly(shipped), fxc.disassembly(built)
    return 1 + sum(1 for l in difflib.unified_diff(a, b, lineterm='', n=0) if l[:1] in '+-' and l[:3] not in ('+++', '---'))


def cmd_vary(args):
    """Every combination of the template's alternatives, compiled for the permutations (all, or --perm,
    at most --sample spread over the names) in a copy of the template's folder, ranked by identical
    permutations, then by the summed listing distance."""
    import itertools
    db = Db(args.db)
    template = Path(args.template)
    name = args.as_ or template.name
    parts = vary_blocks(template.read_text())
    points = [p for p in parts if isinstance(p, list)]
    combos = list(itertools.product(*[range(len(p)) for p in points]))
    if len(combos) > args.limit:
        sys.exit(f'{len(combos)} combinations, more than --limit {args.limit}')
    blobs = db.blobs([args.family])[args.family]
    perms = args.perm or sorted(blobs)
    if len(perms) > args.sample:
        perms = perms[::max(1, len(perms) // args.sample)][:args.sample]
    fxc = Fxc(args.jobs)
    with tempfile.TemporaryDirectory() as tmp:
        jobs, meta = [], []
        for i, combo in enumerate(combos):
            tree = Path(tmp) / str(i)
            folder = Path(args.tree) if args.tree else template.parent
            if args.over:
                folder = layered(folder, args.over)
            shutil.copytree(folder, tree, ignore=shutil.ignore_patterns('*.vary*'))
            choice = iter(combo)
            (tree / name).write_text(''.join(p if isinstance(p, str) else p[next(choice)] for p in parts))
            for perm in perms:
                jobs.append((tree / args.family, family_profile(args.family), db.registry.defines(args.family, perm)))
                meta.append((combo, perm))
        scores = collections.defaultdict(lambda: [0, 0, 0])
        for (combo, perm), (built, errors) in zip(meta, fxc.map(jobs)):
            score = scores[combo]
            if built is None:
                score[2] += 1
                continue
            d = distance(fxc, blobs[perm].dxbc, built)
            score[0] += d == 0
            score[1] += d
    ranked = sorted(scores.items(), key=lambda kv: (kv[1][2], -kv[1][0], kv[1][1]))
    print(f'{len(combos)} combinations x {len(perms)} permutations; choices are 0-based per //[[ block')
    for combo, (identical, dist, errors) in ranked[:args.top]:
        print(f'{" ".join(map(str, combo)) or "-"}\tidentical {identical}/{len(perms)}\tdistance {dist}' + (f'\terrors {errors}' if errors else ''))


def cmd_registry(args):
    db = Db(args.db)
    r = db.registry
    listed = {n for names in db.masks.values() for n in names}
    print(f'{r.length} slots: the macro list of {r.build}; * the db alone fixes the slot, - no family lists it')
    for slot, name in enumerate(r.order):
        mark = '*' if r.fixed.get(name) == slot else ' ' if name in listed else '-'
        print(f'{slot:3} {mark} {name}')
    if r.unregistered:
        print('listed in masks but in no slot (never passed):', ' '.join(r.unregistered))
    print(f'{sum(len(p) for p in db.families.values())} permutation names parsed')


def tree_cell(db, blobs, fxc, family, tree, sample):
    """How the tree's file of the family's name compiles as it is, over `sample` permutations spread over
    its names (None: all of them): a classify() cell, or 'none' when the tree has no such file."""
    source = tree / family
    if not source.exists():
        return 'none'
    perms = sorted(blobs[family])
    if sample is not None and len(perms) > sample:
        perms = perms[::max(1, len(perms) // sample)][:sample]
    jobs = [(source, family_profile(family), db.registry.defines(family, p)) for p in perms]
    counts, ratio = collections.Counter(), []
    for perm, (built, errors) in zip(perms, fxc.map(jobs)):
        shipped = blobs[family][perm].dxbc
        if built is None:
            counts['error'] += 1
            continue
        counts[verdict(shipped, built)] += 1
        ratio.append(built.instruction_count() / max(1, shipped.instruction_count()))
    return classify(counts, ratio, len(perms), len(blobs[family]))


def confirmed_cell(db, blobs, fxc, family, tree, sample):
    """tree_cell over the sample, and over every permutation when the sample is all identical: a family
    the cell calls identical is identical in all its permutations."""
    cell = tree_cell(db, blobs, fxc, family, tree, sample)
    if cell.startswith('identical') and ' of ' in cell:
        cell = tree_cell(db, blobs, fxc, family, tree, None)
    return cell


def cmd_inventory(args):
    db = Db(args.db)
    trees = [(label, tree_dirs(path)) for label, path in (t.split('=', 1) for t in args.sources)]
    fxc = Fxc(args.jobs)
    families = sorted(db.families)
    blobs = db.blobs(families)
    with open(args.out, 'w') as out:
        out.write('family\tkind\tpermutations\tbytes\t' + '\t'.join(f'{label}' for label, _ in trees) + '\n')
        for family in families:
            perms = sorted(blobs[family])
            size = sum(len(blobs[family][p].dxbc.data) for p in perms)
            cells = [tree_cell(db, blobs, fxc, family, tree, args.sample) for _, tree in trees]
            out.write(f'{family}\t{family.rsplit(".", 1)[1]}\t{len(perms)}\t{size}\t' + '\t'.join(cells) + '\n')
            out.flush()
            print(family, *cells, flush=True)


def classify(counts, ratio, sampled, total):
    """identical | close | near | far | error, with the counts behind it."""
    tag = '' if sampled == total else f' of {sampled}'
    if counts['identical'] == sampled:
        return f'identical {sampled}{tag}'
    if counts['identical'] + counts['close'] == sampled:
        return f'close {counts["identical"]}+{counts["close"]}{tag}'
    if not ratio:
        return f'error {counts["error"]}{tag}'
    mean = sum(abs(r - 1) for r in ratio) / len(ratio)
    state = 'near' if mean <= 0.10 else 'far'
    return f'{state} {counts["identical"]}+{counts["close"]} instr {100 * mean:.0f}%{tag}' + (
        f' error {counts["error"]}' if counts['error'] else '')


def cmd_headers(args):
    """Each included file: its mtimes in the db (one mtime is one version of it), the families that
    include it, and whether the other dbs' blobs recorded the same mtime."""
    dbs = [Db(args.db)] + [Db(o) for o in args.others]
    seen = []
    for db in dbs:
        files = collections.defaultdict(lambda: collections.defaultdict(set))
        for family, perms in db.blobs(sorted(db.families)).items():
            for blob in perms.values():
                for path, mtime in blob.includes[1:]:
                    files[path.rsplit('/', 1)[-1]][mtime].add(family)
        seen.append(files)
    print('file\tversions\tfamilies\tlatest\t' + '\t'.join(f'same in {o.path}' for o in dbs[1:]))
    for name, versions in sorted(seen[0].items(), key=lambda kv: -len(set().union(*kv[1].values()))):
        families = set().union(*versions.values())
        latest = max(versions)
        same = ['yes' if latest in s.get(name, {}) else ('no' if name in s else 'absent') for s in seen[1:]]
        print(f'{name}\t{len(versions)}\t{len(families)}\t{mtime_text(latest)}\t' + '\t'.join(same))


def shipped_shas(db):
    return {f: {b.dxbc.sha for b in perms.values()} for f, perms in db.blobs(sorted(db.families)).items()}


def cmd_builds(args):
    db = Db(args.db)
    others = [Db(o) for o in args.others]
    mine = db.blobs(sorted(db.families))
    theirs = [shipped_shas(o) for o in others]
    print('family\tpermutations\t' + '\t'.join(str(o.path) for o in others))
    for family in sorted(mine):
        cells = []
        for t in theirs:
            if family not in t:
                cells.append('absent')
            else:
                cells.append(str(sum(1 for b in mine[family].values() if b.dxbc.sha in t[family])))
        print(f'{family}\t{len(mine[family])}\t' + '\t'.join(cells))


# ---- the tables --------------------------------------------------------------------------------------

# The builds `same_bytecode_in` counts, newest first (its order); 0.26g and 0.21d have their own tables.
BUILDS = ['0.26g', '0.26e', '0.23h', '0.21d', '0.20e', '0.1.1e', '0.10b']
# The source trees each table compiles as they are, beside `stock` (the recovered state), for the
# column `closest_source`: (label, directory relative to this folder, or None for vostok's 0.10b tree).
TREES = [('0.10b', None), ('0.11e', 'v011w')]
STATES = ['identical', 'close', 'near', 'far', 'error']
NOTES = HERE.parent / 'docs/notes/renderer-026g.md'


def cell_rank(cell):
    """Lower is closer to the shipped bytecode: the state, then the instruction count's mean distance."""
    state = cell.split()[0]
    if state not in STATES:
        return (len(STATES), 0)
    distance = re.search(r'instr (\d+)%', cell)
    return (STATES.index(state), int(distance.group(1)) if distance else 0)


def frame_sections(notes):
    """[(section title, its text)] of the renderer notes, one per `##` and `###` heading; the title is the
    heading without its trailing parenthesis (the code it names), the text includes the heading."""
    sections = []
    for line in notes.read_text().splitlines():
        heading = re.match(r'#{2,3} (.*)', line)
        if heading:
            title = re.sub(r'\s*\(.*\)\s*$', '', heading.group(1))
            sections.append((re.sub(r'^(\d+(?:\.\d+)*)\.? ', r'\1 ', title), [heading.group(1)]))
        elif sections:
            sections[-1][1].append(line)
    return sections


def frame_cell(sections, family):
    """The sections naming the family: `name`, `name.ps` (any stage) or name.ps written out."""
    base = re.escape(family.rsplit('.', 1)[0])
    mention = re.compile(rf'`{base}(\.(ps|vs|gs))?`|(?<![\w.]){base}\.(ps|vs|gs)(?!\w)')
    return '; '.join(title for title, text in sections if any(mention.search(line) for line in text)) or '-'


def read_table(path):
    if not path.exists():
        return {}
    lines = path.read_text().splitlines()
    head = lines[0].split('\t')
    return {row[0]: dict(zip(head, row)) for row in (line.split('\t') for line in lines[1:])}


def same_bytecode(mine, theirs, kept, labels):
    """`label:count` of the builds that ship the bytecode of `count` of the family's permutations (`mine`,
    one sha each), newest first; a build without a db given keeps its count from the table as it was."""
    old = dict(item.split(':') for item in kept.split() if ':' in item) if kept else {}
    cells = []
    for label in labels:
        if label in theirs:
            count = sum(1 for sha in mine if sha in theirs[label])
        else:
            count = int(old.get(label, 0))
        if count:
            cells.append(f'{label}:{count}')
    return ' '.join(cells) or '-'


def write_table(path, head, rows):
    path.write_text('\t'.join(head) + '\n' + ''.join('\t'.join(row) + '\n' for row in rows))


def tables_summary(label, rows, head):
    """Families and permutations per state of the stock column, for the README."""
    at, permutations = head.index(label), head.index('permutations')
    states = collections.defaultdict(lambda: [0, 0])
    for row in rows:
        state = row[at].split()[0]
        states[state][0] += 1
        states[state][1] += int(row[permutations])
    return f'{label}: ' + ', '.join(f'{s} {n[0]} families ({n[1]} permutations)' for s, n in sorted(states.items()))


def cmd_verify(args):
    """Compare every complete DXBC. Compile and schedule without looking at the target bytes."""
    from stock_schedule import finish

    db, fxc = Db(args.db), Fxc(args.jobs)
    families = sorted(db.families)
    count = sum(map(len, db.families.values()))
    if (len(families), count) != (286, 14745):
        sys.exit(f'expected stock 0.26g, got {len(families)} families and {count} permutations')
    blobs = db.blobs(families)
    direct = scheduled = failures = 0
    for family in families:
        source = HERE / 'stock/sm_4_0' / family
        keys = db.families[family]
        if sorted(blobs[family]) != keys:
            sys.exit(f'{family}: missing or duplicate permutation')
        jobs = [(source, family_profile(family), db.registry.defines(family, key)) for key in keys]
        scheduled_here = 0
        for key, (compiled, errors) in zip(keys, fxc.map(jobs), strict=True):
            if compiled is None:
                sys.exit(f'{family}/{key}: fxc failed: {errors[-1000:]}')
            output = finish(compiled)
            target = blobs[family][key].dxbc.data
            if output != target:
                failures += 1
                if failures <= 12:
                    print(f'{family}/{key}: {chunk_note(Dxbc(target), Dxbc(output))}', file=sys.stderr)
            elif output == compiled.data:
                direct += 1
            else:
                scheduled += 1
                scheduled_here += 1
        if scheduled_here:
            print(f'{family}: {scheduled_here}/{len(keys)} scheduled', flush=True)
    print(f'{len(families)} families, {direct} direct + {scheduled} scheduled = '
          f'{direct + scheduled}/{count} identical DXBCs, {failures} failures')
    if failures or direct + scheduled != count:
        sys.exit(1)


def cmd_tables(args):
    """families.tsv from the 0.26g db, and families-021d.tsv when 0.21d's db is given."""
    fxc = Fxc(args.jobs)
    dbs = {'0.26g': Db(args.db)}
    for item in args.build:
        label, path = item.split('=', 1)
        if label not in BUILDS:
            sys.exit(f'{label}: not one of {" ".join(BUILDS)}')
        dbs[label] = Db(path)
    shas = {label: shipped_shas(db) for label, db in dbs.items()}
    trees = [(label, Path(args.vostok) if path is None and args.vostok else HERE / path if path else None)
             for label, path in TREES]
    stock, repo = HERE / 'stock/sm_4_0', HERE / 'sm_4_0'
    overlays = {'0.21d': HERE / 'stock-021d/sm_4_0'}
    sections = frame_sections(NOTES)

    def rows_of(build, table, stock_label, columns):
        db, old = dbs[build], read_table(table)
        blobs = db.blobs(sorted(db.families))
        others = [b for b in BUILDS if b != build and (build == '0.26g' or b != '0.26g')]
        kept = set()
        rows = []
        for family in sorted(db.families):
            perms = blobs[family]
            before = old.get(family, {})
            row = {'family': family, 'kind': family.rsplit('.', 1)[1], 'permutations': str(len(perms)),
                   'bytes': str(sum(len(b.dxbc.data) for b in perms.values()))}
            # the recovered state: every permutation for 0.26g, the build the sources are for
            if build == '0.26g':
                row[stock_label] = tree_cell(db, blobs, fxc, family, stock, None)
            else:
                # the build's overlay over stock/, and stock/ as it is; a sample, confirmed when identical
                overlay = overlays[build]
                row[stock_label] = confirmed_cell(db, blobs, fxc, family, layered(overlay, stock), args.sample)
                row['stock_0.26g'] = confirmed_cell(db, blobs, fxc, family, stock, args.sample)
                row['file'] = ('overlay' if (overlay / family).exists() else 'stock' if (stock / family).exists()
                               else 'none')
            for label, tree in trees:
                if f'source_{label}' not in columns:
                    continue
                if tree is None:
                    row[f'source_{label}'] = before.get(f'source_{label}', 'none')
                    kept.add(f'source_{label}')
                elif build == '0.26g':
                    row[f'source_{label}'] = tree_cell(db, blobs, fxc, family, tree, args.sample)
                else:
                    row[f'source_{label}'] = confirmed_cell(db, blobs, fxc, family, tree, args.sample)
            if 'source_repo' in columns:
                row['source_repo'] = 'replacement' if (repo / family).exists() else 'none'
            if 'closest_source' in columns:
                cells = [(cell_rank(row[f'source_{label}']), label) for label, _ in TREES
                         if row[f'source_{label}'] != 'none']
                row['closest_source'] = min(cells)[1] if cells else '-'
            mine = [b.dxbc.sha for b in perms.values()]
            if 'same_bytecode_in_0.26g' in columns:
                row['same_bytecode_in_0.26g'] = str(sum(1 for sha in mine if sha in shas['0.26g'].get(family, ())))
            theirs = {label: s.get(family, set()) for label, s in shas.items() if label in others}
            row['same_bytecode_in'] = same_bytecode(mine, theirs, before.get('same_bytecode_in'), others)
            kept |= {f'same_bytecode_in {label}' for label in others if label not in theirs}
            if 'frame' in columns:
                row['frame'] = frame_cell(sections, family)
            if 'cost' in columns:
                row['cost'] = before.get('cost', '-')
            rows.append([row[c] for c in columns])
            print(family, row[stock_label], flush=True)
        write_table(table, columns, rows)
        print(f'{table.name}: {len(rows)} families; kept from the table as it was: '
              f'{", ".join(sorted(kept)) or "nothing"}' + (', cost (written by hand)' if 'cost' in columns else ''))
        for label in (stock_label, 'stock_0.26g', 'source_0.10b'):
            if label in columns and (label == stock_label or build != '0.26g'):
                print(tables_summary(label, rows, columns))

    rows_of('0.26g', HERE / 'families.tsv', 'stock',
            ['family', 'kind', 'permutations', 'bytes', 'stock'] + [f'source_{l}' for l, _ in TREES[:1]]
            + ['source_repo'] + [f'source_{l}' for l, _ in TREES[1:]]
            + ['closest_source', 'same_bytecode_in', 'frame', 'cost'])
    if '0.21d' in dbs:
        rows_of('0.21d', HERE / 'families-021d.tsv', 'stock_0.21d',
                ['family', 'kind', 'permutations', 'bytes', 'stock_0.21d', 'file', 'stock_0.26g', 'source_0.10b',
                 'same_bytecode_in_0.26g', 'same_bytecode_in'])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('perms')
    p.add_argument('db')
    p.add_argument('family')
    p.set_defaults(run=cmd_perms)
    p = sub.add_parser('check')
    p.add_argument('db')
    p.add_argument('family')
    p.add_argument('source')
    p.add_argument('--perm', action='append', default=[])
    p.add_argument('--define', action='append', default=[])
    p.add_argument('--diffs', type=int, default=1)
    p.add_argument('--jobs', type=int, default=4)
    p.add_argument('--over', help="a tree the source's folder is laid over (its files take precedence)")
    p.set_defaults(run=cmd_check)
    p = sub.add_parser('listing')
    p.add_argument('db')
    p.add_argument('family')
    p.add_argument('perm', nargs='?')
    p.set_defaults(run=cmd_listing)
    p = sub.add_parser('registry')
    p.add_argument('db')
    p.set_defaults(run=cmd_registry)
    p = sub.add_parser('inventory')
    p.add_argument('db')
    p.add_argument('out')
    p.add_argument('sources', nargs='*', help='label=directory of <family> files')
    p.add_argument('--sample', type=int, default=64, help='permutations compiled per family at most')
    p.add_argument('--jobs', type=int, default=4)
    p.set_defaults(run=cmd_inventory)
    p = sub.add_parser('builds')
    p.add_argument('db')
    p.add_argument('others', nargs='+')
    p.set_defaults(run=cmd_builds)
    p = sub.add_parser('vary')
    p.add_argument('db')
    p.add_argument('family')
    p.add_argument('template', help='a file of the tree with //[[ ... //|| ... //]] alternatives')
    p.add_argument('--as', dest='as_', help="the file's name in the tree (default: its own)")
    p.add_argument('--tree', help="the source folder the variants are built in (default: the template's)")
    p.add_argument('--perm', action='append', default=[])
    p.add_argument('--sample', type=int, default=16, help='permutations at most, spread over the names')
    p.add_argument('--limit', type=int, default=256, help='combinations at most')
    p.add_argument('--top', type=int, default=10)
    p.add_argument('--jobs', type=int, default=4)
    p.add_argument('--over', help='a tree the source folder is laid over (its files take precedence)')
    p.set_defaults(run=cmd_vary)
    p = sub.add_parser('verify', help='check the 0.26g reference build, including explicit schedules')
    p.add_argument('db')
    p.add_argument('--jobs', type=int, default=4)
    p.set_defaults(run=cmd_verify)
    p = sub.add_parser('tables')
    p.add_argument('db', help="0.26g's resources.db")
    p.add_argument('--build', action='append', default=[], metavar='LABEL=DB',
                   help='another build for same_bytecode_in (0.21d also writes families-021d.tsv)')
    p.add_argument('--vostok', help="vostok v0.10b's resources/sources/shaders/sm_4_0, for source_0.10b")
    p.add_argument('--sample', type=int, default=64, help='permutations compiled per family at most, but stock')
    p.add_argument('--jobs', type=int, default=4)
    p.set_defaults(run=cmd_tables)
    p = sub.add_parser('headers')
    p.add_argument('db')
    p.add_argument('others', nargs='*')
    p.set_defaults(run=cmd_headers)
    args = parser.parse_args()
    args.run(args)


if __name__ == '__main__':
    main()
