"""What of release/content.tsv players do not have yet, and what of it this machine lacks: release/plan's
work (run that, not this).

    python3 -I plan.py <checkout> <the last release's tag> <players' list> <packs' folder> <maps> <out>

<maps>: a file of the maps the bots' list offers, a `<level>/<weather>_<mode>` a line. Writes into <out>:
content (section 1), maps (section 3), projects (the maps still played), missing (a line each), notes (what cannot be told or does not
matter, a line each) and bytes (of the new packs' files, of all the packs', and how many copies of
those a build without its cache makes). Nothing is built: what a row touches is what
its pack.json or edit list names."""
from collections import Counter
import fnmatch
import json
from pathlib import Path
import re
import subprocess
import sys
import textwrap

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_content as bc  # noqa: E402

# What a row is about: shaders when it has any, else what most of its paths are under.
GROUPS = (
    ('The picture (shader programs)', ('shaders/',)),
    ("The maps' baked shade", ('baked_ao/',)),
    ('Maps', ('projects/', 'models/level/', 'material_instances/level/', 'textures/environment_probes/',
              'textures/terrain/')),
    ('Models, textures and materials', ('models/', 'textures/', 'material_instances/')),
    ('Effects', ('particles/',)),
    ('Sounds', ('sounds/',)),
    ('Items, modes and texts', ('',)),
)
BAKE = re.compile(r'^baked_ao/([^/]+/[^/]+)\.(?:aogrid|aosurf)$')
MOVERS = 'baked_ao/movers.shapes'
MODELS = ('models/', 'material_instances/')
MANIFEST = 'release/content.tsv'


def git(tree, *args):
    return subprocess.run(['git', '-C', tree, *args], check=True, capture_output=True, text=True).stdout


def size(count):
    return f'{count / 1e9:.1f} GB' if count >= 1e9 else f'{max(1, round(count / 1e6))} MB'


def wrapped(text, indent='    '):
    return textwrap.fill(text, 110, initial_indent=indent, subsequent_indent=indent + '  ',
                         break_long_words=False, break_on_hyphens=False)


def key(kind, name):
    return kind, name.split('@')[0] if kind == 'pack' else name


class Plan:
    def __init__(self, tree, last, packs_dir, rows):
        self.tree, self.last, self.packs_dir = tree, last, Path(packs_dir) if packs_dir else None
        self.rows = [(kind, name, source) for kind, name, source, *_ in rows]
        self.specs = {name: spec for kind, name, source in self.rows if kind == 'pack' and bc.SHA.match(source)
                      and (spec := self.pack(name, source)) is not None}

    def folder(self, name):
        return self.packs_dir / name.replace('@', '-')

    def bytes(self, name):
        files = (self.folder(name) / 'files').rglob('*') if name in self.specs else ()
        return sum(p.stat().st_size for p in files if p.is_file())

    def pack(self, name, source):
        """The pack.json its row pins; None when it is not here so."""
        file = self.packs_dir and self.folder(name) / 'pack.json'
        data = file.read_bytes() if file and file.is_file() else b''
        return json.loads(data) if bc.sha256(data) == source else None

    def since(self, commit):
        """({row: what it was, or None}, [rows taken out]) since that commit: a row that was not there, one
        with another version or source, and one whose own files (the edit list, the movie's tree) changed."""
        was = {key(*fields[:2]): tuple(fields[:3]) for line in git(self.tree, 'show', f'{commit}:{MANIFEST}').splitlines()
               if line.strip() and not line.startswith('#') for fields in [line.split('\t')]}
        files = git(self.tree, 'diff', '--name-only', commit, '--', 'srp-026g/scripts/content-edit',
                    'srp-026g/flash').splitlines()
        touched = {(('movie', p[2]) if p[1] == 'flash' else ('edit', p[-1])) for p in (f.split('/') for f in files)}
        out = {row: was.get(key(*row[:2])) for row in self.rows
               if was.get(key(*row[:2])) != row or row[2] == '-' and row[:2] in touched}
        return out, sorted(set(was.values()) - {was.get(key(*row[:2])) for row in self.rows})

    def paths(self, row):
        """The game paths a row names (an edit list's may be patterns); none for a pack that is not here."""
        kind, name, _ = row
        if kind == 'pack':
            return [op.get('path') or 'gameplay/' for op in self.specs.get(name, {}).get('operations', [])]
        if kind == 'edit' and name.endswith('.json'):
            named = [entry.get(at) for part, entries in self.edits(name).items() if part[0] != '_' and isinstance(entries, list)
                     for entry in entries if isinstance(entry, dict)
                     for at in ('file', 'files', *(['to'] if part == 'copy' else []))]
            return [path for some in named for path in (some if isinstance(some, list) else [some])
                    if isinstance(path, str) and '/' in path]
        return ['gameplay/']

    def edits(self, name):
        return json.loads((bc.edits_dir(self.tree) / name).read_text(encoding='utf-8'))

    def retired(self, offered):
        """The levels of `offered` some version of which an edit list takes out of play (srp_retired)."""
        levels = {project.split('/')[0] for project in offered}
        configs = [path.split('/')[-1] for kind, name, _ in self.rows if kind == 'edit' and name.endswith('.json')
                   for entry in self.edits(name).get('add_value', []) if entry.get('key') == 'srp_retired' and entry['value']
                   for path in entry['files']]
        return {max(on, key=len) for config in configs if (on := [at for at in levels if config.startswith(at + '_')])}

    def after(self, name, source):
        """The rows changed after a pack's row was put in the manifest (its sha256's commit)."""
        commit = git(self.tree, 'log', '-1', '--format=%H', f'-S{source}', '--', MANIFEST).strip()
        return [row for row in (self.since(commit)[0] if commit else []) if row[1] != name]

    def content(self):
        """(section 1's lines, the bytes of the new and changed packs)."""
        changed, gone = self.since(self.last)
        groups, total = {}, 0
        for row, old in changed.items():
            kind, name, _ = row
            if kind == 'movie':
                group = 'Menus and match screen (Flash movies)'
            else:
                about = Counter(next(group for group, starts in GROUPS if path.startswith(starts))
                                for path in self.paths(row))
                group = GROUPS[0][0] if GROUPS[0][0] in about else \
                    about.most_common(1)[0][0] if about else 'Not here, so not known'
            bytes_ = self.bytes(name)
            total += bytes_
            short = name.split('@')[0].removesuffix('.json')
            groups.setdefault(group, []).append((kind, short, 'changed' if old else 'new', bytes_))
        lines = []
        for group in [g for g, _ in GROUPS] + sorted(set(groups) - {g for g, _ in GROUPS}):
            if group not in groups:
                continue
            rows = groups[group]
            counts = ', '.join(f'{n} {word}{"s" * (n > 1)}' for kind, word in
                               (('pack', 'pack'), ('edit', 'edit list'), ('movie', 'movie'), ('base', 'base row'),
                                ('drop', 'drop row')) if (n := sum(r[0] == kind for r in rows)))
            bytes_ = sum(r[3] for r in rows)
            lines.append(f'  {group}: {counts}' + (f', at most {size(bytes_)}' if bytes_ else ''))
            for how in ('new', 'changed'):
                names = [r[1] for r in rows if r[2] == how]
                if names:
                    lines.append(wrapped(f'{how}: {", ".join(names)}'))
        if gone:
            lines.append(wrapped('No longer made: ' + ', '.join(name for _, name, _ in gone), '  '))
        return lines or ['  Nothing: players have every row of the manifest.'], total

    def lacks(self):
        """(what stops the build, what does not) of the packs' folders."""
        changed, _ = self.since(self.last)
        gone = [row for row in self.rows if row[0] == 'pack' and bc.SHA.match(row[2]) and row[1] not in self.specs]
        missing, notes = [], []
        other = [row for row in gone if (self.folder(row[1]) / 'pack.json').is_file()]
        gone = [row for row in gone if row not in other]
        if other:
            missing.append('Packs whose folder here is not the one the manifest names (its pack.json differs): '
                           + ', '.join(row[1] for row in other))
        if fresh := [row[1] for row in gone if row in changed]:
            missing.append(f'Packs new or changed since {self.last}, their folders not here: {", ".join(fresh)}. '
                           'Only their folders will do: copy them from the computer that made them')
        if lost := [was[1] for row, was in changed.items() if was and was[0] == 'pack' and bc.SHA.match(was[2])
                    and not self.folder(was[1]).is_dir()]:
            notes.append(f'Whether the build knows the files these left with players, their folders not here: {", ".join(lost)}')
        old = [row for row in gone if row not in changed]
        # build_content.py players_packs (branch release/unchanged-packs-stay): players' own files stand
        # for the released packs a receipt names, while none of them has changed.
        receipts = [{tuple(line.split('\t')) for line in p.read_text(encoding='utf-8').splitlines() if line.startswith('pack\t')}
                    for p in (self.tree / 'release/pack-receipts').glob('*.tsv') if hasattr(bc, 'players_packs')]
        stay = [row for row in old if any(row in packs and packs <= set(self.rows) - set(changed) for packs in receipts)]
        if stay:
            notes.append(f'Not here and not needed, unchanged since {self.last} (players\' own files serve): '
                         f'{", ".join(name for _, name, _ in stay)}')
        if rest := [row[1] for row in old if row not in stay]:
            missing.append(f'Packs released and unchanged since {self.last}, their folders not here: {", ".join(rest)}. '
                           + ('No release/pack-receipts/*.tsv says which of players\' files are theirs'
                              if hasattr(bc, 'players_packs') else
                              'They stop mattering once branch release/unchanged-packs-stay is merged'))
        return missing, notes

    def maps(self, offered):
        """(section 3's lines, what is missing, what cannot be told) of the maps' baked shade."""
        lines, missing, notes = [], [], []
        packed = [(name, source, self.paths((kind, name, source))) for kind, name, source in self.rows
                  if kind == 'pack' and name in self.specs]
        movers = [(name, source) for name, source, paths in packed if MOVERS in paths]
        if not movers:
            missing.append(f'The shapes of what moves: no pack here has {MOVERS}')
        for name, source in movers:
            later = [row[1] for row in self.after(name, source) if any(p.startswith(MODELS) for p in self.paths(row))]
            if later:
                notes.append(f'Whether {name} still fits the models: changed after it was made: {", ".join(later)}')
        bakes = {m.group(1): (name, source) for name, source, paths in packed for p in paths if (m := BAKE.match(p))}
        if not bakes:
            lines.append("  No pack of the manifest has a map's bake, so the release would stop at every map.\n"
                         '  Bakes made but not yet in the manifest are not seen here.')
            missing.append("The maps' baked shade: no pack has any. Baking takes the graphics card for hours, so start with it")
        else:
            lack = [project for project in offered if project not in bakes]
            lines.append(f'  {len(bakes)} map versions have a bake; of the {len(offered)} the bots play on, '
                         f'{len(lack)} have none.')
            if lack:
                missing.append(f'The baked shade of {len(lack)} map versions: {", ".join(lack)}')
            for name, source in sorted(set(bakes.values())):
                levels = {project.split('/')[0] for project, by in bakes.items() if by == (name, source)}
                for row in self.after(name, source):
                    paths = self.paths(row)
                    on = sorted(level for level in levels if any(
                        p.startswith('projects/') and fnmatch.fnmatch(level, p.split('/')[1]) for p in paths))
                    if on:
                        lines.append(wrapped(f'May be refused, changed by {row[1]} after its bake: {", ".join(on)}', '  '))
                    elif any(p.startswith(MODELS) for p in paths):
                        notes.append(f'Which maps hold the models or materials {row[1]} changed after the bakes of {name}')
        lines.append('  The last word comes after the content build: release/check-bakes --with <the new patch>.')
        return lines, missing, notes


def main():
    tree, last, players, packs_dir, maps, out = sys.argv[1:]
    tree, out = Path(tree), Path(out)
    lines, missing, notes, new, total = ['  Not known: the manifest does not read (2).'], [], [], 0, 0
    baked, projects = list(lines), Path(maps).read_text().split()
    try:
        rows = bc.read_manifest(tree / MANIFEST, bc.read_list(players), tree)
        if packs_dir:
            plan = Plan(tree, last, packs_dir, rows)
            lines, new = plan.content()
            total = sum(map(plan.bytes, plan.specs))
            missing, notes = plan.lacks()
            if retired := plan.retired(projects):
                notes.append(f'Whether a map still needs a bake and surface data, as versions of it are retired: {", ".join(retired)}')
                projects = [project for project in projects if project.split('/')[0] not in retired]
            baked, more, unsure = plan.maps(projects)
            missing, notes = missing + more, notes + unsure
        else:
            lines = baked = ['  Not known without the packs (SKHID_PACKS_DIR).']
    except bc.Problem as problem:
        missing.append(f'The manifest: {problem}')
    for name, text in (('content', lines), ('maps', baked), ('projects', projects), ('missing', missing), ('notes', notes),
                       ('bytes', [f'{new} {total} {0 if hasattr(bc.Cache, "take") else 2}'])):
        (out / name).write_text(''.join(line + '\n' for line in text))


if __name__ == '__main__':
    main()
