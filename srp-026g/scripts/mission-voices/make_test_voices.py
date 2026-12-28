#!/usr/bin/env python3
"""make_test_voices.py: test recordings of a mission's lines of text, made on this computer by Piper.

For tests only: the pack is never listed in release/content.tsv, and in a release these lines are text. The game
plays a recording where it has one (exe patch 625, mission_voices.rs); the match server names it beside the line's
caption by the speaker, the first words of the English line and a digest of all of it (mission-run's
tell/spoken.rs, whose rule `file_of` follows here). The language's folder is the game's.

usage, in this order:
  make_test_voices.py lines --mission <folder> --shared <folder> --friends <name,...> --out lines.tsv
      every line that somebody says (talks, the story, remarks, the radio and the friends' short lines), as
      `speaker, English, Ukrainian, Russian`. A line with a number is written out for each number up to 20.
      It prints the lines that lack a translation: those get no recording in that language.
  make_test_voices.py speak --lines lines.tsv --models <folder> --out <wav folder>
      one wav a line and language that has none yet; run it with a Python that has piper_tts. It prints the
      recordings whose line is no more.
  make_test_voices.py pack --wavs <wav folder> --stock <folder> --out <packs folder>/mission-test-voices-<version>
      the content pack (needs ffmpeg with libvorbis on PATH). It goes over the pack of make_pack.py, whose
      sound preset it uses.
"""
import argparse
import hashlib
import importlib.util
import json
import re
import sys
import wave
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

HERE = Path(__file__).resolve().parent
PACK_ID, VERSION = 'mission-test-voices', '1'
FOLDER = 'sounds/single/vo/srp_test/'
LANGUAGES = ('en', 'uk', 'ru')
MODELS = {'en': 'en_US-john-medium', 'uk': 'uk_UA-oleksa-high', 'ru': 'ru_RU-dmitri-medium'}
NUMBERS = range(1, 21)
FIRST_WORDS, DIGEST = 20, 8

QUOTED = r'"((?:[^"\\]|\\.)*)"'
SAY = re.compile(r'^\s*say\s+(\w+)\s+' + QUOTED)
REMARK = re.compile(r'^\s*remark\s+\w+\s+(\w+)')
TALK = re.compile(r'^\s*talk\s+\w+\s+with=(\w+)')
TOPIC = re.compile(r'^\s*topic\s+\w+\s+' + QUOTED)
LINE = re.compile(r'^\s*line\s+' + QUOTED)
CALLED = re.compile(r'\b(?:resume|call)=' + QUOTED)


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


def file_of(speaker, english):
    """The name the match server gives a line's recording."""
    lower = ''.join(c.lower() if c.isascii() else c for c in english)
    name = ''
    for word in re.findall(r'[a-z0-9]+', lower):
        if len(name) + len(word) >= FIRST_WORDS:
            break
        name += word + '_'
    return f'{speaker}/{name}{hashlib.sha256(english.encode()).hexdigest()[:DIGEST]}'


def said_in(text):
    """(speaker, line) of a mission file, in its order."""
    speaker = None
    for row in text.splitlines():
        row = row.split('//')[0] if not row.lstrip().startswith('say') else row
        if found := REMARK.match(row) or TALK.match(row):
            speaker = found[1]
        if found := SAY.match(row):
            yield found[1], found[2]
        elif found := TOPIC.match(row):
            yield 'player', found[1]
        elif speaker and (found := LINE.match(row)):
            yield speaker, found[1]
        elif speaker:
            for called in CALLED.findall(row):
                yield speaker, called


def unmarked(written):
    """Without the mark at its end, `{#word}`, which is never shown."""
    return re.sub(r'\{#\w+\}$', '', written)


def written_out(english, translation, number):
    """The line and its translation as they are read with `number` in every brace."""
    forms = unmarked(english).split('|')
    said = forms[0 if number == 1 or len(forms) == 1 else -1]
    forms = unmarked(translation).split('|')
    # the order of Language::form_of: one, few, many, other
    if number % 10 == 1 and number % 100 != 11:
        form = 0
    elif number % 10 in (2, 3, 4) and number % 100 not in (12, 13, 14):
        form = 1
    else:
        form = 2
    translated = forms[min(form, len(forms) - 1)]
    return tuple(re.sub(r'\{[^}]*\}', str(number), line).replace('\\"', '"') for line in (said, translated))


def translations(folders, language):
    table = {}
    for folder in folders:
        path = folder / 'text' / f'{language}.tsv'
        for row in path.read_text(encoding='utf-8').splitlines()[1:]:
            cells = row.split('\t')
            if len(cells) > 2 and cells[2]:
                table[cells[0]] = cells[2]
    return table


def lines(a):
    said = [pair for path in sorted(a.mission.rglob('*.kdl')) for pair in said_in(path.read_text(encoding='utf-8'))]
    barks = (a.shared / 'barks.tsv').read_text(encoding='utf-8').splitlines()
    head = barks[0].split('\t')
    for row in barks[1:]:
        cells = dict(zip(head, row.split('\t')))
        if cells.get('who') == 'friend' and cells.get('line'):
            said += [(friend, cells['line']) for friend in a.friends.split(',')]
    tables = {language: translations((a.mission, a.shared), language) for language in LANGUAGES[1:]}
    rows, lacking = {}, set()
    for speaker, english in said:
        for language in LANGUAGES[1:]:
            if english not in tables[language]:
                lacking.add((language, english))
        for number in NUMBERS if '{' in unmarked(english) else (1,):
            both = [written_out(english, tables[language].get(english, ''), number) for language in LANGUAGES[1:]]
            rows[(speaker, both[0][0])] = [translated for _, translated in both]
    table = ['speaker\t' + '\t'.join(LANGUAGES)]
    table += ['\t'.join((speaker, english, *others)) for (speaker, english), others in rows.items()]
    a.out.write_text('\n'.join(table) + '\n', encoding='utf-8', newline='\n')
    for language, english in sorted(lacking):
        print(f'no {language} translation: {english}')
    print(f'{a.out}: {len(rows)} lines')


def speak(a):
    try:
        from piper_tts import PiperVoice
    except ImportError:
        from piper import PiperVoice
    table = [row.split('\t') for row in a.lines.read_text(encoding='utf-8').splitlines()[1:]]
    kept = set()
    for column, language in enumerate(LANGUAGES, 1):
        voice = PiperVoice.load(a.models / f'{MODELS[language]}.onnx')
        for row in table:
            speaker, english = row[0], row[1]
            # no translation: the game shows the English line, and no other language's voice is to read it
            if not row[column]:
                continue
            name = file_of(speaker, english)
            path = a.out / speaker / language / f'{name.split("/")[1]}.wav'
            kept.add(path)
            if path.exists():
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            with wave.open(str(path), 'wb') as out:
                voice.synthesize_wav(row[column], out)
    for path in sorted(set(a.out.rglob('*.wav')) - kept):
        print(f'no line any more: {path}')
    print(f'{a.out}: {len(kept)} recordings')


def pack(a):
    if a.out.exists():
        sys.exit(f'{a.out}: a new folder')
    recorded = module('recorded_pack', HERE / 'make_pack.py')
    options = recorded.options(recorded.read(a.stock / recorded.OPTIONS[0], recorded.OPTIONS[1]))
    files = {}
    for path in sorted(a.wavs.rglob('*.wav')):
        speaker, language, name = path.relative_to(a.wavs).parts
        ogg = recorded.music.ffmpeg(['-v', 'error', '-i', str(path), '-ac', '1', '-ar', '44100', '-c:a', 'libvorbis', '-q:a', '4',
                                     '-f', 'ogg', 'pipe:1'], b'').stdout
        game = f'{FOLDER}{speaker}/{language}/{Path(name).stem}'
        files[f'{game}.high.ogg'] = ogg
        files[f'{game}.high.rms'] = recorded.music.rms_cache(ogg)
        files[f'{game}.raw_options'] = options
    for path, data in files.items():
        (a.out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (a.out / 'files' / path).write_bytes(data)
    described = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "Test recordings of a mission's lines of text, for tests only",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ['made by srp-026g/scripts/mission-voices/make_test_voices.py with Piper; never released'],
    }
    (a.out / 'pack.json').write_bytes((json.dumps(described, indent=2) + '\n').encode())
    pack_manifest.seal(a.out)
    print(f'{a.out}: {len(files)} files, {sum(map(len, files.values()))} bytes')


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    steps = ap.add_subparsers(required=True)
    for step, paths in ((lines, ('mission', 'shared', 'out')), (speak, ('lines', 'models', 'out')),
                        (pack, ('wavs', 'stock', 'out'))):
        sub = steps.add_parser(step.__name__)
        for name in paths:
            sub.add_argument(f'--{name}', required=True, type=Path)
        if step is lines:
            sub.add_argument('--friends', required=True)
        sub.set_defaults(step=step)
    a = ap.parse_args()
    a.step(a)


if __name__ == '__main__':
    main()
