#!/usr/bin/env python3
"""The game's Flash movies as ActionScript source trees (srp-026g/flash/<movie>/).

    flash_tree.py original <movie dir> <archive> <out.swf>
        the movie the tree's graphics come from, cut from the archive
        movie.json names (resources.db or a resources.db.patch_<n>)
    flash_tree.py [--tools T] build <movie dir> <original.swf> <out.swf>
        compile the whole tree (src/) in one Flex run and put the code into
        the original movie in place of all of its code
    flash_tree.py graphics <movie dir> <original.swf> <out.swf>
        the movie build makes, without its code (a tag marks its place): what
        a content pack draws into, the same whatever the code
    flash_tree.py code <drawn.swf> <built.swf> <out.swf>
        a graphics movie (as a pack drew into it) with the code of build's
        movie of the same tree: build's movie with what the pack drew
    flash_tree.py sheets <movie dir> <movie.swf> <folder> <out.swf>
        build's movie with the icon sheets movie.json's `sheets` copies drawn
        (with_sheets), from the movies at their paths under <folder>

A tree is the movie's complete ActionScript; movie.json names the original
movie, whose graphics, fonts, sounds and symbol bindings (everything but the
code) the build keeps. A bitmap the original lacks is bitmaps/<class>.png
(lossless) or bitmaps/<class>.jpg (a baseline JPEG, as the game's own renders are: a picture)
beside src/: the build adds it, bound to <class> (a BitmapData of the
tree, as the original's bitmaps are). A bitmap is decoded when the movie loads and stays so for the
movie's life; an icon drawn into an empty cell of one of the original's atlases is a row of cells.tsv
(cells()); a picture shown only now and then goes in pictures/ instead, named as in bitmaps/: the
build makes it the class <class> holding a movie of its own that shows it (picture_classes), which
the movie decodes while it shows it (Loader.loadBytes, then unloadAndStop); a picture of the name of
one of the original's bitmaps takes its place (the build leaves that bitmap and its export out); one of the original's
bitmaps that no class binds is bound to a class of the tree by a row of bindings.tsv (bindings()), so
the code makes it as it makes those of bitmaps/. A font the original embeds
with fewer glyphs than its texts need is a row of glyphs.tsv (glyphs.py: the glyphs of glyphs.TEXT it
lacks, from another copy of the same font in the original or in another tree's original, found by its
sha256 in --originals). A table is
tables/<package path>/<Class>.tsv beside src/: the build makes it the class <Class> of src/ (table_class: one Array of rows a list). Data
the movie shows that the game's data holds is not written in the tree: movie.json's `data`
({"<package path>/<Class>": "<a table of the repository>"}, e.g. scripts/content-edit's
modifications.tsv) makes each such table the class <Class> (data_class: one Object a column, its
rows' cells by their first column), so the movie and the game read the same file. The
build is one `compc` run of Apache Flex 4.16.1
over src/ (strict, optimized, no debug information, the original's SWF
version), against the Flash Player API (playerglobal.swc) only: every class
the movie uses is in the tree.
"""
import argparse
import base64
from dataclasses import dataclass
import fcntl
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import os
import zlib

import glyphs
import swf

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
# compc's output depends on where the source lies (not on what it says), so
# every tree is compiled from one place: the same tree gives the same bytes
# from any checkout.
BUILD_ROOT = Path('/tmp/srp-flash-build')
# Where the originals of other trees are found by their sha256 (<sha256>.swf), for a tree whose
# glyphs.tsv takes a font's glyphs from another movie: as tools/checks/movie.sh keeps them.
ORIGINALS = Path(os.environ.get('SKHID_CHECKS_CACHE')
                 or Path(os.environ.get('XDG_CACHE_HOME') or Path.home() / '.cache') / 'skhid-checks') / 'originals'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load(movie_dir):
    spec = json.loads((movie_dir / 'movie.json').read_text())
    if spec.get('schema') != 2:
        raise ValueError(f'{movie_dir}: not a movie source tree')
    return spec


def original(movie_dir, archive, output):
    spec = load(movie_dir)
    if archive.name != spec['archive']:
        raise ValueError(f"The original is in {spec['archive']}, not {archive.name}")
    if 'archive_offset' not in spec:
        raise ValueError(f"movie.json gives no offset: take {spec['movie']} out of {spec['archive']} with srp-game-data")
    with archive.open('rb') as stream:
        stream.seek(spec['archive_offset'])
        data = stream.read(spec['movie_size'])
    if sha(data) != spec['movie_sha256']:
        raise ValueError(f'{archive} does not hold the movie at offset {spec["archive_offset"]}')
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open('xb') as stream:
        stream.write(data)


def compile_tree(source, tools, version, work):
    """Every class of `source`, compiled by one compc run: the DoABC tags of its library."""
    config = json.loads(tools.read_text())
    flex = Path(config['flex'])
    output = work / 'library'
    command = [config['java'], '-Xmx3g', '-Djava.awt.headless=true', '-jar', str(flex / 'lib' / 'compc.jar'),
               '+flexlib=' + str(flex / 'frameworks'), '+playerglobalHome=' + str(flex / 'frameworks/libs/player'),
               '-library-path=', '-external-library-path=' + str(flex / 'frameworks/libs/player/32.0/playerglobal.swc'),
               f'-swf-version={version}', '-strict=true', '-debug=false', '-optimize=true',
               '-source-path=' + str(source), '-include-sources=' + str(source),
               '-directory=true', '-output=' + str(output)]
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (work / 'compc.log').write_text(result.stdout)
    if result.returncode:
        errors = [line for line in result.stdout.splitlines() if 'Error' in line]
        raise ValueError('The tree does not compile:\n' + '\n'.join(errors[:20] or result.stdout.splitlines()[-20:]))
    _, tags = swf.split((output / 'library.swf').read_bytes())
    # compc's library has a generated root class of its own (SymbolClass 0).
    roots = {name for cid, name in swf.symbol_classes(tags) if cid == 0}
    return [(kind, raw) for kind, raw in tags if kind == swf.DO_ABC and swf.do_abc(raw)[1] not in roots]


@dataclass(frozen=True)
class Lossless:
    """A bitmap of bitmaps/<name>.png: its pixels, kept as they are."""
    name: str
    width: int
    height: int
    rgba: bytes

    def define(self, cid):
        return swf.DEFINE_BITS_LOSSLESS2, swf.bitmap(cid, self.width, self.height, self.rgba)


@dataclass(frozen=True)
class Jpeg:
    """A bitmap of bitmaps/<name>.jpg: the JPEG file, kept whole (checked baseline when read)."""
    name: str
    data: bytes

    def define(self, cid):
        return swf.DEFINE_BITS_JPEG2, swf.jpeg(cid, self.data)[0]


@dataclass(frozen=True)
class JpegAlpha:
    """A bitmap of bitmaps/<name>.jpg with bitmaps/<name>.alpha.png: the JPEG whole, and its alpha (the
    PNG's red, one byte a pixel)."""
    name: str
    data: bytes
    alpha: bytes

    def define(self, cid):
        return swf.DEFINE_BITS_JPEG3, swf.jpeg_alpha(cid, self.data, self.alpha)


# The version of a picture's own movie: the original movies' own.
PICTURE_VERSION = 10


def picture_classes(movie_dir):
    """{path under src/: ActionScript} of the tree's pictures/ (named and read as bitmaps/ is): each the
    class <Class> whose MOVIE is a movie of its own that shows the picture (swf.picture_movie), as
    base64 text. The game's Scaleform reads no DefineBinaryData: the movie writes the text into a
    ByteArray (writeUTFBytes), decodes it, and Loader.loadBytes the picture while it shows it."""
    out = {}
    for b in bitmaps(movie_dir, 'pictures'):
        relative = Path(b.name + '.as')
        if (movie_dir / 'src' / relative).exists():
            raise ValueError(f'pictures/{b.name}: src/{relative} is a class of the tree already')
        size = (b.width, b.height) if isinstance(b, Lossless) else swf.jpeg(0, b.data)[1]
        text = base64.b64encode(swf.picture_movie(b.define(1)[1], *size, PICTURE_VERSION)).decode('ascii')
        out[relative] = '\n'.join([
            '// Made by the movie build (flash_tree.py picture_classes) from pictures/' + b.name + '.',
            'package', '{', f'   public class {b.name}', '   {',
            f'      public static const WIDTH:int = {size[0]};', f'      public static const HEIGHT:int = {size[1]};',
            '      // a movie of its own that shows it, base64',
            f'      public static const MOVIE:String = "{text}";', '   }', '}', ''])
    return out


def pictures(movie_dir):
    """The names of the tree's pictures/."""
    return [b.name for b in bitmaps(movie_dir, 'pictures')]


def bitmaps(movie_dir, folder='bitmaps'):
    """[Lossless | Jpeg | JpegAlpha] of the tree's bitmaps/ (or `folder`/) <class>.png, <class>.jpg and
    <class>.jpg with <class>.alpha.png, by name."""
    folder = movie_dir / folder
    if not folder.is_dir():
        return []
    out = []
    for path in sorted(folder.iterdir()):
        if path.name.endswith('.alpha.png'):
            if not path.with_name(path.name[:-len('.alpha.png')] + '.jpg').is_file():
                raise ValueError(f'{path}: an alpha without its <class>.jpg')
            continue
        if path.suffix not in ('.png', '.jpg') or not path.stem.isidentifier():
            raise ValueError(f'{path}: a bitmap is <class name>.png or <class name>.jpg')
        data = path.read_bytes()
        if path.suffix == '.png':
            out.append(Lossless(path.stem, *swf.png(data)))
        else:
            _, (width, height) = swf.jpeg(0, data)
            alpha = path.with_name(path.stem + '.alpha.png')
            if alpha.is_file():
                w, h, rgba = swf.png(alpha.read_bytes())
                if (w, h) != (width, height):
                    raise ValueError(f'{alpha}: {w} x {h}, its JPEG {width} x {height}')
                out.append(JpegAlpha(path.stem, data, rgba[0::4]))
            else:
                out.append(Jpeg(path.stem, data))
    if len({b.name for b in out}) != len(out):
        raise ValueError(f'{folder}: a class with both a .png and a .jpg')
    return out


def read_table(path, text=None):
    """(header, rows) of a table (of `text`, `path` naming it, when given): tab-separated, `#` lines
    comments, the header first."""
    text = path.read_text(encoding='utf-8') if text is None else text
    lines = [line.split('\t') for line in text.splitlines() if line and not line.startswith('#')]
    if not lines or any(len(line) != len(lines[0]) for line in lines):
        raise ValueError(f'{path}: a header, then rows of as many columns')
    return lines[0], lines[1:]


IDENTIFIER = re.compile(r'[A-Za-z_][A-Za-z0-9_]*\Z')
INTEGER = re.compile(r'-?[0-9]+\Z')


def table_class(path, package, name):
    """The ActionScript of a table: a class whose `public static const <list>:Array` is each list's rows.

    The header is `list`, then a `<field>:<type>` a column: `int`, `String`, or a class (qualified)
    whose static constant the cell names. A row is `{field: value}` in its list, in the file's order."""
    table = '/'.join(package.split('.') + [name + '.tsv'])
    return list_source(*read_table(path), path, f'tables/{table}: edit that', package, name)


def list_source(header, rows, path, origin, package, name, lists=()):
    """table_class's ActionScript of a table's header and rows (`path` names it in errors, `origin` says
    what it is made of); each of `lists` a constant even with no row."""
    columns = [column.split(':', 1) for column in header[1:]]
    if header[0] != 'list' or any(len(c) != 2 or not IDENTIFIER.match(c[0]) for c in columns):
        raise ValueError(f'{path}: the header is list, then <field>:<type> columns')
    imports = sorted({kind for _, kind in columns if '.' in kind})
    lists = {each: [] for each in lists}
    for row in rows:
        if not IDENTIFIER.match(row[0]):
            raise ValueError(f'{path}: list {row[0]!r} is not a name')
        cells = []
        for (field, kind), cell in zip(columns, row[1:]):
            if kind == 'int' and INTEGER.match(cell):
                value = cell
            elif kind == 'String':
                value = json.dumps(cell)
            elif '.' in kind and IDENTIFIER.match(cell):
                value = f'{kind.rsplit(".", 1)[1]}.{cell}'
            else:
                raise ValueError(f'{path}: {field} {cell!r} is not a {kind}')
            cells.append(f'"{field}":{value}')
        lists.setdefault(row[0], []).append('{' + ','.join(cells) + '}')
    source = [f'package {package}', '{'] + [f'   import {kind};' for kind in imports] + [
        f'   // Made by the build (tools/actionscript/flash_tree.py) from {origin}.',
        f'   public class {name}', '   {']
    for list_name, items in lists.items():
        source += [f'      public static const {list_name}:Array = [',
                   ',\n'.join('         ' + item for item in items), '      ];']
    return '\n'.join(source + ['   }', '}', ''])


def data_sources(movie_dir):
    """{<package path>/<Class>: the repository's table} of movie.json's `data`, the repository the
    tree's (srp-026g/flash/<movie>, three levels up)."""
    if not (movie_dir / 'movie.json').is_file():
        return {}
    repo = movie_dir.resolve().parents[2]
    return {name: repo / path for name, path in load(movie_dir).get('data', {}).items()}


def data_class(path, package, name):
    """The ActionScript of a data table (tab-separated, `#` lines comments, the header first): a class
    whose `public static const <column>:Object` is, for each column but the first, its cells (texts) by
    the first column's, as the table has them."""
    header, rows = read_table(path)
    return data_source(header, rows, path, f'{path.name} (movie.json data): edit that', package, name)


def derived_tables(movie_dir, derived=None):
    """{<package path>/<Class>: (header, rows, lists)} of movie.json's `derived`: the tables the build is
    given, made of the game data the movie ships with (`<derived>/<Class>.tsv`; srp-lobby-tables makes
    the lobby's), empty without `derived` (a build for a check). Each is named with its columns: a list
    of them, a data table (data_source; `lists` None), or `{"<list>": [<field>:<type>...]}`, a table of
    lists (list_source, the header `list` and those columns, every list named a constant)."""
    spec = load(movie_dir) if (movie_dir / 'movie.json').is_file() else {}
    out = {}
    for name, columns in spec.get('derived', {}).items():
        lists = None
        if isinstance(columns, dict):
            lists = sorted(columns)
            if len({tuple(c) for c in columns.values()}) != 1:
                raise ValueError(f'movie.json derived {name}: its lists have other columns')
            columns = ['list'] + next(iter(columns.values()))
        if derived is None:
            out[name] = (columns, [], lists)
            continue
        path = Path(derived) / (Path(name).name + '.tsv')
        given, rows = read_table(path)
        if given != columns:
            raise ValueError(f"{path}: the columns {given}, not movie.json's {columns}")
        if lists is not None and {row[0] for row in rows} - set(lists):
            raise ValueError(f"{path}: a list movie.json does not name ({lists})")
        out[name] = (columns, rows, lists)
    return out


def made_tables(movie_dir):
    """{<package path>/<Class>: its table's text} of movie.json's `made`, `{"<package path>/<Class>": "<a
    script of the repository>"}`: tables of the repository's own files (scripts/weapon-modules' ids.tsv,
    scripts/content-edit's items.tsv) made at every build by `python3 -I <script> <Class>`, which prints
    the table as tables/ has them (table_class), so nothing made of them is kept in the tree."""
    if not (movie_dir / 'movie.json').is_file():
        return {}
    repo = movie_dir.resolve().parents[2]
    out = {}
    for name, script in load(movie_dir).get('made', {}).items():
        made = subprocess.run([sys.executable, '-I', repo / script, Path(name).name], capture_output=True, text=True)
        if made.returncode:
            raise ValueError(f'movie.json made {name}: {script} failed: {made.stderr.strip()}')
        out[name] = made.stdout
    return out


def data_source(header, rows, path, origin, package, name):
    """data_class's ActionScript of a table's header and rows (`path` names it in errors, `origin` says
    what it is made of)."""
    if any(not IDENTIFIER.match(column) for column in header[1:]):
        raise ValueError(f'{path}: a column is not a name')
    keys = [row[0] for row in rows]
    if len(set(keys)) != len(keys):
        raise ValueError(f'{path}: a key twice in its first column')
    source = [f'package {package}', '{',
              f'   // Made by the build (tools/actionscript/flash_tree.py) from {origin}.',
              f'   public class {name}', '   {']
    for i, column in enumerate(header[1:], 1):
        cells = ',\n'.join(f'         {json.dumps(row[0])}:{json.dumps(row[i])}' for row in rows)
        source += [f'      public static const {column}:Object = {{', cells, '      };']
    return '\n'.join(source + ['   }', '}', ''])


def tables(movie_dir, derived=None):
    """{path under src/: ActionScript} of the tree's tables/<package path>/<Class>.tsv and of its
    movie.json's data, made and derived tables (derived_tables, `derived` the folder of the latter)."""
    spec = load(movie_dir) if (movie_dir / 'movie.json').is_file() else {}
    named = [name for kind in ('data', 'made', 'derived') for name in spec.get(kind, {})]
    if len(set(named)) != len(named):
        raise ValueError(f'{movie_dir}/movie.json: a class named twice in its data, made and derived')
    data, made, given = data_sources(movie_dir), made_tables(movie_dir), derived_tables(movie_dir, derived)
    out = {}
    for name in named:
        relative = Path(name + '.as')
        if not all(IDENTIFIER.match(part) for part in Path(name).parts):
            raise ValueError(f'movie.json data {name}: not <package path>/<Class>')
        if (movie_dir / 'src' / relative).exists():
            raise ValueError(f'movie.json data {name}: src/{relative} is a class of the tree already')
        package, cls = '.'.join(relative.parts[:-1]), relative.stem
        if name in data:
            out[relative] = data_class(data[name], package, cls)
        elif name in made:
            origin = f'{spec["made"][name]}, which makes it at every build (movie.json made)'
            out[relative] = list_source(*read_table(Path(name), made[name]), name, origin, package, cls)
        else:
            header, rows, lists = given[name]
            origin = 'the game data the movie ships with (movie.json derived)' if derived else \
                'nothing: movie.json derived, a build given none (for a check)'
            out[relative] = data_source(header, rows, name, origin, package, cls) if lists is None else \
                list_source(header, rows, name, origin, package, cls, lists)
    return out | table_classes(movie_dir)


def table_classes(movie_dir):
    """{path under src/: ActionScript} of the tree's tables/<package path>/<Class>.tsv."""
    folder = movie_dir / 'tables'
    out = {}
    for path in sorted(folder.rglob('*.tsv')) if folder.is_dir() else []:
        relative = path.relative_to(folder).with_suffix('.as')
        if not all(IDENTIFIER.match(part) for part in relative.with_suffix('').parts):
            raise ValueError(f'{path}: a table is tables/<package path>/<Class>.tsv')
        if (movie_dir / 'src' / relative).exists():
            raise ValueError(f'{path}: src/{relative} is a class of the tree already')
        out[relative] = table_class(path, '.'.join(relative.parts[:-1]), relative.stem)
    return out


@dataclass(frozen=True)
class Placement:
    """A row of placements.tsv: in sprite `sprite`'s frame `frame` (from 1), the PlaceObject2 at `depth`
    places `to` where the original places `old`; `to` None (`-` in the file): it places nothing, the
    PlaceObject2 is left out."""
    sprite: int
    frame: int
    depth: int
    old: int
    to: int | None


def placements(movie_dir):
    """[Placement] of the tree's placements.tsv (`sprite frame depth from to`, tab-separated; `#` lines
    and a trailing `# why` are comments): characters the original places wrongly, put right."""
    path = movie_dir / 'placements.tsv'
    if not path.is_file():
        return []
    out = []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        row = line.split('#', 1)[0].strip()
        if not row:
            continue
        cells = [c.strip() for c in row.split('\t')]
        if len(cells) != 5 or not all(c.isdigit() for c in cells[:4]) or not (cells[4].isdigit() or cells[4] == '-'):
            raise ValueError(f'{path}:{n}: sprite, frame, depth, from and to, five numbers (to may be -)')
        out.append(Placement(*(int(c) for c in cells[:4]), None if cells[4] == '-' else int(cells[4])))
    return out


def still_wrong(tags, fixes):
    """Those of `fixes` a movie has not had: tools/test-patch puts a tree's code into the setup's
    movie, whose graphics an earlier build made with the rows placements.tsv had then. A fix it has
    not had still places its `old` character at its sprite, frame and depth; any other must be as the
    fix leaves it there (`to` placed, or no PlaceObject2 for a fix that leaves it out)."""
    placed = {}
    for kind, raw in tags:
        if kind == swf.DEFINE_SPRITE:
            body = swf.payload(raw)
            sprite, = struct.unpack_from('<H', body)
            frame = 1
            for sub_kind, sub in swf.tags_of(body[4:]):
                if sub_kind == swf.SHOW_FRAME:
                    frame += 1
                elif sub_kind == swf.PLACE_OBJECT2:
                    depth, cid = swf.placed(sub)
                    placed[(sprite, frame, depth)] = cid
    out = []
    for f in fixes:
        there = placed.get((f.sprite, f.frame, f.depth))
        if there == f.old:
            out.append(f)
        elif there != f.to:
            raise ValueError(f'placements.tsv: sprite {f.sprite} frame {f.frame} depth {f.depth} places '
                             f'{there}, neither {f.old} nor what the row leaves there')
    return out


def placed_right(tags, fixes):
    """`tags` with each of `fixes` applied: every one must match exactly one PlaceObject2 of its sprite,
    frame and depth that places its `old` character, and `to` must be a character the movie defines; a fix
    whose `to` is None leaves that PlaceObject2 out."""
    left = {(f.sprite, f.frame, f.depth): f for f in fixes}
    defined = swf.character_ids(tags)
    for f in fixes:
        if f.to is not None and f.to not in defined:
            raise ValueError(f'placements.tsv: character {f.to} is not defined')
    out = []
    for kind, raw in tags:
        if kind == swf.DEFINE_SPRITE and left:
            body = swf.payload(raw)
            sprite, = struct.unpack_from('<H', body)
            mine = {key: fix for key, fix in left.items() if key[0] == sprite}
            if mine:
                frame, inner = 1, []
                for sub_kind, sub in swf.tags_of(body[4:]):
                    if sub_kind == swf.SHOW_FRAME:
                        frame += 1
                    elif sub_kind == swf.PLACE_OBJECT2:
                        depth, cid = swf.placed(sub)
                        fix = mine.get((sprite, frame, depth))
                        if fix and cid == fix.old:
                            del left[(sprite, frame, depth)]
                            if fix.to is None:
                                continue
                            sub = swf.with_character(sub, fix.to)
                    inner.append(sub)
                raw = swf.tag(kind, body[:4] + b''.join(inner))
        out.append((kind, raw))
    if left:
        f = next(iter(left.values()))
        raise ValueError(f'placements.tsv: sprite {f.sprite} frame {f.frame} depth {f.depth} places no {f.old}')
    return out


@dataclass(frozen=True)
class Cell:
    """A row of cells.tsv: an icon (`side` x `side` RGBA) drawn into cell `cell` of the atlas the
    original binds to the class `name`, cut as the movie's IconContainer(.., side, side, .., true)
    cuts it: square cells, column-major (cell = column x rows + row)."""
    name: str
    side: int
    cell: int
    rgba: bytes


def bindings(movie_dir):
    """[(character id, class)] of the tree's bindings.tsv (`class character`, tab-separated; `#` lines
    and a trailing `# why` are comments): bitmaps of the original that no class binds, each bound to
    a class of the tree (a BitmapData, as those of bitmaps/ are), so the code makes it with
    `new <class>()`: the original's own pixels, not a copy."""
    path = movie_dir / 'bindings.tsv'
    if not path.is_file():
        return []
    out = []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        row = line.split('#', 1)[0].strip()
        if not row:
            continue
        fields = [c.strip() for c in row.split('\t')]
        if len(fields) != 2 or not fields[0].isidentifier() or not fields[1].isdigit():
            raise ValueError(f'{path}:{n}: a class and a character id')
        out.append((int(fields[1]), fields[0]))
    if len({cid for cid, _ in out}) != len(out) or len({name for _, name in out}) != len(out):
        raise ValueError(f'{path}: a character or a class bound twice')
    return out


def cells(movie_dir):
    """[Cell] of the tree's cells.tsv (`class side cell png`, tab-separated, the PNG's path from the
    tree; `#` lines and a trailing `# why` are comments)."""
    path = movie_dir / 'cells.tsv'
    if not path.is_file():
        return []
    out = []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        row = line.split('#', 1)[0].strip()
        if not row:
            continue
        fields = [c.strip() for c in row.split('\t')]
        if len(fields) != 4 or not fields[0].isidentifier() or not (fields[1].isdigit() and fields[2].isdigit()):
            raise ValueError(f'{path}:{n}: a class, its cells\' side, the cell and a PNG')
        name, side, cell, picture = fields
        width, height, rgba = swf.png((movie_dir / picture).read_bytes())
        if (width, height) != (int(side), int(side)):
            raise ValueError(f'{path}:{n}: {picture} is {width} x {height}, a cell {side} x {side}')
        out.append(Cell(name, int(side), int(cell), rgba))
    if len({(c.name, c.cell) for c in out}) != len(out):
        raise ValueError(f'{path}: a cell drawn twice')
    return out


def drawn(tags, icons):
    """`tags` with each of `icons` (cells()) drawn into its atlas: the 32-bit DefineBitsLossless2 the
    original binds to its class, re-made under its character id. The cell must be in the bitmap and
    empty (transparent): an icon never covers one of the original's."""
    bound = {name: cid for cid, name in swf.symbol_classes(tags)}
    out = list(tags)
    for name in sorted({icon.name for icon in icons}):
        at = next((i for i, (kind, raw) in enumerate(out) if kind == swf.DEFINE_BITS_LOSSLESS2
                   and name in bound and struct.unpack_from('<H', swf.payload(raw))[0] == bound[name]), None)
        if at is None:
            raise ValueError(f'cells.tsv: the movie binds no lossless bitmap to {name}')
        body = swf.payload(out[at][1])
        cid, kind, width, height = struct.unpack_from('<HBHH', body)
        if kind != 5:
            raise ValueError(f'cells.tsv: {name} is not a 32-bit bitmap')
        argb = bytearray(zlib.decompress(body[7:]))
        for icon in (icon for icon in icons if icon.name == name):
            column, row = divmod(icon.cell, height // icon.side)
            x, y, stride = column * icon.side, row * icon.side, 4 * icon.side
            if x + icon.side > width:
                raise ValueError(f'cells.tsv: {name} has no cell {icon.cell}')
            lines = [((y + line) * width + x) * 4 for line in range(icon.side)]
            if any(argb[at_:at_ + stride][0::4].strip(b'\0') for at_ in lines):
                raise ValueError(f'cells.tsv: cell {icon.cell} of {name} is drawn already')
            for line, at_ in enumerate(lines):
                argb[at_:at_ + stride] = swf.premultiplied(icon.rgba[line * stride:(line + 1) * stride])
        out[at] = (swf.DEFINE_BITS_LOSSLESS2, swf.tag(swf.DEFINE_BITS_LOSSLESS2, struct.pack(
            '<HBHH', cid, 5, width, height) + zlib.compress(bytes(argb), 9)))
    return out


def replaced(tags, pictures):
    """`tags` without the bitmaps the original binds to a class of `pictures` (names of pictures/,
    whose classes take their place) and without those bindings (their exports: exported()). Each
    must be a bitmap that no PlaceObject2 places."""
    bound = {name: cid for cid, name in swf.symbol_classes(tags)}
    gone = {bound[name] for name in pictures if name in bound}
    if not gone:
        return tags
    out = []
    for kind, raw in tags:
        body = swf.payload(raw)
        if kind in swf.DEFINES and struct.unpack_from('<H', body)[0] in gone:
            if kind not in swf.BITMAPS:
                raise ValueError(f'pictures/: character {struct.unpack_from("<H", body)[0]} of the original is not a bitmap')
            continue
        if kind == swf.SYMBOL_CLASS:
            raw = swf.symbol_class([(cid, name) for cid, name in swf.symbol_classes([(kind, raw)]) if cid not in gone])
        placing = [raw] if kind == swf.PLACE_OBJECT2 else \
            [sub for sub_kind, sub in swf.tags_of(body[4:]) if sub_kind == swf.PLACE_OBJECT2] if kind == swf.DEFINE_SPRITE else []
        if any(swf.placed(sub)[1] in gone for sub in placing):
            raise ValueError('pictures/: a bitmap of the original it replaces is placed on a frame')
        out.append((kind, raw))
    return out


@dataclass(frozen=True)
class Sheet:
    """A small copy of another movie's icon sheet (movie.json's `sheets`), cell for cell: its class, the
    movie it is of and the class of the sheet there, a cell's [width, height] and the gap under it, and
    a cell's size here."""
    name: str
    movie: str
    bitmap: str
    cell: list
    gap: int
    to: list

    def drawn(self, movie):
        """(width, height, ARGB premultiplied) of the sheet as `movie` (its bytes) has it."""
        _, tags = swf.split(movie)
        cid = next((cid for cid, name in swf.symbol_classes(tags) if name == self.bitmap), None)
        payload = next((swf.payload(raw) for kind, raw in tags if kind == swf.DEFINE_BITS_LOSSLESS2
                        and struct.unpack_from('<H', swf.payload(raw))[0] == cid), None)
        if payload is None or payload[2] != 5:
            raise ValueError(f'sheets: {self.name}: {self.movie} has no 32-bit bitmap {self.bitmap}')
        width, height = struct.unpack_from('<HH', payload, 3)
        columns, rows = width // self.cell[0], height // (self.cell[1] + self.gap)
        key = repr((columns, rows, self.cell, self.gap, self.to)).encode() + payload[3:]
        return columns * self.to[0], rows * self.to[1], swf.kept(
            'sheet', key, lambda: self._scaled(zlib.decompress(payload[7:]), width, columns, rows))

    def _scaled(self, argb, width, columns, rows):
        """The cells of `argb` (`width` pixels a row) at `to`, each pixel the mean of those it covers."""
        (cell_w, cell_h), (to_w, to_h) = self.cell, self.to
        across, down = _spans(cell_w, to_w), _spans(cell_h, to_h)
        out = bytearray()
        for row in range(rows):
            top = row * (cell_h + self.gap)
            lines = []
            for y in range(top, top + cell_h):
                line = argb[y * width * 4:(y * width + columns * cell_w) * 4]
                planes = [line[channel::4] for channel in range(4)]
                lines.append([[sum(plane[at + x] * share for x, share in span)
                               for at in range(0, columns * cell_w, cell_w) for span in across] if any(line) else None
                              for plane in planes])
            for span in down:
                pixels = bytearray(columns * to_w * 4)
                for channel in range(4):
                    parts = [(lines[y][channel], share) for y, share in span if lines[y][channel] is not None]
                    if parts:
                        pixels[channel::4] = bytes(int(sum(values) + 0.5) for values in
                                                   zip(*([value * share for value in part] for part, share in parts)))
                out += pixels
        return bytes(out)


def _spans(size, to):
    """For each of `to` pixels over `size`: the source pixels it covers, each with its share."""
    step = size / to
    spans = []
    for i in range(to):
        start, end = i * step, (i + 1) * step
        spans.append([(n, (min(end, n + 1) - max(start, n)) / step) for n in range(int(start), min(size, int(end) + 1))
                      if min(end, n + 1) > max(start, n)])
    return spans


@dataclass(frozen=True)
class SheetBitmap:
    """A Sheet drawn, as assemble() adds a bitmap."""
    name: str
    width: int
    height: int
    argb: bytes

    def define(self, cid):
        return swf.DEFINE_BITS_LOSSLESS2, swf.tag(swf.DEFINE_BITS_LOSSLESS2, struct.pack(
            '<HBHH', cid, 5, self.width, self.height) + zlib.compress(self.argb, 9))


def sheets(movie_dir):
    """The movie's Sheets (movie.json's `sheets`)."""
    return [Sheet(name, **spec) for name, spec in load(movie_dir).get('sheets', {}).items()]


def with_sheets(movie, movie_dir, movie_of):
    """`movie` (the tree's, built) with its sheets drawn of the movies they copy, `movie_of(path)` each
    one's bytes as players have it (with the icons the packs drew), in place of any it has already."""
    drawn = [SheetBitmap(sheet.name, *sheet.drawn(movie_of(sheet.movie))) for sheet in sheets(movie_dir)]
    if not drawn:
        return movie
    movie = without_bitmaps(movie, {sheet.name for sheet in drawn})
    code = [tag for tag in swf.split(movie)[1] if tag[0] in (swf.DO_ABC, swf.DO_ABC_OLD)]
    movie = assemble(movie, code, drawn)
    check(movie)
    return movie


def without_bitmaps(movie, names, unbound=()):
    """`movie` without the bitmaps bound to `names` (their defining tags and their SymbolClass
    entries), and without the SymbolClass entries of `unbound` (their bitmaps kept: one may be the
    original's, which a tree's bindings.tsv bound and its graphics still fill shapes with)."""
    header, tags = swf.split(movie)
    gone = {cid for cid, name in swf.symbol_classes(tags) if name in names}
    kept = []
    for kind, raw in tags:
        if kind in swf.BITMAPS and struct.unpack_from('<H', swf.payload(raw))[0] in gone:
            continue
        if kind == swf.SYMBOL_CLASS:
            left = [(cid, name) for cid, name in swf.symbol_classes([(kind, raw)])
                    if name not in names and name not in unbound]
            if not left:
                continue
            raw = swf.symbol_class(left)
        kept.append((kind, raw))
    return swf.compressed(swf.join(header, kept), movie)


def exported(tags):
    """`tags` with no ExportAssets entry of a character the movie does not define: Scaleform cannot
    export it, a red "Don't know how to export Resource '<name>'" line in the game's log as the movie
    loads (the lobby's 26 map pictures that replaced() leaves out, from 2026-11-29 to 2026-12-22).
    No movie of ours imports a character (ImportAssets): one would be defined by no tag here."""
    defined = swf.character_ids(tags)
    out = []
    for kind, raw in tags:
        if kind == swf.EXPORT_ASSETS:
            entries = swf.exports([(kind, raw)])
            kept = [(cid, name) for cid, name in entries if cid in defined]
            if len(kept) != len(entries):
                raw = swf.export_assets(kept)
        out.append((kind, raw))
    return out


TREES = REPO / 'srp-026g' / 'flash'


def donor_trees(movie_dir):
    """{movie tree: its original's sha256} of the other movies' originals glyphs.tsv takes glyphs from
    (the trees of srp-026g/flash; a copy of a tree, as a check builds, names the same)."""
    own = load(movie_dir)['movie_sha256']
    out = {}
    for row in glyphs.rows(movie_dir):
        if not (TREES / row.donor / 'movie.json').is_file():
            raise ValueError(f'glyphs.tsv: {row.donor} is not a movie tree of {TREES}')
        digest = load(TREES / row.donor)['movie_sha256']
        if digest != own:
            out[row.donor] = digest
    return out


def donors(movie_dir, original_data, originals=None):
    """{movie tree: its original's tags} of glyphs.tsv's donors: the tree's own original, the others'
    from `originals` (ORIGINALS by default) by their sha256."""
    others = donor_trees(movie_dir)
    own = [row.donor for row in glyphs.rows(movie_dir) if row.donor not in others]
    out = dict.fromkeys(own, swf.split(original_data)[1]) if own else {}
    for tree, digest in others.items():
        path = (originals or ORIGINALS) / f'{digest}.swf'
        if not path.is_file():
            raise ValueError(f'glyphs.tsv takes glyphs from {tree}: its original {path} is missing '
                             f'(tools/checks/movie.sh {tree} keeps it)')
        data = path.read_bytes()
        if sha(data) != digest:
            raise ValueError(f'{path} is not the original of {tree}')
        out[tree] = swf.split(data)[1]
    return out


def assemble(original_data, code, added=(), fixes=(), icons=(), glyph_rows=(), donor_tags=None, pictures=(), bound=()):
    """The original movie with `code` (DoABC tags) in place of all of its code, where its code began.

    `added` (bitmaps()) are new bitmaps: each a DefineBitsLossless2 or a DefineBitsJPEG2 of a new
    character id before the code, bound to its class (a BitmapData of the tree) by one SymbolClass
    after it. `fixes` (placements()) put right characters the original places wrongly; `icons`
    (cells()) are drawn into its atlases; `glyph_rows` (glyphs.rows()) give fonts the glyphs they lack,
    from `donor_tags` (donors()); `pictures` (names of pictures/) leave out the original's bitmaps of
    their names (replaced()), and no character the movie lacks stays exported (exported()); `bound`
    (bindings()) binds bitmaps of the original to classes, in the
    same SymbolClass: each a bitmap no class binds, each class one the original binds to nothing."""
    header, tags = swf.split(original_data)
    tags = exported(replaced(glyphs.given(drawn(placed_right(tags, fixes), icons), glyph_rows, donor_tags), pictures))
    first = next(i for i, (kind, _) in enumerate(tags) if kind in (swf.DO_ABC, swf.DO_ABC_OLD))
    taken = swf.character_ids(tags)
    if {name for _, name in swf.symbol_classes(tags)} & {b.name for b in added}:
        raise ValueError('A bitmap of bitmaps/ is a class the original already binds')
    images = {struct.unpack_from('<H', swf.payload(raw))[0] for kind, raw in tags if kind in swf.BITMAPS}
    classes = swf.symbol_classes(tags)
    for cid, name in bound:
        if cid not in images:
            raise ValueError(f'bindings.tsv: {name}: character {cid} is no bitmap of the original')
        if cid in {c for c, _ in classes} or name in {n for _, n in classes} | {b.name for b in added}:
            raise ValueError(f'bindings.tsv: {name}: character {cid} or the class is bound already')
    defines, bindings = [], list(bound)
    for i, bitmap in enumerate(added):
        cid = max(taken, default=0) + 1 + i
        defines.append(bitmap.define(cid))
        bindings.append((cid, bitmap.name))
    bound = [(swf.SYMBOL_CLASS, swf.symbol_class(bindings))] if bindings else []
    kept = tags[:first] + defines + code + bound \
        + [t for t in tags[first:] if t[0] not in (swf.DO_ABC, swf.DO_ABC_OLD)]
    return swf.compressed(swf.join(header, kept), original_data)


def check(movie):
    """What the movie needs to load: every ABC block parses, and every class a
    SymbolClass tag binds is defined, once. Returns the number of classes."""
    _, tags = swf.split(movie)
    classes = []
    for kind, raw in tags:
        if kind == swf.DO_ABC:
            classes += swf.abc_definitions(swf.do_abc(raw)[2])[0]
    seen, twice = set(), set()
    for name in classes:
        (twice if name in seen else seen).add(name)
    if twice:
        raise ValueError('Classes defined more than once: ' + ', '.join(sorted(twice)[:10]))
    missing = sorted({name for _, name in swf.symbol_classes(tags)} - seen)
    if missing:
        raise ValueError('Classes the movie binds to symbols but the tree does not have: ' + ', '.join(missing))
    return len(classes)


def build(movie_dir, original_swf, tools, report=print, originals=None, derived=None):
    """The tree's movie (bytes); `originals` where other trees' originals are (ORIGINALS by default),
    `derived` the folder of movie.json's derived tables (derived_tables)."""
    spec = load(movie_dir)
    data = original_swf.read_bytes()
    if sha(data) != spec['movie_sha256']:
        raise ValueError(f"Not the original of {spec['movie']} (sha256 {sha(data)})")
    place = BUILD_ROOT / movie_dir.resolve().name
    place.mkdir(parents=True, exist_ok=True)
    with (BUILD_ROOT / (place.name + '.lock')).open('w') as lock, \
            tempfile.TemporaryDirectory(prefix='srp-flash-') as work:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if (place / 'src').exists():
            shutil.rmtree(place / 'src')
        shutil.copytree(movie_dir / 'src', place / 'src')
        for relative, source in (tables(movie_dir, derived) | picture_classes(movie_dir)).items():
            (place / 'src' / relative).write_text(source, encoding='utf-8')
        try:
            code = compile_tree(place / 'src', tools, swf.uncompressed(data)[3], Path(work))
        finally:
            shutil.rmtree(place / 'src')
    added = bitmaps(movie_dir)
    bound = bindings(movie_dir)
    fixes = placements(movie_dir)
    icons = cells(movie_dir)
    glyph_rows = glyphs.rows(movie_dir)
    movie = assemble(data, code, added, fixes, icons, glyph_rows, donors(movie_dir, data, originals), pictures(movie_dir), bound)
    report(f'{movie_dir.name}: {check(movie)} classes in {len(code)} ABC blocks over the original\'s graphics'
           + (f', {len(added)} bitmaps added' if added else '') + (f', {len(bound)} bitmaps bound' if bound else '')
           + (f', {len(fixes)} placements put right' if fixes else '')
           + (f', {len(icons)} atlas cells drawn' if icons else '')
           + (f', {len(glyph_rows)} glyphs.tsv rows' if glyph_rows else ''))
    return movie


# Where graphics() leaves the code out: a DoABC tag of its own, which with_code() replaces.
CODE_PLACE = swf.tag(swf.DO_ABC, struct.pack('<I', 0) + b"srp: the tree's code goes here\0")


def graphics(movie_dir, original_swf, originals=None):
    """The tree's movie without its code (bytes): build()'s, with CODE_PLACE where its code is. What
    a content pack draws into (vostok-port's lobby icons), so that a change of the code alone leaves
    it as it was; with_code() of it and build()'s movie is build()'s movie."""
    spec = load(movie_dir)
    data = original_swf.read_bytes()
    if sha(data) != spec['movie_sha256']:
        raise ValueError(f"Not the original of {spec['movie']} (sha256 {sha(data)})")
    return assemble(data, [(swf.DO_ABC, CODE_PLACE)], bitmaps(movie_dir), placements(movie_dir), cells(movie_dir),
                    glyphs.rows(movie_dir), donors(movie_dir, data, originals), pictures(movie_dir), bindings(movie_dir))


def with_code(drawn, built):
    """`drawn` (graphics() of a tree, as a pack may have drawn into it) with the code of `built`
    (build()'s movie of the same tree) in its CODE_PLACE, compressed as `built` is: build()'s movie
    with what the pack drew."""
    header, tags = swf.split(drawn)
    places = [i for i, (_, raw) in enumerate(tags) if raw == CODE_PLACE]
    if len(places) != 1:
        raise ValueError('Not a movie of graphics(): no single place for the code')
    code = [t for t in swf.split(built)[1] if t[0] in (swf.DO_ABC, swf.DO_ABC_OLD)]
    at = places[0]
    return swf.compressed(swf.join(header, tags[:at] + code + tags[at + 1:]), built)


def recoded(movie, built):
    """`movie` (build()'s movie of a tree, or with_code()'s) with the code of `built` (build()'s of the
    same tree, with other derived tables) in place of its own, compressed as `movie` is: what a pack drew
    kept, the code the new build's."""
    header, tags = swf.split(movie)
    at = [i for i, (kind, _) in enumerate(tags) if kind in (swf.DO_ABC, swf.DO_ABC_OLD)]
    if not at or at != list(range(at[0], at[-1] + 1)):
        raise ValueError('Not a movie of build(): no single run of code')
    code = [t for t in swf.split(built)[1] if t[0] in (swf.DO_ABC, swf.DO_ABC_OLD)]
    return swf.compressed(swf.join(header, tags[:at[0]] + code + tags[at[-1] + 1:]), movie)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--tools', type=Path, default=REPO / 'private' / 'actionscript' / 'tools.json',
                        help='JSON naming java and flex (Apache Flex 4.16.1); default %(default)s')
    parser.add_argument('--originals', type=Path, default=None,
                        help=f'where other trees\' originals are, <sha256>.swf (glyphs.tsv); default {ORIGINALS}')
    commands = parser.add_subparsers(dest='command', required=True)
    listed = commands.add_parser('donors', help="the originals (movie.json's sha256) glyphs.tsv needs, a line each")
    listed.add_argument('movie_dir', type=Path)
    cut = commands.add_parser('original')
    cut.add_argument('movie_dir', type=Path)
    cut.add_argument('archive', type=Path)
    cut.add_argument('output', type=Path)
    make = commands.add_parser('build')
    make.add_argument('movie_dir', type=Path)
    make.add_argument('original', type=Path)
    make.add_argument('output', type=Path)
    make.add_argument('--derived', type=Path, default=None,
                      help="the folder of movie.json's derived tables (srp-lobby-tables); empty without")
    drawn = commands.add_parser('graphics')
    drawn.add_argument('movie_dir', type=Path)
    drawn.add_argument('original', type=Path)
    drawn.add_argument('output', type=Path)
    coded = commands.add_parser('code')
    coded.add_argument('drawn', type=Path)
    coded.add_argument('built', type=Path)
    coded.add_argument('output', type=Path)
    copied = commands.add_parser('sheets')
    copied.add_argument('movie_dir', type=Path)
    copied.add_argument('movie', type=Path)
    copied.add_argument('folder', type=Path)
    copied.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.command == 'donors':
        for tree, digest in donor_trees(args.movie_dir).items():
            print(tree, digest)
    elif args.command == 'original':
        original(args.movie_dir, args.archive, args.output)
        print(f'Wrote {args.output}')
    elif args.command == 'sheets':
        data = with_sheets(args.movie.read_bytes(), args.movie_dir, lambda path: (args.folder / path).read_bytes())
        with args.output.open('xb') as stream:
            stream.write(data)
        print(f'Created {args.output}: sha256 {sha(data)}')
    elif args.command in ('graphics', 'code'):
        data = graphics(args.movie_dir, args.original, args.originals) if args.command == 'graphics' else \
            with_code(args.drawn.read_bytes(), args.built.read_bytes())
        with args.output.open('xb') as stream:
            stream.write(data)
        print(f'Created {args.output}: sha256 {sha(data)}')
    else:
        if args.output.exists():
            raise ValueError('Output already exists; choose a new path')
        data = build(args.movie_dir, args.original, args.tools, originals=args.originals, derived=args.derived)
        with args.output.open('xb') as stream:
            stream.write(data)
        print(f'Created {args.output}: sha256 {sha(data)}')
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
