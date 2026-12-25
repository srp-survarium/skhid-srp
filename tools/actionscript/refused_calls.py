"""refused_calls.py <source folder>...: the ActionScript calls the game's Scaleform does differently from the test
player (Ruffle), refused in the .as files under the folders: a check passes them and a game shows the fault. Each was
seen in a game (docs/notes/lobby-source.md, "Scaleform pitfalls"). Prints each call found; exits 1 when there is one."""
import pathlib
import re
import sys

# A mark of the dictionaries (%1$s) as a String.replace or split takes it.
MARK = r'\(\s*"[^"]*%[0-9]+\$'
PATTERNS = [
    (re.compile(r'\breplace' + MARK), 'String.replace of a mark leaves the mark in the text: take it by its place'),
    (re.compile(r'\bsplit' + MARK), 'a split of a line that is the mark alone gives nothing to join: take the mark '
                                    'by its place'),
]
CONCAT = 'Array.concat joins only its first argument, each further one becomes one element: join one array a call'


def bare(source):
    """The source with its comments and the insides of its strings blanked, the lines where they were."""
    return re.sub(r'//[^\n]*|/\*.*?\*/|"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'',
                  lambda m: re.sub(r'[^\n"\']', ' ', m[0]), source, flags=re.S)


def several_arguments(text, start):
    """Whether the call whose arguments begin at `start` has more than one."""
    depth = 0
    for char in text[start:]:
        if char in '([{':
            depth += 1
        elif char in ')]}':
            if depth == 0:
                return False
            depth -= 1
        elif char == ',' and depth == 0:
            return True
    return False


def found(source):
    """(line number, why) of each refused call in one file's source."""
    plain = bare(source)
    # the marks stand inside strings: looked for in the lines that are no comment
    for number, (line, code) in enumerate(zip(source.split('\n'), plain.split('\n')), 1):
        for pattern, why in PATTERNS:
            match = pattern.search(line)
            if match and code[match.start():match.start() + 3].strip():
                yield number, why
    for match in re.finditer(r'\.concat\(', plain):
        if several_arguments(plain, match.end()):
            yield plain.count('\n', 0, match.start()) + 1, CONCAT


def main(folders):
    calls = 0
    for folder in folders:
        files = sorted(pathlib.Path(folder).rglob('*.as'))
        if not files:
            print(f'refused calls: no sources in {folder}')
            return 1
        for file in files:
            for number, why in found(file.read_text(encoding='utf-8')):
                print(f'{file}:{number}: {why}')
                calls += 1
    return 1 if calls else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
