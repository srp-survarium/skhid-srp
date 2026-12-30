#!/usr/bin/env python3
"""Patch 507 (the Rust rules of a match's time, tickets, and kills and deaths over crates/game-core): when a match begins and
ends and what a death does to it, by the original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_match_rules_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match of twenty places with its three rules somewhere in it, and what the game then tells one of them: steps,
who enters and leaves, deaths, the hud, whether the match is over, its world and blackboard; or a rule's section of a world
saved, and loaded over another. The other rules, the blackboard, the start's effect and the log's writer are not ported:
they answer here, each with a word of what it was given. Compared are the rules, the match's statistics, every player's
body, and those words in their order.

The original is run with what a patch of ours had made of it: a death after the match's end counts (patch 11)."""
import struct

import calls_026g as calls
from calls_026g import BYTE, Check, Program

READY, TICK, TIME_SAVE, TIME_LOAD, TIME_SET_CORE = 0x317EE0, 0x317F10, 0x317F30, 0x317FD0, 0x318050
TIME_ENTERED, TIME_LEFT, STEP, TIME_IS_OVER = 0x3180C0, 0x3180E0, 0x318100, 0x318360
TDM_EVENT, TDM_ENTERED, TDM_LEFT, TDM_SET_CORE, TDM_SET_BOARD = 0x316090, 0x316590, 0x3165D0, 0x267810, 0x267820
TDM_SAVE, TDM_LOAD, TDM_HUD, TDM_IS_OVER = 0x316340, 0x3163D0, 0x316430, 0x316520
KD_EVENT, KD_SAVE, KD_LOAD, KD_HUD = 0x3237E0, 0x323870, 0x323910, 0x323980
KD_SET_CORE, KD_ENTERED, KD_LEFT = 0x3239E0, 0x3239F0, 0x323A00
PLACES, KITS, NEVER, NOBODY = 20, 3, 0xFFFFFFFF, 0xFF
STARTED, DEATH = 0, 1

# what the check lays out past the room
CORE = calls.BEYOND
PROFILES, PROFILE = CORE + 0x19040, 0x4600
ENTRIES = PROFILES + PLACES * PROFILE
TIME, TIME_SIZE = ENTRIES + 0x400, 0x150
TDM, TDM_SIZE = TIME + 0x200, 0x130
KD, KD_SIZE = TDM + 0x200, 0x1B8
OTHERS, OTHER = KD + 0x200, 0x10
RULES, COUNTER, BOARD = OTHERS + 0x40, OTHERS + 0x60, OTHERS + 0x80
STATISTICS, STATISTICS_SIZE = OTHERS + 0x100, 0x3280
PLAYERS, PLAYER = STATISTICS + STATISTICS_SIZE, 0x6C0
LOG, LOG_SIZE = PLAYERS + PLACES * KITS * PLAYER, 0x400
SAVED, SAVED_SIZE = LOG + LOG_SIZE, 0x400
PASSES = SAVED + SAVED_SIZE
END = PASSES + 0x10
MINE = END - CORE
#: a body is in its player, where nothing of the rules' is
BODY = 0x200
#: the end of the statistics, which the rules write
TOLD, TOLD_SIZE = STATISTICS + 0x31C0, 0x30

#: the log's globals: whether lines are filtered, a word for each line, where they go
LOG_FILTERED, LOG_CONTEXT, LOG_SINK = 0x1F1D60C, 0x1F1D610, 0x1F1D614
#: the exe's import of GetCurrentThreadId, which our own modes ask
THREAD_ID = 0x870118

#: what stands at EXTRA, each a jump long, and the methods of the other rules
LAY, SUM, WHO, BOARD_SET, EFFECT, FILTER, LINE, WRITTEN = (calls.EXTRA + 8 * n for n in range(8))
METHODS = calls.EXTRA + 0x40
EXTRA = f"""
%macro entry 1
    jmp near %1
    align 8, db 0CCh
%endmacro
lay_entry:
    entry lay
    entry sum
    entry who
    entry board_set
    entry effect
    entry filter
    entry line
    entry written
    times 0x40 - ($ - lay_entry) db 0
methods:
    times 7 dd 0
    dd hears                             ; +1Ch: on_event

%macro log 1                             ; a word more
    push eax
    push ecx
    mov eax, %1
    mov ecx, [{LOG:#x}]
    mov [{LOG:#x} + 4 + ecx * 4], eax
    inc dword [{LOG:#x}]
    pop ecx
    pop eax
%endmacro

who:                                     ; the one thread there is
    mov eax, 1
    ret
hears:                                   ; another rule: who, what, about what, when, and how the match stands by then
    log 1
    log ecx
    mov edx, [esp + 4]
    log edx
    mov edx, [esp + 8]
    log edx
    mov edx, [esp + 12]
    log edx
    log dword [{CORE + 0x18FE4:#x}]
    log dword [{TIME + 0x12C:#x}]
    mov edx, [esp + 12]                  ; it may change the match's times
    test edx, 1
    jz .kept
    add dword [{TIME + 0x12C:#x}], 7
.kept:
    ret 12
board_set:                               ; eax which, a blackboard, where the answer is
    log 2
    log eax
    mov edx, [esp + 4]
    log edx
    mov edx, [esp + 8]
    movzx edx, byte [edx]
    log edx
    ret 8
effect:                                  ; a world, from when
    log 3
    mov edx, [esp + 4]
    log edx
    mov edx, [esp + 8]
    log edx
    ret 8
filter:                                  ; a channel, a level: the answer is a byte
    log 4
    mov edx, [esp + 4]
    call text
    log eax
    mov edx, [esp + 8]
    log edx
    mov eax, [{PASSES:#x}]
    ret
line:                                    ; eax where it goes, ecx the context; a helper, a template, file, number, who, channel, level
    log 5
    log ecx
    mov edx, [eax]
    log edx
    test edx, edx
    jz .nowhere
    mov edx, [eax + 8]
    log edx
.nowhere:
    mov edx, [esp + 8]
    log edx
    mov edx, [esp + 12]
    call text
    log eax
    mov edx, [esp + 16]
    log edx
    mov edx, [esp + 20]
    call text
    log eax
    mov edx, [esp + 24]
    call text
    log eax
    mov edx, [esp + 28]
    log edx
    mov eax, [esp + 4]
    ret 28
written:                                 ; a format, and as many words as it has marks
    push ebx
    log 6
    mov edx, [esp + 8]
    call text
    log eax
    mov edx, [esp + 8]
    mov ebx, [esp + 12]
.letter:
    mov al, [edx]
    inc edx
    test al, al
    jz .end
    cmp al, '%'
    jne .letter
    log dword [ebx]
    add ebx, 4
    jmp .letter
.end:
    pop ebx
    ret 8
text:                                    ; a word of the text at edx, in eax
    push edx
    mov eax, 0x811C9DC5
.letter:
    cmp byte [edx], 0
    je .end
    xor al, [edx]
    imul eax, eax, 0x01000193
    inc edx
    jmp .letter
.end:
    pop edx
    ret
sum:                                     ; (words, how many)
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    mov eax, 0x811C9DC5
.word:
    xor eax, [esi]
    imul eax, eax, 0x01000193
    ror eax, 5
    add esi, 4
    dec edi
    jnz .word
    pop edi
    pop esi
    ret

lay:                                     ; (a match as Match.lay has it)
    pushad
    mov edi, {ENTRIES:#x}
    mov ecx, {(LOG - ENTRIES) // 4}
    xor eax, eax
    rep stosd
    mov ecx, {(END - LOG) // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
    mov dword [{LOG:#x}], 0
    mov esi, [esp + 36]
    xor ebx, ebx                         ; each place: its team, its kit, and a player of each kit
.place:
    imul edx, ebx, {PROFILE}
    add edx, {PROFILES:#x}
    lodsd
    mov [edx + 0x45EC], eax
    imul ebp, ebx, 0x30
    lodsd
    mov [ebp + {ENTRIES + 0xC:#x}], eax
    xor ecx, ecx
.kit:
    imul edi, ebx, {KITS}
    add edi, ecx
    imul edi, edi, {PLAYER}
    add edi, {PLAYERS:#x}
    mov [ebp + ecx * 4 + {ENTRIES:#x}], edi
    mov dword [edi + 0x108], 0xA10B04    ; its second face, which gives its body
    lea eax, [edi + {BODY:#x}]
    mov [edi + 0x2E0], eax
    mov [edi + 0x114], bl
    mov [edi + 0x6B8], edx
    mov dword [edi + {BODY + 0x330:#x}], 0x77
    inc ecx
    cmp ecx, {KITS}
    jb .kit
    inc ebx
    cmp ebx, {PLACES}
    jb .place
.words:                                  ; then words: where, how many, they
    lodsd
    test eax, eax
    jz .laid
    mov edi, eax
    lodsd
    mov ecx, eax
    rep movsd
    jmp .words
.laid:
    popad
    ret
"""


def word(value):
    return struct.pack("<f" if isinstance(value, float) else "<I", value)


class Match:
    """A match somewhere in it, and its rules."""

    def __init__(self, rng, what):
        self.rng, self.program = rng, Program(what)
        self.now = rng.choice((0, 50, 60_000, rng.randrange(1 << 21), rng.randrange(1 << 21), rng.randrange(1 << 32)))
        self.teams = [rng.randrange(2) for _ in range(PLACES)]
        self.kits = [rng.randrange(KITS) for _ in range(PLACES)]
        self.lay()

    def garbage(self, value, size):
        """A smaller value, and whatever else its word has."""
        return self.rng.getrandbits(32) >> 8 * size << 8 * size | value

    def places(self):
        """Some of the places, a bit each."""
        rng = self.rng
        return rng.choice((0, 1 << rng.randrange(PLACES), rng.getrandbits(PLACES), rng.getrandbits(PLACES),
                           rng.getrandbits(PLACES) & rng.getrandbits(PLACES), (1 << PLACES) - 1))

    def about(self, *times):
        """One of these times, or the step before or after it."""
        return self.rng.choice(times) + self.rng.choice((0, 0, 1, -1, 50, -50, self.rng.randrange(-5000, 5000))) & NEVER

    def time_rule(self):
        rng = self.rng
        wait, countdown, play = (rng.choice((0, 50, 999, 1000, 20_000, 60_000, rng.randrange(1 << 20), rng.getrandbits(32)))
                                 for _ in range(3))
        since = rng.choice((NEVER, self.about(self.now), self.about(self.now - wait, self.now - countdown, self.now - play),
                            self.about(self.now - wait, self.now - countdown, self.now - play)))
        entered = self.places()
        # about as many places as are there
        size = rng.choice((0, 2, 8, 16, PLACES, 0xFF))
        share = rng.choice((0.0, 0.35, 0.5, 0.8, 1.0, rng.uniform(0, 1.2), -0.1,
                            (bin(entered).count("1") + rng.choice((-1, 0, 0, 0.5, 1))) / max(size, 1)))
        state = rng.choice((0, 1, 1, 1, 2, 2, 2, 3, 3, 4, rng.getrandbits(32)))
        return [since, rng.getrandbits(32), entered, play, wait, countdown, float(share), state, self.garbage(size, 1)]

    def tickets(self):
        rng = self.rng
        return rng.choice((0, 0, 1, 1, 2, rng.randrange(200), 0xFFFF))

    def lay(self):
        """The match as it is, and its rules."""
        rng, program = self.rng, self.program
        words = [value for place in range(PLACES) for value in (self.teams[place], self.garbage(self.kits[place], 1))]
        others = rng.randrange(4)
        alive = self.places()
        blocks = [(CORE + 0x18458, [ENTRIES, ENTRIES + PLACES * 0x30]),
                  (CORE + 0x18824, [RULES, RULES + 4 * others]), (RULES, [OTHERS + n * OTHER for n in range(4)]),
                  (CORE + 0x18FA8, [STATISTICS]), (CORE + 0x18FB0, [COUNTER]), (CORE + 0x18FC0, [rng.getrandbits(32)]),
                  (CORE + 0x18FE4, [rng.getrandbits(32)]), (COUNTER, [rng.getrandbits(32)]),
                  (CORE + 0x18850, [0, 0, 0]), (PASSES, [rng.choice((0, 1, 0x1200, 0x3401))]),
                  (TOLD, [rng.getrandbits(32) for _ in range(TOLD_SIZE // 4)]),
                  (TIME + 0x128, [CORE, *self.time_rule()]),
                  (TDM + 0x110, [self.tickets() | self.tickets() << 16, self.garbage(rng.choice((0, 0, 100)), 2), BOARD,
                                 rng.getrandbits(32), alive, alive | self.places(), CORE,
                                 rng.choice((NEVER, NEVER, self.about(self.now)))]),
                  (KD + 0x110, [value for _ in range(PLACES) for value in (
                      rng.choice((0, rng.getrandbits(32), 0xFFFFFFFF)), rng.getrandbits(32))]),
                  (KD + 0x1B0, [self.garbage(rng.choice((PLACES, PLACES, 0, 1, rng.randrange(PLACES + 1))), 1), CORE])]
        blocks += [(OTHERS + n * OTHER, [METHODS]) for n in range(4)]
        for at, values in blocks:
            words += [at, len(values), *values]
        program.call(LAY, program.put(b"".join(map(word, (*words, 0)))))
        for at, value in ((LOG_FILTERED, rng.choice((0, 0x100))), (LOG_CONTEXT, rng.getrandbits(32)),
                          (LOG_SINK, rng.choice((0, 0x1234)))):
            program.write(at, value)

    def ends(self):
        """What is compared of it."""
        program = self.program
        # nothing after a case has the log it had
        program.write(LOG_FILTERED, 0)
        program.write(LOG_SINK, 0)
        program.dump("time", "the time's rule", TIME_SIZE, esi=TIME)
        program.dump("tdm", "the tickets' rule", TDM_SIZE, esi=TDM)
        program.dump("kd", "the kills' rule", KD_SIZE, esi=KD)
        program.dump("told", "the statistics' end", TOLD_SIZE, esi=TOLD)
        program.dump("core", "the match's state", 4, esi=CORE + 0x18FE4)
        program.dump("log", "what others hear", LOG_SIZE, esi=LOG)
        for what, at, size in (("the statistics", STATISTICS, STATISTICS_SIZE), ("the places", ENTRIES, PLACES * 0x30),
                               ("the players", PLAYERS, PLACES * KITS * PLAYER)):
            program.gives(program.call(SUM, at, size // 4), what)
        return program

    def place(self):
        """A place of the match: the rest of its word is whatever it was."""
        return self.garbage(self.rng.randrange(PLACES), 1)

    def later(self):
        self.now = self.rng.choice((self.now, self.now + 50 & NEVER, self.about(self.now)))
        return self.now

    # what the time's rule is told

    def is_ready(self):
        self.program.call(READY, self.later(), ecx=TIME)

    def steps(self):
        if self.rng.random() < 0.7:
            self.program.call(TICK, self.rng.getrandbits(32), self.later(), 0x77, ecx=TIME)
        else:
            self.program.call(STEP, TIME, self.later())

    def someone_comes(self):
        self.program.call(self.rng.choice((TIME_ENTERED, TIME_LEFT)), self.place(), self.later(), ecx=TIME)

    def time_is_up(self):
        self.program.gives(self.program.call(TIME_IS_OVER, self.later(), ecx=TIME), "whether the time is up", BYTE)

    # what the tickets' rule is told

    def dies(self, rule, event):
        rng, program = self.rng, self.program
        victim = rng.randrange(PLACES)
        killer = rng.choice((NOBODY, victim, rng.randrange(PLACES), rng.randrange(PLACES), rng.randrange(PLACES)))
        what = DEATH if rng.random() < 0.9 else rng.choice((STARTED, 2, 3, 0x101))
        program.call(event, what, program.put(bytes((killer, victim, 0xCC, 0xCC))), self.later(), ecx=rule)

    def loses_one(self):
        self.dies(TDM, TDM_EVENT)

    def starts(self):
        self.program.call(TDM_EVENT, STARTED, 0, self.later(), ecx=TDM)

    def joins_or_leaves(self):
        self.program.call(self.rng.choice((TDM_ENTERED, TDM_LEFT, TDM_LEFT)), self.place(), self.later(), ecx=TDM)

    def shows(self, rule, method):
        state = self.program.put(b"", 0x140)
        self.program.call(method, state, self.later(), ecx=rule)
        self.program.keep("hud", "the hud's state", state, 0x140)

    def shows_tickets(self):
        self.shows(TDM, TDM_HUD)

    def a_team_is_out(self):
        self.program.gives(self.program.call(TDM_IS_OVER, self.later(), ecx=TDM), "whether a team is out")

    # what the kills' rule is told

    def counts_one(self):
        self.dies(KD, KD_EVENT)

    def comes_or_goes(self):
        self.program.call(self.rng.choice((KD_ENTERED, KD_LEFT)), self.place(), self.later(), ecx=KD)

    def shows_kills(self):
        self.shows(KD, KD_HUD)

    # what each of them is given first

    def taken_in(self):
        """The core takes the time's rule in, after others or first; the others only keep it."""
        rng, program = self.rng, self.program
        before = [program.put(struct.pack("<6I", 0, 0, 0x11, 0x22, rng.randrange(9), 1)) for _ in range(2)]
        if rng.random() < 0.7:
            for at, value in zip((0, 4, 8), (2, *before)):
                program.write(CORE + 0x18850 + at, value)
        program.call(TIME_SET_CORE, CORE, ecx=TIME)
        program.dump("taken", "who is asked at a step", 12, esi=CORE + 0x18850)
        program.dump("taken", "how many were taken in", 4, esi=COUNTER)
        for other in before:
            program.keep("taken", "who is asked before it", other, 24)
        given = rng.getrandbits(32)
        for method, rule in rng.sample(((TDM_SET_CORE, TDM), (TDM_SET_BOARD, TDM), (KD_SET_CORE, KD)), 2):
            program.call(method, given, ecx=rule)


def told(rng, what, *tells):
    """A match in which one rule is told a few things."""
    match = Match(rng, what)
    ways, shares = zip(*tells)
    for way in rng.choices(ways, shares, k=rng.randrange(1, 5)):
        way(match)
    return match.ends()


def of_the_time(rng):
    return told(rng, "a match's time", (Match.is_ready, 1), (Match.steps, 5), (Match.someone_comes, 3), (Match.time_is_up, 3))


def of_the_tickets(rng):
    return told(rng, "a match's tickets", (Match.starts, 1), (Match.loses_one, 6), (Match.joins_or_leaves, 3),
                (Match.shows_tickets, 1), (Match.a_team_is_out, 2))


def of_the_kills(rng):
    return told(rng, "a match's kills", (Match.counts_one, 5), (Match.comes_or_goes, 2), (Match.shows_kills, 1))


def of_a_start(rng):
    return told(rng, "a match's rules taken in", (Match.taken_in, 1))


def of_a_world(rng):
    match = Match(rng, "a world")
    program = match.program
    rule, save, load, own = rng.choice((
        (TIME, TIME_SAVE, TIME_LOAD, range(0x12C, 0x14C, 4)),
        (TIME, TIME_SAVE, TIME_LOAD, (0x148,)),
        (TDM, TDM_SAVE, TDM_LOAD, (0x110, 0x114, 0x11C, 0x120, 0x124)),
        (KD, KD_SAVE, KD_LOAD, range(0x110, 0x1B0, 4))))
    packet = program.put(struct.pack("<4I", 0, SAVED, SAVED_SIZE, 0))
    program.call(save, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), ecx=rule)
    program.gives(program.call(SUM, SAVED, SAVED_SIZE // 4), "a saved world")
    program.dump("saved", "how long a saved world is", 4, esi=packet + 12)
    program.dump("saved", "a saved world's start", 0xC0, esi=SAVED)
    # over others, and in part another world's
    for _ in range(3):
        program.write(rule + rng.choice(own), rng.choice((1, 2, 3, rng.getrandbits(32))))
    if rng.random() < 0.3:
        program.write(SAVED + 4 * rng.randrange(4), rng.getrandbits(32))
    reader = program.put(struct.pack("<3I", SAVED, SAVED, SAVED_SIZE))
    program.call(load, reader, rng.getrandbits(32), ecx=rule)
    program.keep("reader", "how far a world was read", reader, 12)
    return match.ends()


def answered(va, at):
    """A function of the exe that is one at EXTRA instead."""
    return va, b"\xE9" + struct.pack("<i", at - va - 5)


CHECK = Check(
    kinds=((of_the_time, 0.35), (of_the_tickets, 0.3), (of_the_kills, 0.15), (of_a_start, 0.05), (of_a_world, 0.15)),
    own={},
    ported=((0x267810, 0x26781D), (0x267820, 0x26782D), (0x316090, 0x3161E1), (0x3161F0, 0x316335), (0x316340, 0x3163C9),
            (0x3163D0, 0x316421), (0x316430, 0x31646B), (0x316470, 0x31651D), (0x316520, 0x316531), (0x316590, 0x3165C4),
            (0x3165D0, 0x316628), (0x317EE0, 0x317F0C), (0x317F10, 0x317F2A), (0x317F30, 0x317FC4), (0x317FD0, 0x318048),
            (0x318050, 0x3180BA), (0x3180C0, 0x3180DC), (0x3180E0, 0x3180FE), (0x318100, 0x31835F), (0x318360, 0x318397),
            (0x3237E0, 0x323864), (0x323870, 0x323907), (0x323910, 0x323971), (0x323980, 0x3239D2), (0x3239E0, 0x3239ED),
            (0x3239F0, 0x323A00), (0x323A00, 0x323A10)),
    entry=TICK,
    told=1.0,
    # whether there is a function that copies the log's sink: there is always one, and what it writes is written over
    untold=frozenset((0x3181A9, 0x3182CC)),
    extra=EXTRA,
    room=MINE,
    both=(answered(0x316630, BOARD_SET), answered(0x2D37C0, EFFECT), answered(0x111860, FILTER), answered(0x111C90, LINE),
          answered(0x111D10, WRITTEN), (THREAD_ID, struct.pack("<I", WHO))),
    # a death after the match's end counts
    patched=((0x3160F1, bytes.fromhex("0f85e6000000"), b"\x90" * 6),),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 507, "the built exe's rules of a match are the original's")
