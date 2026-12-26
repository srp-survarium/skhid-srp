#!/usr/bin/env python3
"""Patch 606 (calm_walk): how a calm man of a mission stands and walks (docs/notes/client_patch.md).

    python check_calm_walk_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own makers of a standing man's and of a walking man's clips
(0x335A50, 0x335F10) and of a crouched man's who is in place (0x337850) run in the original and in the build up to the node of the picked clip
(0x394BB0), over a made-up man: his gun with its clips, his tree of clips. The calm list and the list of
motions are those that the mission's world loaded, and the rule says who is calm and what he plays, by the
build's own code. Played
for the game are how many pieces a clip has and their making, and his speed. Compared is the whole
request, and who holds the clips.

1. The original's request has a man who is not calm, whatever he plays; a calm one with his sights up,
   firing, or going another way than ahead; and everyone in another match.
2. A calm man who stands has the calm stand. After a walk in its first step he has the stop, which
   plays as a walk does (the gait's time group, his body moved); late in the step the walk goes on to
   the next one.
3. A calm man who walks has the start after a stand, from its first step; near the start's end, and
   after any walk of his weapon's, the walk.
4. A clip that was picked and is not used has given its reference back.
5. A calm man who was told a motion and stands has the clip of its row, from its first piece, in the place where
   he would have the calm stand; not while he still stops, nor when he walks. A clip of the second table comes
   from there.
6. The man's tick (0x2DAAD3) asks for a new pick when a clip of a moment nears its end and when he is
   told to be calm or no more; and when a motion begins, 0.4 s before its clip is over, and when he plays one that
   he is to play no more; not for one who aims, and never between two ticks of the world.
7. A calm man who crouches in place has the clip of a motion for a crouched man, from the third table, and his
   tick asks for it; without one, or told one for a man who stands, he has the original's request.
8. A calm man whom the rule lets jog has the calm jog when he goes, from a stand and from the walk, and his
   tick asks for it; he who stands, or is let walk again, goes over to the walk. One who is told to step to an exact
   place has the jog when he goes and the calm stand as soon as he lets the key go.
9. A calm man with a pistol has the clips of its family's list, standing and setting off.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESP,
                               UC_X86_REG_XMM0)

import check_calm_clips_026g as clips
import check_hide_ui_026g as hide
import check_mission_rule_026g as rule
import patch_026g as base

STANDS, WALKS = 0x335A50, 0x335F10       # (state, where the lexeme goes, the pieces' room, request, -); EAX the way
CROUCHES = 0x337850                      # the same of a crouched man who is in place
COUNT_PIECES, MAKE_PIECES = 0x395070, 0x394E20
NODE = 0x394BB0                          # EDI the filled request
SPEED = 0x2DBB50                         # XMM0 the clips' rate, ret 10h
TICK, TICKED, TICK_ANIMATIONS = 0x2DAAD3, 0x2DAAE0, 0x2D8EE0
ASK_FOR_RESOURCES = 0xE5B60              # cdecl: other patches' effects at a player's first tick
WEAPON_TABLE = 0xA04174

MAN = 0x37000000
PLAYER, INVENTORY, GUN, OWN, STATE, SELECTOR, REQUEST, TREE, CLIPS = (MAN + 0x10000 * at for at in range(9))
CLIP_SIZE, REFERENCES, HOLDERS = 0x100, 0xDC, 1000   # a clip is a managed resource
CALM, MOTIONS, DOWNED, PISTOL_CALM = clips.LISTS[:4]     # a rifle's three, and the TT-33 family's first
ITEM, PISTOL = MAN + 0xF0000, 89         # a gun's item, and a Makarov's number in the dictionary
STAND, AHEAD, START, RIGHT, JOG, STOP = 0, 6, 12, 18, 30, 48
SLOTS = 54                               # of each table
TABLES = ("", " aimed", " crouched", " crouched aimed")  # of a list, on end
CROUCH = 2 * SLOTS                       # the slot of a crouched man who is in place
BLOCKS = {"eye": 0x108, "body": 0x598}
FIRING, NOT_FIRING, IDLE = 5, 1, 3
CROUCHED, ON_SITE, RUN = 1, 0, 2
GAIT, NO_GROUP = 0, 0xFFFFFFFF           # the time groups
ENDS, COMES = 0x102, 0x100               # the next weight events of a clip on its way out, and in
SECONDS = {STAND: (13.3, 13.3), AHEAD: (0.63, 0.63), START: (2.05, 0.63), STOP: (0.63, 3.46), CROUCH: (13.3, 13.3),
           JOG: (0.4, 0.4)}
CLIPS_TREE = 0xE034                      # the registry's tree of clips, an empty one its own first node
# A request from its animated object's key on, and what of it the patch sets.
REQUEST_SIZE, FIRST_PIECE, GROUP, MOVES = 0x64, 0x3C, 0x4C, 0x60

# Four motions: played once, with the clip of the second table's first entry; held; the same with his left hand free;
# one of a crouched man, held.
ONCE_MS = 1500
HALTS, SITS, WAVES, SQUATS = range(4)
HALT, SIT, SQUAT = SLOTS, 3, CROUCH      # their clips' slots
LEFT_FREE, OF_A_CROUCHED_MAN = 8, 2
# (its last five bytes: a free hand's two times and the thing in his hand, none)
ROWS = b"".join(struct.pack("<3BH3B5x", what, slot, 0xFF, ms, 0xFF, 0, 0)
                for what, slot, ms in ((0, HALT, ONCE_MS), (4, SIT, 0), (4 | LEFT_FREE, SIT, 0),
                                       (4 | OF_A_CROUCHED_MAN, SQUAT, 0)))
MISSION = rule.mission(1, 1, motions=ROWS)
TOLD_AT = 4000                           # the world's ms

LIVES = rule.rules_of(rule.read_run("lives.txt"))
PLACE = 1                                # its body lives, and is calm from 2200 ms on
IS_TENSE, IS_CALM = LIVES[2150], LIVES[2200]
CALM_MARK, CALM_AND_JOGS = 4, 32         # in the first byte of a man's row


def told(motion):
    """The rule with the calm man told to play that motion."""
    at = 1 + 8 * PLACE + 3               # in the men's rows (mission-rule, wire.rs)
    return IS_CALM[:at] + struct.pack("<BI", motion + 1, TOLD_AT) + IS_CALM[at + 5:]


def jogs():
    """The rule with the calm man let jog."""
    at = 1 + 8 * PLACE                   # as in `told`
    return IS_CALM[:at] + bytes([IS_CALM[at] | CALM_AND_JOGS]) + IS_CALM[at + 1:]


def steps_exactly():
    """The rule with the calm man told to step to an exact place: the jog's mark without the calm one."""
    at = 1 + 8 * PLACE                   # as in `told`
    return IS_CALM[:at] + bytes([IS_CALM[at] - CALM_MARK | CALM_AND_JOGS]) + IS_CALM[at + 1:]


class Request:
    """What reached the node."""

    def __init__(self, first, second, piece, group, moves, rest):
        self.pair, self.piece, self.group, self.moves, self.rest = (first, second), piece, group, moves, rest

    def __eq__(self, other):
        return vars(self) == vars(other)

    def __repr__(self):
        return f"{self.pair} from piece {self.piece}, group {self.group:#x}, moves {self.moves}"


class Game(clips.World):
    """A match with the options' `entries`, its world made, and in it a man with a gun."""

    def __init__(self, exe, *entries, world=b""):
        super().__init__(exe, *entries)
        self.emu.mem_map(MAN, 0x100000, UC_PROT_ALL)
        for at, played in ((COUNT_PIECES, self._count_pieces), (MAKE_PIECES, self._make_pieces), (SPEED, self._speed),
                           (TICK_ANIMATIONS, self._tick_animations), (ASK_FOR_RESOURCES, self._ask_for_resources)):
            self.emu.hook_add(UC_HOOK_CODE, played, begin=at, end=at)
        self._make_clips()
        self._make_man()
        self.word(clips.REGISTRY + CLIPS_TREE + 4, clips.REGISTRY + CLIPS_TREE)
        self.makes(self.asks()[0])
        if world:
            self.load(world)

    def _make_clips(self):
        """The clips of his gun's set and of the calm list, each with a name."""
        self.names = {}
        for of, clip_set in (("own", OWN), ("calm", CALM), ("motion", MOTIONS), ("downed", DOWNED)):
            for view, block in BLOCKS.items():
                for slot in range(len(TABLES) * SLOTS):
                    clip = CLIPS + CLIP_SIZE * len(self.names)
                    self.names[clip] = f"{of}{TABLES[slot // SLOTS]} {slot % SLOTS} {view}"
                    self.word(clip_set + block + 4 * slot, clip)

    def _make_man(self):
        animations, self.posture, weapon_state = (GUN + 0x2000 + 0x200 * at for at in range(3))
        for at, value in ((PLAYER + 0x10C, INVENTORY), (PLAYER + 0x128, GUN), (GUN, WEAPON_TABLE), (GUN + 0x278, animations),
                          (GUN + 0x330, weapon_state), (animations + 0x20, self.posture), (animations + 0x48, OWN),
                          (weapon_state + 0x124, IDLE), (STATE + 0x18, SELECTOR), (STATE + 0x1C, PLAYER), (SELECTOR + 0x40, OWN)):
            self.word(at, value)
        self.emu.mem_write(PLAYER + 0x33C, b"\1")
        self.emu.mem_write(PLAYER + 0x114, bytes([PLACE]))

    def takes_a_pistol(self):
        """His gun is a Makarov, whose family's list has its own calm stand, start, walk and stop."""
        self.word(GUN + 0x10 + 0x25C, ITEM)
        self.emu.mem_write(ITEM, struct.pack("<H", PISTOL))
        for view, block in BLOCKS.items():
            for slot in (STAND, AHEAD, START, STOP):
                clip = CLIPS + CLIP_SIZE * len(self.names)
                self.names[clip] = f"pistol {slot} {view}"
                self.word(PISTOL_CALM + block + 4 * slot, clip)

    # ---- played for the game

    def _count_pieces(self, emu, *_):
        emu.reg_write(UC_X86_REG_EAX, 2)
        self.leave(emu, 0)

    def _make_pieces(self, emu, *_):
        """(the request, the picked pair)"""
        request, pair = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 4, 8))
        first, second = self.read(pair), self.read(pair + 4)
        for piece in range(2):
            emu.mem_write(self.read(request + 0x1C) + 0x14 * piece, struct.pack("<3I2f", first, second, piece, 0, 0.5))
        self.leave(emu, 8)

    def _speed(self, emu, *_):
        emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", 1.06))[0])
        self.leave(emu, 16)

    def _tick_animations(self, emu, *_):
        self.leave(emu, 8)

    def _ask_for_resources(self, emu, *_):
        self.leave(emu, 0)

    # ---- the man

    def plays(self, *tree):
        """His tree of clips: (the set, the slot, the piece it is in, its seconds left, its next weight event) each."""
        self.word(PLAYER + 0xE850, TREE if tree else 0)
        self.word(TREE + 0x10, TREE + 0x100)
        self.word(TREE + 0x20, len(tree))
        for at, (clip_set, slot, piece, left, event) in enumerate(tree):
            animation, node = TREE + 0x100 + 0xB0 * at, TREE + 0x1000 + 0x100 * at
            pieces, lengths = node + 0x80, (3.0,) if clip_set == MOTIONS else SECONDS[slot]
            for where, value in ((animation + 0x5C, piece), (animation + 0xA8, node), (node + 0x18, pieces),
                                 (node + 0x30, PLAYER),
                                 (node + 0x40, NO_GROUP if slot in (STAND, CROUCH) or clip_set == MOTIONS else GAIT),
                                 (node + 0x48, len(lengths))):
                self.word(where, value)
            self.emu.mem_write(animation + 0x64, struct.pack("<f", lengths[piece] - left))
            self.emu.mem_write(animation + 0x94, struct.pack("<H", event))
            clip = self.read(clip_set + BLOCKS["eye"] + 4 * slot)
            for n, length in enumerate(lengths):
                self.emu.mem_write(pieces + 0x14 * n, struct.pack("<3I2f", clip, 0, n, 0, length))

    def picks(self, walks, way=AHEAD, aimed=False, fires=False, time=5000, crouched=False):
        """The request of his next clip; and the clips that it holds, by their names, with how often each."""
        for clip in self.names:
            self.word(clip + REFERENCES, HOLDERS)
        self.word(PLAYER + 0x324, time)
        room, pieces = REQUEST + 0x100, REQUEST + 0x1000
        self.emu.mem_write(REQUEST, struct.pack("<3I4B", 0, FIRING if fires else NOT_FIRING, 0, aimed, 0, 0, 0))
        self.emu.mem_write(room, struct.pack("<2I", pieces, 0x1000))
        sp = hide.STACK + 0x9000
        self.emu.mem_write(hide.STACK, bytes(0x9000))        # the request has gaps that nobody fills
        self.emu.mem_write(sp, struct.pack("<6I", rule.respawn.RETURN, STATE, REQUEST + 0x200, room, REQUEST, REQUEST + 0x300))
        maker = CROUCHES if crouched else WALKS if walks else STANDS
        after, _ = self.run(maker, (NODE,), sp, {**hide.GAME, UC_X86_REG_EAX: way})
        assert self.stopped == NODE, hex(self.stopped or 0)
        held = {name: count for clip, name in self.names.items() if (count := self.read(clip + REFERENCES) - HOLDERS)}
        return self._request(after[UC_X86_REG_EDI]), held

    def _request(self, at):
        first, second = (self.names[clip] for clip in struct.unpack("<2I", self.emu.mem_read(self.read(at + 0x1C), 8)))
        whole = bytearray(self.emu.mem_read(at, REQUEST_SIZE))
        moves, whole[MOVES] = whole[MOVES], 0
        fields = [self.read(at + field) for field in (FIRST_PIECE, GROUP)]
        for field in (FIRST_PIECE, GROUP):
            whole[field:field + 4] = bytes(4)
        return Request(first, second, *fields, moves, bytes(whole))

    def is_asked_again(self, walks, time=5000, crouched=False, aimed=False):
        """Whether his tick asks for a new pick."""
        self.word(self.posture + 0x20, CROUCHED if crouched else 0)
        self.word(self.posture + 0x24, RUN if walks else ON_SITE)
        self.emu.mem_write(GUN + 0x5E8, bytes([aimed]))
        self.word(PLAYER + 0x324, time)
        self.emu.mem_write(PLAYER + 0x33E, b"\0")
        after, _ = self.run(TICK, (TICKED,), hide.STACK + 0x9000,
                            {**hide.GAME, UC_X86_REG_EBX: PLAYER, UC_X86_REG_EDI: time, UC_X86_REG_EBP: rule.TICK_MS})
        assert self.stopped == TICKED and after[UC_X86_REG_EBX] == PLAYER, hex(self.stopped or 0)
        return self.emu.mem_read(PLAYER + 0x33E, 1) == b"\1"


STANDS_CALMLY, WALKS_CALMLY, WALKS_LATE = (CALM, STAND, 0, 9.0, 0), (CALM, AHEAD, 0, 0.5, 0), (CALM, AHEAD, 0, 0.2, 0)
SECOND_STEP = (CALM, AHEAD, 1, 0.5, 0)
STARTS, HAS_STARTED = (CALM, START, 0, 1.5, 0), (CALM, START, 1, 0.35, 0)
STOPS, HAS_STOPPED = (CALM, STOP, 1, 2.0, 0), (CALM, STOP, 1, 0.35, 0)
STOOD, RAN = (OWN, STAND, 0, 5.0, 0), (OWN, AHEAD, 0, 0.3, 0)
SAT_LOW = (OWN, CROUCH, 0, 5.0, 0)
FADES_OUT, FADES_IN = (CALM, STAND, 0, 9.0, ENDS), (CALM, STAND, 0, 9.0, COMES)


def the_originals(stock, tense, calm, other):
    trees = {"nothing": (), "the calm walk": (WALKS_CALMLY,), "his run": (RAN,), "his stand": (STOOD,)}
    for what, game in (("a man who is not calm", tense), ("another match", other)):
        for plays, tree in trees.items():
            for walks in (False, True):
                game.plays(*tree)
                assert game.picks(walks) == stock.picks(walks), (what, plays, walks, game.picks(walks), stock.picks(walks))
    for more in ({"aimed": True}, {"fires": True}, {"way": RIGHT}):
        for walks in (True,) if "way" in more else (False, True):
            calm.plays(WALKS_CALMLY)
            assert calm.picks(walks, **more) == stock.picks(walks, **more), (more, walks)
    print("ok: a man who is not calm, a calm one who aims, fires or goes aside, and everyone in another match: the original's "
          "request, its clips held as often")


def the_calm_clips(stock, calm):
    own_walk, own_stand = stock.picks(True)[0], stock.picks(False)[0]
    assert (own_walk.piece, own_walk.group, own_walk.moves) == (1, GAIT, 1), own_walk
    assert (own_stand.group, own_stand.moves) == (NO_GROUP, 0), own_stand
    stands, walks = False, True
    for what, does, tree, slot in (
            ("he stood in his own way", stands, (STOOD,), STAND),
            ("in the walk's first step", stands, (WALKS_CALMLY,), STOP),
            ("late in the walk's first step", stands, (WALKS_LATE,), AHEAD),
            ("in the walk's second step", stands, (SECOND_STEP,), AHEAD),
            ("the stop goes on", stands, (STOPS,), STOP),
            ("the stop is over", stands, (HAS_STOPPED,), STAND),
            ("he had only begun to set off", stands, (STARTS,), STAND),
            ("he stood", walks, (STANDS_CALMLY,), START),
            ("he stood in his own way", walks, (STOOD,), START),
            ("he sets off", walks, (STARTS,), START),
            ("he has set off", walks, (HAS_STARTED,), AHEAD),
            ("he ran", walks, (RAN,), AHEAD),
            ("he was stopping", walks, (STOPS,), AHEAD),
            ("the stand fades out as he sets off", walks, (FADES_OUT, STARTS), START),
            ("the stand's own fade is not over as he sets off", walks, (FADES_IN, STARTS), START)):
        calm.plays(*tree)
        request, held = calm.picks(does)
        pair, own = (f"calm {slot} eye", f"calm {slot} body"), own_walk if does else own_stand
        as_a_walk = does or slot != STAND
        want = Request(*pair, 0 if slot == START else own.piece, GAIT if as_a_walk else NO_GROUP, int(as_a_walk), own.rest)
        assert request == want, (what, request, want)
        assert held == dict.fromkeys(pair, 1), (what, held)
    print("ok: a calm man stands, sets off from the first step, walks, and stops with the walk's first step, his body "
          "moved until he stands; each picked clip is held once, the game's own pick by nobody")


def the_tick(tense, calm, other):
    stands, walks = False, True
    for what, game, does, tree, more, asked in (
            ("his own stand", calm, stands, (STOOD,), {}, True),
            ("his own run", calm, walks, (RAN,), {}, True),
            ("the calm stand", calm, stands, (STANDS_CALMLY,), {}, False),
            ("the walk", calm, walks, (WALKS_CALMLY,), {}, False),
            ("the start goes on", calm, walks, (STARTS,), {}, False),
            ("the start is over", calm, walks, (HAS_STARTED,), {}, True),
            ("the stop goes on", calm, stands, (STOPS,), {}, False),
            ("the stop is over", calm, stands, (HAS_STOPPED,), {}, True),
            ("the keys are up in the second step", calm, stands, (SECOND_STEP,), {}, False),
            ("and then the first one comes", calm, stands, (WALKS_CALMLY,), {}, True),
            ("he aims", calm, walks, (RAN,), {"aimed": True}, False),
            ("he crouches", calm, stands, (STOOD,), {"crouched": True}, False),
            ("between two ticks", calm, walks, (HAS_STARTED,), {"time": 5020}, False),
            ("no more calm, in the walk", tense, walks, (WALKS_CALMLY,), {}, True),
            ("no more calm, the walk fades out", tense, walks, ((CALM, AHEAD, 0, 0.5, ENDS), RAN), {}, False),
            ("not calm, his own run", tense, walks, (RAN,), {}, False),
            ("another match", other, walks, (RAN,), {}, False)):
        game.plays(*tree)
        assert game.is_asked_again(does, **more) == asked, what
    print("ok: his tick asks for a new pick as a clip of a moment nears its end and as the rule's word changes, "
          "and for no one else")


def the_motions(stock, tense, motions):
    stands, walks = False, True
    own_stand, own_walk = stock.picks(False)[0], stock.picks(True)[0]
    halts, sits = motions[HALTS], motions[SITS]
    in_time, too_late = TOLD_AT + ONCE_MS - 450, TOLD_AT + ONCE_MS - 400
    plays_halt, plays_sit = (MOTIONS, HALT, 0, 1.0, 0), (MOTIONS, SIT, 0, 1.0, 0)
    for what, game, does, tree, time, clip, asked in (
            ("he stood calmly", halts, stands, (STANDS_CALMLY,), TOLD_AT, "motion aimed 0", True),
            ("he plays it", halts, stands, (plays_halt,), in_time, "motion aimed 0", False),
            ("it is over in a moment", halts, stands, (plays_halt,), too_late, "calm 0", True),
            ("it was over", halts, stands, (STANDS_CALMLY,), too_late, "calm 0", False),
            ("one that is held goes on", sits, stands, (plays_sit,), 60_000, "motion 3", False),
            ("he plays another", sits, stands, (plays_halt,), 60_000, "motion 3", True),
            ("he plays another, whose own fade is not over", sits, stands,
             ((*plays_halt[:4], COMES), plays_sit), 60_000, "motion 3", False),
            ("he stops first", sits, stands, (STOPS,), TOLD_AT, "calm 48", False),
            ("he has stopped", sits, stands, (HAS_STOPPED,), TOLD_AT, "motion 3", True),
            ("he sets off", sits, walks, (plays_sit,), 60_000, "calm 12", True),
            ("he is told none and plays one", motions[None], stands, (plays_sit,), TOLD_AT, "calm 0", True)):
        game.plays(*tree)
        request, held = game.picks(does, time=time)
        pair, own = (f"{clip} eye", f"{clip} body"), own_walk if does else own_stand
        as_a_walk = clip in ("calm 12", "calm 48")
        want = Request(*pair, 0 if as_a_walk and does else own.piece, GAIT if as_a_walk else NO_GROUP, int(as_a_walk), own.rest)
        assert request == want, (what, request, want)
        assert held == dict.fromkeys(pair, 1), (what, held)
        assert game.is_asked_again(does, time) == asked, what
    for more in ({"aimed": True}, {"fires": True}):
        sits.plays(plays_sit)
        assert sits.picks(stands, **more) == stock.picks(stands, **more), more
    tense.plays(plays_sit)
    assert tense.picks(stands) == stock.picks(stands) and tense.is_asked_again(stands)
    print("ok: a calm man who stands plays the motion that he was told, until 0.4 s before it is over; one that is held until he "
          "walks, is told another or is calm no more")


def the_crouched(stock, tense, motions):
    squats, sits = motions[SQUATS], motions[SITS]
    stock.plays(SAT_LOW)
    own = stock.picks(False, crouched=True)
    assert set(own[1]) == {"own crouched 0 eye", "own crouched 0 body"}, own
    plays_squat = (MOTIONS, SQUAT, 0, 1.0, 0)
    for what, game, playing, clip, asked in (("he is told to squat", squats, SAT_LOW, "motion crouched 0", True),
                                             ("he squats", squats, plays_squat, "motion crouched 0", False),
                                             ("he is told none", motions[None], SAT_LOW, None, False),
                                             ("he is told a standing man's", sits, SAT_LOW, None, False),
                                             ("he is told none and squats", motions[None], plays_squat, None, True)):
        game.plays(playing)
        request, held = game.picks(False, time=60_000, crouched=True)
        if clip is None:
            assert (request, held) == own, (what, request, held)
        else:
            pair = (f"{clip} eye", f"{clip} body")
            assert request == Request(*pair, own[0].piece, NO_GROUP, 0, own[0].rest), (what, request)
            assert held == dict.fromkeys(pair, 1), (what, held)
        assert game.is_asked_again(False, 60_000, crouched=True) == asked, what
    squats.plays(plays_squat)
    assert squats.picks(False, crouched=True, aimed=True) == stock.picks(False, crouched=True, aimed=True)
    assert tense.picks(False, crouched=True) == stock.picks(False, crouched=True)
    print("ok: a calm man who crouches in place plays his motion for a crouched man, and the game's own clip without one")


def the_jog(stock, calm, jogging, stepping):
    stands, walks = False, True
    own_walk, own_stand = stock.picks(True)[0], stock.picks(False)[0]
    jogs_on = (CALM, JOG, 0, 0.3, 0)
    for what, game, does, tree, slot, asked in (
            ("he stood calmly", jogging, walks, (STANDS_CALMLY,), JOG, True),
            ("he walked", jogging, walks, (WALKS_CALMLY,), JOG, True),
            ("he jogs", jogging, walks, (jogs_on,), JOG, False),
            ("he lets the key go", jogging, stands, (jogs_on,), AHEAD, True),
            ("he is let walk again", calm, walks, (jogs_on,), AHEAD, True)):
        game.plays(*tree)
        request, held = game.picks(does)
        pair = (f"calm {slot} eye", f"calm {slot} body")
        own = own_walk if does else own_stand
        assert request == Request(*pair, own.piece, GAIT, 1, own.rest), (what, request)
        assert held == dict.fromkeys(pair, 1), (what, held)
        assert game.is_asked_again(does) == asked, what
    print("ok: a calm man who is let jog has the calm jog while he goes, and the walk as he stops or is let walk again")
    for what, does, tree, slot in (("he steps on", walks, (WALKS_CALMLY,), JOG), ("he has stepped there", stands, (jogs_on,), STAND)):
        stepping.plays(*tree)
        request, held = stepping.picks(does)
        assert request.pair == (f"calm {slot} eye", f"calm {slot} body") and held == dict.fromkeys(request.pair, 1), (what, request)
        assert stepping.is_asked_again(does), what
    print("ok: who steps to an exact place has the calm jog while he goes, and the calm stand as soon as he lets the key go")


def a_pistol_has_its_own(stock, pistol):
    pistol.takes_a_pistol()
    stands, walks = False, True
    for what, does, tree, slot in (("he stood in his own way", stands, (STOOD,), STAND),
                                   ("he stood", walks, ((PISTOL_CALM, STAND, 0, 9.0, 0),), START)):
        pistol.plays(*tree)
        request, held = pistol.picks(does)
        pair = (f"pistol {slot} eye", f"pistol {slot} body")
        assert request.pair == pair and held == dict.fromkeys(pair, 1), (what, request, held)
    print("ok: a calm man with a pistol stands and sets off with his pistol's clips")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    exe = bytes(built)
    stock, other = Game(original), Game(exe)
    plain = stock.serialize()
    tense, calm = (Game(exe, *rule.MISSION, world=plain + rules) for rules in (IS_TENSE, IS_CALM))
    the_originals(stock, tense, calm, other)
    the_calm_clips(stock, calm)
    the_tick(tense, calm, other)
    motions = {motion: Game(exe, *MISSION, world=plain + (IS_CALM if motion is None else told(motion)))
               for motion in (None, HALTS, SITS, SQUATS)}
    the_motions(stock, tense, motions)
    the_crouched(stock, tense, motions)
    the_jog(stock, calm, *(Game(exe, *rule.MISSION, world=plain + rules) for rules in (jogs(), steps_exactly())))
    a_pistol_has_its_own(stock, Game(exe, *rule.MISSION, world=plain + IS_CALM))


if __name__ == "__main__":
    main()
