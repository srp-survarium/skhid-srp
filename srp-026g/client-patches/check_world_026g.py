#!/usr/bin/env python3
"""Patches 522 and 523 (a match's world as it goes on, and its save and load, over crates/game-core's step.rs): what a world
does by the original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_world_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match in which some come and leave at any time: it goes on to a time and keeps what it is at each step's end; an
input may come late; the world becomes one of the states it kept, and goes on again from there. Who plays, the rules, the
things of the map and what goes by the world's time are stand-ins: each says what it is asked, and has a word in every state,
which it says when it is loaded. Compared are those words in their order, who is in the world and who was when, its lists,
its places and its kept states, and of each kept state the hash that a game sends to be compared with the others'
(game_state_history_item::hash 0x325150, the game's own in both exes): the CRC-32 of who was in the world at the state's
time, by the list of who was in it when, and of what the state has of each of those places for every game, of the bullets,
the statistics, the things of the map, the rules with who may come back, and the effects, each with its length. What a
state has for its own game alone, its time and whether the match is over are not in it. The original is told what we ship
of the statistics' save and load, which are its own: twenty places' records, whatever the match's count (TWENTY).

What a match did (its statistics) and its bullets have checks of their own: here is nothing in them but that they are saved
and loaded. What our patches add to those is not compared. So has the tick of the bodies (check_world_things_026g.py)."""
import struct

import calls_026g as calls
from calls_026g import Check, Program
from check_gun_026g import stands_in

RUN, SAVE, LOAD, EFFECTS_GO = 0x2D21E0, 0x2D2570, 0x2D2770, 0x2D1CE0
#: a state's hash: EAX the state, (who was in the world when); it is kept in the state once it is asked for
HASH, HASHED = 0x325150, 0xC0BB4
#: what we ship of the statistics' save and load, which are the game's own in the original: twenty places' records, whatever
#: the match's own count (the late join's change of `cmp [esi+31E0h],bl` and `cmp bl,[esi+31E0h]` to `cmp bl,14h`)
TWENTY = tuple((at, bytes.fromhex(was), b"\x80\xfb\x14" + b"\x90" * 3) for at, was in (
    (0x2F5ACF, "389ee0310000"), (0x2F5AF4, "3a9ee0310000"), (0x2F5BE6, "389ee0310000"), (0x2F5C03, "3a9ee0310000")))
PLACES, KITS, STEP, NEVER = 20, 3, 50, 0xFFFFFFFF

#: the world, and in it: the inputs' events, its states, who was in it when, its lists, its rules, what it saves, and the rest
CORE, CORE_SIZE = calls.BEYOND, 0x19040
EVENTS, EVENT, EVENTS_MOST = CORE + 0x48, 0x1C0, 27
LEAVING, NEXT_EVENT, EVENT_TIME = 0x1A8, 0x1B4, 0x1BC
RING, PRESENCE, PRESENCE_SIZE, ENTRY = CORE + 0x2FB8, CORE + 0x12280, 0x2C8, 0x10
ENTRIES, ENTRIES_MOST, FREE = PRESENCE + 0x48, 40, PRESENCE + 0x38
PLACES_AT, RULES_AT, LISTS, BOARD, SAVED = CORE + 0x18458, CORE + 0x18824, CORE + 0x18840, CORE + 0x188B0, CORE + 0x18910
BULLETS_AT, PHYSICS_AT, STATISTICS_AT, FIRST, NOW, NEWEST, AGAIN = (
    CORE + at for at in (0x18F58, 0x18FA4, 0x18FA8, 0x18FBC, 0x18FC0, 0x18FC4, 0x18FC8))
IN_IT, IS_LOADING, EFFECTS, START, SHOWS = (CORE + at for at in (0x18FD8, 0x18FE0, 0x18FE8, 0x19030, 0x19034))
SHOWN_BY = 0x38
LIST, NODE, PLACE = 0x10, 0x18, 0x30

#: what the check lays out past the world
PLACE_AT = CORE + CORE_SIZE
PLAYERS, PLAYER = PLACE_AT + PLACES * PLACE, 0x10
BULLETS, STATISTICS, STATISTICS_SIZE = PLAYERS + PLACES * KITS * PLAYER, PLAYERS + 0x500, 0x3280
LOG, LOG_SIZE = STATISTICS + STATISTICS_SIZE, 0x4000
TOLD, OF_A_PLACE = LOG + LOG_SIZE, 0x24
TOLD_SIZE = PLACES * OF_A_PLACE + 0x90
STATES, STATE, STATES_MOST = CORE + 0x28000, 0xC0C00, 5
assert TOLD + TOLD_SIZE < STATES
ROOM = STATES + STATES_MOST * STATE - CORE

#: in a state: a place's part of it, and after what every place has, each part with the bytes before it
OF_PLACE, WORLD, OWN, KEPT, CLIPS = 0x9054, 0x1000, 0x2028, 0x2050, 0x2054
PARTS = {"bullets": (0xB6A90, 0x2000), "statistics": (0xB76B8, 0xC00), "rules": (0xB7EE0, 0x800),
         "things": (0xBDF30, 0x1000), "things_own": (0xBFF58, 0x1000), "effects": (0xC0B80, 0xC00)}
OLDER, NEWER, TIME, RESOLVES, OVER = 0xC0BA8, 0xC0BAC, 0xC0BB0, 0xC0BB9, 0xC0BBA
SAVES_STATISTICS, STATISTICS_TABLE, SET_BOARD = 0x26DB40, 0xA0755C, 0x316630

#: the engine's own functions that are stand-ins here
INSTEAD = {0x2D09C0: "makes_a_state", 0x324AD0: "empties", 0x2DDAD0: "effects_saved", 0x2DDDF0: "effects_loaded",
           0x2DE560: "effects_shown", 0x2DD8A0: "effects_go", 0x2DDA40: "effects_went"}
#: the methods of what is a stand-in, and where they stand
TABLES = {
    "player": {0x20: "comes", 0x24: "goes", 0x38: "player_saved", 0x3C: "player_loaded"},
    "rule": {0x20: "hears_come", 0x24: "hears_leave", 0x3C: "rule_saved", 0x40: "rule_loaded", 0x48: "is_over"},
    "thing": {0: "thing_saved", 4: "thing_loaded", 8: "thing_is_loaded"},
    "start": {0x1C: "start_saved", 0x20: "start_loaded"},
    "shows": {8: "shown_saved", 0xC: "shown_loaded"},
    "physics": {0x40: "takes_one", 0x44: "takes_two"},
}
OF = {name: calls.EXTRA + 0x60 * n for n, name in enumerate(TABLES)}
CALLED = calls.EXTRA + 0x60 * len(TABLES)
LAY, TELL = CALLED + 8, CALLED + 16


def table(slots):
    return "\n".join(f"    dd {slots.get(4 * n, 'never')}" for n in range(0x60 // 4))


def says(number, *words):
    return f"    push eax\n    mov eax, {number}\n    call line\n    pop eax\n" + "".join(
        f"    push eax\n    mov eax, {word}\n    call line\n    pop eax\n" for word in words)


#: (their bytes, where they are) of each part of a state that ends in one
ENDS = [(at - room, at, room) for at, room in PARTS.values()]
EXTRA = "\n".join(table(slots) for slots in TABLES.values()) + f"""
    jmp near called_each_step
    align 8, db 0CCh
    jmp near lay
    align 8, db 0CCh
    jmp near tell
    align 8, db 0CCh
never: ud2
takes_one: ret 4
takes_two: ret 8
line:                                   ; eax: a word more; those there is no room for go together in the last one
    push ecx
    mov ecx, [{LOG:#x}]
    inc dword [{LOG:#x}]
    cmp ecx, {LOG_SIZE // 4 - 2}
    jae .together
    mov [{LOG + 4:#x} + ecx * 4], eax
    pop ecx
    ret
.together:
    mov ecx, [{LOG + LOG_SIZE - 4:#x}]
    rol ecx, 5
    xor ecx, eax
    mov [{LOG + LOG_SIZE - 4:#x}], ecx
    pop ecx
    ret
writes:                                 ; eax: a writer, ecx: a word
    push edx
    push eax
    mov eax, [eax + 0x14]
    mov edx, [eax + 0xC]
    add dword [eax + 0xC], 4
    add edx, [eax + 4]
    mov [edx], ecx
    pop eax
    pop edx
    ret
reads:                                  ; eax: a reader: its next word
    push edx
    push eax
    mov edx, eax
    mov eax, [edx + 4]
    add dword [edx + 4], 4
    mov eax, [eax]
    call line
    pop eax
    pop edx
    ret
called_each_step:                       ; ecx: whose; (how long, until when, whether a whole step ends)
{says(1, "ecx", "[esp + 8]", "[esp + 12]")}
    movzx eax, byte [esp + 12]
    call line
{says(2, f"[{NOW:#x}]", f"[{IN_IT:#x}]")}
    ret 12
comes:                                  ; ecx: a player; (whether anew)
{says(3, "ecx", f"[{IS_LOADING:#x}]")}
    movzx eax, byte [esp + 4]
    call line
    ret 4
goes:                                   ; ecx: a player; (whether for good)
{says(4, "ecx", f"[{NOW:#x}]", f"[{IN_IT:#x}]")}
    movzx eax, byte [esp + 4]
    call line
    ret 4
player_saved:                           ; ecx: a player; (a writer, one's own, room, where the clips are kept)
{says(5, "ecx", "[esp + 16]", "[esp + 20]")}
    mov eax, [esp + 4]
    movzx edx, byte [eax + 0x10]
    push ecx
    lea ecx, [ecx + 0x100 + edx]
    call writes
    pop ecx
    test dword [ecx + 4], 1             ; some have nothing for the game alone
    jz .done
    mov eax, [esp + 8]
    mov ecx, [ecx + 4]
    call writes
.done:
    ret 16
player_loaded:                          ; ecx: a player; (a reader, one's own, the clips, when, of another game's, a word, another kit)
{says(6, "ecx", "[esp + 16]", "[esp + 20]", "[esp + 28]")}
    movzx eax, byte [esp + 20]
    call line
    movzx eax, byte [esp + 28]
    call line
    mov eax, [esp + 4]
    call reads
    mov eax, [esp + 8]
    test eax, eax
    jz .none
    call reads
    jmp .done
.none:
    call line
.done:
    mov eax, [{NOW:#x}]
    call line
    ret 28
hears_come:                             ; ecx: a rule; (a place, when)
{says(7, "ecx", f"[{IN_IT:#x}]", "[esp + 12]")}
    movzx eax, byte [esp + 4]
    call line
    ret 8
hears_leave:
{says(8, "ecx", f"[{IN_IT:#x}]", "[esp + 12]")}
    movzx eax, byte [esp + 4]
    call line
    ret 8
rule_saved:                             ; ecx: a rule; (a writer)
{says(9, "ecx")}
    mov eax, [esp + 4]
    mov ecx, [ecx + 4]
    call writes
    ret 4
rule_loaded:                            ; ecx: a rule; (a reader, a word)
{says(10, "ecx", "[esp + 12]")}
    mov eax, [esp + 4]
    call reads
    ret 8
is_over:                                ; ecx: a rule; (when)
{says(11, "ecx", "[esp + 8]")}
    mov eax, [esp + 4]
    cmp eax, [ecx + 8]
    setae al
    ret 4
thing_saved:                            ; ecx: a thing; (a writer, one's own)
{says(12, "ecx")}
    mov eax, [esp + 4]
    push ecx
    mov ecx, [ecx + 12]
    call writes
    pop ecx
    test dword [ecx + 12], 1
    jz .done
    mov eax, [esp + 8]
    call writes
.done:
    ret 8
thing_loaded:                           ; ecx: a thing; (a reader, one's own, a word)
{says(13, "ecx", "[esp + 16]")}
    mov eax, [esp + 4]
    call reads
    mov eax, [esp + 8]
    test eax, eax
    jz .none
    test dword [ecx + 12], 1
    jz .done
    call reads
    jmp .done
.none:
    call line
.done:
    ret 12
thing_is_loaded:                        ; ecx: a thing; (a world)
{says(14, "ecx", "[esp + 8]", f"[{IS_LOADING:#x}]")}
    ret 4
start_saved:                            ; (a writer, one's own)
{says(15, "ecx", "[esp + 12]")}
    mov eax, [esp + 4]
    mov ecx, 0x5A5A0001
    call writes
    ret 8
start_loaded:
{says(16, "ecx", "[esp + 12]")}
    mov eax, [esp + 4]
    call reads
    ret 8
shown_saved:                            ; ecx: what shows effects; (a writer, one's own)
{says(17, "ecx", "[esp + 12]")}
    mov eax, [esp + 4]
    mov ecx, 0x5A5A0002
    call writes
    ret 8
shown_loaded:                           ; (a reader, one's own, whose effects)
{says(18, "ecx", "[esp + 12]", "[esp + 16]")}
    mov eax, [esp + 4]
    call reads
    ret 12
effects_saved:                          ; eax: effects; (a writer, one's own)
    push eax
    call line
    pop eax
{says(19, "[esp + 12]")}
    mov eax, [esp + 4]
    mov ecx, 0x5A5A0003
    call writes
    ret 8
effects_loaded:                         ; (effects, a reader, one's own)
{says(20, "[esp + 8]", "[esp + 16]")}
    mov eax, [esp + 8]
    call reads
    ret 12
effects_shown:                          ; (effects)
{says(21, "[esp + 8]")}
    ret 4
effects_go:                             ; (effects, until when)
{says(22, "[esp + 8]", "[esp + 12]")}
    ret 8
effects_went:                           ; edi: effects
{says(23, "edi")}
    ret
makes_a_state:                          ; eax: a world: the next of those there is room for
    push eax
    call line
    pop eax
{says(24, f"[{NOW:#x}]")}
    mov eax, [made]
    inc dword [made]
    cmp eax, {STATES_MOST}
    jae never
    imul eax, eax, {STATE:#x}
    add eax, {STATES:#x}
    ret
empties:                                ; (a state): it has nothing any more
    push edi
    mov edi, [esp + 8]
    call without
    pop edi
    ret 4
without:                                ; edi: a state
    push ecx
    push edx
    mov ecx, {PLACES}
    mov edx, edi
.place:
    mov dword [edx + {WORLD + 0xC:#x}], 0
    mov dword [edx + {OWN + 0xC:#x}], 0
    mov byte [edx + {WORLD + 0x20:#x}], 0xEE
    add edx, {OF_PLACE:#x}
    loop .place
{chr(10).join(f"    mov dword [edi + {at + 0xC:#x}], 0" for _, at, _ in ENDS)}
    pop edx
    pop ecx
    ret
part:                                   ; edx: where a part is, ecx: how many bytes are before it
    mov dword [edx + 8], ecx
    neg ecx
    add ecx, edx
    mov [edx + 4], ecx
    mov [edx + 0x24], edx
    mov dword [edx], 0
    mov dword [edx + 0xC], 0
    ret
lay:                                    ; a world with nothing in it, and states with nothing, of which so many are there: eax
    push edi
    push ebx
    mov [made], eax
    xor eax, eax
    mov edi, {CORE:#x}
    mov ecx, {(TOLD + TOLD_SIZE - CORE) // 4}
    rep stosd
    mov dword [{PRESENCE + 0x10:#x}], {PRESENCE + 0x18:#x}
    mov edi, {STATES:#x}
    mov ebx, {STATES_MOST}
.state:
    push ebx
    mov ebx, {PLACES}
    push edi
.place:
    lea edx, [edi + {WORLD:#x}]
    mov ecx, {WORLD:#x}
    call part
    lea edx, [edi + {OWN:#x}]
    mov ecx, 0x1000
    call part
    add edi, {OF_PLACE:#x}
    dec ebx
    jnz .place
    pop edi
{chr(10).join(f"    lea edx, [edi + {at:#x}]{chr(10)}    mov ecx, {room:#x}{chr(10)}    call part" for _, at, room in ENDS)}
    push edi
    add edi, {PARTS["effects"][0] + 0x28:#x}
    mov ecx, {(STATE - PARTS["effects"][0] - 0x28) // 4}
    xor eax, eax
    rep stosd
    pop edi
    pop ebx
    add edi, {STATE:#x}
    dec ebx
    jnz .state
    pop ebx
    pop edi
    ret
tell:                                   ; eax: a state: what is in it goes together, to be compared
    push esi
    push edi
    push ebx
    mov ebx, eax
    mov edi, {TOLD:#x}
    mov edx, {PLACES}
    push ebx
.place:
    lea esi, [ebx + {WORLD:#x}]
    call of_a_part
    movzx eax, byte [ebx + {WORLD + 0x20:#x}]
    stosd
    lea esi, [ebx + {OWN:#x}]
    call of_a_part
    add ebx, {OF_PLACE:#x}
    dec edx
    jnz .place
    pop ebx
{chr(10).join(f"    lea esi, [ebx + {PARTS[name][0]:#x}]{chr(10)}    call of_a_part" for name in ("rules", "things", "things_own", "effects"))}
    mov esi, [ebx + {PARTS["bullets"][0] + 4:#x}]
    mov ecx, 4
    rep movsd
    mov esi, [ebx + {PARTS["statistics"][0] + 4:#x}]
    mov ecx, 4
    rep movsd
    mov eax, [ebx + {TIME:#x}]
    stosd
    mov eax, [ebx + {OLDER:#x}]
    stosd
    mov eax, [ebx + {NEWER:#x}]
    stosd
    movzx eax, byte [ebx + {OVER:#x}]
    stosd
    pop ebx
    pop edi
    pop esi
    ret
of_a_part:                              ; how much it has, and the first of it
    mov eax, [esi + 0xC]
    stosd
    mov esi, [esi + 4]
    movsd
    movsd
    movsd
    ret
align 4
made: dd 0
last:
"""
#: the original's switches for a developer, read from its command line once: they are off
SWITCHES_READ, HASHES, FIRST_DUMP_READ, FIRST_DUMP = 0xA2B394C, 0xA2B3948, 0xADE4B0, 0xADE4AC
SETUP = "".join(stands_in(at, label) for at, label in INSTEAD.items()) + f"""
    mov byte [{SWITCHES_READ:#x}], 1
    mov byte [{HASHES:#x}], 0
    mov byte [{FIRST_DUMP_READ:#x}], 0
    mov dword [{FIRST_DUMP:#x}], {NEVER:#x}
"""


def words(*values):
    return struct.pack(f"<{len(values)}I", *(value & 0xFFFFFFFF for value in values))


class Match:
    """A match, and what is known of it here: who comes and leaves when, and which states it kept."""

    def __init__(self, rng, program):
        self.rng, self.program = rng, program
        self.now = 50 * rng.randrange(4, 30) + rng.choice((0, 0, 0, rng.randrange(1, 50)))
        self.kept = rng.randrange(1, 3)                 # how many states there are at first
        self.changes, self.used = [], 0
        program.op(calls.CALL, LAY, eax=self.kept)
        self.board(rng)
        self.here = {place for place in range(PLACES) if rng.random() < rng.choice((0.1, 0.3, 0.6))}
        self.places(rng)
        self.nodes(rng)
        self.others(rng)
        self.was(rng)
        self.ring()

    def pour(self, at, made):
        """Writes in the world."""
        self.program.op(calls.COPY, ecx=len(made) // 4, esi=self.program.put(made), edi=at)

    def board(self, rng):
        for side in range(2):
            self.program.call(SET_BOARD, BOARD, self.program.put(words(rng.randrange(2))), eax=side)

    def places(self, rng):
        made = b""
        orders = rng.choice(((0,), (1, 2, 3), range(1, 200)))
        inside = sorted(self.here, key=lambda _: rng.random())
        link = lambda n: PLACE_AT + inside[n] * PLACE + 0x10 if 0 <= n < len(inside) else 0
        for place in range(PLACES):
            kits = [PLAYERS + (place * KITS + kit) * PLAYER for kit in range(KITS)]
            at = inside.index(place) if place in self.here else None
            links = (link(at - 1), link(at + 1)) if at is not None else (0, 0)
            made += words(*kits) + bytes((rng.randrange(KITS), rng.randrange(KITS), 0, 0)) \
                + words(0x10000 + place, CALLED, *links, rng.choice(orders)) + bytes((0 if at is not None else 0xFF, 0, 0, 0)) \
                + words(CORE) + bytes((place, 0, 0, 0))
        self.pour(PLACE_AT, made)
        self.pour(PLAYERS, b"".join(words(OF["player"], rng.getrandbits(32), 0, 0) for _ in range(PLACES * KITS)))
        self.pour(PLACES_AT, words(PLACE_AT, PLACE_AT + PLACES * PLACE))
        self.pour(IN_IT, words(sum(1 << place for place in self.here)))
        self.lists = [(len(inside), link(0), link(len(inside) - 1))] + [(0, 0, 0)] * 6

    def nodes(self, rng):
        """What goes by the world's time: at least one of them the world's effects."""
        for which in range(1, 7):
            count = rng.choice((0, 0, 1, 2, 3)) if which != 3 else rng.choice((0, 0, 2, 18, 40))
            orders = rng.choice((range(3), range(1000)))
            at = calls.FRAME + calls.THINGS + len(self.program.things)
            made = b""
            for n in range(count):
                effects = rng.random() < 0.15
                made += words(CORE if effects else 0x20000 + which * 0x100 + n, EFFECTS_GO if effects else CALLED,
                              at + (n - 1) * NODE if n else 0, at + (n + 1) * NODE if n + 1 < count else 0, rng.choice(orders), which)
            if count:
                assert self.program.put(made) == at
                self.lists[which] = count, at, at + (count - 1) * NODE
        self.pour(LISTS, b"".join(words(*one, 0) for one in self.lists))

    def others(self, rng):
        put = self.program.put
        rules = [put(words(OF["rule"], rng.getrandbits(32), rng.choice((0, NEVER, NEVER, self.now + 30)), 0))
                 for _ in range(rng.randrange(4))]
        at = put(words(*rules, 0))
        self.pour(RULES_AT, words(at, at + 4 * len(rules)))
        things = [put(words(OF["thing"], 0, 0, rng.getrandbits(32))) for _ in range(rng.randrange(4))]
        for n, thing in enumerate(things):
            self.program.fill(thing + 4, words(things[n - 1] if n else 0, things[n + 1] if n + 1 < len(things) else 0))
        self.pour(SAVED, words(len(things), *((things[0], things[-1]) if things else (0, 0)), 0))
        self.pour(BULLETS_AT, words(BULLETS))
        nowhere = BULLETS + 0x100
        self.pour(BULLETS, words(rng.getrandbits(32), rng.randrange(900), nowhere, nowhere, nowhere).ljust(0xB4, b"\0") + words(self.now, CORE))
        if rng.random() < 0.5:
            self.pour(STATISTICS, words(STATISTICS_TABLE))
            self.pour(STATISTICS_AT, words(STATISTICS))
        self.pour(PHYSICS_AT, words(put(words(OF["physics"]))))
        shows = put(words(0, put(words(OF["shows"])), 7, 0))
        self.pour(EFFECTS + SHOWN_BY, words(rng.choice((shows + 4, 0, shows))))
        self.pour(START, words(put(words(OF["start"])), shows))
        self.pour(FIRST, words(STEP, self.now, self.now + rng.choice((0, 0, 300)), 0x7777))

    def was(self, rng):
        """Who was in it when: some of it long ago."""
        times = sorted(rng.sample(range(self.now - 180, self.now - 60), rng.randrange(1, 5)))
        full = rng.random() < 0.2
        entries = [ENTRIES + n * ENTRY for n in rng.sample(range(ENTRIES_MOST), ENTRIES_MOST)]
        masks = [rng.getrandbits(PLACES) for _ in times[1:]] + [sum(1 << place for place in self.here)]
        for n, (time, mask) in enumerate(zip(times, masks)):
            self.pour(entries[n], words(entries[n + 1] if n + 1 < len(times) else 0, entries[n - 1] if n else 0, mask, time))
        free = entries[len(times):] if not full else entries[len(times):len(times) + rng.randrange(3)]
        for entry, following in zip(free, free[1:] + [0]):
            self.pour(entry, words(following))
        self.pour(PRESENCE, words(len(times), entries[0], entries[len(times) - 1]))
        self.pour(FREE, words(free[0] if free else 0, len(times), len(times) + len(free)))
        self.known, self.most = times, len(times) + len(free)

    def is_known(self, until):
        """Who was in it at each of the times it comes to is known: what is older than all it knows would end the game."""
        known = list(self.known)
        for time in (time for time, *_ in self.changes if self.now < time <= until):
            if time not in known:
                if known[0] > time:
                    return False
                known = sorted(known[len(known) == self.most:] + [time])
        self.known = known
        return True

    def ring(self):
        """The states it kept: none of them has anything in it but its time."""
        step = (self.now - STEP) // STEP * STEP + STEP
        for n in range(self.kept):
            at = STATES + n * STATE
            self.pour(at + OLDER, words(at - STATE if n else 0, at + STATE if n + 1 < self.kept else 0,
                                        step - (self.kept - 1 - n) * STEP))
        self.pour(RING, words(self.kept, STATES, STATES + (self.kept - 1) * STATE))
        self.at = self.rng.randrange(self.kept)
        self.saved = {}
        for n in range(STATES_MOST):
            self.program.op(calls.WRITE, eax=STATES + n * STATE + RESOLVES - 1, ecx=self.rng.randrange(2) << 8)

    def happens(self, after, until, most):
        """Some come and leave, whoever has nothing to do later."""
        rng, busy = self.rng, {place for time, place, _ in self.changes if time > after}
        inside = set(self.here_at(after))
        for _ in range(rng.randrange(most + 1)):
            free = [place for place in range(PLACES) if place not in busy]
            if not free or until - after < 3:
                break
            place = rng.choice(free)
            busy.add(place)
            time = rng.choice((rng.randrange(after + 1, until), (after // STEP + 1) * STEP, *[time for time, *_ in self.changes
                                                                                           if after < time <= until]))
            self.changes.append((time, place, place not in inside))
            if rng.random() < 0.4:
                self.changes.append((time + rng.randrange(1, 70), place, place in inside))
        self.changes.sort()
        self.write_events()

    def here_at(self, time):
        here = set(self.here)
        for when, place, comes in self.changes:
            if when <= time:
                (here.add if comes else here.discard)(place)
        return here

    def write_events(self):
        """The events of the players' inputs, one for each time."""
        times = sorted({time for time, *_ in self.changes})
        assert len(times) <= EVENTS_MOST
        for n, time in enumerate(times):
            kinds, leaving = bytearray(PLACES * 0x14), 0
            for when, place, comes in self.changes:
                if when == time:
                    kinds[place * 0x14] |= 1 if comes else 2
                    leaving |= 0 if comes else 1 << place
            for place in range(PLACES):
                kinds[place * 0x14] |= self.rng.choice((0, 0, 4, 0x80))
            made = bytes(kinds).ljust(LEAVING, b"\0") + words(leaving)
            link = lambda n: EVENTS + n * EVENT if 0 <= n < len(times) else 0
            self.pour(EVENTS + n * EVENT, made.ljust(NEXT_EVENT, b"\0") + words(link(n + 1), link(n - 1), time))
        self.pour(CORE, words(len(times), EVENTS if times else 0, EVENTS + (len(times) - 1) * EVENT if times else 0))
        self.times = times

    def goes_on(self, until):
        if not self.is_known(until):
            return
        rest = [n for n, time in enumerate(self.times) if time > self.now]
        event = EVENTS + rest[0] * EVENT if rest else 0
        self.program.call(RUN, CORE, event, until, eax=STATES + self.at * STATE)
        while (step := (self.now // STEP + 1) * STEP) <= until:
            self.now, self.at = step, self.at + 1
            self.saved[self.at] = step
        self.kept = max(self.kept, self.at + 1)
        self.now = until

    def becomes(self, which):
        rng = self.rng
        if self.known[0] > self.saved[which]:
            return
        self.program.call(LOAD, CORE, STATES + which * STATE, rng.getrandbits(32))
        self.now, self.at = self.saved[which], which

    def told(self):
        program = self.program
        program.dump("words", "what was said, in its order", LOG_SIZE, esi=LOG)
        program.dump("presence", "who was in the world when", PRESENCE_SIZE, esi=PRESENCE)
        program.dump("ring", "which states it kept", 0xC, esi=RING)
        program.dump("lists", "what goes by its time", 7 * LIST, esi=LISTS)
        program.dump("board", "who may come back", 0x60, esi=BOARD)
        program.dump("world", "when it is, and who is in it", 0x18FE4 - 0x18FBC, esi=FIRST)
        program.dump("effects", "its effects", 0x40, esi=EFFECTS)
        program.dump("places", "its places", PLACES * PLACE, esi=PLACE_AT)
        for which in sorted(self.saved):
            program.op(calls.CALL, TELL, eax=STATES + which * STATE)
            program.dump("state", "a state it kept", TOLD_SIZE, esi=TOLD)
            # who was in the world then is known: a hash of what is older than all that is known would end the game
            if self.known[0] <= self.saved[which]:
                program.call(HASH, PRESENCE, eax=STATES + which * STATE)
                program.dump("hash", "the hash of a state it kept", 4, esi=STATES + which * STATE + HASHED)


def goes_on(rng):
    """It goes on, may go back, and goes on again."""
    program = Program("a match")
    match = Match(rng, program)
    steps = STATES_MOST - 1 - match.at
    until = match.now + rng.randrange(1, STEP * steps - match.now % STEP + 1)
    match.happens(match.now, until, 3)
    match.goes_on(until)
    if match.saved and rng.random() < 0.8:
        which = rng.choice(sorted(match.saved))
        if rng.random() < 0.6:
            # somebody chose another kit meanwhile
            for place in rng.sample(range(PLACES), 3):
                program.write(PLACE_AT + place * PLACE + 0xC, rng.randrange(KITS) | rng.randrange(KITS) << 8)
        if rng.random() < 0.6 and match.now > match.saved[which] + 3:
            match.happens(match.saved[which], match.now, 2)
        match.becomes(which)
        if rng.random() < 0.7:
            most = (STATES_MOST - 1 - match.at) * STEP - match.now % STEP
            if most > 0:
                match.goes_on(match.now + rng.randrange(1, most + 1))
    match.told()
    return program


CHECK = Check(
    kinds=((goes_on, 1),),
    own={},
    ported=((0x2D1CE0, 0x2D1CFB), (0x2D1D20, 0x2D1E95), (0x2D1EF0, 0x2D2034), (0x2D2040, 0x2D2176), (0x2D2180, 0x2D21D9),
            (0x2D224E, 0x2D2357), (0x2D2552, 0x2D2567), (0x2D2570, 0x2D2762), (0x2D2770, 0x2D2D6C), (0x3218E0, 0x321945)),
    entry=RUN,
    told=1.0,
    setup=SETUP,
    extra=EXTRA,
    room=ROOM,
    patched=TWENTY,
)


if __name__ == "__main__":
    calls.main(CHECK, __doc__, 522, "the built exe's matches go on, are saved and are loaded as the original's")
