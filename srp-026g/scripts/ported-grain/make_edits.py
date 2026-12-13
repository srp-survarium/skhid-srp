#!/usr/bin/env python3
"""Stock day film grain on the maps ported from v0.11e (ported-maps-grain-1.json).

usage: python3 -I make_edits.py <live folder> [<level prefix>...]

<live folder> holds the projects of the ported maps at their game paths, as the content build has them
where the list's row is. <level prefix>: the levels covered (default v011e_, the ports with
0.26g's post process). Prints the list's `set` entries for every environment whose grain is not stock day's (0.02 at
update frequency 1): 0.11e's own environments carry 0.08 to 0.09 at 2, which 0.26g adds last at four
times stock (the owner, 2026-11-13: "always noisy in the distance"). The v011w_ projects
use their own pre-grading grain and a quieter sky in complex_post_process_blend_v011w_026g.ps.
"""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'content-edit'))
import content_edit as ce  # noqa: E402

STOCK = {'image_grain_intensity': 0.02, 'image_grain_update_frequency': 1}


def main():
    live, *levels = sys.argv[1:]
    levels = levels or ['v011e_']
    edits = []
    root = os.path.join(live, 'projects')
    for level in sorted(os.listdir(root)):
        if not level.startswith(tuple(levels)):
            continue
        for project in sorted(os.listdir(os.path.join(root, level))):
            f = 'projects/%s/%s/client_project' % (level, project)
            if not os.path.isfile(os.path.join(live, f)):
                continue
            b = bytearray(open(os.path.join(live, f), 'rb').read())
            for i, o in enumerate(ce.children(b, ce.find(b, 'client_objects'))):
                try:
                    if ce.value_of(b, ce.find(b, 'game_object_type', o)) != 'environment':
                        continue
                except KeyError:
                    continue
                for key, stock in STOCK.items():
                    value = ce.value_of(b, ce.find(b, 'properties/' + key, o))
                    if abs(value - stock) > 1e-6:
                        edits.append({'file': f, 'path': 'client_objects[%d]/properties/%s' % (i, key),
                                      'from': round(value, 6), 'to': stock})
    for e in edits:
        print(json.dumps(e) + ',')


if __name__ == '__main__':
    main()
