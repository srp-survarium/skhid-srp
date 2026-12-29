"""What the checks of the hands and the fingers on a gun (check_hand_ik_026g.py, check_finger_ik_026g.py) are made of: the
game's one human skeleton in poses its clips give, guns with their locators, and rows of calls whose matrices are only shown,
so that they need not be the original's to the bit."""
import math
import struct
from dataclasses import dataclass, field

import calls_026g as calls
from calls_026g import Check
from check_bullet_flight_026g import f32

#: a bone's parent, by name, in the order of the skeleton here: scavengers_01's, but for what no hand hangs on
PARENTS = {"object_movement": None, "Root": "object_movement", "Hip": "Root", "Spin": "Hip", "Spin_1": "Spin", "Chest": "Spin_1",
           "LeftClavicle": "Chest", "LeftArm": "LeftClavicle", "LeftForeArm": "LeftArm", "LeftHand": "LeftForeArm",
           "RightClavicle": "Chest", "RightArm": "RightClavicle", "RightForeArm": "RightArm", "RightHand": "RightForeArm",
           "Weapon": "Root"}
JOINTS = [f"{finger}{joint}" for finger in ("Thumb", "Index", "Middle", "Ring", "Pinky") for joint in (1, 2, 3)]
for _side in ("Left", "Right"):
    for _joint in JOINTS:
        PARENTS[_side + _joint] = f"{_side}Hand" if _joint[-1] == "1" else f"{_side}{_joint[:-1]}{int(_joint[-1]) - 1}"
BONES = list(PARENTS)
#: where a bone hangs on its parent, from the game's clips: the same in all of them, but for the hip and the gun
PLACES = {"Root": (0, 0, 0), "Spin": (0.0611, 0.0053, -0.0012), "Spin_1": (0.158, 0, 0), "Chest": (0.1403, 0, 0),
          "LeftClavicle": (0.0965, 0.0685, -0.068), "LeftArm": (0.1369, 0.0186, -0.0192), "LeftForeArm": (0.2718, 0, 0),
          "LeftHand": (0.2747, 0, 0), "RightClavicle": (0.0965, 0.0685, 0.068), "RightArm": (-0.1369, -0.0186, 0.0192),
          "RightForeArm": (0.2718, 0, 0), "RightHand": (0.2747, 0, 0)}
#: the places of the hip and of the gun, and the angles of BONES[1:15], of moments of five clips: an AK's `crouch on_site_idle`,
#: `crouch forward`, `stand aimed_on_site_idle` and `sprint_from_left_leg`, a TT-33's `idle_wpn_loby`
POSES = (
    ((-0.0054, 0.4328, 0.2384), (-0.1708, 0.9081, -0.0851),
     ((0, -3.142, 0), (1.338, 0.005, -1.57), (0, -0.036, 0.15), (-0.141, -0.086, -0.238), (-0.162, 0.155, -0.39),
      (-2.241, -1.317, -0.699), (0.832, -0.864, 0.379), (0, 0, -1.784), (-2.984, -0.108, 0.685),
      (0.24, -1.181, -1.31), (3.137, 1.192, -1.03), (0, 0, -2.038), (0.941, 3.027, 1.025), (-0.008, 0, -0.002))),
    ((-0.0346, 0.7709, 0.4081), (-0.1934, 1.0369, -0.1717),
     ((0, -3.142, 0), (1.184, -0.248, -1.546), (0.118, -0.186, -0.125), (0.033, 0.056, -0.32), (0.037, 0.083, -0.589),
      (-2.092, -0.907, 0.157), (0.73, -1.029, 0.593), (0, 0, -1.431), (-2.809, -0.126, 0.324),
      (-0.165, -0.998, -1.211), (-2.995, 1.342, -1.084), (0, 0, -1.948), (0.727, 2.716, 0.81), (0.008, -0.001, 0.002))),
    ((-0.0054, 0.8861, 0.2384), (-0.1527, 1.3534, -0.085),
     ((0, -3.142, 0), (1.338, 0.005, -1.57), (0, -0.036, 0.15), (-0.141, -0.086, -0.238), (-0.162, 0.155, -0.39),
      (-2.241, -1.317, -0.699), (0.877, -0.894, 0.598), (0, 0, -1.836), (-2.817, -0.164, 0.688),
      (0.24, -1.181, -1.31), (3.008, 1.182, -0.968), (0, 0, -2.033), (0.911, 2.962, 1.047), (-0.009, 0, 0))),
    ((0.0254, 0.2672, 0.0893), (-0.0216, 0.4576, -0.2698),
     ((0, -3.142, 0), (1.592, -0.179, -1.44), (0.02, 0.171, -0.056), (0.026, -0.022, -0.037), (-0.04, -0.06, -0.576),
      (-0.345, -0.988, 1.365), (2.591, -0.709, 1.769), (0, 0, -1.6), (-2.686, 0.767, -0.057),
      (0.069, -1.144, -1.246), (0.61, 2.543, 1.144), (0, 0, -2.061), (1.481, 3.183, 0.11), (0.014, 1.039, 0.202))),
    ((-0.0439, 0.998, 0.2195), (0.0256, 1.4927, -0.3177),
     ((0, -3.142, 0), (1.641, 0.001, -1.544), (0.045, 0.026, 0.253), (-0.027, 0.029, -0.087), (-0.018, 0.047, -0.382),
      (1.186, -1.486, 2.942), (2.122, -0.89, 1.213), (0, 0, -1.332), (-3.375, -0.171, 0.488),
      (-0.098, -1.428, -1.505), (-0.073, 1.919, 2.283), (0, 0, -0.937), (-2.254, 0.299, -2.542), (-0.118, 0.296, 0.026))))
#: three guns' places for the hands, of the grips each has: the 9A-91's, the AK-12's and the Benelli M4's
GRIPS = ("idle", "reload", "reload_pivot", "lobby")
GUNS = (
    {"LeftHand_idle": ((0.035, -0.002, -0.172), (0.441, -1.005, -3.092)),
     "RightHand_idle": ((-0.025, -0.024, 0.087), (1.708, 1.493, -0.047))},
    {"LeftHand_idle": ((0.039, -0.012, -0.235), (0.561, -0.762, -2.713)),
     "LeftHand_reload": ((0.078, -0.166, 0.058), (2.286, -0.78, -2.667)),
     "RightHand_idle": ((-0.031, -0.052, 0.086), (-0.002, 1.366, 1.738)),
     "RightHand_reload": ((-0.076, 0.068, -0.055), (1.527, 2.308, -0.626)),
     "RightHand_lobby": ((-0.031, -0.052, 0.086), (-0.002, 1.366, 1.738))},
    {"LeftHand_idle": ((0.059, -0.026, -0.243), (0.674, -0.686, 2.955)),
     "LeftHand_reload_pivot": ((0.082, 0.043, -0.215), (0.116, -0.162, 2.261)),
     "LeftHand_lobby": ((0.057, -0.031, -0.188), (1.036, -0.689, -2.966)),
     "RightHand_idle": ((-0.036, -0.035, 0.11), (-2.041, 1.408, -2.551))})
#: where the first finger's joints and the thumb are from a hand's place, of the 9A-91
FINGERS = {"Left": ((-0.020, 0.004, -0.084), (0.047, 0.72, 0.37)), "Right": ((-0.012, 0.028, -0.081), (-2.4, -0.05, 2.4))}
MATRIX, LOCATOR, BONE = 0x40, 0x64, 0x1C
#: a model's instance: how long it is at most, and its references
INSTANCE, REFERENCES = 0x6300, 0xD0
SKELETON_INSTANCE, STATIC_INSTANCE = 0x9F0F24, 0x9F2B24
#: a model's vtables, whose +28h is get_locator
MODELS = (0x9F0E38, 0x9F0F90, 0x9F27A8, 0x9F27DC)


def turned(angles):
    """The engine's turn of a clip's three angles, its rows."""
    (sx, cx), (sy, cy), (sz, cz) = ((math.sin(a), math.cos(a)) for a in angles)
    return ((cy * cz, -cy * sz, sy), (sy * sx * cz + cx * sz, -sx * sy * sz + cx * cz, -sx * cy),
            (-cx * sy * cz + sx * sz, cx * sy * sz + sx * cz, cx * cy))


def then(one, other):
    return tuple(tuple(sum(row[k] * other[k][j] for k in range(3)) for j in range(3)) for row in one)


def matrix(turn, place):
    """As the game has it: rows of a row vector's."""
    return b"".join(f32(*row, 0) for row in turn) + f32(*place, 1)


def near(rng, values, spread):
    return [value + rng.uniform(-spread, spread) for value in values]


#: update_bones_matrices turns the gun's bone about its y before the hands go there (0x2FF731)
ABOUT = turned((0, math.pi, 0))


def body(rng):
    """The matrices of BONES[1:] against their parents: one of POSES, or one near it."""
    hip, gun, angles = rng.choice(POSES)
    spread = rng.choice((0, 0.05, 0.3))
    out = []
    for name, turn in zip(BONES[1:], angles):
        place = near(rng, hip, spread / 4) if name == "Hip" else near(rng, gun, spread / 4) if name == "Weapon" else PLACES[name]
        turn = near(rng, turn, spread)
        if name.endswith("ForeArm"):                                      # an elbow bends one way
            turn = [0, 0, rng.choice((turn[2], turn[2], rng.uniform(-2.6, -0.02)))]
        out.append(matrix(then(turned(turn), ABOUT) if name == "Weapon" else turned(turn), place))
    out += [matrix(turned(near(rng, (0, 0, -0.4), 0.6)), near(rng, (0.04, 0, 0), 0.02)) for _ in BONES[len(out) + 1:]]
    return b"".join(out)


def skeleton(program, parents):
    """A skeleton of the game: its bones by name, each on one before it; the first one's children come right after it."""
    names, at = {name: program.put(name.encode() + b"\0") for name in parents}, {}
    size = 0x110 + BONE * len(parents)
    place = program.put(bytes(size))
    made = bytearray(size)
    struct.pack_into("<I", made, 0x108, len(parents))
    for number, (name, parent) in enumerate(parents.items()):
        at[name] = place + 0x110 + BONE * number
        first = at["object_movement"] + BONE if number == 0 else 0
        struct.pack_into("<4I", made, 0x110 + BONE * number, names[name], at[parent] if parent else 0, first, first and first + BONE)
    program.fill(place, bytes(made))
    return place


def locator(rng, name, bone, place, angles):
    text = name.encode() + b"\0"
    return text + rng.randbytes(0x20 - len(text)) + matrix(turned(angles), place) + struct.pack("<H", bone) + b"\xAB\xAB"


def model(rng, program, locators, number=0):
    """An instance of a gun's model that has these locators, and three references; it is too long to lie among a row's things."""
    room = program.put(b"".join(locators) or bytes(4))
    vtable, original = rng.choice(((SKELETON_INSTANCE, 0x62B4), (SKELETON_INSTANCE, 0x62B4), (STATIC_INSTANCE, 0x290)))
    made = bytearray(0x128)
    struct.pack_into("<I", made, 0, rng.choice(MODELS))
    struct.pack_into("<IH", made, 0x120, room, len(locators))
    instance = calls.BEYOND + number * INSTANCE
    program.write(instance, vtable)
    program.write(instance + REFERENCES, 3)
    program.write(instance + original, program.put(bytes(made)))
    return instance


class Change:
    """What is told a hand or its fingers, for what a row says of it: whether a change is on its way."""

    def __init__(self, to, before):
        self.to, self.before, self.ends, self.takes, self.turned_back = to, before, 0, 0, False

    def going(self, now):
        return self.to != self.before and now < self.ends and self.ends - now <= self.takes

    def goes(self, to, quick, now):
        """Whether it turns back on its way: when it is back is another in ours (the plan's Differences, A7)."""
        if to == self.to:
            return False
        back = self.going(now) and to == self.before
        self.to, self.before, self.takes = to, self.to, 100 if quick else 300
        self.ends, self.turned_back = now + self.takes, back
        return back


#: the C library's _vsnprintf_s, which asks its thread's locale: what it makes of the names' "%s_idle" and its like, for both exes
PRINT = (0x420EF7, b"\xE9" + struct.pack("<i", calls.EXTRA - 0x420EF7 - 5))
PRINTS = """
    push esi                            ; (the buffer, its size, the most, the format, its arguments)
    push edi
    push ebx
    mov edi, [esp + 16]
    mov esi, [esp + 28]
    mov ebx, [esp + 32]
    mov ebx, [ebx]
.letter:
    lodsb
    cmp al, '%'
    jne .put
    inc esi
.text:
    mov al, [ebx]
    inc ebx
    test al, al
    jz .letter
    stosb
    jmp .text
.put:
    stosb
    test al, al
    jnz .letter
    lea eax, [edi - 1]
    sub eax, [esp + 16]
    pop ebx
    pop edi
    pop esi
    ret
"""


@dataclass
class Shown(Check):
    """A check of what is only shown. By what a dump is of: how far a float of it may be from the original's (`near`), and
    how far a time (`about`), in milliseconds. A matrix the original has no numbers for (it divided by nothing) must have
    numbers all the same."""
    near: dict = field(default_factory=dict)
    about: dict = field(default_factory=dict)

    def difference(self, program, one, other):
        exact = []
        for at, size, of, what in program.compared:
            if of in self.near:
                for block in range(at, at + size, MATRIX):
                    a, b = (struct.unpack_from("<16f", frame, block) for frame in (one, other))
                    if all(map(math.isfinite, a)):
                        wrong = next((k for k in range(16) if not abs(a[k] - b[k]) <= self.near[of]), None)
                    else:
                        wrong = next((k for k in range(16) if not math.isfinite(b[k])), None)
                    if wrong is not None:
                        return what, block - at + 4 * wrong, *(struct.unpack_from("<I", f, block + 4 * wrong)[0] for f in (one, other))
            elif of in self.about:
                (a,), (b,) = (struct.unpack_from("<I", frame, at) for frame in (one, other))
                if abs(a - b) > self.about[of]:
                    return what, 0, a, b
            else:
                exact.append((at, size, of, what))
        kept, program.compared = program.compared, exact
        try:
            return super().difference(program, one, other)
        finally:
            program.compared = kept
