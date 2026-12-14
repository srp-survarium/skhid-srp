#!/usr/bin/env python3
"""check.py <movie>=<built.swf>...: every font a text field of the built movies shows has every letter
our texts may hold (tools/actionscript/glyphs.py TEXT: the dictionaries' and players' names'), and
TEXT holds every letter of the twelve dictionaries (srp-026g/client-patches/localization) and of the
strings of the movies' code (a letter beyond it only as LITERALS allows).

A font a text field shows: the font of each DefineEditText (but in a font holder, a symbol that only
keeps fonts in the movie and is never shown), and every font of a name an html text (`face=`) or the
tree's code (`new TextFormat("<name>"`) names. A font that lacks a glyph is given it by its tree's
glyphs.tsv; Scaleform otherwise logs it as missing at every layout. Prints `FONTS RESULT pass` or the
fonts and what each lacks."""
from pathlib import Path
import re
import struct
import sys
import unicodedata

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / 'tools' / 'actionscript'))
import glyphs  # noqa: E402
import swf  # noqa: E402

# Symbols that only keep fonts in a movie (never placed, never made by the code).
HOLDERS = {'SymbolFonts', 'SymbolFontsExo'}
# (movie, font): the letters it may lack, and why.
ALLOWED = {
    (movie, font): (set(map(ord, 'ĈĉĔĕĜĝĤĥĨĩĬĭĴĵĸŉŎŏŜŝŨũŬŭſ‛')),
                    'the Exo 2 the lobby embeds has none of them, nor any copy in the game; its fields show '
                    'the dictionaries\' texts (the match result), which have none')
    for movie in ('lobby_menu',) for font in ('Exo 2', 'Exo 2 Extra Bold', 'Exo 2 Black')
}
# (movie, letter): a letter outside glyphs.TEXT a string of the tree's code may hold, and why the
# fields that show it have it. Any other is reported: TEXT is all the fonts are held to, so a letter
# beyond it draws nothing in some font (the hud's quick cell "→", 2026-11-29: Open Sans Condensed
# Bold has no arrow, nor does any copy in the game).
LITERALS = {
    ('lobby_menu', 0x2022): 'the weapon card\'s shotgun kind rows (WeaponDetails); every font of the lobby has it '
                            'but two the text set is added to (glyphs.tsv: the settings tabs\', the warnings\')',
    ('lobby_menu', 0x2116): 'the stock\'s placeholder titles of the profile (CharWindow, "Титул №"), in Russian',
}
# A string of ActionScript (its escapes as written), or a comment.
TOKEN = re.compile(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'|//[^\n]*|/\*.*?\*/', re.S)


def literal_letters(path):
    """{letter: first line} of the letters outside glyphs.TEXT the strings of an ActionScript file hold."""
    text = path.read_text(encoding='utf-8', errors='replace')
    out = {}
    for m in TOKEN.finditer(text):
        token = m.group(0)
        if token[0] not in '"\'':
            continue
        body = re.sub(r'\\u([0-9a-fA-F]{4})', lambda e: chr(int(e.group(1), 16)), token[1:-1])
        for c in body:
            if ord(c) not in glyphs.TEXT and unicodedata.category(c)[0] != 'C':
                out.setdefault(ord(c), text.count('\n', 0, m.start()) + 1)
    return out


def ranges(codes):
    spans = []
    for c in sorted(codes):
        if spans and c == spans[-1][1] + 1:
            spans[-1][1] = c
        else:
            spans.append([c, c])
    return ', '.join(f'U+{a:04X}' + (f'-U+{b:04X}' if b != a else '') for a, b in spans)


def edit_text(body):
    """(font id or None, initial text) of a DefineEditText."""
    at = 2 + glyphs._rect_size(body, 2)
    first, second = body[at], body[at + 1]
    at += 2
    font = None
    if first & 0x01:
        font, = struct.unpack_from('<H', body, at)
        at += 2
    if second & 0x80:
        at = body.index(b'\0', at) + 1
    at += (2 if first & 0x01 or second & 0x80 else 0) + (4 if first & 0x04 else 0) + (2 if first & 0x02 else 0) \
        + (9 if second & 0x20 else 0)
    at = body.index(b'\0', at) + 1
    text = body[at:body.index(b'\0', at)].decode('utf-8', 'replace') if first & 0x80 else ''
    return font, text


def shown(tags):
    """(font ids text fields show, font names html texts name) of a movie."""
    holders = {cid for cid, name in swf.symbol_classes(tags) if name in HOLDERS}
    ids, faces = set(), set()

    def walk(tags):
        for kind, raw in tags:
            body = swf.payload(raw)
            if kind == swf.DEFINE_SPRITE:
                walk(swf.tags_of(body[4:]))
            elif kind == 37:
                font, text = edit_text(body)
                if font is not None:
                    ids.add((font, struct.unpack_from('<H', body)[0]))
                faces.update(re.findall(r'face="([^"]+)"', text))
    walk(tags)
    # an edit text placed only in a holder is not shown
    placed = {}

    def places(tags, owner):
        for kind, raw in tags:
            body = swf.payload(raw)
            if kind == swf.DEFINE_SPRITE:
                places(swf.tags_of(body[4:]), struct.unpack_from('<H', body)[0])
            elif kind in (swf.PLACE_OBJECT2, swf.PLACE_OBJECT3):
                cid = swf.placed(raw)[1]
                if cid is not None:
                    placed.setdefault(cid, set()).add(owner)
    places(tags, None)
    fonts = {font for font, text in ids if not placed.get(text) or placed[text] - holders}
    return fonts, faces


def main(args):
    problems = []
    letters = set()
    for path in sorted((REPO / 'srp-026g' / 'client-patches' / 'localization').glob('*.tsv')):
        for line in path.read_text(encoding='utf-8').splitlines()[1:]:
            text = line.partition('\t')[2]
            letters |= {ord(c) for c in text if unicodedata.category(c)[0] != 'C'}
            bad = sorted({c for c in text if unicodedata.category(c) == 'Cc'})
            if bad:
                problems.append(f'{path.name}: {line.partition(chr(9))[0]} holds the control character U+{ord(bad[0]):04X}')
    if letters - glyphs.TEXT:
        problems.append(f'the dictionaries hold letters glyphs.TEXT has not: {ranges(letters - glyphs.TEXT)}')
    for arg in args:
        movie, _, built = arg.partition('=')
        tags = swf.split(Path(built).read_bytes())[1]
        fonts = glyphs.fonts(tags)
        ids, faces = shown(tags)
        sources = sorted((REPO / 'srp-026g' / 'flash' / movie / 'src').rglob('*.as'))
        code = '\n'.join(p.read_text(encoding='utf-8', errors='replace') for p in sources)
        for path in sources:
            for letter, line in sorted(literal_letters(path).items()):
                if (movie, letter) not in LITERALS:
                    problems.append(f'{path.relative_to(REPO)}:{line}: a string holds U+{letter:04X} '
                                    f'{chr(letter)}, which glyphs.TEXT has not (fonts lack it; LITERALS)')
        faces |= set(re.findall(r'new TextFormat\("([^"$][^"]*)"', code))
        named = {f.lower() for f in faces}
        for cid, font in sorted(fonts.items()):
            if cid not in ids and font.title.lower() not in named:
                continue
            allowed = ALLOWED.get((movie, font.title), (set(), ''))[0]
            lacking = glyphs.TEXT - font.codes() - allowed
            if lacking:
                problems.append(f'{movie}: font {cid} {font.title} ({font.style}) lacks {ranges(lacking)} '
                                f'(srp-026g/flash/{movie}/glyphs.tsv)')
    for problem in problems:
        print(problem)
    print('FONTS RESULT ' + ('pass' if not problems else f'fail: {len(problems)}'))
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
