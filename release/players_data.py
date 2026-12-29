"""Players' game files, what a release makes over them, and which rows of release/content.tsv players
have already: shared by release/build.py, release/content_checks.py, release/plan.py and
tools/testpatch.py."""
import bisect
import fnmatch
import functools
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import time

KINDS = ('base', 'movie', 'pack', 'edit', 'drop')
PATCH = re.compile(r'^resources\.db\.patch_([1-9][0-9]{0,2})$')
SHA = re.compile(r'^[0-9a-f]{64}$')
LISTS = 'srp-026g/scripts/content-edit'
MANIFEST = 'release/content.tsv'
GROUPS = (                                  # what a file is about, for people
    ('The picture (shader programs)', ('shaders/',)),
    ("The maps' baked shade", ('baked_ao/',)),
    ('Maps', ('projects/', 'models/level/', 'material_instances/level/', 'textures/environment_probes/',
              'textures/terrain/')),
    ('Models, textures and materials', ('models/', 'textures/', 'material_instances/')),
    ('Effects', ('particles/',)),
    ('Sounds', ('sounds/',)),
    ('Menus and match screen', ('flash_movies/',)),
    ('Items, modes and texts', ('',)),
)


class Problem(Exception):
    pass


class timed:
    """`with timed(what):` prints how long it took."""

    def __init__(self, what):
        self.what = what

    def __enter__(self):
        self.start = time.monotonic()

    def __exit__(self, *_):
        print(f'time: {self.what} {time.monotonic() - self.start:.1f} s', flush=True)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def file_sha256(path):
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def run(command, what):
    """A command's output; a failure is a Problem with its last lines."""
    result = subprocess.run([str(c) for c in command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if result.returncode:
        raise Problem(f'{what} failed:\n' + '\n'.join('    ' + line for line in result.stdout.splitlines()[-25:]))
    return result.stdout


class LeaveOut:
    """Paths no longer live (`drop` rows): a path, or a folder with its `/` (every path under it), as
    client/updater/logic/src/compact.rs LeaveOut takes them."""

    def __init__(self, rules):
        self.rules = list(rules)
        self.folders = {rule[:-1] for rule in self.rules if rule.endswith('/')}
        self.paths = {rule for rule in self.rules if not rule.endswith('/')}

    def covers(self, path):
        parts = path.split('/')
        return path in self.paths or any('/'.join(parts[:n]) in self.folders for n in range(1, len(parts) + 1))


def rule_problem(rule):
    """Why `rule` is not a drop rule compact.rs takes, or None."""
    path = rule[:-1] if rule.endswith('/') else rule
    if not path or len(rule.encode()) > 249 or any(p in ('', '.', '..') for p in path.split('/')) \
            or any(ord(c) < 32 or 0x7f <= ord(c) <= 0x9f or c == '\\' for c in rule):
        return 'not a path or folder/ of the archive'
    return None


def edits_dir(tree):
    return Path(tree) / LISTS


def read_manifest(tree):
    """The rows of release/content.tsv, checked: [(kind, name, source, what, where)]."""
    path = Path(tree) / MANIFEST
    rows, seen, rank = [], set(), 0
    for number, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        at = f'{MANIFEST}:{number}'
        if not line.strip() or line.startswith('#'):
            continue
        fields = line.split('\t')
        if len(fields) != 4 or not all(fields[:3]):
            raise Problem(f'{at}: not <kind> <name> <source> <what> with tabs between')
        kind, name, source, what = fields
        if kind not in KINDS:
            raise Problem(f'{at}: {kind} is not a kind ({", ".join(KINDS)})')
        if KINDS.index(kind) < rank:
            raise Problem(f'{at}: a {kind} row after the {KINDS[rank]} rows (the kinds go {", ".join(KINDS)})')
        rank = KINDS.index(kind)
        if (kind, name) in seen:
            raise Problem(f'{at}: {kind} {name} is there twice')
        seen.add((kind, name))
        if kind == 'pack' and not (re.match(r'^[a-z0-9._-]+@[A-Za-z0-9._-]+$', name)
                                   and (SHA.match(source) or PATCH.match(source))):
            raise Problem(f'{at}: a pack row is <id>@<version> and the sha256 of its pack.json')
        if kind == 'movie' and not (Path(tree) / 'srp-026g/flash' / name / 'movie.json').is_file():
            raise Problem(f'{at}: movie {name}: no srp-026g/flash/{name}/movie.json')
        if kind == 'edit' and not (edits_dir(tree) / name).is_file():
            raise Problem(f'{at}: edit {name}: no {LISTS}/{name}')
        if kind == 'drop' and (source != '-' or rule_problem(name)):
            raise Problem(f'{at}: drop {name}: a path or folder/ of the archive, the source `-`')
        rows.append((kind, name, source, what, at))
    lists = [p.name for p in edits_dir(tree).iterdir() if p.suffix in ('.json', '.tsv')]
    movies = [p.parent.name for p in (Path(tree) / 'srp-026g/flash').glob('*/movie.json')]
    for kind, names in (('movie', movies), ('edit', lists)):
        for name in sorted(names):
            if (kind, name) not in seen:
                raise Problem(f'{kind} {name} has no row in {MANIFEST}: it would never reach players')
    return rows


def without_notes(edits):
    """An edit list without what it only says (its `_` keys)."""
    return {key: value for key, value in edits.items() if key[0] != '_'}


class Released:
    """What the last release was made of: the tree at the tag of the newest listed patch."""

    def __init__(self, tree, revision):
        self.tree, self.revision, self.tag = tree, revision, f'026g-rev{revision}'
        self.rows = [tuple(line.split('\t')[:3]) for line in self.text(MANIFEST).splitlines()
                     if line.strip() and not line.startswith('#')]

    def git(self, *args):
        done = subprocess.run(['git', '-C', self.tree, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if done.returncode:
            raise Problem(f'git {args[0]} of {self.tag}, the release players have: {done.stderr.decode().strip()} '
                          "(git fetch --tags brings the releases' tags)")
        return done.stdout.decode('utf-8')

    def text(self, path):
        return self.git('show', f'{self.tag}:{path}')

    def changed(self, *paths):
        """The files under `paths` that differ from the last release's, or are new (committed or not)."""
        untracked = self.git('ls-files', '--others', '--exclude-standard', '--', *paths)
        return sorted({*self.git('diff', '--name-only', self.tag, '--', *paths).splitlines(), *untracked.splitlines()})

    def new_rows(self, rows):
        """The rows players do not have. A released pack or edit list is what players' files are made of
        and is never made again, so a change of one is a Problem: it goes on top, in a new one."""
        def stop(kind, name, why):
            raise Problem(f'{kind} {name} {why}. Players have it since revision {self.revision} or before, and nothing '
                          f'released is made again: leave it as it was and put the change in a new {kind} at the end')

        here, released = {row[:3]: n for n, row in enumerate(rows)}, set(self.rows)
        for kind, name, source in self.rows:
            if kind in ('pack', 'edit') and (kind, name, source) not in here:
                stop(kind, name, 'is no longer a row as it was')
        for path in self.changed(LISTS):
            name = Path(path).name
            if path.endswith('.json') and ('edit', name, '-') in released and \
                    without_notes(json.loads((Path(self.tree) / path).read_text(encoding='utf-8'))) != \
                    without_notes(json.loads(self.text(path))):
                stop('edit', name, 'has changed')
        for kind in ('pack', 'edit'):
            last = max((here[row] for row in self.rows if row[0] == kind), default=-1)
            for row in rows[:last + 1]:
                if row[0] == kind and row[:3] not in released:
                    raise Problem(f'{row[4]}: {kind} {row[1]} is new and stands above released rows, but it works on '
                                  f"players' files, after all of them: put its row at the end of the {kind} rows")
        return [row for row in rows if row[:3] not in released]


class Data:
    """Players' files (`archives` mounted in order) with what this release makes over them: a
    container of game paths. What it makes is held as bytes, or as the file on disk that has them."""

    def __init__(self, binary, archives, work):
        self.binary, self.archives, self.work, self.count = binary, archives, work, 0
        self.made, self.why = {}, {}
        listing = run([binary, 'files', *self.layers()], 'srp-game-data files')
        self.live = {path: int(size) for path, size, *_ in (line.split('\t') for line in listing.splitlines())}

    def layers(self):
        return ['--db', self.archives[0], *(arg for patch in self.archives[1:] for arg in ('--patch', patch))]

    def __contains__(self, path):
        return path in self.made or path in self.live

    def __iter__(self):
        yield from self.live
        yield from (path for path in self.made if path not in self.live)

    def put(self, path, data, row):
        self.made[path] = data
        self.why.setdefault(path, []).append(row)

    def bytes(self, path):
        """A made file's bytes."""
        held = self.made[path]
        return held.read_bytes() if isinstance(held, Path) else held

    def size(self, path):
        held = self.made.get(path)
        return self.live[path] if held is None else held.stat().st_size if isinstance(held, Path) else len(held)

    def extract(self, paths, folder):
        """Players' files at `paths`, into the new `folder` at their paths."""
        if paths:
            listing = self.work / f'{folder.name}.txt'
            listing.write_text(''.join(path + '\n' for path in paths))
            run([self.binary, 'get', *self.layers(), '--out', folder, '--paths', listing], 'srp-game-data get')

    def players(self, paths):
        """{path: bytes} of players' own files."""
        self.count += 1
        folder = self.work / f'get-{self.count}'
        self.extract(paths, folder)
        got = {path: (folder / path).read_bytes() for path in paths}
        shutil.rmtree(folder, ignore_errors=True)
        return got

    def read(self, paths):
        """{path: bytes} of files as players will have them."""
        return {path: self.bytes(path) for path in paths if path in self.made} | \
            self.players([path for path in paths if path not in self.made])


@functools.cache
def content_edit():
    """This checkout's content_edit.py, loaded once."""
    import importlib.util
    path = edits_dir(Path(__file__).resolve().parent.parent) / 'content_edit.py'
    spec = importlib.util.spec_from_file_location('content_edit', str(path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def matching(known, pattern):
    """fnmatch.filter(known, pattern) of a sorted list, trying only the paths that begin with the
    pattern's head before its first wildcard."""
    head = re.split(r'[*?[]', pattern, maxsplit=1)[0]
    return fnmatch.filter(known[bisect.bisect_left(known, head):bisect.bisect_left(known, head + '\U0010ffff')], pattern)


def text_number_configs(known):
    """What a localization list only reads: the gameplay configs, whose numbers fill the texts' numbers
    of the game data (localization_026g.VALUE) of the keys they name."""
    return [p for p in known if p.startswith('gameplay/') and p.endswith('.options')]


def table_paths(name, known):
    """The game paths a table (<name>.tsv) reads: its configs, and what its own edits (the weapon
    card's properties) write and read."""
    category = content_edit().stats_category(name)
    return sorted(set(content_edit().stats_paths(category, known)) | set(edit_paths(category.get('edits', {}), known)))


def edit_paths(edits, known):
    """The game paths an edit list reads: its `file`s, its `files` lists and what its `files` globs match
    (a rotate_clip's `files` are globs also as a list, each clip with its `.bones_names`)."""
    known = sorted(known)
    paths = set()
    if 'localization' in edits:
        # The catalog compiler reads every existing dictionary, the UI mapping,
        # and support files copied into newly registered language directories; and the configs of
        # the texts' numbers.
        paths.update(p for p in known if p.startswith('localization/'))
        paths.update(text_number_configs(known))
    if 'promote_rolled_defaults' in edits:
        # Computed from the data (content_edit.py promoted_defaults): the modifications, the item
        # dictionary and every equipment config; an item of the categories elsewhere stops the edit.
        paths.update({'gameplay/items/modifications/modifications.options', 'gameplay/db_static_dictionaries'})
        paths.update(p for p in known if p.startswith('gameplay/items/armour/'))
    for kind, entries in edits.items():
        if not isinstance(entries, list):
            continue
        for entry in entries:
            if kind == 'rotate_clip':
                # Its `files` is one glob or a list of them; each clip is read with its bone names.
                globs = [entry['files']] if isinstance(entry['files'], str) else entry['files']
                clips = [p for g in globs for p in matching(known, g) if p.endswith('.b-spline')]
                paths.update(clips)
                paths.update(p.removesuffix('.b-spline') + '.bones_names' for p in clips)
                continue
            if kind == 'copy_entries':
                paths.add(entry['source'])
            if 'file' in entry:
                paths.add(entry['file'])
            if isinstance(entry.get('files'), list):      # add_value: the game paths themselves
                paths.update(entry['files'])
            elif 'files' in entry:
                paths.update(matching(known, entry['files']))
    # What the list's own `copy` makes anew it then edits (an add_value of a copy): no read. A copy
    # onto a live file is refused by content_edit.py; it stays a read here.
    made = set()
    for e in edits.get('copy', []):
        for p in matching(known, e['files']):
            if not p.startswith(e['from']):
                raise Problem(f"copy: {p} does not start with {e['from']}")
            made.add(e['to'] + p[len(e['from']):])
    return sorted(paths - (made - set(known)))
