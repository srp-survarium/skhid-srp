"""refused_calls.py <source folder>...: the ActionScript calls the game's Scaleform does differently from the test
player (Ruffle), refused in the .as files under the folders: a check passes them and a game shows the fault. Each was
seen in a game (docs/notes/lobby-source.md, "Scaleform pitfalls"). Prints each call found; exits 1 when there is one."""
import pathlib
import re
import sys

# A call of String.replace or split with a string, which may stand on the next line; a mark of the dictionaries
# (%1$s) in it.
TEXT_CALL = re.compile(r'\b(replace|split)\s*\(\s*("(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\')')
MARK = re.compile(r'%[0-9]+\$')
WHY = {'replace': 'String.replace of a mark leaves the mark in the text: take it by its place',
       'split': 'a split of a line that is the mark alone gives nothing to join: take the mark by its place'}
CONCAT = 'Array.concat joins only its first argument, each further one becomes one element: join one array a call'


def blanked(source, strings):
    """The source with its comments blanked, and with `strings` the insides of its strings, the lines where they
    were."""
    def blank(m):
        if m[0][0] != '/' and not strings:
            return m[0]
        return re.sub(r'[^\n"\']', ' ', m[0])

    return re.sub(r'//[^\n]*|/\*.*?\*/|"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'', blank, source, flags=re.S)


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
    code = blanked(source, False)
    for match in TEXT_CALL.finditer(code):
        if MARK.search(match[2]):
            yield code.count('\n', 0, match.start()) + 1, WHY[match[1]]
    plain = blanked(source, True)
    for match in re.finditer(r'\.concat\s*\(', plain):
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
