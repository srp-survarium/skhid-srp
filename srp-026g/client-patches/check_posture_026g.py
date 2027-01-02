"""Whether how a player stands and moves is in the built exe (patch 486) as the original's: calls of both on
this machine's CPU (calls_026g.py):

    python check_posture_026g.py <the 0.26g survarium.exe> [--patched exe] [--cases n] [--seed n]

A case is a player with something in hand, and the machine the game makes for how they stand and move with it. They run, sprint,
crouch, jump out of every way to go and on the spot, tire, break legs, are hit, lose the ground and die; the clips that draw them
tell of their steps and of what comes in a jump, on time or not; a world has them, and they are put back as it has them; and what
they hold is put away. Compared are after every tick the state they are in and the part of a jump, all of the machine, what
their body is told, who listens to their clips, how often a clip is kept, and who hears of a jump. Other cases ask how fast they
go and what the last hits do to that."""
import struct

import calls_026g as calls
from calls_026g import BYTE, COPY_AT, Check, Program
from check_gun_026g import CLIP_OVER as GUNS_CLIP_OVER, DOES, FALLING, HEARD, HEARD_SIZE, HELD, IDLE, KEYS, NORMAL, NUMBERS, NUMBERS_SIZE, OWN, SETUP, SPEED, STRIKE, STRIKE_OVER, \
    UPDATE, WEIGHT, WORLD_OF_A_GUN, Whole, stands_in
from check_gun_life_026g import Life
from check_gun_numbers_026g import ACTIONS, AIMED, ALIVE, BROKEN, CLIPS, KEPT, STAMINA, TIRED, WEAPON, floats, patched, word
from check_player_events_026g import Zone
from check_player_numbers_026g import LINK, LIST, LISTS, STAMINA_SIZE, node
from check_world_things_026g import UPRIGHT

MAKE, TICK, START, LISTEN, SAVE, LOAD, PUT_AWAY = 0x2FAB70, 0x2FB980, 0x2FBA50, 0x2FBB30, 0x2FBBB0, 0x2FF970, 0x2FF4A0
OF_CLIPS, OF_STEPS, STAGGER_AT = 0x2DBB50, 0x2DC010, 0x2DBCD0
# the game's own, which the case has stand-ins for: what looks at the clips that play, and what else of what is held a world has
# and is put away
LOOK, MAKE_LOOK, ELSE_LOADED, ELSE_PUT_AWAY = 0x39EDE0, 0x344440, 0x330A20, 0x2E57E0
#: Behind the jump the game makes the three ways between its parts, 30h each. Each has a predicate, a plain function (0x372420),
#: in a buffer of 24 bytes that is copied from the stack (0x1EE923): its invoker (0x2E4AD0) reads the first word of it, and the
#: next two are what the stack held. The original's own differ with its stack, and ours holds other leftovers since an entry of
#: ours takes less of it (docs/PLAN-RUST-ENGINE.md, Differences)
LEFT_ON_THE_STACK = frozenset(0x260 + 0x30 * way + at for way in range(3) for at in (0x1C, 0x20))
#: The game's console setting of a long jump, which its startup.cfg may set: at this share of the most a step goes, or
#: faster, a jump forward is a long one. A row sets it to something else, in both exes: no port has it as a constant
LONG_JUMP_FACTOR = 0xA710D4
#: and the setting of how long the clips before a jump out of a sprint take to come in, s, which hurries the step before
#: it: 0.1 in the exe, 0.040 in the game's startup.cfg (a port had 0.1 as a constant, and every such jump parted from the
#: released game)
JUMP_PREPARE = 0xA6FB48
#: where a player has the clips that play: what is counted there is who looks at them
PLAYING = 0xE850
#: the numbers of a kit that the game has no use for, and our own skills and modifiers have
OURS = (37, 40, 42, 43, 45, 47)
#: the methods of how one jumps and of the dead, of a battery, and of who looks for a foot
OF_A_JUMP, OF_THE_DEAD, OF_A_BATTERY, OF_A_FOOT = 0xA1A16C, 0xA1A2A0, 0xA13DBC, 0xA135BC
# the things of a set of clips: a sprint's and a jump's, first the first person's; the deaths, and how many
SPRINTS, JUMPS, DEATHS, SET = (0x468, 0x8F8), (0x480, 0x910), ((0x590, 0x594), (0xA20, 0xA24)), 0xA28
# a player's: the config's speeds, their stagger, who hears them
SPEEDS, LEAST_JUMP, BLOWS, STAGGER, MOST_STAGGER, JUMP, HEARERS, SPRINTS_NOW = 0x15C, 0x308, 0x2E8, 0x2F4, 0x31C, 0x338, 0x4C8, 0x748
#: what those are made for: a jump's from the fifth on
OF_A_LEAP = 0x1B4
#: the machine's: its states, the one now; what it is about, and the foot on the ground
MACHINE = 8
NOW, SET_OF, MACHINE_SIZE = 0x18, 0x40, 0x54
#: the game makes the seven states at once, the first things a case takes memory for; behind the jump are the ways between its parts
STATES_SIZE, STATES = 0x3A0, [calls.ROOM + at for at in (0, 0x30, 0x60, 0xD0, 0x300, 0x330, 0x360)]
SPRINTING, JUMPING = STATES[2:4]
PART, PART_SIZE = JUMPING + 0x128, 0x34
#: what is found of the clips that play, and who was told of a sprint: where the stand-ins have it
FOUND, TOLD = HEARD + HEARD_SIZE, HEARD + HEARD_SIZE + 0x10
#: the case's own calls: a clip tells something; and one is chosen for a part of a jump, as drawing them does
CLIP_TELLS, CHOOSES, OF_A_CALL, STILL_FEELS = (calls.EXTRA + 0xC0 + 0x10 * n for n in range(4))
CLIP_OVER, STEP, LEAPS = 1, 2, int.from_bytes(b"jump", "little")
FORWARD, BACK, LEFT, RIGHT, SPRINT = 1, 2, 4, 8, 0x200
WAYS = (FORWARD, BACK, LEFT, RIGHT, FORWARD | LEFT, FORWARD | RIGHT, BACK | LEFT, BACK | RIGHT)
WORLD = 0x30


class Moving(Whole):
    """A player who moves, with a gun or a battery in hand."""

    reader, saved = Life.reader, Life.saved

    def begins(self, program):
        rng = self.rng
        found = word(rng.choice((0, 1))) + floats(rng.uniform(0, 1.2), rng.choice((1.0, rng.uniform(0.3, 2)))) + bytes(0x24)
        assert program.put(found) == FOUND

    def body(self):
        """With the machine of how they move, before anything else takes memory."""
        super().body()
        rng, program = self.rng, self.program
        self.clip = [program.put(patched(bytes(0xE0), (0xDC, word(1000)))) for _ in range(6)]
        some = lambda n: struct.pack(f"<{n}I", *(rng.choice((*self.clip, *self.clip, 0)) for _ in range(n)))
        self.ways_to_die = rng.choice((1, 2, 3))
        deaths = [struct.pack("<3I", *rng.sample(self.clip, 3)) for _ in DEATHS]
        self.set = program.put(patched(
            bytes(SET), *((at, some(6)) for at in SPRINTS), *((at, some(0x40)) for at in JUMPS),
            *((at, word(program.put(made)) + word(self.ways_to_die)) for (at, _), made in zip(DEATHS, deaths))))
        self.clips = program.put(patched(bytes(0x210), (0x48, word(self.set) + word(self.player)), (0x1F8, word(self.player))))
        self.moves = self.clips + MACHINE
        self.is_at(self.weapon, (CLIPS, word(self.clips)))
        program.call(MAKE, eax=rng.randrange(1 << 32), edi=self.moves)
        self.pours(self.moves + SET_OF, word(self.set) + word(self.player))
        for state in STATES:
            program.write(state + 0x1C, self.player)

    def __init__(self, rng, program, gun_goes_on=False):
        self.rng = rng
        self.gun_goes_on = gun_goes_on or rng.random() < 0.3                             # what it does is its own then, and never put otherwise
        super().__init__(rng, program)
        carries = program.put(patched(bytes(0x30), (0x20, word(rng.choice((1, 2, 3, 3))))))
        self.battery = program.put(patched(bytes(0x280), (0, word(OF_A_BATTERY)), (0x178, word(carries)), (0x1AC, word(self.clips)),
                                           (0x260, word(self.inventory))))
        speeds = [rng.uniform(0.4, 1.6) for _ in range(13)] + [rng.uniform(0.1, 0.9) for _ in range(13)]
        leaps = [rng.uniform(1, 7) for _ in range(8)]
        self.runs, self.sprints = rng.uniform(2, 4), rng.uniform(4, 7)
        self.zones = [Zone(rng, program.put) for _ in range(rng.choice((0, 1, 2)))]
        heard = program.put(b"".join(word(zone.hears) for zone in self.zones) or bytes(4))
        self.is_at(self.player, (SPEEDS, floats(*speeds)), (OF_A_LEAP + 4 * 5, floats(*leaps)),
                   (0x1E8, floats(self.runs, self.sprints, rng.uniform(0.2, 3), rng.uniform(0.2, 5))), (LEAST_JUMP, floats(rng.uniform(0.5, 5))),
                   (HEARERS, word(heard) + word(heard + 4 * len(self.zones))))
        self.goes = 0

    def is_made(self):
        rng, program = self.rng, self.program
        for at, name in ((SPRINTING + 0x30, 0), (SPRINTING + 0x50, 1), (JUMPING + 0x150, 2), (JUMPING + 0x170, 3)):
            if rng.random() < 0.8:
                self.pours(at, word(OF_A_CALL) + word(0) + word(name) + word(0))
        self.is_well()
        program.write(LONG_JUMP_FACTOR, struct.unpack("<I", floats(rng.choice((1.0, 1.0, 0.1, 2.5))))[0])
        program.write(JUMP_PREPARE, struct.unpack("<I", floats(rng.choice((0.04, 0.04, 0.1, 0.25))))[0])
        # they go aside too, and up a slope; how their speed is mixed of a walk's and of one who aims
        for at, most in ((FALLING - 4, 9), (FALLING + 4, 9), (NORMAL, 3), (NORMAL + 8, 3)):
            program.write(self.controller + NUMBERS + at, struct.unpack("<I", floats(rng.uniform(-most, most)))[0])
        for _ in range(rng.choice((0, 3))):
            program.call(LINK, ecx=node(rng, program, 20), edx=self.kit)
        if rng.random() < 0.2:
            program.write(self.controller + 0x200, 0)                       # a life can begin where one has to crouch
        for kind in OURS:
            program.write(self.kit + kind * 4, 0)
        program.write(self.player + PLAYING, program.put(word(1)))
        program.call(START, rng.randrange(1 << 32), esi=self.moves)
        program.call(LISTEN, edi=self.moves)
        self.is_seen()

    def is_well(self):
        """Nothing is in the way of anything."""
        program = self.program
        for at, value in ((self.player + ALIVE, 1), (self.player + TIRED, 0), (self.player + STAGGER + 0xC, 0), (self.wounds + BROKEN, 0),
                          (self.controller + 0x200, 1 << 16), (self.inventory + WEIGHT, 0), (self.player + STAMINA + 0x6C, 0x42C80000)):
            program.write(at, value)
        self.falls(False)

    def holds(self, keys):
        self.goes = keys
        self.program.write(self.player + ACTIONS, keys)

    def does_something(self):
        """They want something else."""
        rng, program = self.rng, self.program
        what, way = rng.random(), rng.choice(WAYS)
        forward = rng.choice((FORWARD, FORWARD, FORWARD | LEFT, FORWARD | RIGHT))
        if self.goes & SPRINT and rng.random() < 0.2:                       # with both arms broken nobody aims
            program.write(self.wounds + BROKEN, rng.choice((0, 1, 2, 2)) << 8)
            self.holds(self.goes | KEYS["aim"])
        elif self.goes & SPRINT and rng.random() < 0.2:                     # nobody stops in the middle of a strike, but with a battery
            self.puts(*rng.choice(((self.weapon + DOES, self.states[STRIKE]), (self.player + HELD, self.battery))))
            self.holds(rng.choice((0, FORWARD)))
        elif what < 0.2:
            self.holds(forward | SPRINT)
        elif what < 0.36:                                                   # out of a sprint, or nearly
            speed = rng.choice((self.sprints * 2, self.sprints * 2, self.runs, 0.1))
            program.write(self.player + SPEED + 0x34, struct.unpack("<I", floats(speed))[0])
            self.holds(forward | SPRINT | KEYS["jump"])
        elif what < 0.44:
            program.write(self.player + SPEED + 0x34, struct.unpack("<I", floats(rng.uniform(0, 8)))[0])
            self.holds(way | KEYS["jump"])
        elif what < 0.5:
            self.holds(KEYS["jump"])
        elif what < 0.58:
            self.holds(way)
        elif what < 0.64:
            self.holds(rng.choice((0, way)) | KEYS["crouch"])
        elif what < 0.7:
            self.holds(rng.choice((0, way)) | KEYS["aim"] | rng.choice((0, KEYS["crouch"])))
            program.write(self.wounds + BROKEN, rng.choice((0, 0, 1, 2)) << 8)
        elif what < 0.74:
            self.holds(0)
        elif what < 0.77:
            self.holds(rng.randrange(1 << 12))
        else:
            self.is_changed()

    def is_changed(self):
        """Something else is with them."""
        rng, program = self.rng, self.program
        for at, value in rng.sample((
                (self.player + ALIVE, rng.choice((0, 1))), (self.player + TIRED, 1), (self.wounds + BROKEN, rng.randrange(3) | rng.randrange(3) << 8),
                (self.player + STAGGER + 0xC, rng.choice((0xBE99999A, 0xB727C5AC, 0xB8D1B717))),
                (self.controller + 0x200, rng.choice((0, 0, 1 << 16, 0x100, 0x1010000))), (self.inventory + WEIGHT, 0x42F00000),
                (self.player + STAMINA + 0x6C, 0), (self.player + HELD, self.battery), (self.player + HELD, self.weapon),
                (self.controller + NUMBERS + FALLING, rng.choice((0xC0A00000, 0x40A00000))), (self.weapon + DOES, self.states[IDLE]),
                (self.weapon + AIMED, rng.choice((0, 1)) | self.double << 8)), rng.choice((1, 1, 2))):
            self.puts(at, value)

    def puts(self, at, value):
        if at != self.weapon + DOES or not self.gun_goes_on:
            self.program.write(at, value)

    def clips_tell(self):
        """What comes in the clips: what they wait for as a rule, and not only that."""
        rng, program = self.rng, self.program
        if rng.random() < 0.6:
            program.call(CHOOSES, self.moves, rng.choice(self.clip), rng.randrange(4))
        for _ in range(rng.choice((1, 1, 2, 3))):
            channel = rng.choice((CLIP_OVER, STEP, LEAPS, LEAPS))
            program.call(CLIP_TELLS, self.moves, self.event, channel, rng.random() < 0.15, rng.choice((0, 0, 0, 0, 1, 2)), rng.random() < 0.9)
            program.dump("event", "what a clip is told to do then", 4, esi=self.event + 0x24)

    def goes_on(self):
        """With what their gun does, which may have them move on once more."""
        if self.gun_goes_on and self.rng.random() < 0.8:
            self.program.call(UPDATE, ecx=self.weapon)
        else:
            self.program.call(TICK, edi=self.moves)
        self.is_seen()

    def is_seen(self):
        program = self.program
        program.dump("machine", "how they move", MACHINE_SIZE, esi=self.moves)
        program.dump("state", "the state they are in", 0x30, kind=COPY_AT, eax=self.moves + NOW)
        program.dump("jump", "their jump", 0x1A0, esi=JUMPING)
        program.dump("body", "what their body is told", 8, esi=self.controller + 0x200)

    def part(self):
        """Only of one who is in a jump."""
        self.program.dump("part", "the part of a jump", PART_SIZE, kind=COPY_AT, eax=PART)

    def is_put_back(self):
        """A world has it, and it is put back as that has it."""
        program = self.program
        room, packet, writer = self.saved(WORLD)
        program.call(SAVE, writer, ecx=self.moves, eax=writer)
        program.dump("world", "what a world has of it", WORLD, esi=room)
        program.dump("saved", "how long that is", 4, esi=packet + 12)
        self.is_put_away()
        if self.rng.random() < 0.5:
            self.is_well()
        reader = self.reader(room, WORLD)
        program.call(LOAD, reader, 0, 0, ecx=self.clips)
        program.dump("saved", "how much of a world is read", 4, esi=reader + 4)
        program.call(LISTEN, edi=self.moves)
        self.is_seen()

    def is_put_away(self):
        self.program.call(PUT_AWAY, 0, ecx=self.clips)
        self.program.dump("machine", "how they moved", MACHINE_SIZE, esi=self.moves)

    def is_kept(self):
        program, player = self.program, self.player
        program.dump("states", "all they can be in", STATES_SIZE, esi=calls.ROOM)
        self.listeners()
        for clip in self.clip:
            program.dump("clip", "how often a clip is kept", 4, esi=clip + 0xDC)
        for zone in self.zones:
            zone.is_kept(program)
        program.dump("told", "who hears of a sprint", 0x10, esi=TOLD)
        program.dump("body", "their body", NUMBERS_SIZE, esi=self.controller + NUMBERS)
        program.dump("player", "the jump they are in", 4, esi=player + JUMP)
        program.dump("player", "whether they sprint", 4, esi=player + SPRINTS_NOW)
        program.dump("stamina", "their stamina", STAMINA_SIZE, esi=player + STAMINA)
        program.dump("gun", "the gun", WEAPON, esi=self.weapon)


def of_moves(rng):
    program = Program("how a player moves")
    one = Moving(rng, program)
    one.is_made()
    saved = rng.choice((None, None, rng.randrange(2, 9)))
    for step in range(9):
        if rng.random() < 0.7:
            one.does_something()
        if rng.random() < 0.75:
            one.clips_tell()
        one.goes_on()
        if step == saved:
            one.is_put_back()
    if rng.random() < 0.8:
        one.is_put_away()
    one.is_kept()
    return program


def of_a_gun_in_use(rng):
    """What their gun does lets them go on to a sprint, a jump or the eye, or holds them back: the gun has them move once more."""
    program = Program("how a player moves by what their gun does")
    one = Moving(rng, program, gun_goes_on=True)
    one.is_made()
    # one who sprints strikes, and would stop: they do once the strike is over. Or whatever comes
    stops = [(FORWARD | SPRINT, 2), (FORWARD | SPRINT | KEYS["strike"], 2), (rng.choice((FORWARD, 0)), 1), (None, 1), (None, 1)]
    if rng.random() < 0.5:
        one.is_well()
    plan = [keys for keys, steps in stops for _ in range(steps)] if rng.random() < 0.6 else []
    for step in range(12):
        what = rng.random()
        if step < len(plan):
            if plan[step] is not None:
                one.holds(plan[step])
            elif step == len(plan) - 2:
                for event in (GUNS_CLIP_OVER, STRIKE_OVER):
                    one.hears(event, rng.randrange(4), one.weapon)
            program.call(UPDATE, ecx=one.weapon)
            one.is_seen()
            continue
        if what < 0.5:
            also = rng.choice(((), ("strike",), ("strike",), ("aim",), ("aim", "reload"), ("aim", "strike"), ("aim", "fire"), ("fire",), ("jump",)))
            one.holds(rng.choice((FORWARD, FORWARD | SPRINT, FORWARD | SPRINT, 0)) | sum(KEYS[key] for key in also))
        elif what < 0.6:
            one.does_something()
        for event in rng.choice(((), (GUNS_CLIP_OVER,), (GUNS_CLIP_OVER, STRIKE_OVER), (STRIKE_OVER,))):
            one.hears(event, rng.randrange(4), rng.choice((one.weapon, one.player)))
        program.call(UPDATE, ecx=one.weapon)
        one.is_seen()
    one.is_kept()
    return program


def of_a_leap(rng):
    """A jump out of a sprint, seen by its clips from its beginning to its end; a world may have it on the way."""
    program = Program("how a player leaps")
    one = Moving(rng, program)
    one.is_made()
    way = rng.choice((FORWARD, FORWARD | LEFT, FORWARD | LEFT, FORWARD | RIGHT, FORWARD | RIGHT))
    one.holds(way | SPRINT)
    one.goes_on()
    speed = rng.choice((one.sprints * 2, one.sprints * 2, one.sprints * 2, rng.uniform(1, one.sprints)))
    program.write(one.player + SPEED + 0x34, struct.unpack("<I", floats(speed))[0])
    one.holds(way | SPRINT | KEYS["jump"])
    one.goes_on()
    one.holds(rng.choice((way, way | SPRINT, way | SPRINT | KEYS["jump"])))
    saved = rng.randrange(8)
    for step in range(8):
        if step == saved:
            one.is_put_back()
        if step == 4 and rng.random() < 0.5:
            one.falls(True)
        elif step == 6:
            one.falls(False)
        for another in rng.choice(((0,), (0,), (1,), (0, 1))):
            program.call(CLIP_TELLS, one.moves, one.event, rng.choice((CLIP_OVER, STEP, LEAPS)), another, rng.choice((0, 0, 0, 1)), 1)
            program.dump("event", "what a clip is told to do then", 4, esi=one.event + 0x24)
        one.goes_on()
    one.is_kept()
    return program


def of_a_pace(rng):
    """How fast they go, asked for every way to."""
    program = Program("how fast a player goes")
    one = Moving(rng, program)
    player = one.player
    slowed = program.put(struct.pack("<2IIf", 0, 0, 4, rng.uniform(-0.6, 0.0)))
    program.call(LINK, ecx=slowed, edx=one.kit)
    for _ in range(rng.choice((0, 3))):                                     # in no order, which their sum has a bit of
        program.call(LINK, ecx=node(rng, program, rng.choice((4, 20, 20))), edx=one.kit)
    for kind in OURS:
        program.write(one.kit + kind * 4, 0)
        program.write(one.kit + LISTS + kind * LIST + 4, 0)
    now = rng.randrange(1000, 1 << 23)
    # most hits are over soon, and they are in the order they came in
    came = sorted(now - rng.choice((0, 50, 100, 300, 900, 1000)) for _ in range(rng.randrange(5)))
    felt = program.put(bytes(8 * max(len(came), 1)))
    blows = program.put(b"".join(word(at) + floats(rng.uniform(-0.4, 0.5)) for at in came) or bytes(8))
    one.is_at(player, (BLOWS, word(blows) + word(blows + 8 * len(came)) if came else bytes(8)), (STAGGER + 8, word(4) + floats(0.0)),
              (MOST_STAGGER, floats(rng.uniform(0.1, 0.9), rng.choice((0.1, 0.3, 1.0)))))
    program.call(LINK, ecx=player + STAGGER, edx=one.kit)
    program.write(one.moves + NOW, rng.choice(one.postures))
    if rng.random() < 0.5:
        one.is_well()
        one.holds(SPRINT | FORWARD)
        program.write(one.moves + NOW, SPRINTING)
    for _ in range(6):
        way = rng.choice((0, 1, 6, 7, 12, 13, 18, 19, 24, 25, 30, 31, 36, 37, 42, 43, 48, 49))
        asked = program.call(OF_CLIPS, player, rng.choice((0, 0, 1, 2)), rng.choice((0, 1, 2, 2, 3)), rng.choice((0, 1)), eax=way)
        program.gives_float(asked, "how fast its clips go")
        if rng.random() < 0.5:
            program.write(player + ACTIONS, rng.choice((SPRINT | FORWARD, FORWARD, 0)))
            program.write(player + HELD, rng.choice((one.weapon, one.weapon, one.battery)))
        program.gives_float(program.call(OF_STEPS, eax=player), "how far its steps go")
        if rng.random() < 0.6:
            now += rng.choice((0, 50, 200, 500))
            program.gives(program.call(STAGGER_AT, now, eax=player), "whether it staggers otherwise", BYTE)
            program.dump("stagger", "how much it staggers", 0x18, esi=player + BLOWS)
            if came:
                program.call(STILL_FEELS, player, felt, len(came))
                program.dump("blows", "the hits it still feels", 8 * len(came), esi=felt)
    return program


CHECK = Check(
    kinds=((of_moves, 0.3), (of_a_leap, 0.2), (of_a_pace, 0.15), (of_a_gun_in_use, 0.35)),
    own={**OWN, "states": LEFT_ON_THE_STACK},
    ported=((0x7EF90, 0x7F048), (0x7F050, 0x7F0F1), (0x2D5BC0, 0x2D5CC8), (0x2D5CD0, 0x2D5CF5), (0x2D6420, 0x2D6468), (0x329710, 0x32978D),
            (0x329C60, 0x329CC1), (0x2D7920, 0x2D7990), (OF_CLIPS, 0x2DBC9D), (STAGGER_AT, 0x2DBE45), (0x2DBF40, 0x2DC00E), (OF_STEPS, 0x2DC0AF), (0x2F0980, 0x2F0A70),
            (TICK, 0x2FB9F2), (START, 0x2FBB11), (LISTEN, 0x2FBBAC), (SAVE, 0x2FBC14), (0x2FBC20, 0x2FBF90), (0x2FC000, 0x2FC01F),
            (0x2FC1F0, 0x2FC2F0), (0x336A10, 0x336AC0), (0x337040, 0x33724E), (0x337280, 0x3373E0), (0x337480, 0x337630), (0x337810, 0x337850),
            (0x338330, 0x338540), (0x341610, 0x341850), (0x3421D0, 0x342420), (0x342540, 0x342620), (0x342A50, 0x342CF0), (0x3432E0, 0x343600),
            (0x3440E0, 0x344380), (0x3446B0, 0x344730), (UPDATE, 0x2E0C92)),
    entry=TICK,
    told=1.0,
    more_turned=4,
    untold=frozenset(UPRIGHT | {
        0x2D5BE6, 0x2D5C90,                                                # nobody asks for those that are added together
        0x2DBD19,                                                          # of a hit more than 2^31 ms ago
        0x2F0990,                                                          # both ways go on alike
        0x2FB9DD,                                                          # of a gun that is not at the eye: lowering it changes nothing
        0x2FBAB8,                                                          # a constant
        0x2FBCFB, 0x2FBD17,                                                # of one who would sprint on, so moves: they do not come to stand
        0x337133,                                                          # by 1
        0x342C67, 0x342C94, 0x342C99, 0x342C9E, 0x342CA3, 0x342CCC,        # how a call for later is kept, copied and dropped: ours is none
    }),
    patched=((0x2DBC4A, b"\x76\x38", b"\x90" * 2),),                         # what helps one who aims to go counts (README.md)
    setup=SETUP + stands_in(LOOK, "looks") + stands_in(MAKE_LOOK, "makes_look")
    + "".join(f"    mov byte [{at:#x}], 0xC3\n" for at in (ELSE_LOADED, ELSE_PUT_AWAY)),
    extra=WORLD_OF_A_GUN.replace("yes: mov al, 1\n    ret\n", """times 0xC0 - ($ - $$ - {extra}) db 0
    jmp clip_tells
times 0xD0 - ($ - $$ - {extra}) db 0
    jmp chooses
times 0xE0 - ($ - $$ - {extra}) db 0
    dd nothing, is_called
times 0xF0 - ($ - $$ - {extra}) db 0
    jmp still_feels
yes: mov al, 1
    ret
""".replace("{extra}", str(calls.EXTRA - calls.DATA)), 1) + f"""
clip_tells:                             ; (the machine, an event, its letters, whether the clip is another, the interval, whose)
    push ebp
    mov ebp, esp
    push edi
    push esi
    mov esi, [ebp + 8]
    mov edi, [ebp + 12]
    mov eax, [esi + {NOW:#x}]
    mov edx, 0x77
    mov ecx, 1
    cmp dword [eax], {OF_A_JUMP:#x}
    jne .falls
    mov eax, [eax + 0x128]
    mov edx, [eax + 0x1C]
    movzx ecx, byte [eax + 0x24]
    jmp .is
.falls: cmp dword [eax], {OF_THE_DEAD:#x}
    jne .is
    movzx eax, byte [eax + 0x30]
    mov edx, [esi + {SET_OF:#x}]
    mov edx, [edx + 0x590]
    mov edx, [edx + eax * 4]
.is: cmp dword [ebp + 20], 0
    je .own
    mov edx, 0x66
.own: mov [edi + 4], edx
    mov eax, [ebp + 24]                 ; 0: the one that is waited for; else one more than it is
    dec eax
    js .waited
    mov ecx, eax
.waited: mov [edi + 0x21], cl
    mov al, [ebp + 28]
    mov [edi + 0x22], al
    mov byte [edi + 0x24], 0x7F
    push edi
    push dword [ebp + 16]
    call tells
    pop esi
    pop edi
    pop ebp
    ret 24
chooses:                                ; (the machine, a clip, an interval): of who is in a jump
    mov eax, [esp + 4]
    mov eax, [eax + {NOW:#x}]
    cmp dword [eax], {OF_A_JUMP:#x}
    jne .no
    mov eax, [eax + 0x128]
    mov ecx, [eax + 0x1C]
    jecxz .none
    dec dword [ecx + 0xDC]
.none: mov ecx, [esp + 8]
    inc dword [ecx + 0xDC]
    mov [eax + 0x1C], ecx
    mov cl, [esp + 12]
    mov [eax + 0x24], cl
.no: ret 12
is_called:                              ; (what a functor holds)
    mov eax, [esp + 4]
    mov eax, [eax]
    inc dword [{TOLD:#x} + eax * 4]
    ret
looks:                                  ; eax: the clips that play, (who looks, who is told whether to go on)
    mov eax, [esp + 4]
    cmp dword [eax], {OF_A_FOOT:#x}
    jne .step
    mov cl, [{FOUND:#x}]
    mov [eax + 8], cl
    ret 8
.step: mov ecx, [{FOUND + 4:#x}]
    mov [eax + 0x48], ecx
    mov ecx, [{FOUND + 8:#x}]
    mov [eax + 0x4C], ecx
    ret 8
still_feels:                            ; (a player, where to, how many at most): the hits, and nothing after them
    push esi
    push edi
    mov eax, [esp + 12]
    mov edi, [esp + 16]
    mov edx, [esp + 20]
    mov esi, [eax + {BLOWS:#x}]
    mov ecx, [eax + {BLOWS + 4:#x}]
    sub ecx, esi
    shr ecx, 2
    lea edx, [edx * 2]
    sub edx, ecx
    rep movsd
    mov ecx, edx
    xor eax, eax
    rep stosd
    pop edi
    pop esi
    ret 12
makes_look:                             ; (who looks, a set of clips, a player)
    push edi
    push ebx
    mov edi, [esp + 12]
    mov dword [edi], 0xA1D150
    mov edx, [esp + 16]
    mov ecx, 15
.clip: mov eax, ecx
    and eax, 3
    mov eax, [edx + 0x468 + eax * 4]
    mov [edi + 4 + ecx * 4], eax
    test eax, eax
    jz .no_clip
    inc dword [eax + 0xDC]
.no_clip: loop .clip
    mov dword [edi + 0x48], 0
    mov dword [edi + 0x4C], 0x3F800000
    mov eax, edi
    pop ebx
    pop edi
    ret 12
""",
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 486, "how the built exe's players stand and move is the original's")
