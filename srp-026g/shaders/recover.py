#!/usr/bin/env python3
"""Recover the HLSL of shipped shaders: compile a source for every shipped permutation of a family with
the game's compiler and compare it with the shipped bytecode. Works on any build's resources.db (0.10b
to 0.26g); run it under tools/dev (python3, Wine).

  recover.py perms <db> <family>                       the permutations, their /D and include records
  recover.py listing <db> <family> [<permutation>]     fxc's disassembly of a shipped blob
  recover.py check <db> <family> <source> [options]    compile and compare every permutation
  recover.py inventory <db> <out.tsv> [label=dir ...]  every family, and how each source tree's file of its
                                                       name compiles as it is
  recover.py builds <db> <other db> ...                per family, how many permutations' bytecode the
                                                       other builds ship too
  recover.py registry <db>                             the define slots of the permutation names

<family> is `<name>.<ps|vs|gs>` (`copy_image.ps`). check's options: --perm P (repeatable, else all),
--define NAME=VALUE (repeatable, added to every compile), --diffs N (disassembly diffs shown, default 1),
--jobs N (fxc runs at once, at most 4). Exit status of check: 0 when every permutation is identical.

A shipped blob is `shaders/sm_4_0/<family>/<permutation>`: a u32 count, that many include records (260
bytes of path, a u32 mtime, in the order fxc opened the files), the DXBC. The permutation name has one
slot per macro of the engine's list (ORDERS, read from each build's exe): the macro's decimal value when
`shaders/masks` lists it for the family, `_` otherwise. The list that fits is chosen by the db itself
(`registry`); a compile gets the family's listed macros, with their values, as /D, in slot order.

Verdicts per permutation:
  identical   the DXBC is byte for byte the shipped one (container checksum included)
  close       same declarations, signatures and reflection, same instructions in another order or with
              other registers (fxc's scheduling); not a pass
  differs     anything else: the instruction counts and the first differing line of the disassemblies
  error       fxc refused the source
fxc runs are cached by everything they read (the compiler, the flags, the defines, the source and every
file it includes) in ~/.cache/skhid-shader-recover (SHADER_RECOVER_CACHE).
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
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROFILES = {'ps': 'ps_4_0', 'vs': 'vs_4_0', 'gs': 'gs_4_0'}
FLAGS = ['/nologo', '/Zpr', '/O3', '/E', 'main']
RECORD = 264
CACHE = Path(os.environ.get('SHADER_RECOVER_CACHE', Path.home() / '.cache/skhid-shader-recover'))


def windows(path):
    return 'Z:' + str(Path(path).resolve()).replace('/', '\\')


def repo_root():
    common = subprocess.check_output(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
                                     cwd=HERE, text=True).strip()
    return Path(common).parent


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

    def key(self, source, profile, defines):
        h = hashlib.sha256(self.ident.encode())
        h.update(repr((FLAGS, profile, defines)).encode())
        files = closure(source)
        root = Path(source).resolve().parent
        for path in sorted(files):
            h.update(os.path.relpath(path, root).encode() + b'\0' + hashlib.sha256(files[path]).digest())
        return h.hexdigest()

    def compile(self, source, profile, defines):
        """(Dxbc, None) or (None, the compiler's errors)."""
        key = self.key(source, profile, defines)
        done, failed = CACHE / 'dxbc' / key, CACHE / 'dxbc' / (key + '.err')
        if done.exists():
            return Dxbc(done.read_bytes()), None
        if failed.exists():
            return None, failed.read_text()
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / 'out.dxbc'
            args = [self.fxc] + FLAGS + ['/T', profile]
            for name, value in defines:
                args += ['/D', f'{name}={value}']
            run = subprocess.run(args + ['/Fo', windows(out), windows(source)], capture_output=True, text=True)
            if run.returncode or not out.exists():
                errors = '\n'.join(l for l in run.stdout.splitlines() + run.stderr.splitlines() if 'error' in l)
                failed.write_text(errors or run.stderr[-2000:])
                return None, failed.read_text()
            shutil.copyfile(out, done)
        return Dxbc(done.read_bytes()), None

    def disassembly(self, dxbc):
        """fxc's listing of a container: reflection, signatures and code, without fxc's own header."""
        path = CACHE / 'asm' / dxbc.sha
        if not path.exists():
            with tempfile.TemporaryDirectory() as tmp:
                blob, listing = Path(tmp) / 'in.dxbc', Path(tmp) / 'out.asm'
                blob.write_bytes(dxbc.data)
                subprocess.run([self.fxc, '/nologo', '/dumpbin', '/Fc', windows(listing), windows(blob)],
                               capture_output=True, check=True)
                path.write_text(listing.read_text(errors='replace'))
        return [l.rstrip() for l in path.read_text().splitlines()
                if l.strip() not in ('', '//') and not LISTING_HEADER.search(l)]

    def map(self, jobs):
        with concurrent.futures.ThreadPoolExecutor(self.jobs) as pool:
            yield from pool.map(lambda job: self.compile(*job), jobs)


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
    counts, total = check(db, args.family, Path(args.source), args.perm, extra, Fxc(args.jobs), args.diffs)
    print(summary(args.family, counts, total))
    sys.exit(0 if counts['identical'] == total else 1)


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


def cmd_inventory(args):
    db = Db(args.db)
    trees = [(label, Path(path)) for label, path in (t.split('=', 1) for t in args.sources)]
    fxc = Fxc(args.jobs)
    families = sorted(db.families)
    blobs = db.blobs(families)
    with open(args.out, 'w') as out:
        out.write('family\tkind\tpermutations\tbytes\t' + '\t'.join(f'{label}' for label, _ in trees) + '\n')
        for family in families:
            perms = sorted(blobs[family])
            size = sum(len(blobs[family][p].dxbc.data) for p in perms)
            cells = []
            for label, tree in trees:
                source = tree / family
                if not source.exists():
                    cells.append('none')
                    continue
                sample = perms if len(perms) <= args.sample else perms[::max(1, len(perms) // args.sample)][:args.sample]
                jobs = [(source, family_profile(family), db.registry.defines(family, p)) for p in sample]
                counts, ratio = collections.Counter(), []
                for perm, (built, errors) in zip(sample, fxc.map(jobs)):
                    shipped = blobs[family][perm].dxbc
                    if built is None:
                        counts['error'] += 1
                        continue
                    counts[verdict(shipped, built)] += 1
                    ratio.append(built.instruction_count() / max(1, shipped.instruction_count()))
                cells.append(classify(counts, ratio, len(sample), len(perms)))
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


def cmd_builds(args):
    db = Db(args.db)
    others = [Db(o) for o in args.others]
    mine = db.blobs(sorted(db.families))
    theirs = [{f: {b.dxbc.sha for b in perms.values()} for f, perms in o.blobs(sorted(o.families)).items()} for o in others]
    print('family\tpermutations\t' + '\t'.join(str(o.path) for o in others))
    for family in sorted(mine):
        cells = []
        for t in theirs:
            if family not in t:
                cells.append('absent')
            else:
                cells.append(str(sum(1 for b in mine[family].values() if b.dxbc.sha in t[family])))
        print(f'{family}\t{len(mine[family])}\t' + '\t'.join(cells))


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
    p = sub.add_parser('headers')
    p.add_argument('db')
    p.add_argument('others', nargs='*')
    p.set_defaults(run=cmd_headers)
    args = parser.parse_args()
    args.run(args)


if __name__ == '__main__':
    main()
