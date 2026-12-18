#!/usr/bin/env python3
"""Reproduce the two shortwave sound files with python3 -I radio.py.

Uses ffmpeg 8.1.2 with libvorbis. Ordinary pack builds use the recorded
files and do not need an audio encoder.
"""
import importlib.util
from math import exp, sin, tanh, tau
from pathlib import Path
from random import Random
import struct


HERE = Path(__file__).resolve().parent
RATE = 44100


def receiver():
    """Broken reception. Everything, including the hint of vowels, is synthetic."""
    rng = Random(2609)
    samples = []
    phase = carrier = contact = treble = bass = 0.
    for i in range(int(RATE * 1.86)):
        t = i / RATE

        def pulse(at, width):
            return exp(-((t-at)/width)**2)

        # A tuning whistle falls through two bursts of bad contact.
        carrier += tau * (340 + 1930*exp(-5.4*t) + 35*sin(73*t)) / RATE
        arc = pulse(.09, .04) + .71*pulse(.23, .052) + .33*pulse(.89, .04)
        if rng.random() < .00024 + .004*arc:
            contact += rng.uniform(.26, .92)
        contact *= .988
        crackle = .15*sin(carrier)*(arc + .29*pulse(.36, .12))

        # A short, unintelligible fragment behind the tuning dial. Move
        # the two vowel formants independently of the fundamental.
        a = pulse(.394, .049)
        b = pulse(.567, .088)
        c = pulse(.784, .056)
        pitch = 149 + 19*a - 13*b + 7*c + 2.8*sin(41*t)
        phase += tau * pitch / RATE
        if .19 < t < 1.08:
            for h in range(2, 19):
                f = h * pitch
                first = exp(-((f - (425 + 283*b))/152)**2)
                second = exp(-((f - (1360 + 850*a - 410*c))/226)**2)
                crackle += (.053*a + .079*b + .044*c)*(first + .45*second)*sin(h*phase)

        # A narrow, noisy speaker. The carrier vanishes a little before
        # the static swells and dies. Two quiet reflections in the vault.
        hiss = .073 + .24*arc + .109*pulse(1.05, .29) + contact
        fade = min(1., t/.043, max(0., (1.84-t)/.71))
        value = tanh(1.54*(crackle + hiss*rng.uniform(-1., 1.))) * fade
        treble += .47*(value-treble)
        bass += .059*(treble-bass)
        samples.append(treble-bass)
    for i in reversed(range(RATE//10, len(samples))):
        samples[i] += .15*samples[i-1301] + .079*samples[i-3214]
    return struct.pack(f'<{len(samples)}f', *samples)


if __name__ == '__main__':
    spec = importlib.util.spec_from_file_location('music_pack', HERE.parent / 'music/make_pack.py')
    music = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(music)
    ogg = music.ffmpeg(['-v', 'error', '-f', 'f32le', '-ar', str(RATE), '-ac', '1',
                        '-i', 'pipe:0', '-c:a', 'libvorbis', '-q:a', '4',
                        '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                        '-f', 'ogg', 'pipe:1'], receiver()).stdout
    (HERE / 'radio.high.ogg').write_bytes(ogg)
    (HERE / 'radio.high.rms').write_bytes(music.rms_cache(ogg))
