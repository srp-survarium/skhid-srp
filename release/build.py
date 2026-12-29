"""The game files of a release: players' files with the rows they do not have yet over them.
release/build's work (run it, not this).

    python3 -I build.py --tree <checkout> --players <list> --released <revision> --bin <srp-game-data>
        --packs <folder> --vostok-port <program> --tools <tools.json> --lobby-tables <srp-lobby-tables>
        --originals <folder> --patches <folder> --stock <resources.db> --work <new folder> --out <folder>

<list> names players' archives, a path a line, as their games mount them. What is made, in this order:
  1. the new packs, composed over players' files in one run (vostok-port pack patch);
  2. the new edit lists, in the manifest's order (content_edit.py);
  3. of the value tables, the rows that changed since the last release;
  4. the texts, when a translation changed;
  5. the movies whose tree changed, and those with tables of the game data or icons of another movie.
A released pack or edit list is never read: players' files have it (players_data.Released.new_rows).
Then every check (content_checks.py), and into --work: patch/, the files players do not have so (links
where a pack has them); into --out: changes.tsv and changes.txt (release/build says what they hold)."""
import argparse
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))

import config_compact
import content_checks
import pack_manifest
from players_data import (GROUPS, MANIFEST, Data, LeaveOut, Problem, Released, content_edit, edit_paths, edits_dir, file_sha256,
                          read_manifest, run, sha256, table_paths, timed)

LOBBY = 'lobby_menu'
LOCALIZATION = 'srp-026g/client-patches/localization'
# What srp-lobby-tables reads of the game's files.
TABLES_READ = ('gameplay/', 'localization/', 'game_materials/')
SOUND_OPTIONS = ('.spl', '.composite_sound', '.sound_collection', '.raw_options')


def compose(rows, data, args):
    """The new packs over players' files. What a pack requires of released ones is in those files, and
    so is the database a pack was made for: neither is asked for."""
    packs = []
    for _, name, source, _, at in rows:
        folder = Path(args.packs) / name.replace('@', '-')
        if not (folder / 'pack.json').is_file():
            raise Problem(f'{at}: pack {name}: no {folder}/pack.json')
        manifest = (folder / 'pack.json').read_bytes()
        spec = json.loads(manifest)
        if sha256(manifest) != source or f'{spec["id"]}@{spec["version"]}' != name:
            known = pack_manifest.known_as(manifest, source)
            raise Problem(f'{at}: pack {name}: {folder}/pack.json is another one (its sha256 or its name){known}')
        wrong = pack_manifest.differences(folder, spec)
        if wrong:
            raise Problem(f'{at}: pack {name}: ' + '; '.join(wrong))
        packs.append((name, folder, spec))
    if not packs:
        return
    here = {spec['id'] for _, _, spec in packs}
    command = [args.vostok_port, 'pack', 'patch', '--base-db', data.archives[0]]
    for patch in data.archives[1:]:
        command += ['--base-patch', patch]
    makers, sources = defaultdict(list), {}
    for name, folder, spec in packs:
        for operation in spec['operations']:
            path = operation.get('path') or {'dictionary_add': content_edit().DICTIONARY, 'localization_add': 'localization/'}.get(
                operation['op'], operation.get('swf', 'flash_movies/lobby_menu.swf'))
            if name not in makers[path]:
                makers[path].append(name)
            if operation['op'] in ('add_file', 'replace_file'):
                sources[path] = folder / (operation.get('source') or f'files/{path}')
        given = data.work / 'packs' / folder.name
        given.mkdir(parents=True)
        for entry in folder.iterdir():
            if entry.name != 'pack.json':
                (given / entry.name).symlink_to(entry.resolve())
        spec = {key: value for key, value in pack_manifest.without_list(spec).items() if key != 'base_db_sha256'}
        spec['requires'] = [required for required in spec.get('requires', []) if required in here]
        (given / 'pack.json').write_text(json.dumps(spec), encoding='utf-8')
        command += ['--pack', given]
    out = data.work / 'composed'
    print(run([*command, '--out-dir', out], 'vostok-port pack patch').strip().splitlines()[-1])
    for file in sorted(path for path in out.rglob('*') if path.is_file()):
        path = file.relative_to(out).as_posix()
        source = sources.get(path)
        if source and file_sha256(source) == file_sha256(file):       # the pack's own file serves, no second copy
            file.unlink()
            file = source.resolve()
        data.put(path, file, 'pack ' + ', '.join(makers.get(path) or makers['localization/']))


def edit(name, paths, data, args, options=()):
    """content_edit.py on edit list or table `name`, over `paths` as the release has them so far."""
    lost = [path for path in paths if path not in data]
    if lost:
        raise Problem(f"edit {name}: {lost[0]} is neither in players' files nor made by a row above")
    folder = data.work / 'edits' / name
    live, out = folder / 'live', folder / 'out'
    folder.mkdir(parents=True)
    data.extract([path for path in paths if path not in data.made], live)
    for path in paths:
        if path in data.made:
            (live / path).parent.mkdir(parents=True, exist_ok=True)
            (live / path).write_bytes(data.bytes(path))
    command = [sys.executable, '-I', edits_dir(args.tree) / 'content_edit.py', edits_dir(args.tree) / name, live, out]
    said = run(command + list(options), f'edit {name} (content_edit.py)').strip().splitlines()
    made = 0
    for file in sorted(path for path in out.rglob('*') if path.is_file()):
        path = file.relative_to(out).as_posix()
        given = live / path
        if not given.is_file() or given.read_bytes() != file.read_bytes():
            data.put(path, file.read_bytes(), f'edit {name}')
            made += 1
    shutil.rmtree(folder)
    print(f'  edit {name}: {made} file(s); {said[-2] if len(said) > 1 else said[-1]}')


def edit_lists(rows, data, args):
    known = sorted(data)
    for _, name, _, _, _ in rows:
        if name.endswith('.json'):
            edits = json.loads((edits_dir(args.tree) / name).read_text(encoding='utf-8'))
            edit(name, edit_paths(edits, known), data, args)
            known = sorted(data)


def rows_of(text):
    """{a table's row: {column: cell}}, the cells that say something."""
    head, *lines = [line.split('\t') for line in text.splitlines() if line.strip() and not line.startswith('#')]
    return {line[0]: {column: cell for column, cell in zip(head[1:], line[1:]) if cell} for line in lines}


def tables(data, released, args):
    """The rows of the value tables that players' configs do not say yet."""
    for path in released.changed(str(edits_dir('.'))):
        name = Path(path).name
        if not name.endswith('.tsv'):
            continue
        was = rows_of(released.text(path)) if ('edit', name, '-') in released.rows else {}
        now = rows_of((Path(args.tree) / path).read_text(encoding='utf-8'))
        if gone := sorted(was.keys() - now.keys()):
            raise Problem(f'{name}: row {gone[0]} is taken out, but players have what it describes: leave it')
        changed = sorted(row for row in now if now[row] != was.get(row))
        category = content_edit().stats_category(name)
        paths = table_paths(name, data)
        if 'columns' not in category:                       # one config, all of it the table's: made anew
            edit(name, [path for path in paths if path != category['configs']], data, args)
        elif changed:
            listing = data.work / f'{name}.rows'
            listing.write_text(''.join(row + '\n' for row in changed), encoding='utf-8')
            edit(name, paths, data, args, [f'--rows={listing}'])


def texts(rows, data, released, args):
    if not released.changed(LOCALIZATION, 'srp-026g/client-patches/localization_026g.py'):
        return
    for kind, name, *_ in rows:
        if kind == 'edit' and name.endswith('.json'):
            text = (edits_dir(args.tree) / name).read_text(encoding='utf-8')
            if '"localization"' in text and 'localization' in (edits := json.loads(text)):
                edit(name, edit_paths(edits, data), data, args)


def lay_out(data):
    """The items dictionary in the ids' order, which the client wants, and it and every made project
    without the bytes an edit leaves behind that nothing reaches (config_compact.py: the game would hold
    them in memory)."""
    ce = content_edit()
    if ce.DICTIONARY in data.made:
        buf = bytearray(data.bytes(ce.DICTIONARY))
        ce.sort_entries(buf, 'items_dict', 'dict_id')
        data.made[ce.DICTIONARY] = bytes(buf)
    for path in data.made:
        if path == ce.DICTIONARY or content_checks.is_project(path):
            data.made[path] = config_compact.compact(path, data.bytes(path))


def original(spec, args):
    """A movie's original (movie.json movie_sha256), kept by its sum in --originals; first taken from
    the archive its movie.json names."""
    kept = Path(args.originals) / f'{spec["movie_sha256"]}.swf'
    if not kept.is_file():
        archive = Path(args.stock) if spec['archive'] == 'resources.db' else Path(args.patches) / spec['archive']
        if not archive.is_file():
            raise Problem(f'{spec["movie"]}: its original ({spec["movie_sha256"]}) is neither in {args.originals} nor in '
                          f'{spec["archive"]} here')
        kept.parent.mkdir(parents=True, exist_ok=True)
        folder = Path(args.work) / f'original-{spec["movie_sha256"]}'
        run([args.bin, 'get', '--db', archive, '--out', folder, spec['movie']], 'srp-game-data get')
        if file_sha256(folder / spec['movie']) != spec['movie_sha256']:
            raise Problem(f'{spec["movie"]} of {archive} is not the original movie.json names')
        shutil.move(folder / spec['movie'], kept)
    return kept


def lobby_tables(data, args):
    """What each item can roll, the weapons' second sights, ...: srp-lobby-tables of players' files with
    what is made over them. Of a made project it reads the name only."""
    over, out = data.work / 'tables-of', data.work / 'tables'
    over.mkdir()
    for path in data.made:
        read = path.startswith(TABLES_READ) or path.startswith('sounds/') and path.endswith(SOUND_OPTIONS)
        if read or content_checks.is_project(path):
            (over / path).parent.mkdir(parents=True, exist_ok=True)
            (over / path).write_bytes(data.bytes(path) if read else b'')
    run([args.lobby_tables, *data.layers(), '--dir', over, '--out', out], 'the lobby\'s tables (srp-lobby-tables)')
    shutil.rmtree(over)
    return out


def movies(rows, data, released, args):
    """Each movie of a tree that changed since the last release, or that shows the game data (its `derived`
    and `made` tables, another movie's `sheets`), built from its tree over its original's graphics. The
    lobby's icon sheets are players', with the new packs' icons: the packs drew them (compose)."""
    sys.path.insert(0, str(Path(args.tree) / 'tools/actionscript'))
    import flash_tree
    derived = None
    for _, name, *_ in sorted((row for row in rows if row[0] == 'movie'), key=lambda row: row[1] != LOBBY):
        folder = Path(args.tree) / 'srp-026g/flash' / name
        spec = json.loads((folder / 'movie.json').read_text(encoding='utf-8'))
        shows = any(spec.get(key) for key in ('derived', 'made', 'sheets')) and data.made
        if not shows and not released.changed(f'srp-026g/flash/{name}', *spec.get('data', {}).values()):
            continue
        source = original(spec, args)
        for tree in flash_tree.donor_trees(folder):                   # the movies whose fonts it takes glyphs from
            original(json.loads((folder.parent / tree / 'movie.json').read_text(encoding='utf-8')), args)
        out = data.work / f'{name}.swf'
        options = ['--originals', args.originals]
        if spec.get('derived'):
            derived = derived or lobby_tables(data, args)
            options += ['--derived', derived]
        program = ['-I', Path(args.tree) / 'srp-026g/client-patches/build_lobby_026g.py', source, out, '--tools', args.tools,
                   *options] if name == LOBBY else \
            [Path(args.tree) / 'tools/actionscript/flash_tree.py', '--tools', args.tools, *options[:2], 'build', folder,
             source, out, *options[2:]]
        with timed(f'movie {name}'):
            run([sys.executable, *program], f'the build of movie {name}')
            movie = out.read_bytes()
            if name == LOBBY:
                movie = flash_tree.with_pack_sheets(movie, data.read([spec['movie']])[spec['movie']])
            data.put(spec['movie'], flash_tree.with_sheets(movie, folder, lambda path: data.read([path])[path]), f'movie {name}')


def write(data, rows, args):
    """patch/ in --work, changes.tsv and changes.txt in --out. Returns how many files players get."""
    drops = LeaveOut(name for kind, name, *_ in rows if kind == 'drop')
    before = data.players([path for path in data.made if path in data.live])
    what = {f'{kind} {name}': what for kind, name, _, what, _ in rows}
    lines, groups = [], defaultdict(Counter)
    for path in sorted(data.made):
        made = data.bytes(path)
        if drops.covers(path) or before.get(path) == made:
            continue
        target, held = data.work / 'patch' / path, data.made[path]
        target.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(held, Path) and held.stat().st_dev == target.parent.stat().st_dev:
            os.link(held, target)
        else:
            target.write_bytes(made)
        why = data.why[path]
        lines.append('\t'.join((path, 'changed' if path in before else 'new', str(len(made)), sha256(made), ', then '.join(why))))
        group = next(name for name, starts in GROUPS if path.startswith(starts))
        for row in {f'pack {pack}' for part in why if part.startswith('pack ') for pack in part[5:].split(', ')} | \
                {part for part in why if not part.startswith('pack ')}:
            groups[row][group] += 1
    out = Path(args.out)
    (out / 'changes.tsv').write_text('path\tnew or changed\tbytes\tsha256\tmade by\n' + ''.join(f'{line}\n' for line in lines))
    text = [f'What players get over revision {args.released}: {len(lines)} files.']
    for name, _ in GROUPS:
        of = [(row, sum(counts.values())) for row, counts in groups.items() if counts.most_common(1)[0][0] == name]
        if of:
            text += ['', name] + [f'  - {what[row] or row} ({row}, {count} file{"s" * (count > 1)})' for row, count in of]
    (out / 'changes.txt').write_text('\n'.join(text) + '\n', encoding='utf-8')
    return len(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ('tree', 'players', 'released', 'bin', 'packs', 'vostok-port', 'tools', 'lobby-tables', 'originals', 'patches',
                 'stock', 'work', 'out'):
        parser.add_argument(f'--{name}', required=True)
    args = parser.parse_args()
    try:
        released = Released(args.tree, int(args.released))
        rows = read_manifest(args.tree)
        new = released.new_rows(rows)
        work = Path(args.work)
        data = Data(args.bin, Path(args.players).read_text().splitlines(), work)
        packs = [row for row in new if row[0] == 'pack']
        print(f"players' files at revision {released.revision}: {len(data.live)}; not in them yet: {len(packs)} packs, "
              f'{sum(row[0] == "edit" for row in new)} edit lists of {MANIFEST}')
        with timed('the packs'):
            compose(packs, data, args)
        with timed('the edit lists'):
            edit_lists([row for row in new if row[0] == 'edit'], data, args)
        with timed('the tables and texts'):
            tables(data, released, args)
            texts(rows, data, released, args)
        with timed('the layout of the configs'):
            lay_out(data)
        movies(rows, data, released, args)
        for check in content_checks.CHECKS:
            with timed(f'the check of {check.__name__.replace("_", " ")}'):
                check(data, args.tree, rows)
        print(f'the patch: {write(data, rows, args)} file(s)')
    except Problem as problem:
        sys.exit(f'release/build: {problem}')


if __name__ == '__main__':
    main()
