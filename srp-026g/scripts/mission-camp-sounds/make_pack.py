#!/usr/bin/env python3
"""make_pack.py: the content pack of a mission's camp and night sounds (exe patches 614 and 625;
docs/notes/client_patch.md 3.168).

usage: python3 -B make_pack.py --takes <folder> --stock <folder> --out <packs folder>/mission-camp-sounds-<version>

--takes  Metro Exodus' recordings, each at its own path under content/sounds (<path>.vba), pinned below by sha256
--stock  the stock 0.26g game data's recordings and options at their game paths
--out    the pack's folder (a new one): pack.json, files/, and levels.tsv with each take's measured length and level
--check  build in memory and compare with an existing --out
Needs ffmpeg (with libvorbis) on PATH.

Every take is mono (the game places no stereo recording), of one loudness for its kind (the mean of its loud twentieths
of a second, so that takes of one kind are alike and no take clips), with a short way in and out. A take of a sound that
goes on is as long as the time from one stroke to the next (mission-rule's sounds.rs) and its crossfade, and fades in
and out by the quarters of a sine, so that two that overlap are as loud as one. How far it is heard is its distance
preset, one of the game's own; how loud against the game's steps (15) and shots (120) is its options' spl_value.
"""
import argparse
import array
import importlib.util
import json
import math
import struct
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

SCRIPTS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('music_pack', SCRIPTS / 'music/make_pack.py')
music = importlib.util.module_from_spec(spec)
spec.loader.exec_module(music)
T_INT, T_NAMED, T_STR = 1, 3, 5

PACK_ID, VERSION = 'mission-camp-sounds', '4'
FOLDER = 'sounds/single/props/mission_camp_srp/'
RATE = music.RATE
# The options every take has but for its preset and loudness: the stock metal hit's, heard at a place.
OPTIONS = ('sounds/single/material/bullet_hit/metal_baloon_hit/metal_baloon_hit_01.raw_options',
           '013d13221eb5c2edc7dd8a271227e80a07b59d2fa6bcb055f37ff2c6fc869083')
# The loud parts of a take are its twentieths of a second above this share of the loudest.
ACTIVE = 0.1
CEILING_DB = -2.0
EDGE_S = 0.01

# Recordings by where they are taken from: `game/...` of the stock data (under sounds/single), `metro/...` of Metro's
# (under content/sounds; `metro/us/...` under content/sounds.us), `made/...` made here.
# name: (distance preset, spl_value, loudness in dBFS, crossfade of one that goes on or None,
#        [(source, start s, length s or None for all of it)])
SOUNDS = {
    'radio_hiss': ('metro_12m', 20, -30, 0.4, [
        ('metro/objects/radio/radio_receiver_noise_3', 0.5, 4.0),
        ('metro/objects/radio/radio_receiver_noise_4', 0.5, 4.0),
        ('metro/objects/radio/radio_receiver_noise_5', 0.5, 4.0)]),
    'radio_call': ('metro_18m', 30, -22, None, [
        (f'metro/ambients/walkie_talkie/walkie_talkie_signal{n}', 0, None) for n in (5, 8, 10, 11, 13)]),
    'fire_crackle': ('metro_18m', 35, -33, 0.5, [
        ('game/scapes/lobby/fire_close', start, 6.0) for start in (0.0, 5.5, 11.0)]),
    'night_wind': ('scape', 20, -28, 1.5, [
        ('game/scapes/creatures/cold_wind', start, 14.0) for start in (24.0, 38.0)]),
    'crickets': ('metro_35m', 20, -30, 1.5, [
        ('game/scapes/creatures/crickets_lone', start, 12.0) for start in (2.0, 22.0, 44.0)]),
    'far_dog': ('scape', 40, -24, None, [
        (f'game/scapes/level_02/lvl_02_dogs_background_{n}', 0, None) for n in ('01', '05', '08', '09')]),
    # Coughs of men by their recordings' names: Sam's and Pavel's. Coughs of Metro's crowds do not say whose they are.
    'cough': ('metro_35m', 35, -18, None, [
        *((f'metro/us/voices/m3_dlc2/dlc2_175_school_samcough_01_0{n}', 0, None) for n in (1, 2, 3)),
        *((f'metro/ambients/l04_plane/pla_pavel_coughing_{n}', 0, None) for n in (1, 2))]),
    'pot': ('metro_35m', 30, -24, None, [
        (f'metro/objects/metal_element/tin_hit_{n}', 0, None) for n in (0, 1, 2, 3)]),
    'bolt': ('metro_35m', 30, -20, None, [
        ('game/weapons/akm_n/m/reload/akm_n_reload_1', 0, None),
        ('game/weapons/akm_n/m/reload/akm_n_reload_2', 0, None),
        ('game/weapons/akm_n/m/reload/akm_n_mag_in', 0, None)]),
    'paper': ('metro_12m', 15, -28, None, [
        ('metro/cutscenes/m3_l08_desert/brieffing_2/map_unfold', 0, None),
        ('metro/cutscenes/m3_dlc1/two_colonels/part_2/dlc1_two_colonels_scene_miller_map_spreadout', 0, None),
        ('metro/objects/paper_elements/book_5', 0, None)]),
    'cloth': ('metro_12m', 15, -28, None, [
        (f'game/material/step/default_clothes_sprint/default_clothes_0{n}', 0, None) for n in (1, 2, 3, 4)]),
    'bag': ('metro_18m', 20, -24, None, [
        ('metro/interface/backpack/backpack_actions/n_back_bag_zipopen_fast_0', 0, None),
        ('metro/interface/backpack/backpack_actions/n_back_bag_zipclose_fast_0', 0, None),
        ('metro/weapons/backpack/hide_backpack_00', 0, None)]),
    'case_latch': ('metro_18m', 25, -22, None, [
        ('metro/objects/door/door_wicket/door_wicket_latch_open2', 0, None),
        ('metro/cutscenes/m3_dlc2/arriving_to_the_base/dlc2_arriving_to_the_base_bolt_unlock', 0, None)]),
    # The night goggles' own sounds, played by their patch: no sound of a mission's rule.
    'goggles_strap': ('metro_8m', 15, -26, None, [('metro/interface/gasmask/gasmask_holster_fast', 0, None)]),
    'goggles_on': ('metro_8m', 20, -22, None, [('metro/2033/objects/usable_items/lamp_electric_on', 0, None)]),
    'goggles_off': ('metro_8m', 20, -22, None, [('metro/2033/objects/usable_items/lamp_electric_off', 0, None)]),
    'goggles_whine': ('metro_8m', 15, -32, None, [('made/whine', 0, None)]),
}

# sha256 of each recording; a name that is not here is made by this script.
PINS = {
    'metro/us/voices/m3_dlc2/dlc2_175_school_samcough_01_01':
        'c9be63b4b4299d2c630dfe059b3f49e9f36310c1846233d290294c9e9fa76dc2',
    'metro/us/voices/m3_dlc2/dlc2_175_school_samcough_01_02':
        '725775b883b0dbc0006d852aa132f5f20152a716bd44e15513e5e58ca99decf3',
    'metro/us/voices/m3_dlc2/dlc2_175_school_samcough_01_03':
        '4942e7cad03fa9b504d3bc8814a45d56ce75ca1194346b87a6d747271f72828f',
    'metro/ambients/l04_plane/pla_pavel_coughing_1':
        '86b0a565eb4abc9be3f07b652c21f17a442416fc4a818a7998e5525d517e1dcb',
    'metro/ambients/l04_plane/pla_pavel_coughing_2':
        '2c855e9d0c2cfe0a082724195bbc72743141307d60f7ec5c4cd7cc2cc84c81b4',
    'game/material/step/default_clothes_sprint/default_clothes_01':
        '27ec3459930e8eb217bdba6017dd0c826266df89ac0009c5075742e12edbbc21',
    'game/material/step/default_clothes_sprint/default_clothes_02':
        'f8a1b4f27ab612c2ff2352de51cb8b01c77656db9db701a84d43f0df71aedb55',
    'game/material/step/default_clothes_sprint/default_clothes_03':
        'bee4a3967e81f06558f323a0d06a7d554a642f2291252f74b34a1e64b84f45d1',
    'game/material/step/default_clothes_sprint/default_clothes_04':
        'dee91c284ceec889f59a1a70f3ee3164a478886134e05e3bb02e71446e2ef91d',
    'game/scapes/creatures/cold_wind':
        'e8321927449878d12c1cb9599788e237dc19e9916c92d5832f3a9ffaa8185483',
    'game/scapes/creatures/crickets_lone':
        'becce18efd5db1070b3d0e54c769c797aae880b6ef873c6c865928ecdb35de1d',
    'game/scapes/level_02/lvl_02_dogs_background_01':
        '20475e0bb564dcb98df9d6d5a660b94d0d2d4ca95ee442215fdc4b587023b5c6',
    'game/scapes/level_02/lvl_02_dogs_background_05':
        '80f555dc3cdce0ee0e27e34ae907eb6387bb5179a5700ed9ed66ccaff5dcb69a',
    'game/scapes/level_02/lvl_02_dogs_background_08':
        'fd2adc4fb5e57997bf4667f33967e52e7b1ad3129a39eb601756149e7abbc93f',
    'game/scapes/level_02/lvl_02_dogs_background_09':
        '12c5d8c5ae205f79b25791657e6536f3f09fe2152a5511095b192fe639295057',
    'game/scapes/lobby/fire_close':
        'abef2f0fd3d1f96095e3a041cc8c70b2c9c8eca05a4ddb10e660deff54f95dd9',
    'game/weapons/akm_n/m/reload/akm_n_mag_in':
        '59ae2441891bbc47cdf91c8e2708a20d83b1f094fba3ce5a02eedad1343a69ec',
    'game/weapons/akm_n/m/reload/akm_n_reload_1':
        '0faed18f40b8fcf857be99fbfe0d6c2128a706d2b9d05a89c8d0f07a73ae9c28',
    'game/weapons/akm_n/m/reload/akm_n_reload_2':
        '810a6dee4dcda23c5d1e00793ca287ac3c0acfbf2fa8b4d093ad244b1e73aef0',
    'metro/2033/objects/usable_items/lamp_electric_off':
        '5392fcce90ffb5690631fa6b8ebaddd78d871da26913bf4f69fe4de4646db8b9',
    'metro/2033/objects/usable_items/lamp_electric_on':
        '94e659a6986892b06e8c07b4e50abeb5fcc5810743ae8562ddcc596dc4b70ea5',
    'metro/ambients/walkie_talkie/walkie_talkie_signal10':
        '559e746b105e4f716a5baa8fa6b9bcaa2732ca389628f38736a97c280e7e45ec',
    'metro/ambients/walkie_talkie/walkie_talkie_signal11':
        'c10ccec8714518474ff2aade8e77593555fff0cf618fb6b60d1ecd0ab663d5dd',
    'metro/ambients/walkie_talkie/walkie_talkie_signal13':
        'f932be4728dfd9399c204eaf7b7aa596dcefbce0015b0fc9e4ce9d556d0d680d',
    'metro/ambients/walkie_talkie/walkie_talkie_signal5':
        '3e4487f226815d0c1762b0a51b9bd7eeb7c30818a7167190670b47881e1757c6',
    'metro/ambients/walkie_talkie/walkie_talkie_signal8':
        '62365d11fc905e445ae7251f04688a6b32760784955376cc3fc32a9b4de9dcb0',
    'metro/cutscenes/m3_dlc1/two_colonels/part_2/dlc1_two_colonels_scene_miller_map_spreadout':
        'bc7d8fb583c2c6dc62cb0d5efe209016111c76ee065995a9d058f9770e7da547',
    'metro/cutscenes/m3_dlc2/arriving_to_the_base/dlc2_arriving_to_the_base_bolt_unlock':
        '7e946881641debe645268809828ae34bb21c25530f8224d5d2bd6be7fff23308',
    'metro/cutscenes/m3_l08_desert/brieffing_2/map_unfold':
        '33c23b0494d8afc4cb62eae7f69c91b103e79cbb8ab6513677c60d7610eeb0dd',
    'metro/interface/backpack/backpack_actions/n_back_bag_zipclose_fast_0':
        '3acf3f25834c32d55233d5c4ab6b8348e8b25202faf1c6d8353938f10c823b91',
    'metro/interface/backpack/backpack_actions/n_back_bag_zipopen_fast_0':
        '7ec174783e0bf86c636ddacfa4ae0e7a06af8fc401874316516e6c29f81720a0',
    'metro/interface/gasmask/gasmask_holster_fast':
        'e6598c0f5c9f2c2e72f4bc3f1f680c4257340e67b23093208e5855a183a3426f',
    'metro/objects/door/door_wicket/door_wicket_latch_open2':
        '1b10b4fd7563d1b233f744c178d5ac0b3425ed2cb2a2320abbf49ea4ab0823ff',
    'metro/objects/metal_element/tin_hit_0':
        'b06a3d6002f9fc3318c04f3b537bcc5e6fb8e5411814d1ca0a1f0abbec7a054c',
    'metro/objects/metal_element/tin_hit_1':
        '44f229c569366c6cc869a8433d472d12f4b7d99fcc3f4a997c5d82bef6f57c0d',
    'metro/objects/metal_element/tin_hit_2':
        '2a17ea44bc1ed25ff3c5482124a4048b8b666d2a08bdc7406ae7a9caeda5f026',
    'metro/objects/metal_element/tin_hit_3':
        '1ff8c711a59bdd028ea97c19e3701dfd1db15ffa201370ddbe7b281028a6e09b',
    'metro/objects/paper_elements/book_5':
        '7ba7f4722e4bbb760e359de8ff1c157edc23ca8b23ef56988689674312218e25',
    'metro/objects/radio/radio_receiver_noise_3':
        '4b24925d5732d0cee7f14de57ba1c7302cebdbb1036ed58124b3cc72499e82ce',
    'metro/objects/radio/radio_receiver_noise_4':
        '25e60b5d7692974d6c71b61f99a5abd971ca4b9328cd7e0cf3730acafa42a10d',
    'metro/objects/radio/radio_receiver_noise_5':
        'fd52ec44ae15804955d12d61aa142d2f39699403b247feea22a1616c30d83d36',
    'metro/weapons/backpack/hide_backpack_00':
        '15796a9051b4d44f5728746c2c0fbde4f66bf2d6760d24e82d7406453d8cb0b3',
}


def source_path(key):
    """Where a recording is, in the folder of its origin."""
    origin, name = key.split('/', 1)
    return origin, f'{name}.vba' if origin == 'metro' else f'sounds/single/{name}.high.ogg'


def whine():
    """A tube's rising whine as it is switched on: our own, 0.9 s from 3 to 9 kHz that dies away."""
    phase, samples = 0.0, array.array('f')
    for n in range(int(0.9 * RATE)):
        t = n / RATE
        phase += 2 * math.pi * (3000 + 6000 * min(1.0, t / 0.6)) / RATE
        envelope = min(1.0, t / 0.05) * math.exp(-max(0.0, t - 0.4) / 0.12)
        samples.append(envelope * math.sin(phase))
    return samples


def decode(key, takes, stock):
    """The recording as mono samples, its two channels in equal parts."""
    if key == 'made/whine':
        return whine()
    origin, path = source_path(key)
    data = music.read(takes if origin == 'metro' else stock, path, PINS[key])
    raw = music.ffmpeg(['-v', 'error', '-i', 'pipe:0', '-ac', '2', '-ar', str(RATE), '-f', 'f32le', 'pipe:1'], data).stdout
    stereo = array.array('f', raw)
    return array.array('f', ((left + right) / 2 for left, right in zip(stereo[0::2], stereo[1::2])))


def loudness(samples):
    """The root of the mean square of the loud twentieths, and the peak."""
    step = RATE // 20
    squares = [sum(s * s for s in samples[i:i + step]) / len(samples[i:i + step]) for i in range(0, len(samples), step)]
    loud = [sq for sq in squares if sq >= max(squares) * ACTIVE * ACTIVE]
    return math.sqrt(sum(loud) / len(loud)), max(abs(s) for s in samples)


def db(value):
    return 20 * math.log10(max(value, 1e-9))


def shaped(samples, start, length, fade, target):
    first = int(start * RATE)
    part = samples[first:] if length is None else samples[first:first + int(length * RATE)]
    if length is not None and len(part) != int(length * RATE):
        sys.exit(f'a take of {length} s from {start} s has only {len(part) / RATE:.2f} s')
    rms, peak = loudness(part)
    gain = 10 ** (min(target - db(rms), CEILING_DB - db(peak)) / 20)
    edge = int((fade or EDGE_S) * RATE)
    out = array.array('f', (s * gain for s in part))
    for n in range(min(edge, len(out) // 2)):
        # a quarter of a sine for one that goes on (two overlapping are as loud as one), else a straight ramp
        share = math.sin(math.pi / 2 * n / edge) if fade else n / edge
        out[n] *= share
        out[-1 - n] *= share
    return out


def encode(samples):
    ogg = music.ffmpeg(['-v', 'error', '-f', 'f32le', '-ar', str(RATE), '-ac', '1', '-i', 'pipe:0',
                        '-c:a', 'libvorbis', '-q:a', '6', '-map_metadata', '-1', '-fflags', '+bitexact',
                        '-flags:a', '+bitexact', '-f', 'ogg', 'pipe:1'], samples.tobytes()).stdout
    assert struct.unpack_from('<BI', ogg, ogg.index(b'\x01vorbis') + 11) == (1, RATE)
    return ogg


def changed(tree, key, value):
    """`tree` with the value of every `key` in it changed; at least one has to be there."""
    found = 0

    def walk(node):
        nonlocal found
        kind, body = node
        if kind != T_NAMED:
            return node
        children = []
        for name, child in body:
            if name == key:
                found += 1
                children.append((name, value))
            else:
                children.append((name, walk(child)))
        return kind, children
    new = walk(tree)
    assert found, key
    return new


def options(stock, preset, spl):
    tree = music.parse(bytearray(stock))
    tree = changed(tree, 'spl_preset', (T_STR, preset))
    return music.serialize(changed(tree, 'spl_value', (T_INT, spl)))


# A room's bed (exe patch 269) is one take played over and over with nothing to cover its seam, so it is cut to
# join itself. `name: (preset, spl, target dBFS, (recording, from, seconds))`; each take reads BED_JOIN_S more.
BED_JOIN_S = 2.0
BEDS = {
    'wind_bed_outdoor': ('scape', 20, -32, ('game/scapes/creatures/cold_wind', 24.0, 12.0)),
    'wind_bed_indoor': ('scape', 20, -40, ('game/scapes/creatures/cold_wind', 38.0, 12.0)),
}


def looped(samples, start, length, target):
    """`length` seconds whose end runs into their beginning: what follows them is crossed over their beginning."""
    first, count, join = int(start * RATE), int(length * RATE), int(BED_JOIN_S * RATE)
    part = samples[first:first + count + join]
    if len(part) != count + join:
        sys.exit(f'a bed of {length} s from {start} s has only {len(part) / RATE:.2f} s')
    out = array.array('f', part[:count])
    for n in range(join):
        angle = math.pi / 2 * n / join
        out[n] = out[n] * math.sin(angle) + part[count + n] * math.cos(angle)
    rms, peak = loudness(out)
    gain = 10 ** (min(target - db(rms), CEILING_DB - db(peak)) / 20)
    return array.array('f', (s * gain for s in out))


def build(takes, stock):
    template = music.read(stock, *OPTIONS)
    files, levels = {}, ['name\tseconds\tloud_dbfs\tpeak_dbfs\tpreset\tspl\tsource']
    for name, (preset, spl, target, fade, recordings) in SOUNDS.items():
        for number, (key, start, length) in enumerate(recordings, 1):
            samples = shaped(decode(key, takes, stock), start, length, fade, target)
            ogg = encode(samples)
            path = f'{FOLDER}{name}_{number}'
            files[path + '.high.ogg'] = ogg
            files[path + '.high.rms'] = music.rms_cache(ogg)
            files[path + '.raw_options'] = options(template, preset, spl)
            rms, peak = loudness(samples)
            where = key if start == 0 and length is None else f'{key} from {start} s'
            levels.append(f'{name}_{number}\t{len(samples) / RATE:.2f}\t{db(rms):.1f}\t{db(peak):.1f}\t{preset}\t{spl}\t{where}')
    for name, (preset, spl, target, (key, start, length)) in BEDS.items():
        samples = looped(decode(key, takes, stock), start, length, target)
        ogg = encode(samples)
        files[f'{FOLDER}{name}.high.ogg'] = ogg
        files[f'{FOLDER}{name}.high.rms'] = music.rms_cache(ogg)
        files[f'{FOLDER}{name}.raw_options'] = options(template, preset, spl)
        rms, peak = loudness(samples)
        levels.append(f'{name}\t{len(samples) / RATE:.2f}\t{db(rms):.1f}\t{db(peak):.1f}\t{preset}\t{spl}\t{key} from {start} s')
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "A mission's camp and night sounds (exe patches 614, 625): mono takes of its men's noises, a "
                       "radio, a fire, the night, and the night goggles.",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ["Made by srp-026g/scripts/mission-camp-sounds/make_pack.py from stock 0.26g recordings, from "
                  "recordings of Metro Exodus, and one tone made by the script."],
    }
    return {'pack.json': (json.dumps(pack, indent=2) + '\n').encode(), 'levels.tsv': ('\n'.join(levels) + '\n').encode(),
            **{'files/' + path: data for path, data in files.items()}}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--takes', required=True, type=Path)
    parser.add_argument('--stock', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    files = build(args.takes, args.stock)
    if args.check:
        if not pack_manifest.reproduces(args.out, files):
            sys.exit(f'{args.out} differs from the regenerated pack')
    else:
        args.out.mkdir()
        for path, data in files.items():
            target = args.out / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        files['pack.json'] = pack_manifest.seal(args.out)
    count = sum(len(sound[4]) for sound in SOUNDS.values()) + len(BEDS)
    print(f"{args.out}: {count} mono recordings, pack.json sha256 {music.sha256(files['pack.json'])}")


if __name__ == '__main__':
    main()
