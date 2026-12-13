#!/usr/bin/env python3
"""Check replaceable factory silencers in the attachment plans and models."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from edits import listed_record
sys.path.insert(0, str(HERE.parent / 'content-edit'))
from content_edit import items_of

# Live item -> donor mesh name. The Legend shares the suppressed MP7A1 body; the plain MP7 has the same can.
FACTORY = {
    'sr3m': 'sr3m_suppressor',
    'sr3m_premium': 'sr3m_suppressor',
    'a9_91': 'vsk_94_suppressor',
    'kriss_vector': 'defiance_hps4gsk_m16x1l_suppressor',
    'mp7': 'hk_mp7_suppressor',
    'mp7_silencer': 'hk_mp7_suppressor',
    'wpn_mp7_silencer_special': 'hk_mp7_suppressor',
    'vsk_94': 'vsk_94_suppressor',
    'vsk_94_premium': 'vsk_94_camo_suppressor',
}


def check(record_path):
    record = json.loads(record_path.read_text())
    pack = record_path.parent / record_path.name.removesuffix('.modules-069d.json')
    for item, mesh in FACTORY.items():
        _, donor = record['items'][item]
        gun = record['guns'][donor]
        if not any(fit['kind'] == 'muzzle' for fit in gun['plan']['fits']):
            raise ValueError(f'{item}: unexpected muzzle compatibility')
        for body in ('model', 'bare'):
            model = gun[body]
            settings = pack / 'files/models' / (model + '.skinned_model') / 'settings'
            surfaces = items_of(settings.read_bytes(), 'lod_hierrarchy/LOD0/surfaces')
            expected = body == 'model'
            if any(surface.startswith(mesh + '_') for surface in surfaces) != expected:
                raise ValueError(f'{item}: {model} should draw {mesh}: {expected}')
    print(f'{len(FACTORY)} replaceable factory silencers verified')


if __name__ == '__main__':
    check(Path(sys.argv[1]) if len(sys.argv) > 1 else listed_record())
