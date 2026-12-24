#!/usr/bin/env python3
"""Patch 497 (blast, the Rust blast over crates/game-core): blasts of the original exe and of the built one, on this machine's
CPU (calls_026g.py):

    python check_blast_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a blast or two of random numbers in a match's bullet manager (bullet_manager::explode 0x339630), with players near
it, in its reach and past it, some found twice, and other things that are nobody's. Each ray to a bone meets what the case
says: walls of every armour turned either way, players, and the one it is for. A player's bones are moved when they are asked
to be, and a player who is hit stands elsewhere then. Compared is all that was asked and told, in its order: the ball and the
rays with their numbers, the places, the poses, the materials, the hits with their damage, and the lists that were freed."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_bullet_flight_026g import LOG, MATERIAL, MATERIALS, SAID, SAYS, TABLE, WORDS, Thing, f32, vector

EXPLODE = 0x339630
#: what stands at EXTRA: the start of a case, the world, a body, and whose it is: a player, or nothing that is one
BEGIN, WORLD, BODY, PLAYER, OTHER = (calls.EXTRA + 0x80 * n for n in range(5))
#: the bones of a hit model; a btCompoundShapeChild, and where a player has its pose to come
BONES, PART, POSE = 6, 0x50, 4
#: no more bones; and an answer without anything, not even room
NONE = 0xFFFFFFFF
#: the game's functions that something stands in for: recompute_damage_collision_bones, and what frees a list
STANDS_IN = {0x2DA5B0: "posed", 0xEB5B0: "freed"}
THINGS = calls.FRAME + calls.THINGS


def turned(rng):
    """Any three rows, each with a fourth float."""
    return b"".join(f32(*(rng.choice((0.0, -0.0, 1.0, -1.0, *vector(rng, 1))) for _ in range(3)), rng.uniform(-1, 1)) for _ in range(3))


def parts(rng, still):
    """A hit model's bones, in its space."""
    return b"".join(turned(rng) + f32(*(([0.0] * 3) if still else rng.choice((vector(rng, 2), [0.0, -0.0, 0.5], [0.3, 1.0, -0.0]))), 1.0)
                    + struct.pack("<4I", 0, 0, 0, 0) for _ in range(BONES))


class Yard:
    """Where the blasts of a case are."""

    def __init__(self, rng, program):
        self.rng, self.put = rng, program.put
        self.middle, self.radius = vector(rng, 50), rng.choice((rng.uniform(2, 30), rng.uniform(2, 30), 8.0))
        self.pierce = rng.choice((0.15, 1.0, rng.uniform(0.05, 3), rng.uniform(0.05, 3)))
        armour = lambda: rng.choice((0.0, *(self.pierce * rng.uniform(0.3, 1.2) for _ in range(4)), rng.uniform(0, 3),
                                     rng.choice((float("nan"), float("inf"), -1.0))))
        assert program.put(b"".join(Thing(MATERIAL, _4C=armour()) for _ in range(MATERIALS))) == THINGS
        self.manager = program.put(Thing(0xC0, _94=TABLE, _98=program.put(struct.pack("<I", WORLD))))
        self.players = [self.player() for _ in range(rng.randrange(1, 4))]
        self.others = [self.body(0, self.middle), self.body(program.put(struct.pack("<I", OTHER)), self.middle)]

    def body(self, user, at, **more):
        x, y, z = at
        shown = self.put(bytes(0x10) + turned(self.rng) + f32(x, y, -z, 1.0))
        ids = struct.pack("<4H", *(self.rng.choice((0, 1, 2, 3, 4, 5, 40, 0xFFFF)) for _ in range(4)))
        return self.put(Thing(0x40, _0=BODY, _C=user, _30=shown, _38=ids, **more))

    def player(self):
        rng = self.rng
        way, still = vector(rng, 1), rng.random() < 0.05
        far = self.radius * rng.uniform(0, 1.2) / max(sum(part * part for part in way) ** 0.5, 1e-3)
        place = rng.choice((*([m + w * far for m, w in zip(self.middle, way)] for _ in range(6)), self.middle,
                            [self.middle[0] + self.radius, *self.middle[1:]]))
        stands = turned(rng) + f32(*(self.middle if still else place), 1.0)
        at = self.put(bytes(0x49C))
        shape = self.put(Thing(0x20, _10=BONES, _18=self.put(parts(rng, still))))
        body = self.body(at + 0x118, place, _34=shape)
        model = self.put(Thing(0x130, _12C=body))
        self.has(at, Thing(0x49C, **{f"_{POSE:X}": self.put(parts(rng, still))}, _118=PLAYER, _40C=stands, _498=model))
        return body

    def has(self, at, thing):
        things = self.put.__self__.things
        self.put.__self__.things = things[:at - THINGS] + bytes(thing) + things[at - THINGS + len(thing):]

    def splash(self):
        rng = self.rng
        attacker, item = (rng.choice((0, rng.getrandbits(31))) for _ in range(2))
        inflictor = self.put(struct.pack("<4I", rng.getrandbits(31), rng.getrandbits(31), attacker, item))
        self.bones = [rng.randrange(BONES) for _ in range(rng.choice((0, 1, 2, 3, 3, 4)))]
        bones = (self.bones + [NONE] + [rng.randrange(BONES) for _ in range(8)])[:8]
        radius = rng.choice((*(self.radius,) * 9, 0.0))
        pierce = rng.choice((*(self.pierce,) * 9, 0.0))
        return self.put(struct.pack("<10I", inflictor, *bones, rng.randrange(12))
                        + f32(radius, rng.uniform(0, 50), rng.uniform(0, 200), pierce, rng.uniform(0, 9), rng.uniform(0, 9)))

    def found(self):
        """What is in the ball: a list, or none; and how many rays there may be."""
        rng = self.rng
        if rng.random() < 0.05:
            return struct.pack("<I", NONE), 0
        found = [body for body in self.players for _ in range(rng.choice((1, 1, 1, 2)))] + rng.sample(self.others, rng.randrange(3))
        rng.shuffle(found)
        found = found[:rng.choice((0, *(9,) * 9))]
        return struct.pack(f"<{1 + len(found)}I", len(found), *found), len(found) * len(self.bones)

    def ray(self):
        rng = self.rng
        if rng.random() < 0.2:
            return struct.pack("<I", NONE)
        hits = [f32(*vector(rng, 50), rng.random(), *rng.choice((*(vector(rng, 1) for _ in range(9)), [0.0, 0.0, 0.0])))
                + struct.pack("<3I", rng.choice((*self.players, *self.others, *self.others)), rng.randrange(600), 0xABABAB00 | rng.choice((0, 1)))
                for _ in range(rng.choice((0, 1, 2, 3, 4)))]
        return struct.pack("<I", len(hits)) + b"".join(hits)


def of_a_yard(rng):
    program = Program("a match's blasts")
    yard = Yard(rng, program)
    for _ in range(rng.choice((1, 1, 2))):
        splash = yard.splash()
        found, rays = yard.found()
        program.call(BEGIN, program.put(found), program.put(b"".join(yard.ray() for _ in range(rays))), splash)
        program.call(EXPLODE, yard.manager, program.put(f32(*yard.middle)), rng.getrandbits(32), esi=splash)
        program.dump("said", "how much was asked and told, and all of it", 8, esi=SAID - 8)
        program.dump("said", "what was asked and told", 0x600, esi=SAID)
    return program


CHECK = Check(
    kinds=((of_a_yard, 1.0),),
    own={},
    ported=((0x3393F0, 0x33962D), (0x339630, 0x3398F2)),
    entry=EXPLODE,
    told=1.0,
    setup="".join((
        f"    mov dword [{TABLE + 0x10308:#x}], {THINGS:#x}\n",
        *(f"    mov dword [{TABLE + 0x108 + 4 * id:#x}], {THINGS + id * MATERIAL:#x}\n" for id in range(1, MATERIALS)),
        *(f"    mov byte [{at:#x}], 0E9h\n    mov dword [{at + 1:#x}], {name} - {at + 5:#x}\n" for at, name in STANDS_IN.items()))),
    extra=WORDS + f"""
stands {BEGIN}                          ; (what the balls find, what the rays meet, what is told with everything)
    push edi
    mov ecx, SAYS + 2
    xor eax, eax
    mov edi, SAID - 8
    rep stosd
    pop edi
    mov eax, [esp + 4]
    mov [founds], eax
    mov eax, [esp + 8]
    mov [rays], eax
    mov eax, [esp + 12]
    mov [whose], eax
    ret
stands {WORLD}
    times 19 dd 0
    dd ray, 0, 0, 0, 0, ball
stands {BODY}
    times 4 dd 0
    dd material, 0, 0, place
stands {PLAYER}                         ; the game's own, but for what a hit does
    dd 0x246380, 0x300040, 0x1F56B0, 0, 0, 0, 0, 0, 0, hit, 0x1F17C0
stands {OTHER}
    dd 0x246380, 0x300040, 0x300040
ball:
    push .what
    call told
    add esp, 4
    mov eax, founds
    mov ecx, 1
    mov edx, [esp + 20]
    call fill
    ret 20
.what: db "Bvwww."
ray:
    push .what
    call told
    add esp, 4
    mov eax, rays
    mov ecx, 10
    mov edx, [esp + 16]
    call fill
    ret 24
.what: db "Rvvw-ww."
fill:                                   ; the list at edx, with the next at [eax], each of ecx words
    pushad
    mov ebp, eax
    mov edi, edx
    mov esi, [ebp]
    lodsd
    cmp eax, -1
    je .none
    imul eax, ecx
    mov ebx, eax
    shl eax, 2
    push 4
    push eax
    call take
    add esp, 8
    mov [edi], eax
    lea ecx, [eax + ebx * 4]
    mov [edi + 4], ecx
    mov edi, eax
    mov ecx, ebx
    rep movsd
.none:
    mov [ebp], esi
    popad
    ret
place:
    push .what
    call told
    add esp, 4
    jmp 0x70F20
.what: db "Pc."
material:                               ; of a part and what kind it is of
    mov eax, [esp + 4]
    mov edx, [esp + 8]
    and eax, 1
    and edx, 1
    lea eax, [eax + edx * 2]
    movzx eax, word [ecx + 38h + eax * 2]
    or eax, 0ABCD0000h
    says 8, "Tcww"
posed:                                  ; its pose to come is its pose
    push esi
    push edi
    mov esi, [ecx + {POSE}]
    mov edi, [ecx + 498h]
    mov edi, [edi + 12Ch]
    mov edi, [edi + 34h]
    mov edi, [edi + 18h]
    push ecx
    mov ecx, {BONES * PART // 4}
    rep movsd
    pop ecx
    pop edi
    pop esi
    says 4, "Ocw"
hit:                                    ; it stands elsewhere then
    movss xmm0, [ecx + {0x40C + 0x30 - 0x118}]
    addss xmm0, [.step]
    movss [ecx + {0x40C + 0x30 - 0x118}], xmm0
    says 40, "Hcwwwwwwwvww"
.step: dd 0.25
freed:
    mov eax, [esp + 4]
    mov dword [eax], 0DDDDDDDDh
    says 16, "Fcwwww"
founds: dd 0
rays: dd 0
""" + LOG)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 497, "the built exe's blasts are the original's")
