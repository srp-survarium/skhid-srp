#!/usr/bin/env python3
"""Patch 483 (the Rust gun over crates/game-core): a gun in its user's hands, of the original exe and of the built one, on
this machine's CPU (calls_026g.py):

    python check_gun_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a gun of some make, put together of what it can do as the game does it, with ammunition of some kinds; and its
user, who for a few seconds presses and lets go of keys, stands, runs, jumps, breaks arms, tires, dies, and takes another
thing in hand. The game's own movement asks the gun what they may do, brings it to the eye and takes it down. What the gun
does are the game's objects, which its own constructors link where there are any, and a clip's end is told to those who asked
for it. Compared are all of the gun after every tick, what it does and who listens to its clips, the ammunition, and all else
the gun writes of its user's. What each of the things it does comes to is check_gun_states_026g.py's."""
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program
from check_gun_numbers_026g import ALIVE, ACTIONS, AIMED, BREATH, BROKEN, CLIPS, EXTRA, INVENTORY, \
    KEPT, NEVER, POSTURE, STAMINA, TIRED, WEAPON, WOUNDED, Hands, floats, patched, stands, word

BUILD, GUN_TICK, UPDATE, CAN_SPRINT, CAN_JUMP, CAN_AIM, AIM, LOWER, EMPTY = \
    0x2DF780, 0x2E09E0, 0x2E0BA0, 0x2E3A10, 0x2E3A70, 0x2E3AA0, 0x2E1B50, 0x2E1BF0, 0x2E18E0
# the game's own, which the case has stand-ins for: its memory, and a type's name
MALLOC, TYPE_NAME = 0xE4F90, 0x420789
#: a tick of how who holds it moves
MOVES = 0x2FB980
#: how steep the ground may be that one can jump off, which the game computes when it starts
WALKABLE = 0x21E51D8
#: a player's body's: its last numbers, of them what it stands on, how fast it falls and whether it is in a jump. They are not in
#: its case but in the memory an exe hands out, far behind what any case takes
NUMBERS, NORMAL, FALLING, NUMBERS_SIZE = 0x2C700, 0x10, 0x74, 0x88
#: a gun's methods, and a set of grenades'
OF_A_GUN, OF_GRENADES = 0xA11094, 0xA14824
# a player's
HELD, WANTED, SPEED, CONTROLLER, STUNNED, HOLDS_NOTHING = 0x128, 0x12C, 0x300, 0x494, 0x738, 0x17
# an inventory's, and an item's
SLOTS, GRENADE_SLOT, WEIGHT, WEIGHT_DIRTY, ITEM_OF, ENTRY, COUNT, STACKS = 0x10C, 0x17C, 0x180, 0x184, 0x250, 0x25C, 0x260, 0x22A
# a gun's
KEPT_STATES, MACHINE, DOES, AMMO_SLOTS, KINDS, FIRES, ROUNDS, AT_HAND, CHAMBER, LOADS_ITSELF = \
    0x2F0, 0x320, 0x330, 0x5AC, 0x5B0, 0x5E0, 0x5E4, 0x5EC, 0x5F0, 0x5F4
#: of what shoots, how many of its burst are left
QUEUED = 0x13C
#: when another kind of ammunition was asked for
CHOSEN_AT = 0x5A8
#: The game's console settings that a gun reads: its startup.cfg may set each, so no port has the exe's value as a constant.
#: A row sets them to something else, in both exes: how far out a shot and a pellet go (two floats), and how long one can
#: choose another kind of ammunition, ms
SIGMAS, SWITCH_DELAY = 0xA7108C, 0xA71094
CALLBACK = 0x338
#: the methods of how one stands
OF_A_POSTURE, OF_A_GRENADE = calls.EXTRA + 0x60, calls.EXTRA + 0x80
#: a grenade's: how many keep it, when it goes off, that it is no more; past it all that it was told as it was armed and thrown
GRENADE_KEPT, ENDS, SPENT, ARMED, THROWN, GRENADE = 0xF0, 0x14C, 0x154, 0x160, 0x170, 0x1C0
#: a set's: its world, its grenades, how hard one is thrown, its fuse; a world's bullets, which count the blasts too, and its first step
WORLD_OF, HAS_GRENADES, POWER, FUSE, BULLETS, FIRST_STEP = 0x248, 0x268, 0x2B8, 0x2BC, 0x18F58, 0x18FBC
#: who has an inventory; a player as what is hit, with its table, and where they are
HOLDER, IS_HIT, OF_WHO_IS_HIT, WHERE, BONE = 0x174, 0x118, 0xA10B24, 0x40C, 0x2DA540
# what a gun does: how many have it, whose gun it is, its number, whether it is done, its clips and which of them it waits for,
# whether a throw's part lets its gun do something else, and here, behind what the largest of them has, the clips themselves
HAVE_IT, OF_GUN, ID, IS_AWAY, DONE, HAS_CLIPS, AWAITED, FREES, OWN_CLIPS, STATE = \
    0xE8, 0x120, 0x124, 0x12C, 0x12D, 0x130, 0x134, 0x13C, 0x1C0, 0x1F0
SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE, PREVIEW = range(1, 10)
#: the methods of each, by what kind of gun it is; those it is loaded by rounds and throws with, and what makes both of these
METHODS = {SHOW: 0xA04CF4, HIDE: 0xA04D70, IDLE: 0xA14B9C, RELOAD: 0xA04DEC, FIRE: 0xA04EE4, CHAMBERS: 0xA04E68, STRIKE: 0xA05438}
KINDS_OF_GUN = {"a gun": {}, "a pistol": {IDLE: 0xA151AC, RELOAD: 0xA051CC, FIRE: 0xA05248},
                "two barrels": {IDLE: 0xA15038, RELOAD: 0xA050D4, FIRE: 0xA05150}, "round by round": {}}
LOADING, THROWING = (0xA04F60, 0xA04FDC, 0xA05058), (0xA052C4, 0xA05340, 0xA053BC)
MAKE_LOADING, MAKE_THROW = 0x339900, 0x33A020
#: what the lobby's gun does, its only state, which 0x24B550 puts into its machine; and how the lobby's character stands
#: and moves (0x296AB0)
ON_VIEW, SHOWN = 0xA0D300, (3, 0)
#: a resource's constructor, whose count of those who have it a state then has, and who keeps count of all of them
MAKE_RESOURCE, COUNT_RESOURCE = 0xF70F0, 0xF17E0
#: where the original says that a shot has come with none left of its burst: here it never does
SAYS_IT_IS_EMPTY = 0x30EC1F
#: and that a dead player shoots, which nothing comes of either way
SAYS_THEY_ARE_DEAD = 0x2E23E1
KEYS = {"jump": 0x10, "fire": 0x20, "reload": 0x40, "aim": 0x80, "crouch": 0x100, "sprint": 0x201, "way to fire": 0x400,
        "ammunition": 0x800, "breath": 0x100000, "strike": 1 << 27}

#: who listens to the clips of a gun's user: the first thing of a case. Of each which event, the key it goes by, the object it is
#: of, how it is bound and to which function (nothing for a state's, which each exe has its own), and which object's events;
#: the last two are only for the stand-in that tells them. Behind them all, how many there are
HEARD, HEARERS, HEARER = calls.FRAME + calls.THINGS, 20, 0x20
LISTENS, HEARD_SIZE = HEARERS * HEARER, HEARERS * HEARER + 0x10
SUBSCRIBE, UNSUBSCRIBE, STOP_SOUNDS = 0x391C40, 0x3921A0, 0x297BC0
#: the events, by their first letters
CLIP_OVER, STRIKE_OVER, SHOOT = 1, 3, int.from_bytes(b"shoo", "little")
#: the case's own calls: a clip's event, of what the gun does now; and all its clips end till it does nothing
CLIP, RESTS = calls.EXTRA + 0x40, calls.EXTRA + 0x50


class Whole(Hands):
    """A gun with all it does, and somebody who does everything."""

    def __init__(self, rng, program):
        assert program.put(b"", HEARD_SIZE) == HEARD
        self.wrote(program, HEARD, (0, bytes(HEARD_SIZE)))
        self.begins(program)
        super().__init__(rng, program)
        self.event = program.put(bytes(0x28))
        self.body()
        self.make()

    def begins(self, program):
        """Room for what a case has at a place of its own."""

    @staticmethod
    def wrote(program, thing, *places):
        """What a thing holds at first."""
        offset = thing - calls.FRAME - calls.THINGS
        program.things = patched(program.things, *((offset + at, what) for at, what in places))

    def is_at(self, thing, *places):
        self.wrote(self.program, thing, *places)

    def pours(self, to, made):
        """Memory is this now."""
        self.program.op(calls.COPY, ecx=len(made) // 4, edi=to, esi=self.program.put(made))

    def falls(self, does):
        self.program.write(self.controller + NUMBERS + FALLING, 0xC0A00000 if does else 0)

    def body(self):
        """What the game's movement asks of a player."""
        rng, program = self.rng, self.program
        #: in the air, on the ground
        self.controller = program.put(patched(bytes(0x210), (0x202, bytes((rng.choice((0, 1, 1, 1)),)))))
        self.pours(self.controller + NUMBERS, patched(bytes(NUMBERS_SIZE), (4, floats(0.05, 16.5)), (NORMAL, floats(0.0, 1.0, 0.0))))
        self.inventory = program.put(patched(bytes(0x190), (GRENADE_SLOT, word(HOLDS_NOTHING)), (WEIGHT, floats(rng.uniform(0, 60))),
                                             (HOLDER, word(self.player + WOUNDED))))
        self.is_at(self.player, (IS_HIT, word(OF_WHO_IS_HIT)), (WHERE, floats(
            0.6, 0.0, 0.8, 0, 0.0, 1.0, 0.0, 0, -0.8, 0.0, 0.6, 0, *(rng.uniform(-90, 90) for _ in range(3)), 1)))
        for at, value in ((INVENTORY, self.inventory), (HELD, self.weapon), (WANTED, self.weapon),
                          (CONTROLLER, program.put(word(self.controller)))):
            program.write(self.player + at, value)
        # they come after the seven that one moves in, as the lobby's does: a gun alone moves nobody (check_posture_026g)
        states = [program.put(patched(bytes(0x30), (0, word(OF_A_POSTURE)))) for _ in range(7 + 4)]
        for one, after in zip(states, states[1:]):
            program.fill(one + 4, word(after))
        self.postures = states[7:]
        for one in self.postures:
            kind, motion = stands(rng)
            program.fill(one + 0x20, word(kind) + word(motion))
            program.fill(one + 0x2B, bytes((rng.choice((0, 1, 1, 1)), rng.choice((0, 0, 1)))))
        program.fill(self.clips + 0x10, word(len(states)) + word(0) + word(states[0]) + word(states[-1]) + word(self.postures[0]))

    def item(self, table, count, stacks, more=()):
        program = self.program
        entry = self.entries + (0 if stacks else 4)
        made = patched(bytes(0x2B0), (0, word(table)), (KEPT, word(9)), (ITEM_OF, word(self.inventory)), (ENTRY, word(entry)),
                       (COUNT, struct.pack("<H", count)), (0x26C, floats(1.0)), *more)
        return program.put(made)

    def make(self):
        rng, program, weapon = self.rng, self.program, self.weapon
        # two entries of the items' dictionary in one: a stack's, and one thing's
        self.entries = program.put(patched(bytes(0x230), (STACKS, b"\1")))
        self.kinds = rng.choice((1, 1, 2, 3))
        items = [self.item(0, rng.choice((0, 0, 1, 3, 30, 200)), rng.random() < 0.9) for _ in range(self.kinds)]
        now, chamber = rng.randrange(self.kinds), rng.random() < 0.7
        have = [n == now or rng.random() < 0.8 for n in range(self.kinds)]
        slots = [0] * 23
        self.items, self.had = items, [n for n in range(self.kinds) if have[n]]
        for n, item in enumerate(items):
            slots[2 + n] = item if have[n] else 0
        if rng.random() < 0.5:
            self.grenade = grenade = program.put(patched(
                bytes(GRENADE), (0, word(OF_A_GRENADE)), (GRENADE_KEPT, word(9)), (ENDS, word(rng.choice((NEVER, NEVER, 5)))),
                (SPENT, bytes((rng.choice((0, 0, 1)),)))))
            two, self.blasts = program.put(word(grenade) * 2), program.put(word(0) + word(rng.randrange(1 << 31)))
            world = program.put(patched(bytes(0x70), (0, word(self.blasts)), (FIRST_STEP - BULLETS, word(50)))) - BULLETS
            slots[8] = self.grenades = self.item(OF_GRENADES, rng.choice((0, 1, 2)), rng.random() < 0.7, (
                (HAS_GRENADES, word(two) + word(two + 8)), (0x254, word(8)), (WORLD_OF, word(world)),
                (POWER, floats(rng.uniform(1, 20)) + struct.pack("<H", rng.choice((0, 50, 120, 3000))))))
            program.write(self.inventory + GRENADE_SLOT, 8)
        else:
            self.grenades = None
        capacity = rng.choice((1, 2, 5, 30))
        self.capacity, self.queues = capacity, rng.choice((1, 2, 3))
        offset = weapon - calls.FRAME - calls.THINGS
        kept = weapon + KEPT_STATES
        self.has_ammunition = rng.random() < 0.97 or self.kinds > 1
        # what is loaded is of some ammunition, and only a gun with a chamber has a round in it
        rounds, chambered = (rng.choice((0, capacity, capacity - 1, capacity - 1)), int(chamber and rng.random() < 0.5)) if self.has_ammunition else (0, 0)
        places = program.put(struct.pack("<3I", 2, 3, 4))
        fires = program.put(bytes(rng.sample((1, 1, 2, 3, 255), 3) + [0]))
        program.things = patched(
            program.things,
            (offset, word(OF_A_GUN)), (offset + 0x10 + ITEM_OF, word(self.inventory)), (offset + kept - weapon, word(kept + 12) * 2 + word(kept + 44)),
            (offset + AMMO_SLOTS, word(places)), (offset + FIRES, word(fires)),
            (offset + KINDS, bytes((self.kinds, now, now))),
            (offset + 0x538, word(items[now] if self.has_ammunition else 0)),
            (offset + ROUNDS, bytes((capacity, rounds, 0, self.queues, 0, self.double, rng.choice((0, 1, 1, 1))))),
            (offset + AT_HAND, word(6)),
            (offset + CHAMBER, bytes((0, chambered, rng.choice((0, 0, 1)), rng.choice((0, 1)), 0, rng.choice((0, 0, 1))))),
            (self.inventory + SLOTS - calls.FRAME - calls.THINGS, struct.pack("<23I", *slots)))
        self.does(chamber)

    def state(self, methods, what):
        """One of the things it does, as its cook leaves it."""
        rng, program = self.rng, self.program
        first = program.put(b"") & 0xFFFF                                     # clips of its own
        at = program.put(patched(
            bytes(STATE), (0, word(methods)), (HAVE_IT, word(1)), (OF_GUN, word(self.weapon)), (ID, word(what)),
            (IS_AWAY, bytes((rng.choice((0, 0, 1)),))), (AWAITED, b"\xFF"), (FREES, bytes((rng.choice((0, 1)),))),
            (OWN_CLIPS, struct.pack("<10I", *(0x10000 + first + n for n in range(10))))))
        self.is_at(at, (HAS_CLIPS, word(at + OWN_CLIPS)))
        return at

    def machine(self, make, parts, what):
        """One with parts, put together by the game's own constructor."""
        program, at = self.program, self.program.put(bytes(STATE))
        parts = [self.state(methods, what) for methods in parts]
        program.call(make, at, self.weapon, *parts)
        program.write(at + HAVE_IT, 1)
        self.parts += parts
        return at

    def does(self, chamber):
        """What it can do, and the gun put together of it."""
        rng, program = self.rng, self.program
        self.kind, self.parts = rng.choice(tuple(KINDS_OF_GUN)), []
        methods = {**METHODS, **KINDS_OF_GUN[self.kind]}
        if self.kind == "round by round":
            del methods[RELOAD]
        self.states = {what: self.state(of, what) for what, of in methods.items()}
        if self.kind == "round by round":
            self.states[RELOAD] = self.machine(MAKE_LOADING, LOADING, RELOAD)
        lacks = {CHAMBERS: not chamber, THROW: rng.random() < 0.3, STRIKE: rng.random() < 0.3}
        if not lacks[THROW]:
            self.states[THROW] = self.machine(MAKE_THROW, THROWING, THROW)
        cells = program.put(struct.pack("<8I", *(0 if lacks.get(what) else self.states[what] for what in range(1, 9))))
        handles = [cells + 4 * (what - 1) for what in (SHOW, HIDE, IDLE, RELOAD, FIRE, CHAMBERS, THROW, STRIKE)]
        program.call(BUILD, self.weapon, *handles)
        # one with parts begins with the first of them: a gun is never put into its middle
        can = [what for what in self.states if not lacks.get(what) and what != THROW and self.states[what] + STATE not in self.parts]
        program.write(self.weapon + DOES, self.states[rng.choice((SHOW, IDLE, IDLE, rng.choice(can)))])

    def hears(self, event, clip=None, of=None):
        """Its user's clips tell something of what it does now, as a rule of the clip it waits for."""
        rng = self.rng
        clip = rng.choice((0, 0, 1, 2, 3, 3, 4, 9)) if clip is None else clip
        self.program.call(CLIP, self.weapon, self.event, event, clip, of or rng.choice((self.weapon, self.player, self.player, self.clips)))

    def listeners(self):
        self.program.dump("heard", "who listens to its clips", HEARD_SIZE, esi=HEARD)

    def changes(self):
        """Something else goes on."""
        rng, program = self.rng, self.program
        if rng.random() < 0.15:
            program.call(rng.choice((AIM, LOWER)), ecx=self.weapon)
        what = rng.random()
        if what < 0.45:
            keys = rng.choice((rng.sample(sorted(KEYS), rng.choice((0, 1, 1, 2, 3))), rng.sample(sorted(KEYS), rng.choice((0, 1, 1, 2, 3))),
                               ("reload", rng.choice(("reload", "jump", "sprint"))), rng.choice((("strike",), ("fire",)))))
            program.write(self.player + ACTIONS, sum({KEYS[key] for key in keys}))
        elif what < 0.6:
            program.write(self.clips + POSTURE, rng.choice(self.postures))
        elif what < 0.68:
            program.write(self.wounds + BROKEN, rng.choice((0, 0, 1)) | rng.randrange(3) << 8)
        elif what < 0.7:
            program.write(self.player + TIRED, rng.choice((0, 1, 1)))
        elif what < 0.76:
            program.write(self.player + WANTED, rng.choice((self.weapon, self.weapon, self.player)))
        elif what < 0.82:
            at_hand = rng.choice((6, 6, 6, 2, 2))
            program.write(self.weapon + AT_HAND, at_hand)
            if at_hand != 6 and rng.random() < 0.7:
                # not at hand it does not shoot, and loads only when empty
                program.write(self.player + ACTIONS, KEYS["fire"])
                if self.has_ammunition and rng.random() < 0.5:
                    program.write(self.weapon + ROUNDS, self.capacity | self.left()[-1] << 8 | self.queues << 24)
        elif what < 0.86:
            self.falls(rng.choice((True, False)))
        elif what < 0.89:
            program.write(self.player + ALIVE, rng.choice((0, 1)))
        elif what < 0.91:
            program.write(self.inventory + GRENADE_SLOT, rng.choice((HOLDS_NOTHING, 8)) if self.grenades else HOLDS_NOTHING)
        elif what < 0.93:
            # nobody takes a gun's ammunition while it is loaded with it
            program.call(RESTS, self.weapon, self.event)
            program.write(self.items[rng.randrange(self.kinds)] + COUNT, rng.choice((0, 0, 1, 40)))
        elif what < 0.96:
            program.write(self.player + rng.choice((SPEED, STUNNED)), rng.choice((0, 0, 0x3F800000)))
        else:
            rounds = rng.choice(self.left()) if self.has_ammunition else 0
            program.write(self.weapon + ROUNDS, self.capacity | rounds << 8 | rng.randrange(self.queues) << 16 | self.queues << 24)

    def left(self):
        """How many rounds it may have of a sudden."""
        return (0, 0, self.capacity, self.capacity - 1, self.capacity - 1)

    def runs_out(self):
        """Nothing is left of any ammunition, and another kind is asked for."""
        if not self.has_ammunition or len(self.had) < 2:
            return
        program, (now, following) = self.program, self.rng.sample(self.had, 2)
        for item in self.items:
            program.write(item + COUNT, 0)
        for at, value in ((0x538, self.items[now]), (KINDS, self.kinds | now << 8 | following << 16), (CHOSEN_AT, 0),
                          (ROUNDS, self.capacity | self.queues << 24)):
            program.write(self.weapon + at, value)

    def shoots_once(self, step):
        """It shoots, and then is not at hand for another while the trigger is held: it idles, and is not loaded."""
        rounds = self.capacity | self.capacity - 1 << 8 | self.queues << 24
        for at, value in ((self.weapon + DOES, self.states[IDLE]) if step == 0 else (self.weapon + AT_HAND, 2),
                          (self.player + ACTIONS, KEYS["fire"]), (self.weapon + ROUNDS, rounds)):
            self.program.write(at, value)
        if step == 1:
            for item in self.items:
                self.program.write(item + COUNT, 40)
            self.program.write(self.weapon + CHAMBER + 4, 0)                # it does not load itself
            self.program.write(self.states[FIRE] + QUEUED, 0)               # and the burst is shot
            self.hears(CLIP_OVER, 0, self.weapon)

    def is_kept(self):
        """All that may have changed since."""
        program = self.program
        program.dump("gun", "the gun", WEAPON, esi=self.weapon)
        for state in (*self.states.values(), *self.parts):
            program.dump("state", "one of the things it does", STATE, esi=state)
        self.listeners()
        if self.grenades:
            program.dump("grenades", "its user's grenades", 0x2B0, esi=self.grenades)
            program.dump("grenade", "a grenade of its user's", GRENADE, esi=self.grenade)
            program.dump("blasts", "how many blasts there were", 4, esi=self.blasts + 4)
        program.dump("user", "its user", 4, esi=self.player + ALIVE)


class OnView(Whole):
    """A gun of the lobby's character: they look at it, and it does nothing."""

    def body(self):
        super().body()
        for one in self.postures:
            self.program.fill(one + 0x20, word(SHOWN[0]) + word(SHOWN[1]))
            self.program.fill(one + 0x2B, bytes((1, 0)))

    def does(self, chamber):
        program, self.parts = self.program, []
        state = self.state(ON_VIEW, PREVIEW)
        self.states = {PREVIEW: state}
        # how many, the first, the last and the one now
        program.fill(self.weapon + MACHINE, word(1) + word(0) + word(state) * 3)

    def changes(self):
        rng, program = self.rng, self.program
        what = rng.random()
        if what < 0.5:
            program.write(self.player + ACTIONS, sum({KEYS[key] for key in rng.sample(sorted(KEYS), rng.choice((0, 1, 2, 3)))}))
        elif what < 0.6:
            program.write(self.wounds + BROKEN, rng.choice((0, 0, 1)) | rng.randrange(3) << 8)
        elif what < 0.7:
            program.write(self.player + TIRED, rng.choice((0, 1)))
        elif what < 0.8:
            program.write(self.player + WANTED, rng.choice((self.weapon, self.player)))
        elif what < 0.9:
            program.write(self.weapon + AT_HAND, rng.choice((6, 2)))
        else:
            program.write(self.player + ALIVE, rng.choice((0, 1)))


def of_a_gun_on_view(rng):
    program = Program("a gun of the lobby")
    hands = OnView(rng, program)
    hands.now = rng.choice((0, 50, rng.randrange(1 << 23)))
    hands.spreads()
    for _ in range(6):
        hands.changes()
        hands.tick(rng.choice((50, 50, 300)))
        program.call(UPDATE, ecx=hands.weapon)
        for name, ask in (("sprint", CAN_SPRINT), ("jump", CAN_JUMP), ("aim", CAN_AIM)):
            program.gives(program.call(ask, ecx=hands.weapon), f"whether one may {name}", BYTE)
        program.dump("does", "what it does", 4, esi=hands.weapon + DOES)
        program.dump("numbers", "its numbers", 0x6C, esi=hands.weapon + 0x5A4)
    hands.is_kept()
    return program


def of_a_gun(rng):
    program = Program("a gun")
    hands = Whole(rng, program)
    weapon = hands.weapon
    hands.now = rng.choice((0, 50, rng.randrange(1 << 23)))
    hands.spreads()
    program.write(hands.player + STAMINA + 0x6C, struct.unpack("<I", floats(rng.uniform(0, 30)))[0])
    program.write(SWITCH_DELAY, rng.choice((1000, 1000, 300, 2500, 0)))
    shoots = hands.has_ammunition and hands.capacity > 1 and rng.random() < 0.25
    for step in range(9):
        if shoots and step < 2:
            hands.shoots_once(step)
        else:
            for _ in range(rng.choice((1, 2, 3))):
                hands.changes()
            if rng.random() < 0.05:
                hands.runs_out()
            # a clip is over once
            for event in rng.choice(((), (), (CLIP_OVER,), (CLIP_OVER, STRIKE_OVER), (STRIKE_OVER, CLIP_OVER))):
                hands.hears(event)
        hands.tick(rng.choice((50, 50, 50, 300, 1000)))
        program.call(UPDATE, ecx=weapon)
        what = rng.random()
        if what < 0.3:
            name, ask = rng.choice((("sprint", CAN_SPRINT), ("jump", CAN_JUMP), ("aim", CAN_AIM)))
            program.gives(program.call(ask, ecx=weapon), f"whether one may {name}", BYTE)
        elif what < 0.55:
            program.call(EMPTY, eax=weapon)
        program.dump("does", "what it does", 4, esi=weapon + DOES)
        program.dump("numbers", "its numbers", 0x6C, esi=weapon + 0x5A4)
    hands.is_kept()
    for item in hands.items:
        program.dump("item", "its ammunition", 4, esi=item + COUNT)
        program.dump("item", "how often its ammunition is kept", 4, esi=item + KEPT)
    program.dump("inventory", "what its user has", 0x190, esi=hands.inventory)
    return program


#: memory that is handed out, and who listens to a user's clips: what a check needs whose case has them first (HEARD)
LISTENING = """
malloc: push eax                        ; eax bytes; its caller's word is taken off
    push eax
    call take
    add esp, 8
    ret 4
letters:                                ; eax: an event's name, to its first four letters
    cmp byte [eax + 1], 0
    je .one
    mov eax, [eax]
    ret
.one: movzx eax, byte [eax]
    ret
subscribes:                             ; (its name, a functor, a key, a resource, whose), esi: the channels
    pushad
    mov eax, [esp + 36]
    call letters
    cmp eax, 'relo'                     ; what the built exe alone hears: that a magazine is seated (patch 205)
    je .heard
    mov edi, [{count:#x}]
    cmp edi, {hearers}
    jae .full
    inc dword [{count:#x}]
    shl edi, 5
    add edi, {heard:#x}
    mov eax, [esp + 36]
    call letters
    stosd
    mov eax, [esp + 44]
    stosd
    mov esi, [esp + 40]
    mov ecx, [esi + 12]                 ; how far into its object a method's is, then the object: or that at once
    mov eax, [esi + 16]
    cmp ecx, 0x10000
    jb .within
    mov eax, ecx
    xor ecx, ecx
.within: cmp dword [esi], {function:#x} ; a function alone is of no object
    jne .bound_to
    xor eax, eax
    xor ecx, ecx
.bound_to: stosd
    mov edx, [esi + 8]
    mov eax, [esi]
    cmp edx, 0x2FC000                   ; all before that are the game's in both
    jb .named
    xor eax, eax
    stosd
    jmp .bound
.named: stosd
    mov eax, edx
.bound: stosd
    mov eax, [esp + 52]
    stosd
    mov eax, edx
    stosd
    mov eax, ecx
    stosd
    mov eax, [esp + 48]
    cmp dword [eax], 0
    jne .full
    popad
    xor eax, eax
    ret 20
.full: ud2
.heard: popad
    xor eax, eax
    ret 20
unsubscribes:                           ; (the channels, a key), eax: its name
    pushad
    call letters
    mov edx, [esp + 40]
    mov edi, {heard:#x}
    mov ecx, [{count:#x}]
.next: jecxz .none
    dec ecx
    cmp [edi], eax
    jne .on
    cmp [edi + 4], edx
    je .found
.on: add edi, 32
    jmp .next
.found: dec dword [{count:#x}]
    lea esi, [edi + 32]
    shl ecx, 3
    rep movsd
    mov ecx, 8
    xor eax, eax
    rep stosd
.none: popad
    ret 8
tells:                                  ; (an event's letters, what it says): all who listen to it hear it
    push ebx
    push esi
    push edi
    mov ebx, {heard:#x}
.next: mov eax, [{count:#x}]
    shl eax, 5
    add eax, {heard:#x}
    cmp ebx, eax
    jae .done
    mov eax, [esp + 16]
    cmp [ebx], eax
    jne .on
    mov esi, [ebx + 8]
    mov edi, [ebx + 24]
    mov ecx, esi
    add ecx, [ebx + 28]
    push dword [esp + 20]
    call edi
    cmp [ebx + 8], esi                  ; who listens no more has the next in its place
    jne .next
    cmp [ebx + 24], edi
    jne .next
.on: add ebx, 32
    jmp .next
.done: pop edi
    pop esi
    pop ebx
    ret 8
""".format(count=HEARD + LISTENS, hearers=HEARERS, heard=HEARD, function=0xA0B3B1)

#: what stands in for what is around a gun: who listens to its user's clips, and those clips telling it; how one stands; its sounds,
#: and a grenade that leaves the hand
WORLD_OF_A_GUN = EXTRA + """
    jmp clip
times 0x50 - ($ - $$ - {extra}) db 0
    jmp rests
times {posture} - ($ - $$ - {extra}) db 0
    times 6 dd nothing
    dd yes, nothing
    dd nothing, nothing, nothing, nothing, arms, nothing, throws, nothing
yes: mov al, 1
    ret
""".format(extra=calls.EXTRA - calls.DATA, posture=OF_A_POSTURE - calls.EXTRA) + LISTENING + """
clip:                                   ; (gun, event, its letters, which of its clips, whose it is)
    push ebp
    mov ebp, esp
    push edi
    mov ecx, [ebp + 8]
    mov eax, [ecx + {does:#x}]          ; what it does, or the part of that
    cmp dword [eax], {by_round:#x}
    je .part
    cmp dword [eax], {throws:#x}
    jne .whole
.part: mov eax, [eax + 0x150]
.whole: mov edi, [ebp + 12]
    mov ecx, [ebp + 20]
    mov [eax + {awaited:#x}], cl
    mov edx, 0x77                       ; a clip of another's
    cmp ecx, 4
    jae .told
    mov eax, [eax + {clips:#x}]
    mov edx, [eax + ecx * 4]
.told: mov [edi + 4], edx
    mov eax, [ebp + 24]
    mov [edi], eax
    mov dword [edi + 0x20], 0x7F7F7F7F  ; what it is told to do then
    push edi
    push dword [ebp + 16]
    call tells
    pop edi
    pop ebp
    ret 20
rests:                                  ; (gun, event)
    push ebp
    mov ebp, esp
    push ebx
    mov ebx, 5
.next:
  %assign which 1
  %rep 2
    push dword [ebp + 8]
    push 0
    push which
    push dword [ebp + 12]
    push dword [ebp + 8]
    call clip
    %assign which which + 2
  %endrep
    mov ecx, [ebp + 8]
    mov eax, {update:#x}
    call eax
    dec ebx
    jnz .next
    pop ebx
    pop ebp
    ret 8
arms:                                   ; ecx: a grenade, (when it goes off, its blast's id, by whom, 0): it has all that
    push edi
    push esi
    lea edi, [ecx + {armed:#x}]
    lea esi, [esp + 12]
    mov ecx, 4
    rep movsd
    pop esi
    pop edi
    ret 16
throws:                                 ; (from what hand, how fast): and where it went
    push edi
    push esi
    lea edi, [ecx + {thrown:#x}]
    mov esi, [esp + 12]
    mov ecx, 16
    rep movsd
    mov esi, [esp + 16]
    mov ecx, 3
    rep movsd
    pop esi
    pop edi
    ret 8
bone:                                   ; edi: a player, (to, which): one that is no part of the case, twice as large as life
    push edi
    push esi
    mov edi, [esp + 12]
    mov eax, edi
    mov esi, .is
    mov ecx, 16
    rep movsd
    pop esi
    pop edi
    ret 8
.is: dd 0.0, 2.0, 0.0, 0.0, -1.2, 0.0, 1.6, 0.0, 1.6, 0.0, 1.2, 0.0, 3.0, 4.0, 5.0, 1.0
""".format(does=DOES, by_round=0xA1C0B8, throws=0xA1C1B0, awaited=AWAITED, clips=HAS_CLIPS, update=UPDATE, armed=ARMED, thrown=THROWN)


#: where the game's builder asks what a gun is for the ways between its states: the rest of it there puts functions away
CHOICES = 0x2DFAFF, 0x2DFC9F, 0x2DFEB9, 0x2E0066, 0x2E0071, 0x2E0215, 0x2E0355, 0x2E0361, 0x2E0683, 0x2E068E


def stands_in(at, label):
    return f"    mov byte [{at:#x}], 0xE9\n    mov dword [{at + 1:#x}], {label} - {at + 5:#x}\n"


#: what each exe has of its own: what the original's machine tells of a change to; its ways from a state to others; and the functions
#: that a clip tells; and two words that one with parts takes from the stack, where nobody wrote them, and that nobody reads
OWN = {"gun": frozenset(range(CALLBACK, CALLBACK + 0x20, 4)), "state": frozenset((8, 0x10, 0x14, 0x170, 0x174)),
       "heard": frozenset(at + n for at in range(0, LISTENS, HEARER) for n in (0x18, 0x1C))}
SETUP = "".join(stands_in(at, label) for at, label in (
    (MALLOC, "malloc"), (TYPE_NAME, "yes"), (SUBSCRIBE, "subscribes"), (UNSUBSCRIBE, "unsubscribes"),
    (BONE, "bone"))) + f"""\
    mov byte [{STOP_SOUNDS:#x}], 0xC3
    mov byte [{COUNT_RESOURCE:#x}], 0xC3
    mov dword [{MAKE_RESOURCE:#x}], 0x0008C2
    mov word [{SAYS_IT_IS_EMPTY:#x}], 0xE990
    mov word [{SAYS_THEY_ARE_DEAD:#x}], 0xE990
    mov dword [{WALKABLE:#x}], 0x3F350481
"""
#: how its user moves is another check's (check_posture_026g), and whether what a gun does has them move once more
STANDS_STILL = f"    mov byte [{MOVES:#x}], 0xC3\n"

CHECK = Check(
    kinds=((of_a_gun, 0.97), (of_a_gun_on_view, 0.03)),
    own=OWN,
    ported=((BUILD, 0x2DF9C5), *((at, at + 6) for at in CHOICES), (GUN_TICK, 0x2E0B94), (0x2E0CA0, 0x2E0D00), (0x2E0DE0, 0x2E0F60),
            (0x2E1730, 0x2E17C5), (EMPTY, 0x2E19FF), (AIM, 0x2E1BE3), (LOWER, 0x2E1C7F),
            (0x2E2650, 0x2E26B0), (0x2E39D0, 0x2E3A0B), (CAN_SPRINT, 0x2E3A6D), (CAN_JUMP, 0x2E3A94),
            (CAN_AIM, 0x2E3AF6), (0x2E3B00, 0x2E41C0)),
    entry=UPDATE,
    told=1.0,
    more_turned=4,
    faint=(("gun", BREATH + 0x44),),                                      # where a breath has swung back to
    untold=frozenset((
        0x2DF7D5,                                                          # it is put together once: it had no idle state before
        0x2E3D78,                                                          # of a gun shown or fired: an empty one is loaded anyway
    )),
    setup=SETUP + STANDS_STILL,
    extra=WORLD_OF_A_GUN,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 483, "the built exe's gun is the original's")
