"""Read the G-buffer shader resources as installed, including in-place pack edits."""
import collections
import hashlib
from pathlib import Path
import subprocess
import tempfile

from post_blend_pack import HERE, listed_pack

MATERIAL_PACKS = (
    'v021d-material-visibility', 'v021d-vertex-blend', 'v021d-vertex-blend-normal-off',
    'v021d-vertex-blend-normal-on', 'v021d-vertex-alpha', 'v021d-vertex-alpha-parallax',
    'v021d-vertex-blend-consider-off', 'v021d-vertex-blend-parallax', 'london-v042',
    'weapon-decal-uv',
)
PREFIX = 'shaders/sm_4_0/'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def installed(db, packs, families, dependencies, digest, bases=None):
    """The programs of `families` as the stock db, the base patches (in the folder `bases`, when a
    family has programs in one) and the packs of `dependencies` leave them."""
    rows = (HERE.parents[1] / 'release/content.tsv').read_text().splitlines()
    archives = [db.path] + [bases / line.split('\t', 2)[1] for line in rows if bases and line.startswith('base\t')]
    files = {}
    for archive in archives:
        listing = subprocess.check_output([db.dbgrab, archive, 'list', PREFIX], text=True)
        held = {line.split('/')[2] for line in listing.splitlines() if line.count('/') >= 3}
        for family in held.intersection(families):
            with tempfile.TemporaryDirectory() as work:
                subprocess.run([db.dbgrab, archive, 'get', PREFIX + family + '/', work],
                               check=True, stdout=subprocess.DEVNULL)
                for path in Path(work).iterdir():
                    files[PREFIX + family + '/' + path.name.split('__', 3)[-1]] = path.read_bytes()
    layers = []
    for line in rows:
        if not line.startswith('pack\t'):
            continue
        name = line.split('\t', 2)[1]
        ident = name.split('@')[0]
        if ident not in dependencies:
            continue
        folder = packs / name.replace('@', '-')
        layers.append(ident)
        for op in listed_pack(folder, ident)['operations']:
            path = op.get('path', '')
            if not path.startswith(PREFIX) or path.split('/')[2] not in families:
                continue
            if path in files:
                if op['op'] != 'replace_file' or op['base_sha256'] != sha(files[path]):
                    raise ValueError(f'{name} has a different base for {path}')
            elif op['op'] != 'add_file':
                raise ValueError(f'{name} lacks the base for {path}')
            files[path] = (folder / 'files' / path).read_bytes()
    if tuple(layers) != dependencies or collections.Counter(p.split('/')[2] for p in files) != families:
        raise ValueError('unexpected shader layers or coverage')
    files = dict(sorted(files.items()))
    found = sha(b''.join(p.encode() + hashlib.sha256(b).digest() for p, b in files.items()))
    if found != digest:
        raise ValueError(f'shader inputs changed ({found}), review the substitutions before converting')
    return files
