#!/usr/bin/env python3
"""Check the fixed suppressors in the weapon pack's attachment plans and rendered models."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from edits import listed_record
sys.path.insert(0, str(HERE.parent / 'content-edit'))
from content_edit import items_of

# Live item -> donor mesh name. The Legend shares the suppressed MP7A1 body.
SUPPRESSORS = {
    'a9_91': 'vsk_94_suppressor',
    'kriss_vector': 'defiance_hps4gsk_m16x1l_suppressor',
    'mp7_silencer': 'hk_mp7_suppressor',
    'wpn_mp7_silencer_special': 'hk_mp7_suppressor',
    'vsk_94': 'vsk_94_suppressor',
    'vsk_94_premium': 'vsk_94_camo_suppressor',
}


def check(record_path):
    record = json.loads(record_path.read_text())
    pack = record_path.parent / record_path.name.removesuffix('.modules-069d.json')
    for item, mesh in SUPPRESSORS.items():
        _, donor = record['items'][item]
        gun = record['guns'][donor]
        if any(fit['kind'] == 'muzzle' for fit in gun['plan']['fits']):
            raise ValueError(f'{item} accepts a device over its built-in suppressor')
        for model in (gun['model'], gun['bare']):
            settings = pack / 'files/models' / (model + '.skinned_model') / 'settings'
            surfaces = items_of(settings.read_bytes(), 'lod_hierrarchy/LOD0/surfaces')
            if not any(surface.startswith(mesh + '_') for surface in surfaces):
                raise ValueError(f'{item}: {model} does not draw {mesh}')
    print(f'{len(SUPPRESSORS)} items keep their suppressor with and without other attachments')


if __name__ == '__main__':
    check(Path(sys.argv[1]) if len(sys.argv) > 1 else listed_record())
