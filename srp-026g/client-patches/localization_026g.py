#!/usr/bin/env python3
"""Read/write the game's string dictionaries without the legacy CP1251 decoder.

Accepts extracted resource trees, dbgrab's flat filenames, and UTF-8 JSON.
Game resources are inputs supplied by the operator, never repository fixtures.
"""
import json
import re
from pathlib import Path
import struct
import zlib


# Resource directory, the language's own name (the Settings' Language list,
# exe patch 79, and the launcher's), its Windows primary language id (a LANGID's
# low ten bits), or a tuple of exact LANGIDs where languages share a primary id
# (a new player starts in the language of his Windows user locale,
# patch 79) and its two-letter code (the launcher's button, and its pages' and
# the site's ?lang= where the launcher has a page in it), in the list's order.
# The exe's table (RUST_TABLE) and the launcher's (launcher_table) are made from
# it by their builds.
LANGUAGES = (
    ('english', 'English', 0x09, 'en'), ('ukrainian', 'Українська', 0x22, 'ua'),
    ('russian', 'Русский', 0x19, 'ru'), ('german', 'Deutsch', 0x07, 'de'), ('polish', 'Polski', 0x15, 'pl'),
    # Serbian remains the fallback for primary 0x1A; exact Croatian locales take precedence.
    ('serbian', 'Srpski', 0x1A, 'sr'), ('czech', 'Čeština', 0x05, 'cs'), ('hungarian', 'Magyar', 0x0E, 'hu'),
    ('finnish', 'Suomi', 0x0B, 'fi'), ('belarusian', 'Беларуская', 0x23, 'be'),
    ('croatian', 'Hrvatski', (0x041A, 0x101A), 'hr'), ('portuguese', 'Português', 0x16, 'pt'),
)
# Languages written in Cyrillic; every other dictionary is Latin.
CYRILLIC = frozenset({'ukrainian', 'russian', 'belarusian'})
# Letters of the neighbouring Cyrillic alphabets that standard Belarusian does not use.
FOREIGN_LETTERS = {'belarusian': 'иИщЩъЪїЇєЄґҐ'}
CATALOG = Path(__file__).resolve().parent / 'localization'
# srp's own texts (keys st_srp_...) reach these movies under their own keys: the
# content compile maps each such key to itself in the movie's table of
# localization/flash_movies_localizations.options (<movie>_strings), which the exe
# hands the movie through set_localization_data (at every match start, the hud's).
# The movies call LocalizationData.getName("st_srp_...") / LocalizationData.format(...).
# Each movie is given the keys of its prefix: the menus every srp text, the match hud
# its own (st_srp_hud_...).
FLASH_PREFIX = 'st_srp_'
FLASH_MOVIES = {'lobby_menu': FLASH_PREFIX, 'login_menu': FLASH_PREFIX, 'hud': FLASH_PREFIX + 'hud_'}


def flash_rows(keys, prefix=FLASH_PREFIX):
    """The UI mapping rows of srp's own texts of `prefix`: each key as its own UI key."""
    return [[key, key] for key in sorted(keys) if key.startswith(prefix)]
# A text names a key by its action (exe patch 212, README "Keys in texts"): the game's localizer
# makes `{NAME}` the name of the key bound to the action NAME (ASCII case aside) in the player's
# language, the text of KEY_UNBOUND when the action has none, and any other `{...}` nothing. These
# are the actions a text may name, each with its default key's dictionary key (what
# item_hotkeys_026g.asm's action table binds it to); check_localization_026g.py checks both against
# that table, check_key_prompts_026g.py that the built exe's table has each action.
KEY_ACTIONS = {'USE': 'kE', 'SCOPE_NEXT': 'kY', 'HIDE_INTERFACE': 'kF9',
               'RETICLE_NEXT': 'kPRIOR',
               'RETICLE_PREVIOUS': 'kNEXT',
               'RETICLE_SIZE': 'kEND',
               'RETICLE_COLOUR': 'kHOME',
               'RETICLE_BRIGHTER': 'kINSERT',
               'RETICLE_DIMMER': 'kDELETE',
               # the six quick keys, which the lobby's quick places show (docs/notes/quick-slots.md)
               'QUICK_USE_1': 'k3', 'QUICK_USE_2': 'k4', 'QUICK_USE_3': 'k5', 'QUICK_USE_4': 'k6',
               'QUICK_USE_5': 'k7', 'QUICK_USE_6': 'k8',
               # the worn oxygen tank's own key, which the hud's tank cell shows (patch 254)
               'USE_OXYGEN_TANK': 'kZ',
               # the key that kills one's own player: a fallen player's hold gives up with it
               'COMMIT_SUICIDE': 'kK',
               # a mission's call of a waiting friend (patch 611)
               'CALL_COMPANION': 'kB'}
KEY_UNBOUND = 'st_srp_key_unbound'
KEY_PLACEHOLDER = re.compile(r'\{([^{}]*)\}')
# A number of the game data in a text (README "Numbers from the game data"), filled in by the content
# build (build_localization_026g.py): the game never sees one. `{mode/parameters/score}` is the
# number at that path of every gameplay config naming the text's key; `{st_other_key:path}` of those
# naming that key; paths joined by `|` must all hold it too. ` %` writes a fraction as a percent
# (0.05 and -0.05: 5), ` 1-%` a multiplier's change (0.95: 5); the text says which way and has the %.
VALUE = re.compile(r'\{(?:(st_\w+):)?([a-z]\w*(?:/[\w\[\]]+)+(?:\|[a-z]\w*(?:/[\w\[\]]+)+)*)(?: (%|1-%))?\}')
ACTION_TABLE = Path(__file__).resolve().parent / 'item_hotkeys_026g.asm'


def action_defaults(source=ACTION_TABLE):
    """The action table's rows as item_hotkeys_026g.asm writes them, {name: default key's dictionary
    key or None}: each row's comment `; <name>, [kind n, ]<key>` (`none` for none); a row of patch
    149's sixteen, without a comment, is named by its label and has no default key."""
    rows = {}
    for line in Path(source).read_text(encoding='utf-8').splitlines():
        code, _, comment = line.partition(';')
        fields = re.fullmatch(r'\s*ACTION\s+(.*?)\s*', code)
        if not fields:
            continue
        label, *_, default = [field.strip() for field in fields.group(1).split(',')]
        named = re.match(r'\s*([a-z_0-9]+),\s*(?:kind \d+,\s*)?(\w+)', comment)
        name, key = named.groups() if named else (label, 'none' if default == '0' else None)
        assert key is not None, f'{source}: a row with a default key and no comment: {line}'
        rows[name] = None if key == 'none' else key
    return rows


def expand_keys(text, strings, keys=None):
    """`text` as the exe hands it on: each `{NAME}` the text in `strings` (a language's dictionary)
    of the key `keys` binds the action to ({action: key's dictionary key, or None for no key};
    the default keys, KEY_ACTIONS, without it), KEY_UNBOUND's text for none, and any other name
    nothing; `{{` a brace."""
    keys = KEY_ACTIONS if keys is None else keys
    out, at = [], 0
    while at < len(text):
        if text.startswith('{{', at):
            out.append('{')
            at += 2
        elif text[at] == '{':
            end = text.find('}', at)
            end = len(text) if end < 0 else end
            name = text[at + 1:end].upper()
            if name in keys:
                key = keys[name]
                out.append(strings[key] if key is not None else strings[KEY_UNBOUND])
            at = end + 1
        else:
            out.append(text[at])
            at += 1
    return ''.join(out)


def fill_values(text, key, numbers):
    """`text` (of `key`) with each VALUE its number: numbers(key, path) is {config: its number at
    `path`} of the configs naming `key`. None of them, or two texts of their numbers, stop it."""
    def written(value, form):
        # three decimals: a float32's digits (0.05 is 0.0500000007) go
        value = round(abs(value) * 100 if form == '%' else abs(1 - value) * 100 if form else value, 3)
        return str(int(value)) if value == int(value) else f'{value:g}'

    def number(match):
        named, paths, form = match[1] or key, match[2].split('|'), match[3]
        found = {}
        for path in paths:
            for config, value in numbers(named, path).items():
                found.setdefault(written(value, form), []).append(f'{config} {path}')
        if not found:
            raise ValueError(f'{key}: {match[0]}: no gameplay config names {named}')
        if len(found) > 1:
            raise ValueError(f'{key}: {match[0]}: the game data says {len(found)} numbers: '
                             + '; '.join(f'{v} in {", ".join(sorted(at))}' for v, at in found.items()))
        return next(iter(found))
    return VALUE.sub(number, text)


# These unused directional controls intentionally have no visible label.
EMPTY_KEYS = frozenset('st_turn_' + direction + '_action'
                       for direction in ('down', 'left', 'up', 'right'))


def may_be_empty(key):
    """Whether a text may be empty: those above, and a muzzle device's description, which is empty
    where the device changes no stat (scripts/muzzle-devices/texts.py: its card's lines say it all)."""
    return key in EMPTY_KEYS or key.startswith('st_muzzle_') and key.endswith('_description')


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate key: {key}")
        result[key] = value
    return result


def read_config(path):
    if isinstance(path, bytes):
        data, path = path, '<binary config>'
    else:
        path = Path(path)
        if path.suffix == '.json':
            return json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=unique_object), []
        data = path.read_bytes()
    encoding_errors = []

    def string(offset, label):
        if not 0 <= offset < len(data):
            raise ValueError(f'{path}: string offset outside file: {offset}')
        end = data.find(b'\0', offset)
        if end < 0:
            raise ValueError(f'{path}: unterminated string at {offset}')
        raw = data[offset:end]
        try:
            return raw.decode('utf-8')
        except UnicodeDecodeError:
            # Keep the defect visible. Do not silently reinterpret UTF-8 as CP1251.
            encoding_errors.append(label)
            return raw.decode('utf-8', errors='surrogateescape')

    def value(offset, ancestors=(), label='root'):
        if offset in ancestors or len(ancestors) >= 64:
            raise ValueError(f'{path}: cyclic or excessively nested config')
        if offset < 0 or offset + 24 > len(data):
            raise ValueError(f'{path}: truncated value at {offset}')
        pointer, _, _, kind, count = struct.unpack_from('<QQIHH', data, offset)
        if kind == 5:
            text = string(pointer, label)
            if len(text.encode('utf-8', errors='surrogateescape')) + 1 != count:
                raise ValueError(f'{path}: wrong string byte count for {label}')
            return text
        if kind not in (3, 4):
            raise ValueError(f'{path}: unsupported localization value type {kind}')
        if pointer + 24 * count > len(data):
            raise ValueError(f'{path}: table outside file')
        children = []
        for index in range(count):
            child = pointer + 24 * index
            name_offset = struct.unpack_from('<Q', data, child + 8)[0]
            key = string(name_offset, label + '.key') if kind == 3 else index
            item = value(child, (*ancestors, offset), str(key))
            children.append((key, item))
        return unique_object(children) if kind == 3 else [v for _, v in children]

    return value(0), encoding_errors


def read_strings(path):
    root, errors = read_config(path)
    strings = root.get('strings') if isinstance(root, dict) else None
    if not isinstance(strings, dict) or not all(
            isinstance(k, str) and isinstance(v, str) for k, v in strings.items()):
        raise ValueError(f'{path}: expected an object containing a strings dictionary')
    return strings, errors


def read_translations(path):
    """Read a two-column UTF-8 TSV; escapes keep each key on one physical line."""
    pairs = []
    lines = Path(path).read_text(encoding='utf-8').splitlines()
    if not lines or lines[0] != 'key\ttext':
        raise ValueError(f'{path}: expected key<TAB>text header')
    for number, line in enumerate(lines[1:], 2):
        if line.count('\t') != 1:
            raise ValueError(f'{path}:{number}: expected key, TAB, translation')
        key, text = line.split('\t')
        if not re.fullmatch(r'[A-Za-z0-9_]+', key):
            raise ValueError(f'{path}:{number}: invalid full dictionary key: {key!r}')
        def unescape(match):
            escapes = {'\\': '\\', 'n': '\n', 'r': '\r', 't': '\t'}
            if match[1] not in escapes:
                raise ValueError(f'{path}:{number}: invalid escape: {match[0]!r}')
            return escapes[match[1]]
        text = re.sub(r'\\(.)|\\$', unescape, text)
        if '\0' in text:
            raise ValueError(f'{path}:{number}: NUL in text')
        pairs.append((key, text))
    return unique_object(pairs)


def encode_strings(strings):
    """Serialize a named strings table, sorted by the engine's CRC32 key order."""
    if not all(isinstance(k, str) and isinstance(v, str) and '\0' not in k + v
               for k, v in strings.items()):
        raise ValueError('dictionary keys and values must be NUL-free strings')
    entries = sorted(strings.items(), key=lambda pair: zlib.crc32(pair[0].encode('utf-8')))
    if len(entries) > 65535:
        raise ValueError('too many dictionary entries')
    data = bytearray(24 * (2 + len(entries)))

    def append(text):
        raw = text.encode('utf-8') + b'\0'
        if len(raw) > 65535:
            raise ValueError('string too long for binary config')
        offset = len(data)
        data.extend(raw)
        return offset, len(raw)

    root_name, _ = append('strings')
    struct.pack_into('<QQIHH', data, 0, 24, 0, 0, 3, 1)
    struct.pack_into('<QQIHH', data, 24, 48, root_name, zlib.crc32(b'strings'), 3, len(entries))
    for i, (key, text) in enumerate(entries):
        name, _ = append(key)
        pointer, count = append(text)
        struct.pack_into('<QQIHH', data, 48 + 24 * i, pointer, name,
                         zlib.crc32(key.encode('utf-8')), 5, count)
    return bytes(data)


def discover(root):
    """Find dictionaries in either a resource tree or dbgrab output directory."""
    root = Path(root)
    found = {}
    for path in sorted(root.rglob('*')):
        if not path.is_file():
            continue
        parts = path.name.removesuffix('.json').split('__')
        if len(parts) == 3 and parts[0] == 'localization' and parts[2] == 'localization':
            language = parts[1]
        elif path.name in ('localization', 'localization.json') and path.parent.parent.name == 'localization':
            language = path.parent.name
        else:
            continue
        if language in found:
            raise ValueError(f'ambiguous dictionaries for {language}: {found[language]}, {path}')
        found[language] = path
    return found


# The registry as the exe's Language patch (79, rust/patches/src/language.rs)
# reads it: written by every link of the arena (patch_026g.py's
# generate_sources), never committed.
RUST_TABLE = Path(__file__).resolve().parent / 'languages_026g.rs'


def windows_rules():
    """(mask, LANGID, language index), exact locales before primary fallbacks.

    Croatian hr-HR and hr-BA share primary 0x1A with Serbian and Bosnian:
    https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/a29e5c28-9fb9-4c49-8e43-4b9b8e733a05
    """
    exact, primary = [], []
    for index, (_, _, windows, _) in enumerate(LANGUAGES):
        if isinstance(windows, int):
            primary.append((0x3FF, windows, index))
        else:
            exact.extend((0xFFFF, lcid, index) for lcid in windows)
    return exact + primary


def rust_table():
    """The Rust source of RUST_TABLE: every registered language's resource name,
    own name and Windows locale rule, in the registry's order."""
    for name, native, windows, _ in LANGUAGES:
        if not re.fullmatch(r'[a-z]{1,15}', name) or not native or '"' in native or '\\' in native:
            raise ValueError(f'{name}: a resource name is 1..15 lower-case letters (the engine keeps '
                             f'it in 16 bytes) and an own name has no quote or backslash')
        if isinstance(windows, int):
            if not 0 < windows < 0x400:
                raise ValueError(f"{name}: a primary language id is 1..3FFh")
        elif not isinstance(windows, tuple) or not windows or any(
                not isinstance(lcid, int) or not 0x400 <= lcid <= 0xFFFF for lcid in windows):
            raise ValueError(f"{name}: exact locales are a nonempty tuple of LANGIDs")
    rules = [(mask, lcid) for mask, lcid, _ in windows_rules()]
    if len(set(rules)) != len(rules):
        raise ValueError('two language rules match the same Windows locale')
    rows = ''
    for name, native, windows, _ in LANGUAGES:
        if isinstance(windows, int):
            rule = f'WindowsLanguage::Primary(PrimaryLanguage({windows:#04x}))'
        else:
            ids = ', '.join(f'LangId({lcid:#06x})' for lcid in windows)
            rule = f'WindowsLanguage::Locales(&[{ids}])'
        rows += f'    Language {{ name: c"{name}", native: c"{native}", windows: {rule} }},\n'
    return ('// Generated by localization_026g.py from its LANGUAGES: do not edit.\n'
            '// The game languages, by resource name (-localization=, resources/localization/<name>),\n'
            '// their own name and Windows locale rule. Exact LANGIDs take precedence over primaries.\n'
            f'pub const LANGUAGES: [Language; {len(LANGUAGES)}] = [\n{rows}];\n')


# The registry as the launcher (launcher/launcher_values_026g.asm) includes it,
# launcher_languages_026g.inc: made by the launcher's build (patch_launcher_026g.py).
# The launcher's own languages: its five string tables (`.rsrc`, LANGIDs at
# 0x3E098) and its local pages (launcher/launcher_pages.py CODES). Another
# language shows the launcher in English.
LAUNCHER_UI = {'en': 0x0409, 'ru': 0x0419, 'ua': 0x0422, 'de': 0x0407, 'pl': 0x0415}


def launcher_table():
    """The NASM source of launcher_languages_026g.inc: per registered language, in the
    registry's order, its resource name (what user.cfg's `localization` line
    holds), its button label, its own name for the menu, the code of the
    launcher's page and the LANGID of the launcher's texts, and the Windows
    locale rules (patch 79's rule for a player who never chose)."""
    rust_table()                                    # the registry's own checks
    lines = ['; Generated by localization_026g.py from its LANGUAGES: do not edit.',
             f'LANGUAGE_COUNT          equ {len(LANGUAGES)}', '']
    def words(text, size):
        units = list(text.encode('utf-16-le'))
        units = [units[i] | units[i + 1] << 8 for i in range(0, len(units), 2)]
        if len(units) >= size:
            raise ValueError(f'{text}: {size - 1} UTF-16 units fit')
        return ', '.join(f'{unit:#06x}' for unit in units + [0] * (size - len(units)))
    tables = (
        ('language_names', '; user.cfg names, ASCII, 16 bytes each',
         lambda name, native, windows, code: 'db ' + ', '.join(
             [f"'{name}'"] + ['0'] * (16 - len(name)))),
        ('language_labels', "; the button's label, UTF-16, 4 units each",
         lambda name, native, windows, code: 'dw ' + words(code.upper(), 4)),
        ('language_natives', "; the menu's entry, UTF-16, 16 units each",
         lambda name, native, windows, code: 'dw ' + words(native, 16)),
        ('language_pages', "; the page's ?lang= and index-<code>.html, UTF-16, 4 units each",
         lambda name, native, windows, code: 'dw ' + words(code if code in LAUNCHER_UI else 'en', 4)),
        ('language_ui', "; the LANGID of the launcher's texts",
         lambda name, native, windows, code: f'dw {LAUNCHER_UI.get(code, 0x0409):#06x}'),
    )
    for label, comment, row in tables:
        lines += [comment, f'{label}:']
        lines += [f'        {row(*language)}' for language in LANGUAGES]
        lines.append('')
    lines += ['; Exact locales before primary fallbacks: mask, LANGID, language index.',
              f'WINDOWS_RULE_COUNT equ {len(windows_rules())}', 'language_windows:']
    lines += [f'        dw {mask:#06x}, {lcid:#06x}, {index}'
              for mask, lcid, index in windows_rules()]
    lines.append('')
    codes = [code for *_, code in LANGUAGES]
    if len(set(codes)) != len(codes) or any(not re.fullmatch(r'[a-z]{2}', code) for code in codes):
        raise ValueError('every language has its own two-letter code')
    return '\n'.join(lines)


if __name__ == "__main__":
    raise SystemExit(f"{__file__}: its files are written by every build (python link_026g.py --generate)")
