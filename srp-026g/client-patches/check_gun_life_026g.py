#!/usr/bin/env python3
"""Patch 484 (the Rust gun's life over crates/game-core): a gun from being given to somebody to being taken from them, of the
original exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_gun_life_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a gun of some make and its user, as check_gun_026g.py has them. It is given to them, taken up and shown; they do
this and that with it, shoot, begin to sprint, die; it is saved in a world, and put back as that has it; and it is put away,
sometimes for good. What it does are the game's objects, and its user's clips tell those who asked for it of a shot or an end.
The clips themselves, its flash and the bullets are stand-ins that write down what they are told. Compared are all that is
written down, in its order, every answer, the gun, who listens to its clips, its ammunition, what of its user it writes, the
shots their match counts, and the world."""
import math
import struct

import calls_026g as calls
import check_player_events_026g as events
import check_player_hit_026g as hit
from calls_026g import BYTE, COPY, Check, Program
from check_gun_026g import AMMO_SLOTS, AT_HAND, CLIP, CLIP_OVER, COUNT, HEARD, HEARD_SIZE, KEYS, KINDS, OF_A_GUN, OWN, RESTS, ROUNDS, \
    SETUP, SHOOT, SIGMAS, SWITCH_DELAY, SPEED, STANDS_STILL, STRIKE_OVER, STUNNED, UPDATE, WEIGHT, WORLD_OF_A_GUN, Whole, stands_in
from check_gun_numbers_026g import ACTIONS, ALIVE, BREATH, BROKEN, CLIPS, DISPERSION, FIRST_KIT, HOLDS, KEPT, KIT_BYTE, MOTION, NEVER, PLAYER, POSTURE, PROGRESS, \
    RANDOM, RECOIL, SPREAD, STAMINA, TIRED, WEAPON, floats, patched, word
from check_player_numbers_026g import APPLY

GIVE, START, SHOW, PUT_AWAY, IS_AWAY, IS_USABLE, IS_SPRINTING, USER_DIES, AWAITS, SPRINT_OVER, SHOT, SAVE, LOAD = \
    0x2E2990, 0x2E2A30, 0x2E2CC0, 0x2E2DB0, 0x2E2F00, 0x2E3800, 0x2E30A0, 0x2E3390, 0x2E0D00, 0x2E25C0, 0x2E23A0, 0x2E3130, \
    0x2E3490
BULLET = 0x322830
#: where the original takes the rounds a world has of a gun, and goes on: there we ship patch 115's bound (README.md), which is
#: a rule of the port's type. The original has it here too, so a world with more rounds than its gun takes is compared as well
ROUNDS_LOADED, ROUNDS_ARE_LOADED = 0x2E34F5, 0x2E34FB
#: where the original has told all who listen to a shot, and goes on to its match's count: there we ship patch 179 (README.md),
#: which is a plain call of the port's: a shot ends the shooter's protection. The original has it here too
SHOT_TOLD, SHOT_IS_TOLD = 0x2D7843, 0x2D784C
#: of a player's wounds, until when nothing hurts them: never, for none
PROTECTED, MODEL = 0x32C, 0x2E0
# a player's: how they shoot, their numbers, the time, the jump they are in, their eyes
SHOOTER, CHARACTER, INFLUENCE, TIME, JUMP, EYES = 0x110, 0x1F8, 0x234, 0x324, 0x338, 0x44C
# a gun's: its item, that one's entry, wear and condition; whether it is loaded when it is taken up, its bullets, its burden
ITEM, ENTRY, WEAR, CONDITION, LOADS, BULLETS, BURDEN = 0x10, 0x26C, 0x240, 0x270, 0x5F4, 0x5A0, 0x610
#: how a gun kicks: its config's `recoil`, least and most to the left, the right and up, and what brings it back
KICK, KICKS = 0x430, (0.065, 0.084, 0.056, 0.093, 0.028, 0.035, 0.8, 1.0, 1.0, 0.8, 5.0, 10.0, 0.0, 0.01)
#: a jump's flag and its fall, of a body that is not all in its case: the rest of it is in the memory an exe hands out
JUMPS, FALLS = 0x2C70C, 0x2C770
# what is written down: how much of it there is room for, and where. Four times three shots of three pellets are 540 words,
# and a world's and the clips' are some dozens more: a row that is told more stops (`full`)
LOG, LOGGED = HEARD + HEARD_SIZE, 0x1000
#: the methods of what stands in for the clips, the gun, and who shoots
OF_CLIPS = calls.EXTRA + 0x600
#: what makes a saved run nothing
UNRUN = calls.EXTRA + 0x720
#: a world of a gun
WORLD = 0xC0
#: of an item, the world it is in
IN_WORLD = 0x248


def direction(rng):
    while True:
        one = [rng.uniform(-1, 1) for _ in range(3)]
        length = math.sqrt(sum(v * v for v in one))
        if 0.1 < length <= 1:
            return [v / length for v in one]


def eyes(rng):
    """The matrix of somebody's eyes."""
    forward = rng.choice((direction(rng), [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]))
    side = direction(rng)
    along = sum(a * b for a, b in zip(side, forward))
    side = [a - along * b for a, b in zip(side, forward)]
    length = math.sqrt(sum(v * v for v in side)) or 1.0
    side = [v / length for v in side]
    up = [forward[1] * side[2] - forward[2] * side[1], forward[2] * side[0] - forward[0] * side[2],
          forward[0] * side[1] - forward[1] * side[0]]
    return floats(*side, 0, *up, 0, *forward, 0, 1, 2, 3, 1)


class Life(Whole):
    """A gun, and all that goes on with it."""

    def __init__(self, rng, program):
        super().__init__(rng, program)
        program, weapon, player = self.program, self.weapon, self.player
        self.alone = rng.random() < 0.1                                    # it takes no ammunition
        clip = [program.put(patched(bytes(0xE0), (0xDC, word(9)))) for _ in range(4)]
        self.sprints = [rng.choice(clip) for _ in range(8)]
        kinds = program.put(patched(bytes(0x940), (0x468, struct.pack("<8I", *self.sprints)),
                                    (0x8F8, struct.pack("<8I", *(rng.choice((0, *clip)) for _ in range(8))))))
        character = [rng.uniform(0, 6) for _ in range(12)] + [rng.uniform(0, 5), rng.uniform(1, 3), rng.uniform(1, 3)]
        self.place = rng.randrange(hit.PLACE_COUNT)
        self.is_at(player, (SHOOTER, word(events.SHOOTS_TABLE)), (events.PLACE, bytes((self.place,))), (events.WORLD, word(hit.WORLD)), (CHARACTER, floats(*character)),
                   (INFLUENCE, floats(*(rng.choice((0.0, 1.0, rng.random())) for _ in range(13)))), (JUMP, word(rng.randrange(9))), (EYES, self.sees()))
        self.is_at(self.clips, (0, word(OF_CLIPS)), (0x48, word(kinds)))
        self.base = struct.unpack("<f", floats(rng.choice((0.0, rng.uniform(0.01, 3)))))[0]
        self.match = hit.Match(rng, program, player, self.place)
        self.is_at(weapon, (0, word(OF_A_GUN)), (ITEM + IN_WORLD, word(hit.WORLD)), (ENTRY, word(self.entries + rng.choice((0, 4, 4, 4)))),
                   (WEAR, floats(rng.choice((0.0, 0.001, 0.3)), rng.choice((0.0, 0.1, 0.6)))), (CONDITION, floats(rng.choice((0.0, 0.2, 1.0, rng.random())))),
                   (BULLETS, word(0x1234)), (LOADS, bytes((rng.choice((0, 1)), rng.choice((0, 1))))), (DISPERSION, floats(self.base)),
                   (KICK, floats(*KICKS)), (BURDEN, struct.pack("<3If", 0, 0, rng.choice((4, 0x3E)), rng.choice((0.0, -0.1, 0.1)))))
        if self.alone:
            self.is_at(weapon, (AMMO_SLOTS, word(rng.choice((0, program.put(word(0x17) * 3))))), (KINDS, bytes((1, 0, 0))))
        self.now = rng.choice((0, 50, rng.randrange(1 << 23)))
        self.saved_at = None
        self.is_at(self.wounds, (PROTECTED, word(rng.choice((NEVER, 0, rng.randrange(1 << 23))))))
        # the game's settings of a shot and of a switch of ammunition, which are not always what the exe has
        for at, value in ((SIGMAS, rng.choice((0.5, 0.5, 0.25, 0.8))), (SIGMAS + 4, rng.choice((0.5, 0.5, 0.3, 0.9)))):
            program.write(at, struct.unpack("<I", floats(value))[0])
        program.write(SWITCH_DELAY, rng.choice((1000, 1000, 300, 2500)))
        breaths = weapon + BREATH + 8 - calls.FRAME - calls.THINGS
        self.breaths = struct.unpack_from("<2I", program.things, breaths)

    def begins(self, program):
        assert program.put(word(LOG + 4), LOGGED) == LOG
        program.put(bytes(FIRST_KIT))                                      # their profile, up to its kit: no item is in a slot of it

    def sees(self):
        """Along an axis too: a pellet takes another way to find a side then."""
        rng = self.rng
        small = lambda: rng.choice((0.0, 9e-6, -9e-6))                       # under 1e-5
        if rng.random() < 0.6:
            return eyes(rng)
        forward = rng.choice(([small(), 1.0, small()], [small(), small(), -1.0], [small(), small(), 0.7], [small(), 0.6, 0.8]))
        return floats(*direction(rng), 0, *direction(rng), 0, *forward, 0, *(rng.uniform(-90, 90) for _ in range(3)), 1)

    def item(self, table, count, stacks, more=()):
        rng = self.rng
        self.apart = struct.unpack("<f", floats(rng.uniform(0.3, 3)))[0]
        return super().item(table, count, stacks, (
            (0x26C, floats(self.apart)), (0x2A4, floats(rng.uniform(5, 900), rng.choice((0.0, 3.0, rng.uniform(0.1, 9))))),
            (0x2AC, bytes((rng.choice((1, 1, 1, 0, 2, 3)),))), *more))

    def saved(self, size):
        """Room for what a world is given, and its writer."""
        room = self.program.put(b"", size)
        packet = self.program.put(struct.pack("<4I", 0, room, size, 0))
        return room, packet, self.program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet))

    def reader(self, of, size):
        return self.program.put(struct.pack("<3I", of, of, size))

    def is_taken_up(self):
        self.program.write(self.player + TIME, self.now)
        self.program.write(self.player + STUNNED, self.rng.randrange(2))
        self.program.write(self.player + STAMINA + 0x6C, struct.unpack("<I", floats(self.rng.uniform(0, 30)))[0])
        self.program.call(START, ecx=self.weapon)
        self.program.dump("spread", "its spread at first", 0x38, esi=self.weapon + SPREAD)

    def changes_hands(self):
        """What a gun is while it is in somebody's hands is something else."""
        rng = self.rng
        eased = lambda: floats(*(rng.uniform(-3, 3) for _ in range(4))) + word(rng.choice((NEVER, self.now, max(self.now - 90, 0))))
        self.pours(self.weapon + SPREAD + 0xC, eased() + eased() + floats(rng.random()))
        self.pours(self.weapon + PROGRESS, eased())

    def recoils(self, fired):
        """Its recoil is this. Patch 274 has a rule of its own (check_recoil_026g.py): what it comes to is not the original's."""
        rng = self.rng
        self.pours(self.weapon + RECOIL + 4, word(rng.randrange(1, NEVER >> 1)) + word(self.now if fired else NEVER)
                   + floats(*(rng.uniform(-3, 3) if fired is not None else 0 for _ in range(15))))

    def shoots(self):
        """One with ammunition, who is alive most of the time; sometimes with no spread at all."""
        rng, program, weapon = self.rng, self.program, self.weapon
        program.write(self.player + ACTIONS, 0)
        self.is_ready_to_shoot()
        program.call(RESTS, weapon, self.event)
        self.is_ready_to_shoot()
        program.write(self.player + ACTIONS, KEYS["fire"])
        program.call(UPDATE, ecx=weapon)
        if rng.random() < 0.4:
            own, = struct.unpack("<f", floats(self.base * self.apart))
            self.pours(weapon + SPREAD + 0xC, floats(-own, 0, 0, 0) + word(NEVER) + floats(0, 0, 0, 0) + word(NEVER))
            program.write(weapon + PROGRESS, 0)
        elif rng.random() < 0.3:
            program.write(weapon + PROGRESS, 0x3F800000)
        if rng.random() < 0.1:
            program.write(self.player + ALIVE, 0)
        # each finds a round
        for _ in range(min(rng.choice((1, 1, 2, 3)), self.loaded)):
            self.hears(SHOOT)
        if rng.random() < 0.5:
            self.hears(CLIP_OVER, 0, weapon)

    def left(self):
        """A burst of so many shots finds as many rounds."""
        return self.capacity,

    def is_ready_to_shoot(self):
        """Alive, with the gun in hand and something in it."""
        program, weapon = self.program, self.weapon
        program.write(self.player + ALIVE, 1)
        program.write(weapon + AT_HAND, 6)
        self.loaded = self.rng.choice((1, min(2, self.capacity), self.capacity))
        program.write(weapon + ROUNDS, self.capacity | self.loaded << 8 | self.rng.randrange(self.queues) << 16 | self.queues << 24)

    def hears(self, event, clip=None, of=None):
        self.pours(self.event + 0x10, word(self.now))
        super().hears(event, clip, of)

    def does_something(self):
        rng, program, weapon = self.rng, self.program, self.weapon
        what = rng.random()
        if what < 0.35:
            if not self.alone:
                self.shoots()
            self.hears(rng.choice((CLIP_OVER, STRIKE_OVER)))
        elif what < 0.45:
            program.call(AWAITS, weapon, rng.choice((0, 2, 4)))
        elif what < 0.55:
            way = rng.choice((0, 2, 4))
            program.write(weapon + AT_HAND, way)
            self.pours(self.event, word(0) + word(rng.choice((self.sprints[way], self.sprints[way], self.sprints[0]))) + word(0) * 8)
            program.gives(program.call(SPRINT_OVER, self.event, ecx=weapon), "a clip that ended")
            program.dump("event", "what a clip's end says", 4, esi=self.event + 0x24)
        elif what < 0.7:
            self.is_asked()
        elif what < 0.8:
            self.dies()
        elif what < 0.9:
            self.changes_hands()
            self.recoils(rng.random() < 0.6)
            self.is_saved()
            self.recoils(None)
        elif self.saved_at:
            # it is nobody's when a world gives it to somebody
            program.call(PUT_AWAY, 1, ecx=weapon)
            program.call(GIVE, self.player, ecx=weapon)
            self.is_loaded()

    def is_asked(self):
        """Whether it is away, usable, or in a sprint: of one who may stand so that it is."""
        rng, program = self.rng, self.program
        posture, actions = rng.choice(self.postures), rng.choice((0x201, 0x201, 0x200, 1, 0x223))
        program.write(self.clips + POSTURE, posture)
        program.write(self.player + ACTIONS, actions)
        for at, value in ((MOTION, rng.choice((0, 2, 4))), (MOTION + 4, rng.randrange(2) << 24), (MOTION + 8, rng.choice((0, 1, 1)))):
            program.write(posture + at, value)
        if rng.random() < 0.7:
            # nothing keeps them from it
            for at in (TIRED, SPEED):
                program.write(self.player + at, 0)
            program.write(self.wounds + BROKEN, 0)
            program.write(self.controller + 0x200, 1 << 16)
            program.write(self.inventory + WEIGHT, 0)
        for ask, args in rng.sample(((IS_AWAY, ()), (IS_SPRINTING, ()), (IS_USABLE, (self.player,))), 2):
            program.gives(program.call(ask, *args, ecx=self.weapon), "a question", BYTE)
        for at in range(MOTION, MOTION + 12, 4):
            program.write(posture + at, 0)

    def dies(self):
        """And falls, if they were in a jump."""
        self.program.write(self.controller + JUMPS, 1)
        for n in range(3):
            self.program.write(self.controller + FALLS + 4 * n, struct.unpack("<I", floats(self.rng.uniform(-4, 4)))[0])
        self.program.call(USER_DIES, ecx=self.weapon + ITEM)
        self.program.dump("fall", "how a body falls", 12, esi=self.controller + FALLS)
        self.program.dump("jump", "whether it jumps", 4, esi=self.controller + JUMPS)

    def is_saved(self):
        program = self.program
        self.saved_at, packet, writer = self.saved(WORLD)
        self.effects, effects, beside = self.saved(0x10)
        program.call(SAVE, writer, beside, ecx=self.weapon)
        program.call(UNRUN, self.weapon, self.saved_at)
        program.dump("world", "what a world has of it", WORLD, esi=self.saved_at)
        program.dump("saved", "how long that is", 4, esi=packet + 12)
        program.dump("world", "what it has of its sounds", 0x10, esi=self.effects)
        program.dump("saved", "how long that is", 4, esi=effects + 12)

    def is_loaded(self):
        program = self.program
        reader = self.reader(self.saved_at, WORLD)
        self.recoils(True)
        # What goes with a world is there whole or not at all: a game keeps it for itself, and writes a sound for each state
        # that it saves. Whatever sound that was: what it does takes it as it is, and the states kept at the end have it.
        self.pours(self.effects, bytes(self.rng.randrange(256) for _ in range(0x10)))
        beside = self.rng.choice((0, self.reader(self.effects, 0x10), self.reader(self.effects, 0x10)))
        program.call(LOAD, reader, beside, 0x5678, ecx=self.weapon)
        self.listeners()
        program.dump("saved", "how much of a world is read", 4, esi=reader + 4)
        if beside:
            program.dump("saved", "how much of what goes with it is read", 4, esi=beside + 4)
        program.dump("numbers", "a gun a world had", WEAPON - SPREAD, esi=self.weapon + SPREAD)
        program.gives_float(program.call(APPLY, 0.0, 1.0, eax=self.kit, esi=0x3E), "what weighs on its user")
        self.recoils(None)


def of_a_life(rng):
    program = Program("a gun's life")
    life = Life(rng, program)
    weapon = life.weapon
    if rng.random() < 0.1:
        program.call(GIVE, 0, ecx=weapon)
        life.is_saved()
        life.is_loaded()
        life.saved_at = None                                               # it is not all of a gun in somebody's hands
    program.call(GIVE, life.player, ecx=weapon)
    life.is_taken_up()
    program.call(SHOW, rng.choice((0, 1, 0xAB00)), ecx=weapon)
    life.listeners()
    for _ in range(4):
        life.changes()
        life.tick(rng.choice((50, 50, 300, 1000)))
        program.call(UPDATE, ecx=weapon)
        life.does_something()
    program.dump("numbers", "its numbers", WEAPON - ROUNDS, esi=weapon + ROUNDS)
    flag = rng.choice((0, 1, 1, 0xAB00, 0x101))
    program.call(PUT_AWAY, flag, ecx=weapon)
    if flag & 0xFF:
        life.is_saved()
        life.is_loaded()
    life.is_kept()
    life.match.dump()
    program.dump("log", "what was told", LOGGED, esi=LOG)
    program.dump("wounds", "until when nothing hurts its user", 4, esi=life.wounds + PROTECTED)
    for state in life.breaths:
        program.dump("breath", "whose breath it is", 4, esi=state + 0x1C)
    for item in life.items:
        program.dump("item", "its ammunition", 4, esi=item + COUNT)
        program.dump("item", "how often its ammunition is kept", 4, esi=item + KEPT)
    program.dump("player", "the jump they are in", 4, esi=life.player + JUMP)
    return program


#: what stands in for the rest of a gun and writes down what it is told: [LOG] is where the next word goes
TOLD = WORLD_OF_A_GUN + """
%define LOG {log:#x}
%macro opens 1                          ; its number, if there is room
    push ebx
    mov ebx, [LOG]
    cmp ebx, {full:#x}
    ja %%full
    jmp %%room
%%full: ud2
%%room: mov dword [ebx], %1
    add ebx, 4
%endmacro
%macro put 1
    mov [ebx], %1
    add ebx, 4
%endmacro
%macro closes 1                         ; how much it takes off
    mov [LOG], ebx
    pop ebx
    xor eax, eax
    ret %1
%endmacro
%macro logs 2                           ; its number, how many words it is told
    opens %1
    put ecx
  %assign n 0
  %rep %2
    mov eax, [esp + 8 + n * 4]
    put eax
    %assign n n + 1
  %endrep
    closes 4 * %2
%endmacro
%macro copies 2                         ; how many floats, of what
    mov edx, %2
  %assign n 0
  %rep %1
    mov eax, [edx + n * 4]
    put eax
    %assign n n + 1
  %endrep
%endmacro
times {extra} + 0x600 - ($ - $$) db 0
    dd clips_of, clips_start, clips_listen, clips_end, nothing, clips_save, clips_load
times {extra} + 0x720 - ($ - $$) db 0
; patch 274 saves where in its run a gun is after a shot's recoil. These put a byte of nothing there in what the original
; saves, as is there of a gun that has none, and take it off again.
unrun:                                  ; (gun, world): it is nothing in the built one's too
    mov ecx, [esp + 4]
    mov edx, [esp + 8]
    mov eax, [ecx + 0x26C]
    add edx, 4 + 3 + 13 + 8 + 48        ; how good its item is, and whose
    cmp byte [eax + 0x22A], 0
    je .no_stack
    sub edx, 2                          ; or how many of it there are
.no_stack:
    cmp byte [ecx + 0x5F0], 0
    je .no_chamber
    inc edx
.no_chamber: cmp dword [ecx + 8], 0
    je .none
    cmp byte [ecx + 0x5B0], 2
    jb .one_kind
    add edx, 4
    cmp dword [ecx + 0x5A8], -1
    je .one_kind
    inc edx
.one_kind: cmp dword [ecx + 0x470], -1
    je .none
    mov byte [edx], 0
.none: ret 8
save_run: cmp dword [ebx], -1
    pop ebx
    je .none
    push eax
    mov byte [esp], 0
    mov eax, esp
    push run
    push run
    push 0
    push run
    push esi
    call {write_u8:#x}
    pop eax
.none: add esp, 8
    ret
load_run: inc dword [ecx + 4]
    pop esi
    ret
run: db "run", 0
shot_told:                              ; esi: who shoots, 110h into the player: nothing protects them from now on
    mov ecx, [esi + {wounds:#x}]
    jecxz .none
    mov dword [ecx + {protected:#x}], -1
.none: mov ecx, [esi + 0x10]
    mov ebx, [ecx + 0x18fa8]
    jmp {shot_is_told:#x}
rounds_loaded:                          ; cl: the rounds a world has, edi: the gun. More than it takes are as many as it takes
    pushfd
    cmp cl, [edi + 0x5E4]
    jbe .takes
    mov cl, [edi + 0x5E4]
.takes: popfd
    mov [edi + 0x5E5], cl
    jmp {rounds_are_loaded:#x}
clips_of: logs 1, 1
clips_start: logs 2, 1
clips_listen: logs 3, 1
clips_end: logs 4, 1
clips_save: logs 5, 2
clips_load: logs 6, 3
lies: opens 7                           ; the gun is put at a place
    put ecx
    copies 16, [esp + 8]
    closes 4
flash: logs 8, 1
shows: logs 9, 1
hides: logs 10, 1
bullet: opens 18
    put edi
    mov eax, [esp + 8]
    put eax
    copies 3, [esp + 12]
    copies 3, [esp + 16]
  %assign n 0
  %rep 4
    mov eax, [esp + 20 + n * 4]
    put eax
    %assign n n + 1
  %endrep
    movzx eax, byte [esp + 36]
    put eax
    closes 32
""".format(log=LOG, full=LOG + LOGGED - 0x50, extra=calls.EXTRA - calls.DATA, write_u8=0x1F3DE0, rounds_are_loaded=ROUNDS_ARE_LOADED,
           wounds=MODEL - SHOOTER, protected=PROTECTED, shot_is_told=SHOT_IS_TOLD)


def told_of(table, *methods):
    return "".join(f"    mov dword [{table + at:#x}], {label}\n" for at, label in methods)


CHECK = Check(
    kinds=((of_a_life, 1.0),),
    own={**OWN, "gun": OWN["gun"] | frozenset(range(RECOIL + 0xC, RECOIL + 0x48, 4))},
    ported=((AWAITS, 0x2E0DD7), (SHOT, 0x2E25BC), (SPRINT_OVER, 0x2E264E), (0x2E27C0, 0x2E2934), (GIVE, 0x2E2A26), (START, 0x2E2CBD),
            (SHOW, 0x2E2DA6), (PUT_AWAY, 0x2E2EFA), (IS_AWAY, 0x2E2F27), (IS_SPRINTING, 0x2E30CA), (SAVE, 0x2E338D),
            (USER_DIES, 0x2E3483), (LOAD, 0x2E37F2), (IS_USABLE, 0x2E383B),
            # and what they alone called: of its spread, a shot and its pellets, what it saves
            (0x331050, 0x33114D), (0x331150, 0x331215), (0x3312F0, 0x33132E), (0x331480, 0x331540), (0x2E1D50, 0x2E1FAF), (0x2E1FB0, 0x2E2113),
            (0x2E2120, 0x2E2396), (0x2E4850, 0x2E48EA), (0x2E49F0, 0x2E4A6D), (0x32FEE0, 0x32FF62), (0x32FF70, 0x32FFEB),
            (0x31DA30, 0x31DAFC), (0x31DB00, 0x31DBF6), (0x331FF0, 0x3320AB), (0x3320B0, 0x332138)),
    entry=SAVE,
    told=1.0,
    # where a breath has swung back to, of one wholly out of breath: 1 less a sine that is 1 to its last bits, as
    # check_gun_026g.py has it (the plan's Differences, 2b)
    faint=(("gun", BREATH + 0x44),),
    untold=frozenset((
        # who listens to a channel is a small object of the game's own, which it puts away again
        0x2E0D82, 0x2E0D86, 0x2E0D8F, 0x2E2CDF, 0x2E2D38, 0x2E2D3C, 0x2E2D45, 0x2E36FE, 0x2E3702, 0x2E370B,
        0x2E23B6, 0x2E23D0, 0x2E23E1, 0x2E2426, 0x2E242D,                  # what it writes to its log of the dead who shoot
        0x2E2B45,                                                          # who keeps the ammunition is counted, never nobody
        0x2E48E0, 0x2E49FD, 0x2E4A4B,                                      # about 0, from 0
        0x2E4A41,                                                          # a whole number over 2^31
        0x2E33F5,                                                          # whoever dies has it idle: that begins nothing
        0x2E2079,                                                          # a shot straight along the map's third axis: by 1 or -1
        0x31DBE2, 0x31DBEC,                                                # a word of the three states that nobody reads
    )),
    setup=SETUP + STANDS_STILL + hit.NO_STATISTICS + stands_in(BULLET, "bullet") + stands_in(0x3320AB, "save_run") + stands_in(0x332138, "load_run")
    + stands_in(ROUNDS_LOADED, "rounds_loaded") + stands_in(SHOT_TOLD, "shot_told")
    + told_of(OF_A_GUN, (0x94, "lies"), (0xA4, "flash"), (0xA8, "shows"), (0xAC, "hides")),
    extra=TOLD,
    room=hit.MORE_ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 484, "the built exe's gun lives as the original's")
