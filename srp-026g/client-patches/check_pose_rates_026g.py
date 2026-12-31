#!/usr/bin/env python3
"""Patch 563 (pose_rates): what mt_draw gets for a body's bones with the option off and at each of its levels, of the original
exe and of the built one, on this machine's CPU, without a window:

    python check_pose_rates_026g.py <original survarium.exe> [--seed <n>]

Eleven players are drawn over 230 frames of uneven length by mt_draw's own code (0x247655..0x2476F8, our two sites in it),
in any order, some in the middle of another's draw on another thread. What each holds asks six questions (0x39F7A0): the body's
picture on another thread than the one that draws it, what a bullet hits (reader 2) before and after its picture, the picture,
another object's, and the picture a second time.
The camera, the world's frame, the start and the end of a match reach our handlers as their sites call them.

Six of the players hold a gun, and two something without places for fingers. Of those the picture is asked for as the game does it,
by all of update_bones_matrices (0x2FF600): the gun's bones, the body's, the hands put on the gun and the fingers around it, all of
them joined; and so is, besides, what a bullet hits (reader 2) and what both read (reader 3). The bones are the game's human
skeleton as far as the hands go, in poses its clips give (held_guns_026g.py), and what the fingers do changes all the time: they
are at one of the gun's four sets, do as the clips say, and are on their way between any two of those, from rest or from the
middle of another way.

The original answers all of them as they are. The built exe answers the same with the option off, and with it on for every
question but the picture, and for the picture of whoever is posed whole: the near, the one aimed at, this game's own player, the
one its camera follows, the dead and a body of no match. The same is the same bits for what a bullet hits, and what patch 560
allows a drawn bone (check_poses_026g.PICTURE) for the others. The others' pictures are compared with the rule, written here a second
time (Rule): it says which frames a body is shown of and how far between them, and the matrices are mixed of the original's of
those frames, to NEAR.

Whatever the option says, the bones an arm has on a gun are what patch 570 allows (check_hand_ik_026g.NEAR), and every finger at a
set has the original's very bits, though nobody mixed its clips. One between two sets, or on its way from or to what the clips say,
is within FINGERS of it. Of a body with less, a finger that has to do with its clips is mixed with the body and shown of the same
frames, and of the frame it left the gun on when that lies between two mixes; its hands are where its gun leads them."""
import argparse
import math
import random
import struct
import zlib
from pathlib import Path

import calls_026g as calls
import check_clip_cook_026g as cook
import check_finger_ik_026g as finger_ik
import check_hand_ik_026g as hand_ik
import check_poses_026g as poses
import held_guns_026g as held
import laid_world_026g as laid
import native_run_026g as native
import patch_026g as patch
from check_bullet_flight_026g import Thing, f32

NEAR, BODY = 1e-5, 1.8
#: how far a finger may be that is on its way; and a drawn bone against the object, behind an arm on a gun and elsewhere
FINGERS, BEHIND_AN_ARM, JOINED = 3e-5, 4e-3, 5e-5
#: how far a hand may be from where its gun leads it
ON_THE_GUN = 2e-4
FRAMES = 230
#: how long a clip is: what is played of it stays within it
CLIP_FRAMES = 120.0
#: mt_draw where our two sites are, and where the check goes on after them
ASKS, ASKED = 0x247655, 0x2476F8
#: update_bones_matrices, which what is held asks for its user's bones
UPDATE = 0x2FF600
#: who goes where on which frame: nearer and farther, as many as three at the same level; at the end to where a level's way in
#: and its way back have other edges, some who have it already and some who have not
MOVES = {30: {"quarter": (6.0, 31.0)}, 140: {"small": (6.0, 29.0)}, 143: {"half as well": (2.6, 6.0)},
         146: {"half as well": (5.0, 13.0)}, 170: {"small": (8.0, 120.0)}, 175: {"quarter": (-9.0, 100.0)},
         205: {"near": (4.0, 10.5), "half as well": (4.0, 10.5), "half too": (6.0, 18.0), "small": (8.0, 75.0),
               "aimed at": (2.2, 40.0), "half": (2.2, 40.0)}}
#: past the heap: the players, what they are made of, the program of what happens, the answers
PLAYERS, PLAYER_SIZE = calls.BEYOND + poses.HEAP_SIZE, 0x10000
#: name, place, where the feet are (x and z, the camera at nought), what else is written in the player, and what they hold: a
#: gun, a thing hands go to but no fingers (portable_interactive_object), or nothing that asks for anybody's bones by itself
GUN, THING = 0xA04C34, 0xA0B3C4
WHO = (
    ("small", 2, (3.5, 14.0), {}, GUN), ("half", 4, (6.0, 30.0), {}, GUN), ("half too", 6, (-6.0, 28.0), {}, None),
    ("half as well", 8, (5.0, 33.0), {}, THING), ("quarter", 10, (9.0, 110.0), {}, GUN), ("near", 12, (2.6, 6.0), {}, GUN),
    ("aimed at", 14, (0.3, 40.0), {}, None), ("own", 1, (6.0, 30.0), {}, GUN),
    ("followed", 3, (6.0, 31.0), {0xF470: "handler"}, THING), ("of no match", 5, (6.0, 32.0), {0xF4E0: 0xFF000000}, None),
    ("dead", 7, (6.0, 33.0), {0x33C: 0xFF000000}, GUN))
OWN_PLACE, NOT_ASKED = 1, {"own", "followed", "of no match", "dead"}
THINGS = PLAYERS + len(WHO) * PLAYER_SIZE
THINGS_SIZE, SCRIPT_SIZE = 0x200000, 0xC0000
SCRIPT = THINGS + THINGS_SIZE
OUT = SCRIPT + SCRIPT_SIZE


def bones(parents, readers):
    """A skeleton: name, the bone it hangs on, who reads it; the children of a bone side by side."""
    names = [name for name, parent in parents.items() if parent is None]
    for name in names:
        names += [child for child, parent in parents.items() if parent == name]
    return tuple((name, names.index(parents[name]) if parents[name] else None, readers.get(name, 3)) for name in names)


#: the body's, and a gun's. Matrix n is bone n + 1's
BONES = bones({**held.PARENTS, "LeftToe": "Root", "Hit": "Chest"},
              {"Hit": 2, "RightHand": 1, "LeftIndex3": 1, "LeftThumb1": 1})
GUN_BONES = bones({"object_movement": None, "zatvor": "object_movement", "left_hand_cont": "object_movement",
                   "right_hand_cont": "object_movement"}, {})
NUMBER = {name: n - 1 for n, (name, _, _) in enumerate(BONES)}
MATRICES = len(BONES) - 1
PICTURE = {n - 1 for n, (_, _, by) in enumerate(BONES) if n and by & 1}
SIDES = finger_ik.SIDES
#: the joints of a hand's fingers, in the corrector's order, and the hand and joint a matrix is of
FINGERS_OF = [[NUMBER[side + joint] for joint in held.JOINTS] for side in SIDES]
JOINT = {n: (side, at) for side in (0, 1) for at, n in enumerate(FINGERS_OF[side])}
TOE, WEAPON = NUMBER["LeftToe"], NUMBER["Weapon"]
ARMS = {NUMBER[side + part] for side in SIDES for part in ("Arm", "ForeArm", "Hand")}
QUESTIONS = ("the picture, on another thread", "what a bullet hits", "the picture", "another object", "the picture again",
             "what a bullet hits, after",
             # of who holds something: the picture's bones and the gun's against their objects, and the others who read
             "the picture, joined", "the gun", "what a bullet hits, joined", "what both read")
ASKED_FOR = QUESTIONS.index("the picture")
JOINED_AT, GUN_AT, HIT_AT, BOTH_AT = (QUESTIONS.index(name) for name in QUESTIONS[6:])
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
keep:                                   ; (what listens, the bones, how many): between the fingers and the joining (0x2FF8DB)
    push esi
    push edi
    mov esi, [esp + 16]
    mov ecx, [esp + 20]
    shl ecx, 4
    mov edi, [seen_at]
    rep movsd
    pop edi
    pop esi
    ret
nobody:                                 ; no gun with sights, its vtable's +70h
    xor eax, eax
    ret
prepare:                                ; (what they are to their gun, their skeleton, the gun's): who holds it takes it up
    push ebx
    push esi
    push edi
    mov ebx, [esp + 16]
    mov esi, [ebx]
    lea ecx, [esi + 200h]
    call {hand_ik.MADE:#x}
    lea ecx, [esi + 200h + {hand_ik.HAND}]
    call {hand_ik.MADE:#x}
    lea edi, [esi + 200h]
    mov eax, [ebx + 4]
    call {hand_ik.USER:#x}
    push dword [ebx + 8]
    call {hand_ik.GUN:#x}
    cmp dword [esi], {GUN:#x}
    jne .no_fingers
    push dword [ebx + 4]
    lea eax, [esi + {finger_ik.CORRECTOR}]
    push eax
    call {finger_ik.USER:#x}
.no_fingers:
    pop edi
    pop esi
    pop ebx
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
    cmp dword [esi + 20], 0
    je .by_itself
    mov ecx, ebp
    lea edx, [ebp + {(JOINED_AT - ASKED_FOR) * ANSWER}]
    lea edi, [ebp + {(GUN_AT - ASKED_FOR) * ANSWER}]
    call .whole
    add ebp, {ANSWER}
    jmp .asked
.by_itself:
    mov ecx, ebx
    call .ask
.asked:
    mov eax, [esp + 52]
    mov ecx, {calls.EXTRA}
    call .ask
    mov eax, [esp + 52]
    mov ecx, ebx
    call .ask
    mov eax, 2
    mov ecx, ebx
    call .ask
    cmp dword [esi + 20], 0
    je .told
    mov eax, 2
    mov ecx, waste
    lea edx, [ebp + {(HIT_AT - JOINED_AT) * ANSWER}]
    mov edi, waste
    call .whole
    mov eax, 3
    lea ecx, [ebp + {(BOTH_AT - JOINED_AT) * ANSWER}]
    mov edx, waste
    mov edi, waste_of_a_gun
    call .whole
.told:
    pop ebp
    pop edi
    pop esi
    pop ebx
    ret 24h
.whole:                                 ; eax who reads, ecx where they go against their parents, edx joined, edi the gun's
    mov [seen_at], ecx
    push eax
    push seen
    push no_resolver
    push nowhere
    lea ecx, [ebx + 750h]
    push ecx
    push esi                            ; the gun, which the clips have by its own number
    push {len(GUN_BONES) - 1}
    push edi
    mov ecx, [esi + 20]
    push dword [ecx + 200h + 680h]
    push {MATRICES}
    push edx
    push user_skeleton
    call {UPDATE:#x}
    mov edi, [user_skeleton]
    ret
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
nowhere: times 16 dd 0
held: times 11h dd 0
    dd asks
    times 10 dd 0
    dd nobody
user_skeleton: dd 0
seen: dd seen_by + 1, 0
seen_at: dd 0
seen_by: dd 0, keep
waste_of_a_gun: times {(len(GUN_BONES) - 1) * 16} dd 0
waste: times {MATRICES * 16} dd 0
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

    def skeleton(self, bones):
        """One of the game's, of (name, the bone it hangs on, who reads it)."""
        names = [self.put(name.encode() + b"\0") for name, _, _ in bones]
        at = self.put(bytes(0x110 + 0x1C * len(bones)))
        bone = lambda n: at + 0x110 + 0x1C * n
        self.write(at, Thing(0x110, _108=len(bones)))
        for n, ((_, parent, readers), track) in enumerate(zip(bones, tracks(bones))):
            children = [child for child, (_, on, _) in enumerate(bones) if on == n]
            first, end = (bone(children[0]), bone(children[-1] + 1)) if children else (0, 0)
            self.write(bone(n), struct.pack("<7I", names[n], bone(parent) if n else 0, first, end, 0xFFFFFFFF, track, readers))
        return at

    def write(self, at, made):
        made = made if isinstance(made, (bytes, bytearray)) else struct.pack("<I", made)
        self.made[at - calls.DATA:at - calls.DATA + len(made)] = made


def tracks(bones):
    """Which of a clip's tracks each bone has: its place among all of them by their names' checksums (0x3ACFB0)."""
    names = [name.encode() for name, _, _ in bones]
    in_order = sorted(range(len(names)), key=lambda n: (zlib.crc32(names[n]), names[n]))
    return [in_order.index(n) for n in range(len(names))]


def moves(rng, place, turn, spread):
    """What a clip has for a bone that is about there."""
    of = [(value, spread / 10) for value in place] + [(value, spread) for value in turn] + [(1.0, 0.1)] * 3
    return [poses.curve(rng, 0.0, CLIP_FRAMES, *one) for one in of]


def clip(rng, made):
    """A clip's file of what it has for each bone, the bones in any order, room for what it becomes and the bones' names, as an
    exe is given it to cook."""
    names = rng.sample(list(made), len(made))
    curves = [curve for name in names for curve in made[name]]
    return cook.file(1, curves)[0], cook.largest(curves), [name.encode() for name in names]


def body_clip(rng):
    """One of the game's moments of a body, moving about."""
    hip, gun, angles = rng.choice(held.POSES)
    turns, places = dict(zip(held.BONES[1:], angles)), {**held.PLACES, "Hip": hip, "Weapon": gun}
    return clip(rng, {name: moves(rng, places.get(name, (0.04, 0, 0)), turns.get(name) or held.near(rng, (0, 0, -0.4), 0.6), 0.15)
                      for name, _, _ in BONES})


def gun_clip(rng):
    places = held.GUNS[0]
    leads = {f"{side.lower()}_hand_cont": places[f"{side}Hand_idle"] for side in SIDES}
    return clip(rng, {name: moves(rng, *leads.get(name, ((0, 0.02, 0.1), (0, 0, 0))), 0.1) for name, _, _ in GUN_BONES})


class Grip:
    """What one is to what they hold (portable_interactive_object), and what the fingers do of who holds a gun."""
    SIZE = finger_ik.CORRECTOR + 0x2620

    def __init__(self, rng, memory, player, holds):
        made = bytearray(Thing(self.SIZE, _0=holds, _1F8=player))
        self.sets, self.hands = [], [[0, finger_ik.OWN, 0, 0] for _ in SIDES] if holds == GUN else None
        if not self.hands:
            # a thing ends where a gun has its corrector: behind it is anything
            made[finger_ik.CORRECTOR:] = b"\xAB" * (self.SIZE - finger_ik.CORRECTOR)
        for side in (0, 1) if self.hands else ():
            at = finger_ik.CORRECTOR + side * finger_ik.HAND
            struct.pack_into("<4I", made, at + finger_ik.KEPT, 0, 0, *self.hands[side][:2])
            self.sets.append([])
            for grip in range(4):
                turns = [held.turned(held.near(rng, (0, 0, -0.5), 1.0)) for _ in held.JOINTS]
                self.sets[side].append([held.matrix(turn, held.near(rng, (0.04, 0, 0), 0.02)) for turn in turns])
                struct.pack_into(f"<{finger_ik.SET}s", made, at + grip * finger_ik.SET, b"".join(self.sets[side][-1]))
        self.at = memory.put(made)

    def change(self, rng, now):
        """What is written when somebody tells the fingers something else (set_target 0x390B50): now and then, since the frame
        before."""
        for side, hand in enumerate(self.hands or ()):
            if rng.random() < 0.03:
                to = rng.choice([to for to in (0, 0, 1, 2, 3, finger_ik.OWN, finger_ik.OWN) if to != hand[0]])
                takes = rng.choice((100, 300))
                hand[:] = to, hand[0], now - rng.randrange(8) + takes, takes
                at = self.at + finger_ik.CORRECTOR + side * finger_ik.HAND + finger_ik.KEPT
                yield from ((WRITE, at + 4 * n, value) for n, value in enumerate((*hand[2:], *hand[:2])))

    def stages(self, now):
        """Of each hand: a set, None for what the clips say, or the two it is between and how far."""
        if not self.hands:
            return None
        out = []
        for side, (to, before, ends, takes) in enumerate(self.hands):
            sets = [*self.sets[side], None]
            left = ends - now
            out.append((sets[before], sets[to], soft(takes - left, takes)) if 0 < left <= takes else (sets[to],))
        return out


def soft(into, takes, edge=0.005):
    """How much of a change is behind: slow, fast, slow."""
    half = takes / 2000
    power = (into / 1000 - half) * -math.log(1 / edge + 1) / half
    return min(max((2 * edge + 1) / (math.exp(power) + 1) - edge, 0.0), 1.0)


def by_the_clips(stage):
    """Whether what the clips have for the fingers is of any use."""
    return None in stage[:2]


class Player:
    def __init__(self, rng, clips, memory, item, model, handler, number):
        self.what, self.place, self.feet, fields, holds = WHO[number]
        self.at, self.life, self.gun = PLAYERS + number * PLAYER_SIZE, 1000 + number, 0
        self.grips = [Grip(rng, memory, self.at, holds) for _ in range(2)] if holds else None
        grips = [grip.at for grip in self.grips or ()] or (0, 0)
        self.guns = [memory.put(Thing(0x20, _0=item, _8=self.at, _14=grip)) for grip in grips]
        states, self.resources = b"", []
        self.playing = [(self.at, 0.4), (self.at, 0.6), (calls.EXTRA, 1.0), *((gun, 1.0) for gun in self.guns)]
        for whose, weight in self.playing:
            clip = next(clips)
            self.resources.append(memory.put(Thing(0xE0, _5C=len(clip), _D4=memory.put(bytes(0x34) + clip), _DC=1)))
            node = memory.put(Thing(0x68, _18=memory.put(Thing(0x14, _0=self.resources[-1])), _30=whose, _48=1, _58=0xFFFFFFFF))
            states += bytes(Thing(0xB0, _68=weight, _A8=node))
        self.states = memory.put(states)
        self.tree = memory.put(Thing(0x30, _0=1, _10=self.states, _20=len(self.playing)))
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

    def draw(self, player, now, stages):
        """None for a body posed whole, or (the frame its small bones are of, the older pose's, the newer's, how far, and of each
        hand's fingers that have to do with the clips the same two)."""
        body = self.bodies.get(player.place) if self.eye else None
        if not self.eye or player.what in NOT_ASKED:
            return None
        who = player.life, player.gun
        # on which frame each hand's fingers are mixed, if they are
        mixed = lambda: [self.number if stages and by_the_clips(stage) else None for stage in stages or (None, None)]
        goes_on = body and body["who"] == who and 0 <= now - body["times"][-1] <= 40
        level = self.level(player.feet, body["level"] if goes_on else 0)
        if not level:
            self.bodies.pop(player.place, None)
            return None
        if not goes_on:
            body = self.bodies[player.place] = dict(who=who, late=0, mixed=[self.number], times=[now], held=self.number, at={},
                                                    fingers=[mixed()])
        else:
            wanted = 8 * (self.EVERY[level] - 1)
            body["late"] += (wanted > body["late"]) - (wanted < body["late"])
            body["times"].append(now)
            after = 8 * (self.number - body["mixed"][-1]) - body["late"]
            if after > 0 or (after == 0 and player.place in self.sooner):
                body["mixed"].append(self.number)
                body["fingers"].append(mixed())
            newest = body["fingers"][-1]
            newest[:] = [one if one is not None else other for one, other in zip(newest, mixed())]
        body["level"], body["drawn"], body["at"][self.number] = level, self.number, now
        late, times = body["late"], [*[body["times"][0]] * 4, *body["times"]]
        whole, rest = divmod(late, 8)
        shown = times[-1 - whole] + (times[-2 - whole] - times[-1 - whole]) * rest / 8
        newer = body["mixed"][-1]
        older = body["mixed"][-2] if len(body["mixed"]) > 1 else newer
        begins, ends = body["at"][older], body["at"][newer]
        part = 1.0 if shown >= ends else (shown - begins) / (ends - begins)
        fingers = [(before, after) for before, after in zip(body["fingers"][-2 if older != newer else -1], body["fingers"][-1])]
        return body["held"], older, newer, part, fingers


def story(rng, memory, players, symbols, match):
    """What happens, as the program plays it, and what each draw is of: (frame, player, where its answers are)."""
    say = [(CALL, symbols("start"), match["saved"])]
    say += [(CALL, match["prepare"], memory.put(struct.pack("<3I", grip.at, match["skeleton"], match["gun_skeleton"])))
            for player in players for grip in player.grips or ()]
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
        if number == 127:
            changes = by_name["quarter"]
            changes.gun = 1
            say.append((WRITE, changes.at + 0x128, changes.guns[1]))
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
            say += [(WRITE, player.tree + 0x2C, now), (WRITE, player.at + 0x324, now)]
            say += [(WRITE, player.states + 0xB0 * state + 0x6C, bits((now - 5000) / 1000 + 0.1 * state))
                    for state in range(len(player.playing))]
            for grip in player.grips or ():
                say += grip.change(rng, now) if number > 12 else ()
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
            (player, dict(life=player.life, gun=player.gun, feet=player.feet), player.grips and player.grips[player.gun].stages(now), at)
            for player, at in frame]))
    say.append((CALL, symbols("leave"), match["saved"]))
    return b"".join(struct.pack("<4I", *one, 0) for one in say) + bytes(16), draws, out - OUT


def played(seed, exe, symbols, level):
    """The answers of every draw."""
    rng, memory = random.Random(seed), Memory()
    skeleton, gun_skeleton = memory.skeleton(BONES), memory.skeleton(GUN_BONES)
    program = calls.code(poses.CHECK.setup + f"""
    mov dword [{calls.THREAD_ID:#x}], this_thread
    mov dword [{calls.ENVIRONMENT:#x}], option
    mov dword [said], {int.from_bytes(level.encode(), 'little'):#x}
    mov dword [said + 4], {len(level)}
    mov dword [user_skeleton], {skeleton:#x}
""", PROGRAM + laid.heap(calls.BEYOND, poses.HEAP_SIZE) + """
align 4
places: dd play, held, drawn, prepare
""")
    made = calls.assembled(program)
    assert len(made) <= calls.FRAME - calls.DATA
    play, item, drawn, prepare = struct.unpack("<4I", made[-16:])
    memory.write(calls.DATA, made)
    model = memory.put(Thing(0x120, _10C=skeleton))
    director = memory.put(Thing(0x84, _2C=1.0, _38=1.6, _58=1.57))
    clock = memory.put(Thing(0x14, _8=8))
    registers = memory.put(Thing(36, _8=clock, _10=0, _14=director))
    match = dict(clock=clock, director=director, prepare=prepare, skeleton=skeleton, gun_skeleton=gun_skeleton,
                 saved=memory.put(Thing(8, _0=registers, _4=memory.put(bytes(128)))))
    handler = memory.put(bytes(0x400))
    # as many of each as a player has playing
    clips = [made(rng) for _ in WHO for made in (body_clip, body_clip, body_clip, gun_clip, gun_clip)]
    clips = iter(cook.cooked(exe, clips))
    players = [Player(rng, clips, memory, item, model, handler, number) for number in range(len(WHO))]
    script, frames, size = story(rng, memory, players, symbols, match)
    assert len(script) <= SCRIPT_SIZE
    memory.write(SCRIPT, script)
    one = calls.Program("a match")
    one.call(play, SCRIPT)
    memory.write(calls.FRAME, one.frame())
    exe, at = bytearray(exe), patch.file_offset(ASKED)
    exe[at:at + 5] = b"\xE9" + struct.pack("<i", drawn - ASKED - 5)
    # whose view it is hangs on more of a game than is here: nobody's
    at = patch.file_offset(finger_ik.FIRST_VIEW)
    exe[at:at + 3] = b"\x31\xC0\xC3"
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


def rows(matrix):
    return [struct.unpack_from("<4f", matrix, 16 * row) for row in range(4)]


def joined(one, other):
    """One and then the other."""
    return [sum(row[k] * other[k][j] for k in range(4)) for row in one for j in range(4)]


def half_round(matrix):
    """A bone turned half round about its own y, as update_bones_matrices has the gun's (0x2FF731)."""
    i, j, k, place = rows(matrix)
    return [*(-x for x in i), *j, *(-x for x in k), *place]


def on_the_way(before, after, part):
    """Fingers' matrix `part` of the way: places in a straight line, turns along the arc between them, the short way."""
    a, b = (struct.unpack("<16f", one) for one in (before, after))
    p, q = (turn([one[0:3], one[4:7], one[8:11]]) for one in (a, b))
    cosine = sum(x * y for x, y in zip(p, q))
    angle, side = math.acos(min(abs(cosine), 1.0)), math.copysign(1, cosine)
    first, second = (math.sin((1 - part) * angle) / math.sin(angle), math.sin(part * angle) / math.sin(angle)) if angle > 1e-3 \
        else (1 - part, part)
    x, y, z, w = (one * first + other * second * side for one, other in zip(p, q))
    return (1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y), 0,
            2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x), 0,
            2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y), 0,
            *(a[n] + (b[n] - a[n]) * part for n in (12, 13, 14)), 1)


class Worst(dict):
    """Of each kind of number how far the built exe's were from what they had to be, and how many there were."""

    def near(self, kind, bound, ours, theirs, what):
        off = max(abs(x - y) for x, y in zip(ours if isinstance(ours, (list, tuple)) else struct.unpack("<16f", ours), theirs))
        assert off <= bound, f"{what}: {off:.2g} off, more than {bound:g}"
        worst, count = self.get(kind, (0.0, 0))
        self[kind] = max(worst, off), count + 1

    def bits(self, kind, ours, theirs, what):
        assert ours == theirs, f"{what}: not the same bits"
        self[kind] = 0.0, self.get(kind, (0.0, 0))[1] + 1


def of_a_holder(worst, stages, original, built, picture, what):
    """The bones of who holds something, as its corrector leaves them: `original` and `built` give a matrix of a question.
    `picture`: whether the clips were mixed for the picture alone."""
    asked = ASKED_FOR if picture else BOTH_AT
    for n in range(MATRICES):
        ours, theirs, of = built(asked, n), original(asked, n), f"{what}: {BONES[n + 1][0]}"
        floats = struct.unpack("<16f", theirs)
        if n in JOINT and stages and None not in stages[JOINT[n][0]]:
            if len(stages[JOINT[n][0]]) == 1:
                worst.bits("fingers on the gun", ours, theirs, of)
            else:
                worst.near("fingers from one set to another", FINGERS, ours, floats, of)
        elif n in JOINT and stages and len(stages[JOINT[n][0]]) > 1:
            worst.near("fingers from or to the clips'", FINGERS, ours, floats, of)
        elif n in ARMS:
            worst.near("arms on the gun", hand_ik.NEAR, ours, floats, of)
        elif not picture:
            worst.bits("bones for both", ours, theirs, of)
        elif UNWRITTEN in (ours, theirs):
            assert ours == theirs, f"{of} is written"
        else:
            worst.near("fingers as the clips say" if n in JOINT else "bones", poses.PICTURE, ours, floats, of)


def compare(frames, original, built, most):
    """How many pictures were of the rule, how many bones of those were neither of their two poses, and how far off all were."""
    rule, exact, ruled, mixed, worst, levels = Rule(most), {}, 0, 0, Worst(), set()
    answer = lambda answers, at, question: answers[at - OUT + question * ANSWER:at - OUT + (question + 1) * ANSWER]
    bone = lambda pose, n: pose[n * 0x40:(n + 1) * 0x40]
    apart = lambda one, other: max(abs(x - y) for x, y in zip(struct.unpack("<16f", one), other))
    # a drawn bone; one that nobody wrote is nobody's in both
    drawn = lambda ours, theirs: ours == theirs or UNWRITTEN not in (ours, theirs) \
        and apart(ours, struct.unpack("<16f", theirs)) <= poses.PICTURE
    drawn_all = lambda ours, theirs: all(drawn(bone(ours, n), bone(theirs, n)) for n in range(MATRICES))
    for frame in frames:
        rule.begin(frame["number"], frame["step"], frame["paused"], frame["focal"])
        for player, was, stages, at in frame["drawn"]:
            what = f"frame {frame['number']}, {player.what}"
            for question, name in enumerate(QUESTIONS):
                if question not in (ASKED_FOR, JOINED_AT, BOTH_AT):
                    same = bytes.__eq__ if name.startswith("what a bullet hits") or question == GUN_AT else drawn_all
                    assert same(answer(built, at, question), answer(original, at, question)), f"{what}: {name}"
            picture, whole = answer(built, at, ASKED_FOR), answer(original, at, ASKED_FOR)
            of_question = lambda answers: lambda question, n: bone(answer(answers, at, question), n)
            assert {n for n in range(MATRICES) if bone(whole, n) != UNWRITTEN} == PICTURE
            # what the clips have, before anybody puts it on a gun
            exact[player.place, frame["number"]] = answer(original, at, 0)
            player.life, player.gun, player.feet = was["life"], was["gun"], was["feet"]
            shows = most and rule.draw(player, frame["now"], stages)
            if player.grips:
                of_a_holder(worst, stages, of_question(original), of_question(built), False, f"{what}, {QUESTIONS[BOTH_AT]}")
            if not shows:
                if player.grips:
                    of_a_holder(worst, stages, of_question(original), of_question(built), True, what)
                    for n in PICTURE:
                        behind = n in ARMS or n in JOINT
                        ours, theirs = (of_question(answers)(JOINED_AT, n) for answers in (built, original))
                        worst.near(f"joined{', behind an arm' if behind else ''}", BEHIND_AN_ARM if behind else JOINED, ours,
                                   struct.unpack("<16f", theirs), f"{what}, joined: {BONES[n + 1][0]}")
                else:
                    assert drawn_all(picture, whole), f"{what}: the picture"
                continue
            held_since, *older_and_newer, fingers = shows
            ruled += 1
            levels.add(rule.bodies[player.place]["level"])
            of = lambda number, n: bone(exact[player.place, number], n)
            for n in range(MATRICES):
                ours, name = bone(picture, n), f"{what}: {BONES[n + 1][0]}"
                older, newer, part = older_and_newer
                stage = stages[JOINT[n][0]] if stages and n in JOINT else None
                if n not in PICTURE:
                    assert ours == UNWRITTEN, f"{name} is written"
                    continue
                if n == TOE or n in JOINT and not stages:
                    assert drawn(ours, of(held_since, n)), name
                    continue
                if stage and not by_the_clips(stage):
                    if len(stage) == 1:
                        worst.bits("fingers on the gun, far away", ours, bone(whole, n), name)
                    else:
                        worst.near("fingers from one set to another, far away", FINGERS, ours, struct.unpack("<16f", bone(whole, n)), name)
                    continue
                if stage:
                    before, after = fingers[JOINT[n][0]]
                    # those that left the gun after the newest mix
                    alone = after != newer
                    older, newer, part = before, after, part if before is not None else 1.0
                clips = struct.unpack("<16f", of(newer, n)) if part == 1.0 else between(of(older, n), of(newer, n), part)
                if n in ARMS and player.grips:
                    continue
                if n == WEAPON and player.grips:
                    clips = half_round(struct.pack("<16f", *clips))
                if stage and len(stage) > 1:
                    clips = struct.pack("<16f", *clips)
                    before, after = (clips if one is None else one[JOINT[n][1]] for one in stage[:2])
                    kind = "fingers from or to the clips', far away" + (" and mixed alone" if alone else "")
                    worst.near(kind, FINGERS, ours, on_the_way(before, after, stage[2]), name)
                    continue
                mixed += part != 1.0
                worst.near("fingers as the clips say, far away" if stage else "bones, far away", NEAR if part != 1.0 else poses.PICTURE,
                           ours, clips, name)
            for side in SIDES if player.grips else ():
                gun, hand = (bone(answer(built, at, JOINED_AT), n) for n in (WEAPON, NUMBER[side + "Hand"]))
                leads = bone(answer(built, at, GUN_AT), 1 + SIDES.index(side))
                worst.near("hands on the gun, far away", ON_THE_GUN, hand, joined(rows(leads), rows(gun)), f"{what}: {side}Hand")
    assert levels == set(range(1, most + 1)), levels
    kinds = {"fingers on the gun", "fingers from one set to another", "fingers from or to the clips'", "fingers as the clips say"}
    kinds |= {f"{kind}, far away" for kind in kinds if most}
    kinds |= {"fingers from or to the clips', far away and mixed alone"} if most > 1 else set()
    assert kinds <= worst.keys(), kinds - worst.keys()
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
              f"between two poses; the most off:")
        for kind, (off, count) in sorted(worst.items()):
            print(f"    {off:7.1g}  {count:7} {kind}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--seed", type=int, default=563)
    args = parser.parse_args()
    stock = args.original.read_bytes()
    section, late_join = (Path(f).read_bytes() for f in (patch.default_bin("section"), patch.late_join_bin()))
    exercise(stock, patch.build(stock, "section", section, None, late_join)[0], patch.BUILT_ARENA[0].symbols, args.seed)
