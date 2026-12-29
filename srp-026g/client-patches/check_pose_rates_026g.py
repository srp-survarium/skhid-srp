#!/usr/bin/env python3
"""Patch 563 (pose_rates): what mt_draw gets for a body's bones with the option off and at each of its levels, of the original
exe and of the built one, on this machine's CPU, without a window:

    python check_pose_rates_026g.py <original survarium.exe> [--seed <n>]

Eleven players are drawn over 230 frames of uneven length by mt_draw's own code (0x247655..0x2476F8, our two sites in it),
in any order, some in the middle of another's draw on another thread. What each holds asks six questions (0x39F7A0): the body's
picture on another thread than the one that draws it, what a bullet hits (reader 2) before and after its picture, the picture,
another object's, and the picture a second time.
The camera, the world's frame, the start and the end of a match reach our handlers as their sites call them.

The original answers all of them as they are. The built exe answers the same with the option off, and with it on for every
question but the picture, and for the picture of whoever is posed whole: the near, the one aimed at, this game's own player, the
one its camera follows, the dead and a body of no match. The same is the same bits for what a bullet hits, and what patch 560
allows a drawn bone (check_poses_026g.PICTURE) for the others. The others' pictures are compared with the rule, written here a second
time (Rule): it says which frames a body is shown of and how far between them, and the matrices are mixed of the original's of
those frames, to NEAR."""
import argparse
import math
import random
import struct
from pathlib import Path

import calls_026g as calls
import check_clip_cook_026g as cook
import check_poses_026g as poses
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_bullet_flight_026g import Thing, f32

NEAR, BODY = 1e-5, 1.8
FRAMES = 230
#: mt_draw where our two sites are, and where the check goes on after them
ASKS, ASKED = 0x247655, 0x2476F8
#: who goes where on which frame: nearer and farther, as many as three at the same level; at the end to where a level's way in
#: and its way back have other edges, some who have it already and some who have not
MOVES = {30: {"quarter": (6.0, 31.0)}, 140: {"small": (6.0, 29.0)}, 143: {"half as well": (2.6, 6.0)},
         146: {"half as well": (5.0, 13.0)}, 170: {"small": (8.0, 120.0)}, 175: {"quarter": (-9.0, 100.0)},
         205: {"near": (4.0, 10.5), "half as well": (4.0, 10.5), "half too": (6.0, 18.0), "small": (8.0, 75.0),
               "aimed at": (2.2, 40.0), "half": (2.2, 40.0)}}
#: past the heap: the players, what they are made of, the program of what happens, the answers
PLAYERS, PLAYER_SIZE = calls.BEYOND + poses.HEAP_SIZE, 0x10000
#: name, place, where the feet are (x and z, the camera at nought), what else is written in the player
WHO = (
    ("small", 2, (3.5, 14.0), {}), ("half", 4, (6.0, 30.0), {}), ("half too", 6, (-6.0, 28.0), {}),
    ("half as well", 8, (5.0, 33.0), {}), ("quarter", 10, (9.0, 110.0), {}), ("near", 12, (2.6, 6.0), {}),
    ("aimed at", 14, (0.3, 40.0), {}), ("own", 1, (6.0, 30.0), {}), ("followed", 3, (6.0, 31.0), {0xF470: "handler"}),
    ("of no match", 5, (6.0, 32.0), {0xF4E0: 0xFF000000}), ("dead", 7, (6.0, 33.0), {0x33C: 0xFF000000}))
OWN_PLACE, NOT_ASKED = 1, {"own", "followed", "of no match", "dead"}
THINGS = PLAYERS + len(WHO) * PLAYER_SIZE
THINGS_SIZE, SCRIPT_SIZE = 0x60000, 0x60000
SCRIPT = THINGS + THINGS_SIZE
OUT = SCRIPT + SCRIPT_SIZE
#: the skeleton: name, the bone it hangs on, who reads it. Matrix n is bone n + 1's
BONES = (("object_movement", None, 3), ("Root", 0, 3), ("RightHand", 1, 1), ("LeftToe", 1, 3), ("Spin", 1, 2),
         ("RightIndex1", 2, 3), ("RightIndex2", 5, 1))
MATRICES = len(BONES) - 1
PICTURE, SMALL = {n - 1 for n, (_, _, by) in enumerate(BONES) if n and by & 1}, {2, 4, 5}
QUESTIONS = ("the picture, on another thread", "what a bullet hits", "the picture", "another object", "the picture again",
             "what a bullet hits, after")
ASKED_FOR = QUESTIONS.index("the picture")
ANSWER = MATRICES * 0x40
DRAW = len(QUESTIONS) * ANSWER
UNWRITTEN = b"\xAB" * 0x40
END, CALL, DRAWS, WRITE = range(4)
bits = lambda value: struct.unpack("<I", f32(value))[0]

PROGRAM = f"""
play:                                   ; (what happens): four words each
    push ebp
    push esi
    mov esi, [esp + 12]
.next:
    mov eax, [esi]
    add esi, 16
    jmp [.does + eax * 4]
align 4
.does: dd .end, .calls, .draws, .writes
.calls:                                 ; a handler, its stack as the hooks' entries give it
    mov ebp, esp
    and esp, -16
    sub esp, 12
    push dword [esi - 8]
    call [esi - 12]
    mov esp, ebp
    jmp .next
.draws:
    push dword [esi - 8]
    push dword [esi - 12]
    call draw
    add esp, 8
    jmp .next
.writes:
    mov eax, [esi - 12]
    mov ecx, [esi - 8]
    mov [eax], ecx
    jmp .next
.end:
    pop esi
    pop ebp
    ret
draw:                                   ; (the player, where the answers go): mt_draw from where it has made room for the bones
    push ebp
    mov ebp, esp
    mov ecx, [ebp + 8]
    mov eax, [ebp + 12]
    sub esp, 0ECh
    push ebx
    push esi
    push edi
    mov ebx, ecx
    mov ecx, [ebx + 128h]
    mov [ecx + 4], eax
    mov al, [ebx + 114h]
    cmp al, {OWN_PLACE}
    sete [ebp - 1]
    mov dword [ebp - 14h], 0            ; what holds the bones knows where they go
    mov edi, {MATRICES}
    mov [ebp - 1Ch], edi
    mov esi, 1
    mov [ebp - 18h], esi
    jmp {ASKS:#x}
drawn:
    lea esp, [ebp - 0F8h]
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    pop ebp
    ret
asks:                                   ; what is held asks for the bones, its vtable's +44h: nine arguments
    push ebx
    push esi
    push edi
    push ebp
    mov esi, ecx
    mov ebp, [esi + 4]                  ; the answers
    mov ebx, [esi + 8]                  ; whose hands
    mov edi, [esp + 20]
    mov edi, [edi]                      ; the skeleton
    xor eax, eax
    xchg eax, [esi + 12]                ; somebody else is drawn meanwhile, by another thread
    test eax, eax
    jz .alone
    inc dword [thread_now]
    push dword [esi + 16]
    push eax
    call draw
    add esp, 8
    dec dword [thread_now]
.alone:
    inc dword [thread_now]              ; and somebody asks for this body's picture on another
    mov eax, 1
    mov ecx, ebx
    call .ask
    dec dword [thread_now]
    mov eax, 2
    mov ecx, ebx
    call .ask
    mov eax, [esp + 52]
    mov ecx, ebx
    call .ask
    mov eax, [esp + 52]
    mov ecx, {calls.EXTRA}
    call .ask
    mov eax, [esp + 52]
    mov ecx, ebx
    call .ask
    mov eax, 2
    mov ecx, ebx
    call .ask
    pop ebp
    pop edi
    pop esi
    pop ebx
    ret 24h
.ask:                                   ; eax who reads, ecx whose bones
    push 0
    push eax
    push ebp
    push edi
    push ecx
    mov eax, no_resolver
    mov ecx, [ebx + 0E850h]
    call {poses.PARENT_MATRICES:#x}
    add ebp, {ANSWER}
    ret
this_thread:
    mov eax, [thread_now]
    ret
option:                                 ; GetEnvironmentVariableA of ours
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, .name
    mov ecx, .end - .name
    repe cmpsb
    pop edi
    pop esi
    jne .absent
    mov edx, [esp + 8]
    mov ecx, [said]
    mov [edx], ecx
    mov eax, [said + 4]
    ret 12
.absent:
    xor eax, eax
    ret 12
.name: db 'SKHID_DISTANT_POSES', 0
.end:
align 4
thread_now: dd 7
said: dd 0, 0
no_resolver: times 8 dd 0
held: times 11h dd 0
    dd asks
"""


class Memory:
    """What the match is made of."""

    def __init__(self):
        self.at, self.made = THINGS, bytearray(OUT - calls.DATA)

    def put(self, made):
        at = self.at
        self.write(at, made)
        self.at += -(-len(made) // 16) * 16
        assert self.at <= THINGS + THINGS_SIZE
        return at

    def write(self, at, made):
        made = made if isinstance(made, (bytes, bytearray)) else struct.pack("<I", made)
        self.made[at - calls.DATA:at - calls.DATA + len(made)] = made


class Player:
    def __init__(self, clips, memory, held, model, handler, number):
        self.what, self.place, self.feet, fields = WHO[number]
        self.at, self.life, self.gun = PLAYERS + number * PLAYER_SIZE, 1000 + number, 0
        self.guns = [memory.put(Thing(0x20, _0=held, _8=self.at)) for _ in range(2)]
        states, self.resources = b"", []
        for whose, weight in ((self.at, 0.4), (self.at, 0.6), (calls.EXTRA, 1.0)):
            clip = next(clips)
            self.resources.append(memory.put(Thing(0xE0, _5C=len(clip), _D4=memory.put(bytes(0x34) + clip), _DC=1)))
            node = memory.put(Thing(0x68, _18=memory.put(Thing(0x14, _0=self.resources[-1])), _30=whose, _48=1, _58=0xFFFFFFFF))
            states += bytes(Thing(0xB0, _68=weight, _A8=node))
        self.states = memory.put(states)
        self.tree = memory.put(Thing(0x30, _0=1, _10=self.states, _20=3))
        for where, value in {0x114: self.place, 0x128: self.guns[0], 0x328: self.life, 0x33C: 0xFF0000FF, 0x43C: bits(self.feet[0]),
                             0x444: bits(self.feet[1]), 0xE850: self.tree, 0xF290: model, **fields}.items():
            memory.write(self.at + where, handler if value == "handler" else value)


class Rule:
    """What a frame shows of the bodies, by the option's level and all they were drawn with before it."""
    HEIGHTS = {1: (1 / 8, 1 / 7), 2: (1 / 14, 1 / 12), 3: (1 / 60, 1 / 50)}
    EVERY = {1: 1, 2: 2, 3: 4}

    def __init__(self, most):
        self.most, self.bodies, self.sooner, self.eye = most, {}, set(), None

    def begin(self, number, step, paused, focal):
        """Frame `number`. The bodies of the frame before are kept, and it is settled which are mixed sooner."""
        self.number, self.step, self.sooner = number, step, set()
        self.bodies = {place: body for place, body in self.bodies.items() if body["drawn"] == number - 1}
        self.eye = focal if focal and not paused and 1 <= step <= 40 else None
        for level in (2, 3) if self.eye else ():
            every = self.EVERY[level]
            even = {place: 8 * (number - body["mixed"][-1]) - body["late"] for place, body in sorted(self.bodies.items())
                    if body["level"] == level and body["late"] == 8 * (every - 1)}
            # those whose newest pose is what this frame shows: they would be mixed on the next
            next_one = [place for place, after in even.items() if after == 0]
            self.sooner |= set(next_one[:max(len(next_one) - -(-len(even) // every), 0)])

    def level(self, feet, last):
        x, z = feet
        depth, height = z, BODY * self.eye / (2 * z)
        # the middle of a body stands 0.7 m under the eye
        across = math.hypot(x, 0.7) / max(2.0, 0.05 * depth)
        if across <= (1.0 if last else 1.25):
            return 0
        fit = [level for level in range(1, self.most + 1) if self.step * self.EVERY[level] <= 80
               and height < self.HEIGHTS[level][1 if last >= level else 0]]
        return max(fit, default=0)

    def draw(self, player, now):
        """None for a body posed whole, or (the frame its small bones are of, the older pose's, the newer's, how far)."""
        body = self.bodies.get(player.place) if self.eye else None
        if not self.eye or player.what in NOT_ASKED:
            return None
        who = player.life, player.gun
        goes_on = body and body["who"] == who and 0 <= now - body["times"][-1] <= 40
        level = self.level(player.feet, body["level"] if goes_on else 0)
        if not level:
            self.bodies.pop(player.place, None)
            return None
        if not goes_on:
            body = self.bodies[player.place] = dict(who=who, late=0, mixed=[self.number], times=[now], held=self.number, at={})
        else:
            wanted = 8 * (self.EVERY[level] - 1)
            body["late"] += (wanted > body["late"]) - (wanted < body["late"])
            body["times"].append(now)
            after = 8 * (self.number - body["mixed"][-1]) - body["late"]
            if after > 0 or (after == 0 and player.place in self.sooner):
                body["mixed"].append(self.number)
        body["level"], body["drawn"], body["at"][self.number] = level, self.number, now
        late, times = body["late"], [*[body["times"][0]] * 4, *body["times"]]
        whole, rest = divmod(late, 8)
        shown = times[-1 - whole] + (times[-2 - whole] - times[-1 - whole]) * rest / 8
        newer = body["mixed"][-1]
        older = body["mixed"][-2] if len(body["mixed"]) > 1 else newer
        begins, ends = body["at"][older], body["at"][newer]
        part = 1.0 if shown >= ends else (shown - begins) / (ends - begins)
        return body["held"], older, newer, part


def story(rng, memory, players, symbols, match):
    """What happens, as the program plays it, and what each draw is of: (frame, player, where its answers are)."""
    say = [(CALL, symbols("start"), match["saved"])]
    draws, out = [], OUT
    now, focal = 5000, 1.57
    by_name = {player.what: player for player in players}
    for number in range(FRAMES):
        step, paused, seen, there = rng.choice((8, 8, 9, 7, 13, 5, 18)), 0, True, list(players)
        half, other, third = (by_name[what] for what in ("half", "half too", "half as well"))
        # each a while after the one before, when the bodies are as late as they are to be again
        if number == 40:
            focal = 6.28
        if number == 43:
            focal = 1.57
        if number == 60:
            paused = 1
        if number == 80:
            step = 41
        if number == 100:
            seen = False
        if number == 120:
            half.life += 1
            say.append((WRITE, half.at + 0x328, half.life))
        if number == 125:
            other.gun = 1
            say.append((WRITE, other.at + 0x128, other.guns[1]))
        if number == 130:
            there.remove(third)
        if number == 160:
            now += 60                                   # the clips' clock leaps, the frame does not
        for what, feet in MOVES.get(number, {}).items():
            body = by_name[what]
            body.feet = feet
            say += [(WRITE, body.at + 0x43C, bits(feet[0])), (WRITE, body.at + 0x444, bits(feet[1]))]
        now += step
        say += [(WRITE, match["clock"] + 8, step), (WRITE, match["clock"] + 0x10, paused), (WRITE, match["director"] + 0x58, bits(focal))]
        if seen:
            say.append((CALL, symbols("camera"), match["saved"]))
        say.append((CALL, symbols("frame"), match["saved"]))
        for player in there:
            say.append((WRITE, player.tree + 0x2C, now))
            say += [(WRITE, player.states + 0xB0 * state + 0x6C, bits((now - 5000) / 1000 + 0.1 * state)) for state in range(3)]
        rng.shuffle(there)
        frame = []
        while there:
            player, meanwhile = there.pop(), None
            if there and rng.random() < 0.4:
                meanwhile = there.pop()
                held = player.guns[player.gun]
                say += [(WRITE, held + 12, meanwhile.at), (WRITE, held + 16, out + DRAW)]
            say.append((DRAWS, player.at, out))
            for drawn in (player, meanwhile):
                if drawn:
                    frame.append((drawn, out))
                    out += DRAW
        draws.append(dict(number=number, step=step, paused=paused, focal=focal if seen else None, now=now, drawn=[
            (player, dict(life=player.life, gun=player.gun, feet=player.feet), at) for player, at in frame]))
    say.append((CALL, symbols("leave"), match["saved"]))
    return b"".join(struct.pack("<4I", *one, 0) for one in say) + bytes(16), draws, out - OUT


def played(seed, exe, symbols, level):
    """The answers of every draw."""
    rng, memory = random.Random(seed), Memory()
    parents = [parent for _, parent, _ in BONES]
    names = [memory.put(name.encode() + b"\0") for name, _, _ in BONES]
    skeleton = memory.put(bytes(0x110 + 0x1C * len(BONES)))
    bone = lambda n: skeleton + 0x110 + 0x1C * n
    memory.write(skeleton, Thing(0x110, _108=len(BONES)))
    for n, (_, parent, readers) in enumerate(BONES):
        children = [at for at, on in enumerate(parents) if on == n]
        first, end = (bone(children[0]), bone(children[-1] + 1)) if children else (0, 0)
        memory.write(bone(n), struct.pack("<7I", names[n], bone(parent) if n else 0, first, end, 0xFFFFFFFF, max(n - 1, 0), readers))
    program = calls.code(poses.CHECK.setup + f"""
    mov dword [{calls.THREAD_ID:#x}], this_thread
    mov dword [{calls.ENVIRONMENT:#x}], option
    mov dword [said], {int.from_bytes(level.encode(), 'little'):#x}
    mov dword [said + 4], {len(level)}
""", PROGRAM + laid.heap(calls.BEYOND, poses.HEAP_SIZE) + """
align 4
places: dd play, held, drawn
""")
    made = calls.assembled(program)
    assert len(made) <= calls.FRAME - calls.DATA
    play, held, drawn = struct.unpack("<3I", made[-12:])
    memory.write(calls.DATA, made)
    model = memory.put(Thing(0x120, _10C=skeleton))
    director = memory.put(Thing(0x84, _2C=1.0, _38=1.6, _58=1.57))
    clock = memory.put(Thing(0x14, _8=8))
    registers = memory.put(Thing(36, _8=clock, _10=0, _14=director))
    match = dict(clock=clock, director=director, saved=memory.put(Thing(8, _0=registers, _4=memory.put(bytes(128)))))
    handler = memory.put(bytes(0x400))
    called, clips = [f"bone {n}".encode() for n in range(MATRICES)], []
    for _ in range(3 * len(WHO)):
        curves = poses.curves(rng, MATRICES, 0.0, 120.0)
        clips.append((cook.file(0, curves)[0], cook.largest(curves), called))
    clips = iter(cook.cooked(exe, clips))
    players = [Player(clips, memory, held, model, handler, number) for number in range(len(WHO))]
    script, frames, size = story(rng, memory, players, symbols, match)
    assert len(script) <= SCRIPT_SIZE
    memory.write(SCRIPT, script)
    one = calls.Program("a match")
    one.call(play, SCRIPT)
    memory.write(calls.FRAME, one.frame())
    exe, at = bytearray(exe), patch.file_offset(ASKED)
    exe[at:at + 5] = b"\xE9" + struct.pack("<i", drawn - ASKED - 5)
    out = b"\xAB" * size
    [(answers, left)] = native.Runner().run(bytes(exe), native.Job(calls.DATA, (), calls.DATA, bytes(memory.made) + out, OUT, [out]))
    assert native.keeps(left, 0), "the registers"
    return frames, answers


def turn(matrix):
    """The quaternion of a turn's nine numbers, to its sign."""
    (a, b, c), (d, e, f), (g, h, i) = matrix
    # each number squared four times and one more, by the diagonal
    fours = (1 + a - e - i, 1 - a + e - i, 1 - a - e + i, 1 + a + e + i)
    most = max(range(4), key=fours.__getitem__)
    s = math.sqrt(fours[most])
    rows = ((s * s, b + d, g + c, h - f), (b + d, s * s, f + h, c - g), (g + c, f + h, s * s, d - b), (h - f, c - g, d - b, s * s))
    return [value / (2 * s) for value in rows[most]]


def between(older, newer, part):
    """The matrix `part` of the way: places in a straight line, turns the short way round."""
    a, b = (struct.unpack("<16f", one) for one in (older, newer))
    p, q = (turn([one[0:3], one[4:7], one[8:11]]) for one in (a, b))
    side = part if sum(x * y for x, y in zip(p, q)) >= 0 else -part
    mixed = [x * (1 - part) + y * side for x, y in zip(p, q)]
    size = math.sqrt(sum(x * x for x in mixed))
    x, y, z, w = (value / size for value in mixed)
    return (1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y), 0,
            2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x), 0,
            2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y), 0,
            *(a[n] + (b[n] - a[n]) * part for n in (12, 13, 14)), 1)


def compare(frames, original, built, most):
    """How many pictures were of the rule, and how many of those were neither of their two poses."""
    rule, exact, ruled, mixed, worst, levels = Rule(most), {}, 0, 0, 0.0, set()
    answer = lambda answers, at, question: answers[at - OUT + question * ANSWER:at - OUT + (question + 1) * ANSWER]
    bone = lambda pose, n: pose[n * 0x40:(n + 1) * 0x40]
    apart = lambda one, other: max(abs(x - y) for x, y in zip(struct.unpack("<16f", one), other))
    # a drawn bone; one that nobody wrote is nobody's in both
    drawn = lambda ours, theirs: ours == theirs or UNWRITTEN not in (ours, theirs) \
        and apart(ours, struct.unpack("<16f", theirs)) <= poses.PICTURE
    drawn_all = lambda ours, theirs: all(drawn(bone(ours, n), bone(theirs, n)) for n in range(MATRICES))
    for frame in frames:
        rule.begin(frame["number"], frame["step"], frame["paused"], frame["focal"])
        for player, was, at in frame["drawn"]:
            what = f"frame {frame['number']}, {player.what}"
            for question, name in enumerate(QUESTIONS):
                if name != "the picture":
                    same = bytes.__eq__ if name.startswith("what a bullet hits") else drawn_all
                    assert same(answer(built, at, question), answer(original, at, question)), f"{what}: {name}"
            picture, whole = answer(built, at, ASKED_FOR), answer(original, at, ASKED_FOR)
            assert {n for n in range(MATRICES) if bone(whole, n) != UNWRITTEN} == PICTURE
            exact[player.place, frame["number"]] = whole
            player.life, player.gun, player.feet = was["life"], was["gun"], was["feet"]
            shows = most and rule.draw(player, frame["now"])
            if not shows:
                assert drawn_all(picture, whole), f"{what}: the picture"
                continue
            held, older, newer, part = shows
            ruled += 1
            levels.add(rule.bodies[player.place]["level"])
            for n in range(MATRICES):
                of = lambda number: bone(exact[player.place, number], n)
                if n not in PICTURE:
                    assert bone(picture, n) == UNWRITTEN, f"{what}: bone {n} is written"
                elif n in SMALL:
                    assert drawn(bone(picture, n), of(held)), f"{what}: small bone {n}"
                elif part == 1.0:
                    assert drawn(bone(picture, n), of(newer)), f"{what}: bone {n}"
                else:
                    mixed += 1
                    off = apart(bone(picture, n), between(of(older), of(newer), part))
                    worst = max(worst, off)
                    assert off <= NEAR, f"{what}: bone {n}, {part:.3f} between frames {older} and {newer}, is {off:.2g} off"
    assert levels == set(range(1, most + 1)), levels
    return ruled, mixed, worst


def exercise(original, built, symbols, seed=563):
    """All levels, of a built exe and where its arena's functions are."""
    names = lambda name: symbols[f"hook_pose_rates_on_{name}"]
    # the original has none of our handlers: its own `ret` at 0x2478BB stands for them
    frames, theirs = played(seed, original, lambda name: 0x2478BB, "off")
    for level in ("off", "1", "2", "3"):
        _, ours = played(seed, built, names, level)
        ruled, mixed, worst = compare(frames, theirs, ours, 0 if level == "off" else int(level))
        draws = sum(len(frame["drawn"]) for frame in frames)
        print(f"distant poses {level}: {draws} draws, {ruled} pictures by the rule and the others the original's; {mixed} bones "
              f"between two poses, {worst:.1g} off at the most")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--seed", type=int, default=563)
    args = parser.parse_args()
    stock = args.original.read_bytes()
    section, late_join = (Path(f).read_bytes() for f in (patch.default_bin("section"), patch.late_join_bin()))
    exercise(stock, patch.build(stock, "section", section, None, late_join)[0], patch.BUILT_ARENA[0].symbols, args.seed)
