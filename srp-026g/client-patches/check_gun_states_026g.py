#!/usr/bin/env python3
"""Patch 485 (what a Rust gun does, over crates/game-core): each thing a gun does from its beginning to its end, of the original
exe and of the built one, on this machine's CPU (calls_026g.py):

    python check_gun_states_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a gun of some make and its user, as check_gun_life_026g.py has them, who twice has it do something: be put away and
taken up again, be loaded, with a magazine or round by round, shoot, chamber a round, strike, or be thrown past. While that goes
on its clips tell those who asked for it that they are over, that they shoot or that they are another's, its user holds other
keys, chooses another grenade or dies, and a world has it, which it is put back as. Compared are every step of what it does, who
listens to the clips, the sounds that stop, what is shot, thrown and written, and the gun at last."""
import calls_026g as calls
import check_player_hit_026g as hit
from calls_026g import COPY_AT, Check, Program
from check_gun_026g import AT_HAND, CHAMBER, CHAMBERS, CLIP_OVER, COUNT, DOES, FIRE, FREES, GRENADE_SLOT, HIDE, HOLDS_NOTHING, KEYS, \
    LOADS_ITSELF, OWN, RELOAD, RESTS, ROUNDS, SHOOT, SPENT, STOP_SOUNDS, STRIKE, STRIKE_OVER, THROW, UPDATE, WANTED, stands_in
from check_gun_life_026g import CHECK as OF_A_LIFE, GIVE, LOGGED, LOG, PROTECTED, PUT_AWAY, SHOW, TOLD, Life
from check_gun_numbers_026g import ACTIONS, AIMED, ALIVE, BROKEN, KEPT, MOTION, POSTURE, RECOIL

#: a state's, up to the clips that a case puts behind it; a recoil
OF_A_STATE, RECOIL_SIZE = 0x188, 0x48
#: what a user has a gun do, and how often
WISHES = {RELOAD: 6, FIRE: 5, THROW: 5, STRIKE: 4, HIDE: 3, CHAMBERS: 3}


class Doing(Life):
    """A gun, which its user has do one thing at a time."""

    def __init__(self, rng, program):
        super().__init__(rng, program)
        if self.alone:                                                     # what takes no ammunition has none in it either
            self.has_ammunition = False
            self.is_at(self.weapon, (ROUNDS, bytes((self.capacity, 0, 0, self.queues))), (CHAMBER + 1, b"\0"))
        lacks = {THROW: not self.grenades, FIRE: not self.has_ammunition, RELOAD: not self.has_ammunition, CHAMBERS: not self.has_ammunition}
        self.can = [what for what in WISHES if what in self.states and not lacks.get(what)]
        if THROW in self.states and rng.random() < 0.8:
            self.is_at(self.parts[-1], (FREES, b"\1"))                     # most let their gun go once a grenade flew

    def holds(self, *keys):
        self.program.write(self.player + ACTIONS, sum({KEYS[key] for key in keys}))

    def rests(self):
        """It does nothing, and nothing is in its way: its user stands there with it in their hands, whole."""
        program, weapon, posture = self.program, self.weapon, self.postures[0]
        self.holds()
        for at, value in ((posture + MOTION - 4, 1), (posture + MOTION, 0), (posture + MOTION + 4, 1 << 24), (self.clips + POSTURE, posture),
                          (self.wounds + BROKEN, 0), (self.player + WANTED, weapon), (self.player + ALIVE, 1),
                          (self.inventory + GRENADE_SLOT, HOLDS_NOTHING), (weapon + AT_HAND, 6)):
            program.write(at, value)
        self.falls(False)
        program.call(RESTS, weapon, self.event)
        program.dump("does", "what it does", 4, esi=weapon + DOES)

    def has(self, loaded):
        self.program.write(self.weapon + ROUNDS, self.capacity | loaded << 8 | self.rng.randrange(self.queues) << 16 | self.queues << 24)

    def begins_to(self, what):
        rng, program, weapon = self.rng, self.program, self.weapon
        self.what = what
        self.rests()
        some = max(1, min(self.capacity, rng.choice((1, 2, self.capacity))))
        if what == RELOAD:
            self.has(rng.choice((0, 0, self.capacity - 1, max(self.capacity - 2, 0))))
            for item in self.items:
                program.write(item + COUNT, rng.choice((0, 1, 2, 40, 200)))
            if rng.random() < 0.3:
                program.op(calls.COPY, ecx=1, edi=weapon + LOADS_ITSELF, esi=program.put(b"\1\0\0\0"))
            else:
                self.holds("reload", *rng.sample(("fire", "aim"), rng.choice((0, 0, 0, 1))))
        elif what == FIRE:
            self.has(some)
            self.holds("fire")
        elif what == CHAMBERS:
            self.has(some)
        elif what == THROW:
            program.write(self.inventory + GRENADE_SLOT, 8)
        elif what == STRIKE:
            program.write(weapon + AIMED, 0)
            self.holds("strike")
        elif what == HIDE:
            program.write(self.player + WANTED, self.player)
        self.goes_on()
        if what == THROW and rng.random() < 0.6:
            self.lets_go()
        if rng.random() < 0.15:
            self.is_put_back()

    def lets_go(self):
        """The pin is out, and the hand opens: its last part."""
        self.hears(CLIP_OVER, 0, self.player)
        self.goes_on()
        self.program.write(self.inventory + GRENADE_SLOT, HOLDS_NOTHING)
        self.goes_on()

    def goes_on(self):
        """A tick, and what it does then."""
        self.tick(self.rng.choice((50, 50, 300)))
        self.program.call(UPDATE, ecx=self.weapon)
        self.is_seen()

    def is_seen(self):
        self.program.dump("does", "what it does", 4, esi=self.weapon + DOES)
        self.program.dump("state", "what it does", OF_A_STATE, kind=COPY_AT, eax=self.weapon + DOES)
        self.listeners()

    def hears_its_own(self, event, right=0.85):
        """Its clip, or another, which is its own or its user's."""
        rng = self.rng
        clip = rng.randrange(4) if rng.random() < right else rng.choice((4, 9))
        self.hears(event, clip, rng.choice((self.weapon, self.player)) if rng.random() < right else self.clips)

    def shoots_its_own(self):
        self.hears_its_own(SHOOT, 0.95)

    def left(self):
        """A burst of so many shots finds as many rounds."""
        return (self.capacity,) if self.what == FIRE else super().left()

    def something_happens(self):
        """While it does that."""
        rng, program = self.rng, self.program
        what = rng.random()
        if what < 0.55:
            self.its_clips_tell()
        elif what < 0.7:
            self.keys_change()
        elif what < 0.85:
            self.is_put_back()
        elif what < 0.9:
            program.write(self.player + ALIVE, 0)
        else:
            self.changes()

    def its_clips_tell(self):
        rng = self.rng
        if self.what in (FIRE, STRIKE, THROW) and rng.random() < 0.6:
            for _ in range(rng.choice((1, 1, 2)) if self.what == FIRE else 1):
                self.shoots_its_own()
        if self.what == STRIKE and rng.random() < 0.6:
            self.hears_its_own(CLIP_OVER)
            self.hears_its_own(STRIKE_OVER)
        elif rng.random() < 0.8:
            self.is_over()

    def is_over(self):
        """One of its clips is: what it is loaded with then puts its recoil back."""
        if self.what != RELOAD:
            return self.hears_its_own(CLIP_OVER)
        self.recoils(True)
        self.hears_its_own(CLIP_OVER)
        self.program.dump("recoil", "its recoil", RECOIL_SIZE, esi=self.weapon + RECOIL)
        self.recoils(None)

    def keys_change(self):
        rng, program = self.rng, self.program
        if self.what == THROW:
            program.write(self.inventory + GRENADE_SLOT, rng.choice((8, HOLDS_NOTHING, HOLDS_NOTHING)))
            if self.grenades and rng.random() < 0.3:
                program.op(calls.COPY, ecx=1, edi=self.grenade + SPENT, esi=program.put(b"\1\0\0\0"))
        elif self.what == HIDE:
            program.write(self.player + WANTED, rng.choice((self.weapon, self.weapon, self.player)))
        else:
            self.holds(*rng.sample(("fire", "fire", "aim", "reload", "strike"), rng.choice((0, 0, 1, 2))))

    def is_put_back(self):
        """A world has it, and it is put back as that has it: nobody's before, as it is then. With less than no rounds too,
        after a shot with none left: a world has 255 in it then, and the gun as many as it takes (patch 115, which the
        original has here as we ship it: check_gun_life_026g.py's `rounds_loaded`)."""
        self.recoils(True)
        self.is_saved()
        self.program.call(PUT_AWAY, 1, ecx=self.weapon)
        self.program.call(GIVE, self.player, ecx=self.weapon)
        self.is_loaded()


def of_what_it_does(rng):
    program = Program("what a gun does")
    doing = Doing(rng, program)
    weapon = doing.weapon
    program.call(GIVE, doing.player, ecx=weapon)
    doing.is_taken_up()
    program.call(SHOW, 0, ecx=weapon)
    doing.is_seen()
    for steps in (3, 2):
        doing.begins_to(rng.choices(doing.can, [WISHES[what] for what in doing.can])[0])
        for _ in range(steps):
            doing.something_happens()
            doing.goes_on()
    program.call(PUT_AWAY, 1, ecx=weapon)
    doing.is_kept()
    program.dump("inventory", "what its user has", 0x190, esi=doing.inventory)
    program.dump("log", "what was told", LOGGED, esi=LOG)
    program.dump("wounds", "until when nothing hurts its user", 4, esi=doing.wounds + PROTECTED)
    for item in doing.items:
        program.dump("item", "its ammunition", 4, esi=item + COUNT)
        program.dump("item", "how often its ammunition is kept", 4, esi=item + KEPT)
    return program


#: what the original's states were made of: how each begins and ends its sounds, and hears of clips; all but a throw's and loading's
#: whole; what loads a gun; those two; and whether a set has a grenade, a pin that is pulled, a grenade that is let go
STATES = ((0x2507D0, 0x250920), (0x250B50, 0x250D00), (0x250F30, 0x251130), (0x251360, 0x251530), (0x251760, 0x2519A0), (0x251BD0, 0x251D20),
          (0x251FB0, 0x252080), (0x2522B0, 0x252400), (0x2529D0, 0x252BF0), (0x252F90, 0x253190), (0x2533C0, 0x253580), (0x2537B0, 0x253980),
          (0x253BB0, 0x253C80), (0x253EB0, 0x2540C0), (0x2542F0, 0x254530), (0x2547F0, 0x254A70), (0x2E17D0, 0x2E18D9), (0x2E1A00, 0x2E1B47),
          (0x30D940, 0x30D9C0), (0x30DA60, 0x30DD30), (0x30DEF0, 0x30DF10), (0x30DFB0, 0x30E000), (0x30E400, 0x30E480), (0x30E7E0, 0x30E800),
          (0x30E910, 0x30EE40), (0x30EF60, 0x30EFA0), (0x30F010, 0x30F0B0), (0x30F7F0, 0x30F830), (0x30F8D0, 0x30F910), (0x30FDB0, 0x30FDF0),
          (0x3100F0, 0x310230), (0x3103A0, 0x3107A0), (0x3108D0, 0x310B10), (0x310CF0, 0x310E30), (0x310E40, 0x310E90), (0x31EB70, 0x31EBD0),
          (0x339C90, 0x339D70), (0x33A450, 0x33A6A0), (0x33A770, 0x33A880), (0x33A990, 0x33ACF0),
          (0x30A090, 0x30A11B), (0x30A120, 0x30A247), (0x30A250, 0x30A346))

CHECK = Check(
    kinds=((of_what_it_does, 1.0),),
    own=OF_A_LIFE.own,
    faint=OF_A_LIFE.faint,
    ported=STATES,
    entry=UPDATE,
    told=1.0,
    untold=frozenset((
        # who listens to a channel is a small object of the game's own: it is always of some method, and only its manager's one answer
        # is asked for, that it goes
        0x30DD0B, 0x30ED3B, 0x30ED67, 0x30ED94, 0x30ED99, 0x30ED9E, 0x30EDA3, 0x30EDCC, 0x3106EB, 0x310717, 0x310744, 0x310749,
        0x31074E, 0x310753, 0x31077C, 0x310D7B, 0x310DA7, 0x310DD4, 0x310DD9, 0x310DDE, 0x310DE3, 0x310E0C, 0x33AC3B, 0x33AC67,
        0x33AC94, 0x33AC99, 0x33AC9E, 0x33ACA3, 0x33ACCC,
        0x30EC0E, 0x30EC1F, 0x30EC61, 0x30EC68,                            # what it writes to its log of a shot with none left
        0x31013B,                                                          # a place inside a state, never nowhere
        0x33A612, 0x33A84A,                                                # who keeps a clip is counted, never nobody
        0x30FDC7, 0x30FDD0,                                                # a beginning that no gun of the game's has: each has its own
        0x30A0BD,                                                          # whether grenades are a stack, which it knows
    )),
    setup=OF_A_LIFE.setup + stands_in(STOP_SOUNDS, "stops"),
    extra=TOLD + """
stops: opens 20                         ; esi: whose sounds stop
    put esi
    closes 0
""",
    room=hit.MORE_ROOM,
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 485, "the built exe's gun does all as the original's")
