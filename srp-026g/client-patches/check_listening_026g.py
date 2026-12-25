#!/usr/bin/env python3
"""Patch 540 (what the listener hears of a scene's sounds, in Rust over crates/sound): a scene's tick for its listener,
sound_scene::notify_listener2, by the original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_listening_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a scene of a few proxies (points, cones, in the listener's head) with their propagators (once or again and again, not
there yet, over, after a master, with a gain that stays) of recordings with one channel or two, by the open falloff or a line,
which the listener hears for one to four ticks as time goes on and everybody moves. Compared after every tick are who has a
voice, every propagator, and all that each voice was told: its volume, its matrix, its filter, where in the recording it
began. A voice's numbers may be NEAR apart: the original pans by a table and tells a voice of no change under 0.00001.

The world's voices and XAudio2's answer here. There are enough of them for all, or, where no sound may be displaced, too few:
that a louder sound takes another's is patch 96's, not the original's. That, and what patches 59, 269 and 423 make of a sound
by its proxy's bytes, is asked of the built exe alone, against the same scene without.

Not in the cases, as the original itself is not sure there: a sound between two of the 512 directions of its table; one just
behind the ears, where its filter is the difference of two numbers that are nearly the same; and one straight behind the
listener or a cone that points straight away from them, where its cosine is a little past -1 and it takes the sound for one
ahead (docs/PLAN-RUST-ENGINE.md, Differences)."""
import math
import random
import struct
import sys

import calls_026g as calls
import native_run_026g as native
import patch_026g as patch
from calls_026g import Check, Program
from check_carried_026g import thing
from check_gun_026g import stands_in

HEAR, TABLE_MADE, CREATE, DETACH, TYPE_NAME = 0x5C280, 0x5E150, 0x59E70, 0x5CB80, 0x420789
SINGLE_SOUND, RECORDING_TABLE = 0x9E1FFC, 0x9E207C
ALLOCATOR, OPERATION_SET = 0x1F1D35C, 0xA7AF74
HEAP_ALLOC, PROCESS_HEAP, HEAP_FREE = 0x87004C, 0x870050, 0x870054
SCENE, WORLD, USER, PROXY, PROPAGATOR, RECORDING, LINES = 0x304, 0x48D0, 0x11C, 0x90, 0x50, 0x410, 0x148
POINT, CONE, HUD = 0, 1, 3
#: a place of the pool: a voice, its bridge and its source voice
PLACE, BRIDGE, SOURCE = 0x100, 0x30, 0x70
#: what a source voice was told: volume, matrix, filter, ratio, what into, how many channels to how many sides; how often it began,
#: was emptied and stopped; and with which operation sets
VOLUME, MATRIX, FILTER, RATIO, INTO, BEGAN, EMPTIED, STOPPED, TOGETHER = 4, 8, 0x18, 0x24, 0x28, 0x34, 0x38, 0x3C, 0x40
NEAR, NEAR_FILTER = 4e-5, 4e-4
MOST_PLACES = 8

EXTRA = f"""
creates:                                ; (scene, propagator, emitter), the world eax
    mov ecx, [eax + 0A0h]
    mov edx, [ecx]
    add ecx, 16
.one:
    dec edx
    js .none
    cmp dword [ecx + 18h], 0
    je .free
    add ecx, {PLACE}
    jmp .one
.none:
    xor eax, eax
    ret 12
.free:
    mov eax, [esp + 8]
    mov [ecx + 18h], eax
    mov eax, [esp + 12]
    mov eax, [eax + 4]
    mov [ecx + 20h], eax
    mov al, [eax + 120h]
    mov [ecx + {BRIDGE + 8}], al
    cmp al, 1
    sete [ecx + {BRIDGE + 9}]
    mov eax, [esp + 4]
    mov eax, [eax + 2E0h]
    mov [ecx + {BRIDGE + 0x14}], eax
    mov eax, ecx
    ret 12
detaches:                               ; (propagator)
    mov eax, [esp + 4]
    mov ecx, [eax + 4]
    mov dword [ecx + 18h], 0
    mov dword [eax + 4], 0
    inc dword [ecx + {SOURCE + STOPPED}]
    ret 4
named: xor eax, eax
    ret
sends: ret 8
filters:
    push esi
    push edi
    mov edi, [esp + 12]
    mov eax, [esp + 20]
    mov [edi + {TOGETHER}], eax
    add edi, {FILTER}
    mov esi, [esp + 16]
    mov ecx, 3
    rep movsd
    pop edi
    pop esi
    ret 12
louder:
    mov ecx, [esp + 4]
    mov eax, [esp + 8]
    mov [ecx + {VOLUME}], eax
    mov eax, [esp + 12]
    mov [ecx + {TOGETHER + 4}], eax
    ret 12
mixes:                                  ; (this, into, channels, sides, matrix, together)
    push esi
    push edi
    mov edi, [esp + 12]
    mov eax, [esp + 32]
    mov [edi + {TOGETHER + 8}], eax
    lea esi, [esp + 16]
    push edi
    add edi, {INTO}
    mov ecx, 3
    rep movsd
    pop edi
    add edi, {MATRIX}
    mov esi, [esp + 28]
    mov ecx, [esp + 20]
    imul ecx, [esp + 24]
    rep movsd
    pop edi
    pop esi
    ret 24
begins:
    mov ecx, [esp + 4]
    inc dword [ecx + {BEGAN}]
    mov eax, [esp + 12]
    mov [ecx + {TOGETHER + 12}], eax
    ret 12
empties:
    mov ecx, [esp + 4]
    inc dword [ecx + {EMPTIED}]
    ret 4
queued:
    mov ecx, [esp + 8]
    mov dword [ecx + 4], 3
    ret 8
faster:
    mov ecx, [esp + 4]
    mov eax, [esp + 8]
    mov [ecx + {RATIO}], eax
    ret 12
heap_alloc:
    mov ecx, [esp + 12]
    call bump
    ret 12
heap_free: ret 12
a_heap: ret
align 4
allocator: dd .class
.class: times 5 dd 0
    dd .take, .give
.take:
    mov ecx, [esp + 8]
    call bump
    ret 24
.give: ret 16
align 4
source_table:
    times 1 dd 0
    dd sends
    times 6 dd 0
    dd filters                          ; +20h
    times 3 dd 0
    dd louder                           ; +30h
    times 3 dd 0
    dd mixes                            ; +40h
    times 2 dd 0
    dd begins                           ; +4Ch
    times 2 dd 0
    dd empties                          ; +58h
    times 2 dd 0
    dd queued, faster                   ; +64h, +68h
"""
SETUP = f"""
    mov dword [{ALLOCATOR:#x}], allocator
    mov dword [{OPERATION_SET:#x}], 77
    mov dword [{HEAP_ALLOC:#x}], heap_alloc
    mov dword [{PROCESS_HEAP:#x}], a_heap
    mov dword [{HEAP_FREE:#x}], heap_free
    mov ecx, {MOST_PLACES}
    mov eax, {calls.FRAME + calls.THINGS + 16 + SOURCE}
.table:
    mov dword [eax], source_table
    add eax, {PLACE}
    loop .table
""" + stands_in(CREATE, "creates") + stands_in(DETACH, "detaches") + stands_in(TYPE_NAME, "named")


def halves(vector):
    return struct.pack("<3eH", *vector, 0)


def halved(vector):
    return struct.unpack("<3e", struct.pack("<3e", *vector))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]


def unit(a):
    length = math.sqrt(dot(a, a))
    return tuple(x / length for x in a) if length else a


def a_way(rng):
    return unit([rng.gauss(0, 1) for _ in range(3)])


def degrees(cosine):
    return math.degrees(math.acos(max(-1.0, min(1.0, cosine))))


class Head:
    """Where the listener is, and how their head is turned."""

    def __init__(self, rng, at):
        self.at = halved(at)
        front = unit((rng.gauss(0, 1), rng.gauss(0, 0.4), rng.gauss(0, 1)))
        side = unit(cross(front, (0, 1, 0)))
        up, roll = cross(side, front), rng.choice((0.0, rng.uniform(-math.pi, math.pi)))
        top = [math.cos(roll) * a + math.sin(roll) * b for a, b in zip(up, side)]
        one, other = rng.choice(((1.0, 1.0), (rng.uniform(0.3, 3), rng.uniform(0.3, 3))))
        self.front, self.top = halved([one * a for a in front]), halved([other * a for a in top])

    def is_fair(self, at, along=None):
        """Whether the original is sure of what is there."""
        away = tuple(a - b for a, b in zip(at, self.at))
        if not any(away):
            return along is None
        away, front, top = unit(away), unit(self.front), unit(self.top)
        aside, ahead = abs(dot(away, unit(cross(front, top)))), abs(dot(away, front))
        step = aside / (aside + ahead) * 128 + 0.5
        behind = degrees(dot(away, front))
        return (abs(step - round(step)) > 1e-3 and not 89.9 < behind < 91.5 and behind < 179
                and (along is None or degrees(-dot(away, unit(along))) < 179))


class Scene:
    def __init__(self, rng, what, places, displaced):
        self.rng, self.program, self.places, self.displaced = rng, Program(what), places, displaced
        put = self.program.put
        self.pool = put(struct.pack("<4I", places, 0, 0, 0) + b"".join(self.place(n) for n in range(MOST_PLACES)))
        assert self.pool == calls.FRAME + calls.THINGS
        self.world = put(thing(WORLD, {0xA0: self.pool}))
        self.program.call(TABLE_MADE, self.world + 0xCC)
        self.user = put(thing(USER, {0x118: self.world}))
        self.at = put(b"", SCENE)
        self.head = Head(rng, [rng.uniform(-300, 300), rng.uniform(-10, 40), rng.uniform(-300, 300)])
        self.program.fill(self.at, thing(SCENE, {0x11C: self.world, 0x2E0: self.at + 0x2E0, 0x300: 0.0, 0x2FA: b"\1\0"}))
        self.recordings = [self.recording() for _ in range(rng.randrange(1, 4))]
        self.sounds = [self.sound() for _ in range(rng.randrange(1, 5))]
        self.proxies, self.propagators, self.length = [], [], {}
        self.taken = 0
        for _ in range(rng.randrange(1, 6)):
            self.proxy()
        for n, (at, *_) in enumerate(self.proxies[1:]):
            self.program.fill(self.proxies[n][0] + 0x60, struct.pack("<I", at))
        self.program.fill(self.at + 0x2A8, struct.pack("<I", self.proxies[0][0]))
        self.hears()

    def place(self, n):
        at = calls.FRAME + calls.THINGS + 16 + n * PLACE
        rng = self.rng
        volume, matrix, open_ = rng.random(), [rng.random() for _ in range(4)], rng.random()
        bridge = thing(0x40, {8: b"\2\0", 0x10: at + SOURCE, 0x18: 0, 0x1C: open_, 0x20: 1.0, 0x28: b"\2", 0x2C: volume,
                              0x30: struct.pack("<4f", *matrix)})
        source = thing(0x50, {VOLUME: volume, MATRIX: struct.pack("<4f", *matrix), FILTER + 4: open_, FILTER + 8: 1.0, RATIO: 1.0})
        return (thing(0x28, {0x14: at + BRIDGE}).ljust(BRIDGE, b"\0") + bridge + source).ljust(PLACE, b"\0")

    def recording(self):
        """(its address, how long it is, its loudness from one step of so many ms to the next)"""
        rng = self.rng
        parts, length = rng.randrange(1, 40), rng.choice((rng.randrange(50, 900), rng.randrange(900, 20000)))
        loud = [rng.choice((0.0, rng.random(), rng.random() ** 4, 1.3)) for _ in range(parts)]
        at = self.program.put(struct.pack(f"<{parts}f", *loud))
        channels, bits = rng.choice((1, 1, 2)), rng.choice((2, 4))
        return self.program.put(thing(RECORDING, {
            0: RECORDING_TABLE, 0x108: rng.randrange(1, 1 << 22), 0x110: length, 0x118: rng.choice((44100, 22050)), 0x11C: channels * bits,
            0x120: bytes([channels]), 0x408: parts, 0x40C: at})), length, (loud, math.ceil(length / parts))

    def line(self):
        rng = self.rng
        points = sorted(rng.uniform(1, rng.choice((20, 300))) for _ in range(rng.choice((0, 1, 2, 3, 4))))
        keys = b"".join(struct.pack("<5fI", 0.0, rng.choice((0.0, 1.0, rng.uniform(-0.2, 1.4))), rng.uniform(-0.1, 0.1),
                                    rng.uniform(-0.1, 0.1), x, rng.random() < 0.3) for x in points)
        at = self.program.put(keys) if keys else 0
        return struct.pack("<8I", 0, 0, 0, 0, at, 0, len(points), 0)

    def sound(self):
        rng = self.rng
        lines = self.program.put(thing(LINES, {0x108: self.line(), 0x128: self.line()}))
        recording = rng.choice(self.recordings)
        return self.program.put(thing(0x20, {
            0: SINGLE_SOUND, 4: recording[0], 8: lines, 0xC: rng.uniform(20, 120), 0x10: rng.choice((1.0, rng.uniform(0, 1.3))),
            0x18: bytes((rng.random() < 0.8, self.displaced(rng), rng.random() < 0.5, 0))})), recording

    def somewhere(self, along=None):
        rng = self.rng
        while True:
            far = rng.choice((0.0, rng.uniform(0, 3), rng.uniform(1, 40), rng.uniform(20, 260)))
            at = halved([a + far * w for a, w in zip(self.head.at, a_way(rng))])
            if self.head.is_fair(at, along):
                return at

    def proxy(self):
        rng = self.rng
        kind = rng.choice((POINT, POINT, POINT, CONE, HUD))
        along = halved(a_way(rng))
        at = self.program.put(thing(PROXY, {0x64: self.user, 0x68: self.at, 0x48: halves(along), 0x80: kind}))
        self.proxies.append((at, kind, along))
        own = []
        for _ in range(rng.choice((0, 1, 1, 1, 2, 3))):
            emitter, (_, length, _) = rng.choice(self.sounds)
            reach = rng.choice((0, rng.randrange(400)))
            elapsed = rng.choice((0, reach, rng.randrange(600), rng.randrange(3 * length)))
            master = rng.choice(self.propagators)[0] if self.propagators and rng.random() < 0.3 else 0
            made = {8: at, 0xC: emitter, 0x10: rng.random() < 0.4, 0x14: master, 0x1C: reach, 0x24: elapsed, 0x28: calls.UNTOUCHED ^ 1,
                    0x2C: length, 0x34: bytes((0, rng.random() < 0.15, 0, 0)), 0x4C: rng.choice((0.0, rng.random()))}
            propagator = self.program.put(thing(PROPAGATOR, made))
            own.append(propagator)
            self.propagators.append((propagator, emitter, reach, elapsed, bool(made[0x10])))
            if elapsed >= reach and self.taken < self.places and rng.random() < 0.5:    # it plays already
                self.plays(propagator, emitter)
        for one, other in zip(own, own[1:]):
            self.program.fill(one, struct.pack("<I", other))
        if own:
            self.program.fill(at + 0x58, struct.pack("<I", own[0]))

    def plays(self, propagator, emitter):
        voice = self.pool + 16 + self.taken * PLACE
        recording = next(recording for at, (recording, *_) in self.sounds if at == emitter)
        channels = self.program.things[recording + 0x120 - self.pool]
        self.taken += 1
        self.program.fill(propagator + 4, struct.pack("<I", voice))
        self.program.fill(voice + 0x18, struct.pack("<I", propagator))
        self.program.fill(voice + 0x20, struct.pack("<I", recording))
        self.program.fill(voice + BRIDGE + 8, bytes((channels, channels == 1)))
        self.program.fill(voice + BRIDGE + 0x14, struct.pack("<I", self.at + 0x2E0))
        if channels == 1:
            for of in (BRIDGE + 0x30, SOURCE + MATRIX):
                self.program.fill(voice + of + 8, bytes(8))

    def words(self, at, made):
        for n, (word,) in enumerate(struct.iter_unpack("<I", made)):
            self.program.write(at + 4 * n, word)

    def hears(self):
        """The listener and everybody are somewhere."""
        self.words(self.at + 0x120, halves(self.head.at) + halves(self.head.front) + halves(self.head.top))
        for at, kind, along in self.proxies:
            self.words(at + 0x40, halves(self.head.at if kind == HUD else self.somewhere(along if kind == CONE else None)))

    def ticks(self):
        rng = self.rng
        for n in range(rng.choice((1, 2, 3, 4))):
            if n:
                on = rng.choice((10, 16, 33, rng.randrange(1500)))
                self.propagators = [(at, emitter, reach, elapsed + on, looped) for at, emitter, reach, elapsed, looped in self.propagators]
                for at, _, _, elapsed, _ in self.propagators:
                    self.program.write(at + 0x24, elapsed)
                if rng.random() < 0.7:
                    self.head = Head(rng, [a + rng.gauss(0, 1) for a in self.head.at])
                    self.hears()
            self.hear()
        return self.program

    def hear(self):
        self.program.call(HEAR, self.at, 16)
        for at, *_ in self.propagators:
            self.program.dump("propagator", "a propagator", PROPAGATOR, esi=at)
        self.program.dump("pool", "the voices", 16 + MOST_PLACES * PLACE, esi=self.pool)


def with_enough(rng):
    """As many voices as there can be; a scene that wants more is another one."""
    while True:
        scene = Scene(rng, "a scene with a voice for each", MOST_PLACES, lambda rng: rng.random() < 0.8)
        if len(scene.propagators) <= MOST_PLACES:
            return scene.ticks()


def with_few(rng):
    return Scene(rng, "a scene with few voices that nobody gives up", rng.randrange(4), lambda rng: False).ticks()


class Tick:
    """One tick of a scene in the built exe, and what it was before and is after."""

    def __init__(self, scene, frame):
        self.scene, self.before, self.after = scene, scene.program.things, frame[calls.THINGS:]

    def read(self, form, at, things=None):
        return struct.unpack_from("<" + form, self.after if things is None else things, at - self.scene.pool)

    def gain(self, propagator):
        """How loud it can be: the first of its masters'."""
        while (master := self.read("I", propagator + 0x14)[0]):
            propagator = master
        return self.read("f", propagator + 0x4C)[0]

    def voices(self, things=None):
        """{who has a voice: its place}"""
        found = {at: self.read("I", at + 4, things)[0] for at, *_ in self.scene.propagators}
        return {at: voice for at, voice in found.items() if voice}

    def in_order(self):
        return [one for proxy, *_ in self.scene.proxies for one in self.scene.propagators
                if self.read("I", one[0] + 8)[0] == proxy]


def ticks(built, rng, scenes):
    """Each scene's one tick."""
    for scene in scenes:
        scene.hear()
    memory = calls.assembled(calls.code(SETUP, EXTRA)).ljust(calls.ROOM + calls.ROOM_SIZE - calls.DATA, b"\0")
    job = native.Job(calls.DATA, (), calls.DATA, memory, calls.FRAME, [scene.program.frame() for scene in scenes])
    return [Tick(scene, frame) for scene, (frame, _) in zip(scenes, native.Runner().run(built, job))]


def marked(built, rng):
    """What a proxy's bytes make of its sounds: the Rattle's quiet (patch 59), the left channel alone (269), a pitch (423)."""
    seeds, wrong, seen = [rng.getrandbits(64) for _ in range(500)], [], [0, 0, 0]
    everybody = lambda seed: Scene(random.Random(seed), "", MOST_PLACES, lambda rng: rng.random() < 0.8)
    plain, scenes = ([everybody(seed) for seed in seeds] for _ in range(2))
    marks = []
    for scene in scenes:
        marks.append({at: (rng.choice((0, rng.randrange(0x10000), 0xFFFF)), rng.choice((0, 1)), rng.choice((0, rng.randrange(1, 256))))
                      for at, *_ in scene.proxies})
        for at, (quiet, left, pitch) in marks[-1].items():
            scene.program.fill(at + 0x3A, struct.pack("<H", quiet))
            scene.program.fill(at + 0x8C, bytes((left, 0, 0, pitch)))
    for n, (one, other, of) in enumerate(zip(ticks(built, rng, plain), ticks(built, rng, scenes), marks)):
        say = lambda what, *numbers: wrong.append(f"  FAIL scene {n}: {what} {numbers}")
        was, now = one.voices(), other.voices()
        for at, emitter, reach, elapsed, _ in other.scene.propagators:
            proxy = other.read("I", at + 8)[0]
            quiet, left, pitch = of[proxy]
            gain, before = other.read("f", at + 0x4C)[0], one.read("f", at + 0x4C)[0]
            worked_out = elapsed >= reach and not other.read("B", at + 0x35)[0]
            expected = before * (0xFFFF - quiet) / 0xFFFF if worked_out else before
            seen[0] += worked_out and quiet > 0
            if abs(gain - expected) > NEAR:
                say("a quiet sound's gain", gain, expected)
            if at not in now or at not in was:
                continue
            bridge, source = now[at] + BRIDGE, now[at] + SOURCE
            matrix, plainly = other.read("4f", bridge + 0x30), one.read("4f", was[at] + BRIDGE + 0x30)
            if other.read("B", bridge + 8)[0] == 2 and left:
                seen[1] += 1
                plainly = plainly[0], 0.0, plainly[3], 0.0
            if any(abs(a - b) > NEAR for a, b in zip(matrix, plainly)):
                say("a matrix", matrix, plainly)
            ratio = other.read("f", source + RATIO)[0]
            seen[2] += pitch > 0
            if abs(ratio - (0.85 + 0.3 * (pitch - 1) / 254 if pitch else 1.0)) > 1e-6:
                say("a pitch", ratio, pitch)
            volume = max(0.0, min(1.0, other.read("f", emitter + 0x10)[0] * other.gain(at)))
            if abs(other.read("f", bridge + 0x2C)[0] - volume) > NEAR:
                say("a volume", other.read("f", bridge + 0x2C)[0], volume)
    return seen, wrong


def displaced(built, rng):
    """Who has a voice where there are too few: a refused sound takes that of the quietest that may be displaced, if that is
    less than half as loud (patch 96)."""
    scenes, wrong, taken = [], [], 0
    for _ in range(2000):
        scenes.append(Scene(random.Random(rng.getrandbits(64)), "", rng.randrange(1, 4), lambda rng: rng.random() < 0.8))
    for n, tick in enumerate(ticks(built, rng, scenes)):
        scene, has = tick.scene, set(tick.voices(tick.before))
        heard = [one for one in tick.in_order() if one[3] >= one[2]]
        lent = {at: tick.read("B", emitter + 0x19)[0] for at, emitter, *_ in heard}

        def loudness(one):
            at, emitter, reach, elapsed, looped = one
            _, length, (loud, step) = next(recording for sound, recording in scene.sounds if sound == emitter)
            since = (elapsed - reach) % length if looped else elapsed - reach
            own = max(0.01, min(1.0, loud[since // step])) if since < length else 0.01
            return tick.gain(at) * own

        for one in heard:
            at = one[0]
            if at in has:
                if tick.gain(at) <= 0.01 and lent[at]:
                    has.remove(at)
            elif tick.gain(at) > 0.01:
                if len(has) < scene.places:
                    has.add(at)
                    continue
                held = [other for other in heard if other[0] in has and lent[other[0]]]
                if held and loudness(quietest := min(held, key=loudness)) * 2 < loudness(one):
                    has.remove(quietest[0])
                    has.add(at)
                    taken += 1
        if set(tick.voices()) != has:
            wrong.append(f"  FAIL scene {n}: {len(has)} voices are of others than they should be")
    return taken, wrong


def alone(built, seed):
    rng = random.Random(seed)
    (quiet, left, pitched), wrong = marked(built, rng)
    taken, more = displaced(built, rng)
    return (f"alone: {quiet} quiet sounds, {left} left channels, {pitched} pitches; 2000 scenes with too few voices, "
            f"{taken} of them taken from another"), wrong + more


def places(numbers):
    return {16 + n * PLACE + at: apart for n in range(MOST_PLACES) for at, apart in numbers.items()}


UNTOLD = frozenset((
    # the volumetric sound_type 2, which the game never makes
    0x585CD, 0x585D9, 0x585E5, 0x585EE, 0x585FB, 0x58608, 0x5860C, 0x58611, 0x5863D, 0x58662, 0x5867D, 0x58684, 0x5868D, 0x58696,
    0x5869D, 0x586A4, 0x586A8, 0x586B0, 0x586DC, 0x586FD, 0x5871D,
    # the table is the same ahead and behind; the left's length is 1; what a cone and a point do to the highs: 0 more, times 1; an
    # angle's sign, of one that is never below 0; between a cone's angles or at their ends
    0x57D48, 0x57FAA, 0x57FB7, 0x57FC9, 0x57FD9, 0x582D5, 0x58353, 0x5837F, 0x583BD,
    # the room of the list of propagators, which grows
    0x5C508, 0x5C518, 0x5C51C, 0x5C775,
    # how loud all of it is together, and a sound's own loudness, which only that reads: nobody reads that
    0x5C7B6, 0x5C7B8, 0x5C7BE, 0x5C7CF, 0x5C7D5, 0x5C7EE, 0x5C820, 0x5C859, 0x5C88E, 0x5C8A0, 0x5C8A8, 0x5C8B2, 0x5C8D2, 0x5C8DF,
    0x5C8E9, 0x5C8FD, 0x5C905, 0x5C91E, 0x5C934, 0x5C976, 0x5C98C, 0x5C997, 0x5CD4A, 0x5CD5A, 0x5CD5F, 0x5CD97, 0x5CDAF,
    # whether a voice is told what it was told already
    0x5DC53, 0x5DC5A, 0x5DC7E, 0x5DC85, 0x5DCA3, 0x5DCE8, 0x5DCF3, 0x5DD1F, 0x5DD3C, 0x5DD43, 0x5DD61, 0x63395, 0x633C0, 0x63424))
GAINS = {**{of + 4 * n: NEAR for of in (BRIDGE + 0x30, SOURCE + MATRIX) for n in range(4)}, BRIDGE + 0x2C: NEAR, SOURCE + VOLUME: NEAR,
         BRIDGE + 0x1C: NEAR_FILTER, SOURCE + FILTER + 4: NEAR_FILTER}
CHECK = Check(
    kinds=((with_enough, 3), (with_few, 1)),
    # what only the loudness window of the original read, and which source voice a place has
    own={"propagator": frozenset((0x38, 0x3C, 0x40, 0x44, 0x48))},
    ported=((0x57CC0, 0x58760), (0x5C280, 0x5CB00), (0x5CD40, 0x5CDC0), (0x5DC40, 0x5DDC0), (0x63360, 0x63490)),
    entry=HEAR, told=0.99, untold=UNTOLD, setup=SETUP, extra=EXTRA,
    near={("propagator", 0x4C): NEAR, **{("pool", at): apart for at, apart in places(GAINS).items()}},
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 540, "what every voice is told, and which sounds have one, is the original's", cases=8_000, alone=alone)
