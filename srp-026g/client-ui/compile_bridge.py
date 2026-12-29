"""Build the adapter into Cargo's output. No movie or original artwork needed."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / 'tools/actionscript'))
import flash_tree
import swf


def tools_path():
    if tools := os.environ.get('SKHID_FLASH_TOOLS'):
        return Path(tools)
    root = HERE.parents[1]
    local = root / 'private/actionscript/tools.json'
    if local.exists():
        return local
    trees = subprocess.check_output(['git', 'worktree', 'list', '--porcelain'], text=True)
    return Path(trees.splitlines()[0].removeprefix('worktree ')) / 'private/actionscript/tools.json'


def method_lines(output):
    """Fixed source locations for diagnostics, without logging any script input."""
    roots = {
        'hud': 'HUD',
        'login_menu': 'LoginMenu',
        'lobby_menu': 'LobbyMenu',
        'main_menu': 'MainMenu',
        **{key: key + '_fla/MainTimeline' for key in
           ['cursor', 'debug_animations', 'player_icons', 'replay_player']},
    }
    with (output / 'methods.rs').open('w', encoding='utf-8') as table:
        print('&[', file=table)
        for movie, root in roots.items():
            path = HERE.parent / 'flash' / movie / 'src' / (root + '.as')
            print(f'cargo:rerun-if-changed={path}')
            for number, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
                method = re.search(r'\bpublic\s+function\s+(\w+)\s*\(', line)
                if method:
                    print(f'("{movie}", "{method[1]}", {number}),', file=table)
        print(']', file=table)


def main():
    method_lines(Path(sys.argv[1]))
    tools = tools_path().resolve()
    print(f'cargo:rerun-if-changed={tools}')
    with tempfile.TemporaryDirectory() as work:
        tags = flash_tree.compile_tree(HERE / 'bridge', tools, 10, Path(work))
    classes = {swf.do_abc(tag)[1]: tag for _, tag in tags}
    for name in ['SkhidMoviePort', 'scaleform/gfx/FocusManager', 'scaleform/gfx/Extensions']:
        (Path(sys.argv[1]) / (name.split('/')[-1] + '.tag')).write_bytes(classes.pop(name))
    if classes:
        raise ValueError(f'unexpected bridge classes: {list(classes)}')


if __name__ == '__main__':
    main()
