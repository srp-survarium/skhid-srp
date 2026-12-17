#!/usr/bin/env python3
"""instrument.py <flash dir> <out dir>: copies of the hud and player_icons movie trees of <flash dir>
(srp-026g/flash, of any revision) that count #3629's display writes, for HudRewritesHarness.as's
count mode (compare.sh).

In each element's source (ELEMENTS) every statement that writes a display property (PROPERTIES,
`.prop =` or a member's bare `prop =`, a local of that name left out), calls setTextFormat, or
clears a graphics (a redraw) gets `Probe.add("<element>", writes, redraws);` before it, and the
tree a top-level class Probe that sums them. The same rule over both revisions, so the counts
compare. A write on a line that is not a statement of its own block stops it.
"""
import re
import shutil
import sys
from pathlib import Path

ELEMENTS = {
    'countdowns': [('hud', 'survarium/controls/ResearchCountdownLayout.as', None)],
    'minimap': [('hud', 'survarium/controls/Minimap.as', None)],
    'catch-row': [('hud', 'survarium/modes/CatchBatteryRow.as', None)],
    'hunt-row': [('hud', 'survarium/modes/ArtefactHuntRow.as', None), ('hud', 'survarium/modes/ArtefactHuntWave.as', None)],
    'top-row': [('hud', 'survarium/controls/TopRow.as', None)],
    'markers': [('player_icons', 'survarium/controls/ResearchMarker.as', None),
                ('player_icons', 'survarium/controls/HUDIconLayer.as', {'research_markers'})],
}

PROPERTIES = ('x y rotation scaleX scaleY visible alpha text htmlText textColor filters defaultTextFormat '
              'wordWrap autoSize width height multiline').split()
PROP = '|'.join(PROPERTIES)
DOTTED = re.compile(r'\.(%s)\s*=(?!=)' % PROP)
BARE = re.compile(r'(?<![\w$.])(%s)\s*=(?!=)' % PROP)
FORMAT = re.compile(r'\.setTextFormat\s*\(')
CLEAR = re.compile(r'(?:\bgraphics|\bg)\.clear\s*\(\s*\)')
FUNCTION = re.compile(r'\bfunction\s+(?:(?:get|set)\s+)?(\w+)\s*\(([^)]*)\)')
LOCAL = re.compile(r'\bvar\s+(\w+)')

PROBE = '''package
{
   // #3629's display writes and redraws by element (scripts/hud-rewrites/instrument.py).
   public class Probe
   {
      public static var writes:Object = {};

      public static var redraws:Object = {};

      public static function add(element:String, w:int, r:int) : void
      {
         writes[element] = int(writes[element]) + w;
         redraws[element] = int(redraws[element]) + r;
      }
   }
}
'''


def code(line):
    """The line without its comment and with its strings emptied."""
    line = re.sub(r'"(?:\\.|[^"\\])*"', '""', line)
    return line.split('//', 1)[0]


def functions(lines):
    """[(name, first line, last line, locals and parameters)] of a class file."""
    out = []
    i = 0
    while i < len(lines):
        found = FUNCTION.search(code(lines[i]))
        if not found:
            i += 1
            continue
        names = {p.split(':')[0].strip().lstrip('.').strip() for p in found.group(2).split(',') if p.strip()}
        depth, opened, j = 0, False, i
        while True:
            text = code(lines[j])
            depth += text.count('{') - text.count('}')
            opened = opened or '{' in text
            if opened and depth <= 0:
                break
            j += 1
        for k in range(i, j + 1):
            names |= set(LOCAL.findall(code(lines[k])))
        out.append((found.group(1), i, j, names))
        i = j + 1
    return out


def instrument(path, element, only):
    lines = path.read_text(encoding='utf-8').split('\n')
    marks = {}
    for name, first, last, local in functions(lines):
        if only and name not in only:
            continue
        for k in range(first + 1, last + 1):
            text = code(lines[k])
            writes = len(DOTTED.findall(text)) + len(FORMAT.findall(text))
            writes += sum(1 for m in BARE.finditer(text) if m.group(1) not in local)
            redraws = len(CLEAR.findall(text))
            if not writes and not redraws:
                continue
            before = next(code(lines[b]).strip() for b in range(k - 1, -1, -1) if code(lines[b]).strip())
            if not before.endswith(('{', '}', ';')) or text.lstrip().startswith(('if', 'else', 'for', 'while')):
                raise SystemExit(f'{path}:{k + 1}: a write that is no statement of its own: {lines[k].strip()}')
            marks[k] = (writes, redraws)
    out = []
    for k, line in enumerate(lines):
        if k in marks:
            indent = line[:len(line) - len(line.lstrip())]
            out.append(f'{indent}Probe.add("{element}",{marks[k][0]},{marks[k][1]});')
        out.append(line)
    path.write_text('\n'.join(out), encoding='utf-8')
    return len(marks)


def main():
    flash, target = Path(sys.argv[1]), Path(sys.argv[2])
    for movie in ('hud', 'player_icons'):
        if (target / movie).exists():
            shutil.rmtree(target / movie)
        shutil.copytree(flash / movie, target / movie)
        (target / movie / 'src' / 'Probe.as').write_text(PROBE, encoding='utf-8')
    for element, files in ELEMENTS.items():
        for movie, relative, only in files:
            count = instrument(target / movie / 'src' / relative, element, only)
            print(f'{element}: {movie}/{relative}: {count} statements counted')


if __name__ == '__main__':
    main()
