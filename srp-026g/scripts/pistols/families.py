"""The pistols' clips: a family for each layer that the game lays on a pistol man's body clip, its lists and its clips.

The families are the folders of the pistols' hands clips (animations/single/weapons/<family>/). The exe picks a man's family
by his pistol (crates/calm-hold).
"""
import importlib.util
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
sys.path[:0] = [str(SCRIPTS / 'motions'), str(SCRIPTS / 'downed'), str(SCRIPTS / 'ffa-mode'), str(SCRIPTS / 'battery-hit')]

FAMILIES = ('tt33', 'magnum', 'mauser')
# what a family has a list of, by the name of the list that a man with a long gun has
LISTS = ('calm_walk', 'motions', 'downed')


def of_calm_walk(name):
    """A module of the calm walk's scripts: the motions' own have the same file names."""
    folder = SCRIPTS / 'calm-walk'
    if str(folder) not in sys.path:
        sys.path.append(str(folder))
    spec = importlib.util.spec_from_file_location(f'calm_{name}', folder / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def list_path(family, kind):
    return f'gameplay/srp/pistols/{family}/{kind}.user_animations'


def clip_folder(family):
    return f'animations/single/weapons/srp_pistols/player/{family}/'
