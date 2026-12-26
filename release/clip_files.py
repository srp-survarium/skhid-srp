"""Every animation that the exe's clip lists name has its file (build_content.py).

A mission's game asks for the `user_animations` lists of `calm_hold::CLIP_LISTS` when its world is made, and gives the
match up if one of them, or a clip that one names, is in no archive. The content build compiles none of this, so it reads
the lists' paths from that crate's source and looks for each clip's files among the files that players will have.
"""
import re

LISTS_SOURCE = 'srp-026g/crates/calm-hold/src/lib.rs'
# What the game reads of a clip: the curves and the bones they move.
CLIP_FILES = ('.b-spline', '.bones_names')

_ARRAY = re.compile(r'\bconst CLIP_LISTS\b[^=]*=\s*\[(.*?)\n\];', re.DOTALL)
_PATH = re.compile(r'\bc"([^"]+)"')
# A name in a list is a NUL-terminated string of a binary config.
_CLIP = re.compile(rb'resources/(animations/[^\x00]+)')


def exe_lists(source):
    """The paths of CLIP_LISTS in `source`, the text of the crate that has it."""
    array = _ARRAY.search(source)
    paths = _PATH.findall(array[1]) if array else []
    if not paths:
        raise ValueError(f'{LISTS_SOURCE}: no list of CLIP_LISTS is read: the clips would go unchecked')
    return paths


def named_clips(data):
    """The clips that a list's bytes name, without extension."""
    return {name.decode('utf-8') for name in _CLIP.findall(data)}


def problems(lists, data, have):
    """What is wrong with the lists at the paths `lists`, whose bytes `data` holds for those that are among
    the files `have`: a line each."""
    out, clips = [], {}
    for path in lists:
        if path not in have:
            out.append(f'{path}: the exe asks for this list, and no row gives it')
            continue
        named = named_clips(data[path])
        if not named:
            out.append(f'{path}: names no animation, so it is not the list the exe expects')
        for clip in named:
            clips.setdefault(clip, []).append(path)
    for clip, by in sorted(clips.items()):
        missing = [kind for kind in CLIP_FILES if clip + kind not in have]
        if missing:
            more = f' and {len(by) - 1} more' if len(by) > 1 else ''
            out.append(f'{clip}: no {" or ".join(missing)} in any pack or base row (named by {by[0]}{more})')
    return out
