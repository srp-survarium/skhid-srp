#!/usr/bin/env python3
"""Patches 519 and 520 (a player's life and what a world keeps of it, in Rust): of the original exe and of the built one, on this
machine's CPU (calls_026g.py):

    python check_player_life_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a player of a match with a kit, a body of some parts, a stamina and a walker in a physics world of the game's own. They
come into the world, are put somewhere, bear affects, change what they hold, use things, die, go out of it and come again; and a
world keeps them, and has them again when they are something else. Or players ask whether they can spot each other. Compared are
the player with all that is theirs, what they have, the match's lists, the bytes a world has, how much of them is read, and what
is told on the way, in its order: the clips, the effects, what is held, the sounds, the physics world, the locks.

The clips, the effects and what shows them are stand-ins, each with a word or two of its own in a world.

What the original has not is told to it here: before a player a world has what guns they took (patch 85), and after them what
artefact is in their hand (patch 343). Both are nothing here."""
import struct

import calls_026g as calls
import check_body_026g as body
import check_inventory_026g as inventory
import check_player_numbers_026g as numbers
import check_walk_step_026g as walk
import live_physics_026g as live
from calls_026g import BYTE, COPY_AT, Check, Program
from check_carried_026g import thing
from check_inventory_026g import GUNS, GUNS_ITEM, KIT_SIZE, LOG, NUMBERS, a_writer
from check_match_statistics_026g import goes
from check_player_tick_026g import rows, says, turned
from check_gun_026g import stands_in

BIRTH, INSERT, REMOVE, DEATH, RESET = 0x2DAC00, 0x2DA850, 0x2DA790, 0x1F28E0, 0x2DBED0
PUT, AFFECT, SPOTTED, SPOTTABLE, SAVE, LOAD = 0x2DAB70, 0x2DA480, 0x2DC0B0, 0x2DC0C0, 0x2DAF60, 0x2DB490
#: whoever it is about, and the body that they walk with
PLAYER = calls.BEYOND + live.ROOM
WALKER = PLAYER + 0x10000
MINE = 0x10000 + (walk.CONTROLLER_SIZE + 15 & -16)
#: what of a player the simulation has, and what is told of
SIMULATED, CLIPS, CLIENT = (0xD0, 0x690), (0xE850, 0x20), (0xF270, 0x210)
SPOTS, WORLD, HELD, PENDING, USER, USED = 0x11C, 0x120, 0x128, 0x12C, 0x130, 0x134
WOUNDS, STAGGER, HITS, SPAWNED, ACTIONS, HOW_FAST, JUMP, ALIVE, POSED, LEFT_TO_SEE = \
    0x2E0, 0x2F4, 0x2E8, 0x328, 0x330, 0x334, 0x338, 0x33C, 0x344, 0x348
PHYSICS, EFFECTS_SHOWN, OWN_SHOWS, WHERE, HOLDS_WALKER, HIT_MODEL, HEARERS, STAMINA, PROFILE = \
    0x350, 0x3A0, 0x3A8, 0x40C, 0x494, 0x498, 0x4C8, 0x6C0, 0x6B8
TEAM, MOVEMENT = 0x45EC, 4
#: its clips' tree and its room for who hears of them; the client's: who waits for their step, a sound that goes on, those of
#: their pain with whose they are, and what sees for them
TREE, CHANNELS, MOVED, LOOPS, PAIN, WHOSE_PAIN, SEES = 0xE850, 0xE858, 0xF270, 0xF2B0, 0xF328, 0xF448, 0xF470
#: a match's: its places, the lists that its ticks go through, its batteries and guns, how far it has been
LISTS, OBJECTS, BEEN_AT, CORE = 0x18840, 0x18B4C, 0x18FC4, (0x18450, 0xB80)
#: the methods of a body in the physics world, and where it is put
HIT_BODY, BODY_IS_PUT = 0x9E2AF4, 0x70EE0
#: who takes a lock, and who leaves it
TAKES_LOCK, LEAVES_LOCK = 0x870114, 0x8700CC
#: whether the game's log asks which lines it is to have
LOG_FILTERED = 0x1F1D60C
LOG_SIZE, SAVED = 0x1800, 0x300
#: what other patches have in a world: before a player, and after them what they carry (47) and their second sights (249)
BEFORE, AFTER = b"\x08" + bytes(28), b"\x02" + bytes(31) + bytes(10) + b"\x01"

#: how a sound stops, and is let go of by the last who has it
STOPS, FREES = 0x5AFE0, 0x5B390
#: the game's own functions that are stand-ins here, by where they are
INSTEAD = {
    BODY_IS_PUT: "body_is_put", 0x391BE0: "clips_forget", 0x2DE7F0: "effects_stop", 0x2D9690: "clips_are_chosen", 0x2DA4B0: "has_a_head",
    0x2DDAD0: "effects_saved", 0x2DDDF0: "effects_loaded", 0x2DE560: "effects_shown", 0x395AF0: "clips_copied", 0x395B50: "clips_restored",
    0x395690: "clips_know", 0x391DB0: "channel_ends", 0x39F360: "tree_says", 0x39ED10: "tree_ends", 0x758B0: "body_comes",
    0x75A60: "body_goes", 0x111860: "is_logged", STOPS: "sound_stops", FREES: "sound_ends",
}
#: the methods of what is a stand-in: a slot's place, and by whom it is done
TABLES = {
    "a player": {0x50: "comes_not_again"},
    "what is held": {0x10: "is_theirs", 0x14: "is_made_ready", 0x18: "is_taken", 0x1C: "is_put_away"},
    "what shows": {4: "shows_none", 8: "shown_saved", 0xC: "shown_loaded"},
    "what is used": {0x40: "is_used_no_more"},
    "a sound": {0xC: STOPS, 0x20: FREES},
    "who waits": {0: "nobody_waits"},
}
WORDS = {name: (max(slots) + 4) // 4 for name, slots in TABLES.items()}
#: where they stand, after what other patches write and read: before all of the inventory check's
OTHERS, OF = calls.EXTRA + 0x1000, {}
WRITES_BEFORE, READS_BEFORE, WRITES_AFTER, READS_AFTER, HAS_A_WORLD = (OTHERS + 0x20 * n for n in range(5))
for name in TABLES:
    OF[name] = OTHERS + 0xA0 + 4 * sum(WORDS[other] for other in OF)


def flag(text):
    """A yes or a no is a byte, of the first argument."""
    return text.replace("    log", "    movzx eax, byte [edx + 4]\n    log")


EXTRA = inventory.EXTRA.replace(f"cmp ecx, {LOG + inventory.LOG_SIZE}", f"cmp ecx, {LOG + LOG_SIZE}") + f"""
rows:                                   ; the 16 floats at eax
    push edx
    push ecx
    mov edx, eax
    mov ecx, 16
.row: log [edx]
    add edx, 4
    loop .row
    pop ecx
    pop edx
    ret
writes:                                 ; eax: a writer, ecx: a word
    mov eax, [eax + 0x14]
    mov edx, [eax + 0xC]
    add dword [eax + 0xC], 4
    add edx, [eax + 4]
    mov [edx], ecx
    ret
reads:                                  ; eax: a reader: its next word
    mov edx, [eax + 4]
    add dword [eax + 4], 4
    mov eax, [edx]
    log eax
    ret
body_is_put:                            ; ecx: a body; (where)
    log 20, ecx
    mov eax, [esp + 4]
    call rows
    ret 4
effects_saved:                          ; eax: effects; (a writer, one's own)
    log 21, eax, [esp + 8]
    mov eax, [esp + 4]
    mov ecx, 0xE1E1E1E1
    call writes
    ret 8
effects_loaded:                         ; (effects, a reader, one's own)
    mov eax, [esp + 4]
    log 22, eax, [esp + 12]
    mov eax, [esp + 8]
    call reads
    ret 12
shown_saved:                            ; ecx: what shows effects; (a writer, one's own)
    log 23, ecx, [esp + 8]
    push ebx
    mov ebx, [ecx + 4]
.word:
    mov eax, [esp + 8]
    lea ecx, [ebx + 0xD1D1D100]
    call writes
    dec ebx
    jnz .word
    pop ebx
    ret 8
shown_loaded:                           ; ecx: what shows effects; (a reader, one's own, whose effects)
    log 24, ecx, [esp + 8], [esp + 12]
    push ebx
    mov ebx, [ecx + 4]
.word:
    mov eax, [esp + 8]
    call reads
    dec ebx
    jnz .word
    pop ebx
    ret 12
clips_copied:                           ; eax: clips, edx: into what; (where the copy goes)
    mov edx, [edx + 0x14]
    log 25, eax, [edx + 4], [edx + 8]
    push 0x20
    call take
    pop ecx
    add eax, 0x10
    mov dword [eax], 1
    mov edx, eax
    mov eax, [esp + 4]
    mov [eax], edx
    ret 4
tree_says:                              ; (a tree, where to, whose)
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, [esp + 16]
    log 26, esi, [esp + 20]
    mov eax, edi
    add esi, 0x40
    mov ecx, 16
    rep movsd
    pop edi
    pop esi
    ret 12
comes_not_again:                        ; ecx: a player; (whether)
    movzx eax, byte [esp + 4]
    log 27, eax
    mov [ecx + 0x340], al
    ret 4
is_used_no_more:                        ; ecx: a thing; (its user)
    mov eax, [esp + 4]
    log 28, ecx, eax
    mov dword [eax + 4], 0
    ret 4
is_logged:                              ; no line is, of what a kit has not that its profile knows of
    xor eax, eax
    ret
lock_taken:                             ; (a lock)
    log 29, [esp + 4]
    mov eax, 1
    ret 4
lock_left:
    log 30, [esp + 4]
    ret 4
adds_before:                            ; esi: a writer
    push ecx
    push edi
    mov edi, esi
    mov eax, edi
    mov ecx, 8
    call writes
    times 7 call wrote_none
    mov eax, [edi + 0x14]
    sub dword [eax + 0xC], 3            ; a byte of the last word is theirs
    pop edi
    pop ecx
    mov eax, [ebx + 0x124]
    jmp 0x2DAF76
wrote_none:
    mov eax, edi
    xor ecx, ecx
    jmp writes
adds_after:                             ; edi: a writer
    mov eax, edi
    mov ecx, 2
    call writes
    times 9 call wrote_none
    mov eax, edi
    mov ecx, 0x10000
    call writes
    mov eax, [edi + 0x14]
    sub dword [eax + 0xC], 1            ; a byte of the last word is not theirs
    lea esi, [esp + 0x30]
    push dword 0x2DB45A
    jmp 0x110520
""" + "".join((
    says("clips_forget", 31, "eax"), says("effects_stop", 32, "edi"), says("clips_are_chosen", 33, "esi", "[esi + 0x128]", 0, takes=4),
    says("has_a_head", 34, "eax", "[eax + 0x43C]", "[eax + 0x440]", "[eax + 0x444]"), says("effects_shown", 35, 0, takes=4),
    says("clips_restored", 36, "eax", 0, 1, takes=8), says("clips_know", 37, "ecx", 0, takes=4), says("channel_ends", 38, "eax"),
    says("tree_ends", 39, 0, takes=4), says("body_comes", 40, "ecx", 0, 1, 2, takes=12), says("body_goes", 41, "ecx", 0, 1, takes=8),
    says("is_theirs", 42, "ecx", 0, takes=4), says("is_made_ready", 43, "ecx"), flag(says("is_taken", 44, "ecx", "eax", takes=4)),
    flag(says("is_put_away", 45, "ecx", "eax", takes=4)), says("shows_none", 46, "ecx"), says("sound_stops", 47, "ecx"),
    says("sound_ends", 48, "ecx"), says("nobody_waits", 49, 0, 1, 2),
)) + f"""
times {OTHERS - calls.DATA} - ($ - $$) db 0
    jmp adds_before
times {READS_BEFORE - calls.DATA} - ($ - $$) db 0
    add dword [esi + 4], {len(BEFORE)}
    mov eax, [ebx + 0x124]
    jmp 0x2DB4C3
times {WRITES_AFTER - calls.DATA} - ($ - $$) db 0
    jmp adds_after
times {READS_AFTER - calls.DATA} - ($ - $$) db 0
    lea eax, [eax + {len(AFTER)}]       ; whether what it read is 0 is asked next
    mov [esi + 4], eax
    setnz al
    jmp 0x2DBA9B
times {HAS_A_WORLD - calls.DATA} - ($ - $$) db 0
    cmp dword [ecx + 0x14], 0           ; ecx: a walker
    setne al
    ret
times {min(OF.values()) - calls.DATA} - ($ - $$) db 0
""" + "".join("    dd " + ", ".join(str(slots.get(4 * n, "nothing")) for n in range(WORDS[name])) + "\n"
              for name, slots in TABLES.items()) + live.MEMORY

SETUP = live.SETUP + body.empty_log(LOG_SIZE) + "".join(stands_in(at, by) for at, by in INSTEAD.items()) + f"""
    mov dword [{LOG_FILTERED}], 1
    mov dword [{TAKES_LOCK}], lock_taken
    mov dword [{LEAVES_LOCK}], lock_left
"""


class Match(inventory.Match):
    """One with all that comes and goes with a player."""

    def __init__(self, rng, program):
        super().__init__(rng, program)
        first, size = CORE
        artefacts = program.put(struct.pack("<4I", *self.artefacts, 0))
        self.waits = [program.put(thing(0x18, {0x14: bytes([kind])})) for kind in (2, 4)]
        self.objects = program.put(bytes(4 * 8))
        lists = {LISTS + 0x10 * kind: struct.pack("<3I", 1, one, one) if rng.random() < 0.5 else bytes(12)
                 for kind, one in zip((2, 4), self.waits)}
        self.now = 50 * rng.randrange(20, 1 << 20)
        self.been_at = self.now + rng.choice((-50, 0, 50, 5000))
        self.at = program.put(thing(size, lists | {
            0x18458: struct.pack("<2I", self.places, self.places + 3 * 0x30), 0x18940: struct.pack("<2I", artefacts, artefacts + 16),
            OBJECTS: struct.pack("<2I", self.objects, self.objects + 4 * 8), BEEN_AT: self.been_at}, first)) - first


class Flesh(body.Body):
    """The body of a player who is there already, whom nobody hears of but themselves."""

    def __init__(self, rng, program, names):
        self.rng, self.program, self.names, self.resources = rng, program, names, []
        self.model = program.put(bytes(body.BODY))
        self.poke(self.model + body.TICKED, rng.randrange(5000), rng.choice((body.NONE, 1000, 6000)), rng.choice((0, 500)))
        self.poke(self.model + body.DURATIONS, *(rng.choice((1, 100, rng.randrange(1000))) for _ in range(body.AFFECTS)))
        self.poke(self.model + body.OWNER, PLAYER)
        self.poke(self.model + body.PROTECTOR, self.model)
        self.parts = [program.put(bytes(body.PART)) for _ in names]
        self.poke(self.model + body.PARTS, len(names), calls.UNTOUCHED, self.parts[0], self.parts[-1])
        for at, after, name in zip(self.parts, self.parts[1:] + [0], names):
            self.make_part(at, after, name)

    def is_watched(self):
        """Others are told of it, of whom nobody knows any more after a birth or a load."""
        write, somebody = self.program.write, self.program.put(bytes(0x40))
        for at in (*(part + body.REGENERATION + 4 for part in self.parts), self.model + body.HURT + 0x24):
            write(at, somebody)
            write(at + 4, somebody)
        write(self.model + body.HURT, 1)

    def keep(self):
        self.program.keep("model", "a body", self.model, body.BODY)
        for part, name in zip(self.parts, self.names):
            self.program.keep("part", f"{name} of a body", part, body.PART)


class Life(inventory.Carrier):
    """A player from their birth on."""

    def __init__(self, rng, program):
        self.rng, match = rng, Match(rng, program)
        super().__init__(rng, match, rng.randrange(3), rng.randrange(4))
        # artefacts have the slots from the first empty pocket on: a load would take away what else is there
        pockets = [bool(item) for item in self.items[13:19]] + [True]
        empty = pockets.index(False) if False in pockets else 0
        room = pockets[empty:].index(True)
        program.fill(self.numbers + 4 * inventory.ARTEFACT_SLOTS, struct.pack("<f", rng.choice((0.0, room, max(room - 0.25, 0.0)))))
        put, fill, made, self.at = program.put, program.fill, self.at, PLAYER
        word = lambda *values: struct.pack(f"<{len(values)}I", *values)
        place = calls.FRAME + calls.THINGS
        where = struct.unpack_from("<2B", program.things, made + 0x114 - place)
        fill(match.places + where[0] * 0x30 + where[1] * 4, word(PLAYER))
        fill(self.inventory + inventory.HOLDER, word(PLAYER + 0x108))
        self.held = [self.items[slot] - GUNS_ITEM for slot in GUNS if self.items[slot]]
        for n, gun in enumerate(self.held):
            fill(gun, word(OF["what is held"]))
            fill(gun + 0xC, bytes([3 + n]))
        fill(match.objects, word(*match.batteries, *self.held))
        self.flesh = Flesh(rng, program, body.some_names(rng, rng.choice((0, 1))))
        self.shows = [put(word(OF["what shows"], words)) for words in (1, 2)]
        self.shown_by = put(word(self.shows[0], rng.choice((1, 2))))
        self.other_id = put(word(self.shows[0], 7))
        self.uses = put(word(OF["what is used"]))
        self.tree = put(word(1000) + bytes(0x3C) + rows(turned(rng)))
        self.eyes = put(word(0x1000, 0x1040)) - 0x2A8
        self.sounds = [put(thing(0x30, {0: OF["a sound"], 0x28: rng.choice((1, 2))})) for _ in range(4)]
        self.hearers, self.hits = put(word(1, 2)), put(bytes(8 * 8))
        hit_body = put(word(HIT_BODY))
        fill(made + 0x11C, bytes(4))
        for at, value in ((WOUNDS, word(self.flesh.model)), (HITS, word(self.hits, self.hits, self.hits + 64)),
                          (STAGGER, struct.pack("<3If", 0, 0, MOVEMENT, rng.uniform(-0.5, 0))), (PHYSICS, word(live.WORLD)),
                          (EFFECTS_SHOWN, word(rng.choice((0, self.shown_by, self.shown_by)))), (OWN_SHOWS, word(self.shows[1])),
                          (HOLDS_WALKER, word(put(word(WALKER, live.WORLD)))), (HIT_MODEL, word(put(word(hit_body)) - 0x12C)),
                          (HEARERS, word(self.hearers, self.hearers + 4 * rng.randrange(3), self.hearers + 8)),
                          (0x2E4, bytes([rng.randrange(2)])), (LEFT_TO_SEE, word(rng.randrange(9000), rng.randrange(3000)))):
            fill(made + at, value)
        first, size = SIMULATED
        self.pours(PLAYER + first, program.things[made + first - place:][:size])
        program.write(PLAYER, OF["a player"])
        self.pours(PLAYER + CLIPS[0], word(self.tree, 0, rng.choice((0, 5)), PLAYER + 0xE900, 0x900, 0, 0, 0))
        self.pours(PLAYER + CLIENT[0], bytes(CLIENT[1]))
        program.write(PLAYER + WHOSE_PAIN, PLAYER)
        if rng.random() < 0.7:
            program.write(PLAYER + SEES, self.eyes)
        settings = put(struct.pack("<10f", *numbers.SETTINGS))
        program.call(numbers.MAKE, self.numbers, eax=PLAYER + STAMINA, ecx=settings)
        sizes = [put(struct.pack("<2f", 0.76, tall)) for tall in (1.8, 1.1)]
        program.call(walk.CONSTRUCTOR, WALKER, PLAYER + SPOTS, 7, rng.choice((0, 1)), *sizes, 9.8)
        self.now, self.in_world, self.is_alive, self.kept = match.now, False, False, None

    def pours(self, to, made):
        self.program.op(calls.COPY, ecx=len(made) // 4, edi=to, esi=self.program.put(made))

    def passes(self):
        self.now += self.rng.choice((0, 50, 50, 1000))

    # what becomes of them

    def is_born(self):
        rng = self.rng
        self.has_waiting()
        self.flesh.is_watched()
        feet = self.program.put(struct.pack("<3f", *(rng.uniform(-300, 300) for _ in range(3))))
        self.call(BIRTH, self.now, feet, rng.choice((0.0, rng.uniform(-7, 7))), rng.uniform(-1.5, 1.5), ecx=PLAYER)
        self.call(INSERT, 0xAB01, ecx=PLAYER)
        self.in_world = self.is_alive = True

    def leaves(self):
        self.call(REMOVE, 0xAB01, ecx=PLAYER)
        self.in_world = self.is_alive = False

    def dies(self):
        rng, write = self.rng, self.program.write
        if rng.random() < 0.6:
            for at, sound in zip((LOOPS, PAIN, PAIN + 4, PAIN + 8), self.sounds):
                if rng.random() < 0.7:
                    write(PLAYER + at, sound)
                    write(sound + 0x28, rng.choice((1, 2)))
            write(PLAYER + 0xF458, 1)
        self.is_at_something()
        self.call(DEATH, self.now, ecx=PLAYER)
        self.is_alive = False

    def begins_again(self):
        self.is_at_something()
        self.call(RESET, ecx=PLAYER)

    def is_put(self):
        rng = self.rng
        feet = self.program.put(struct.pack("<3f", *(rng.uniform(-300, 300) for _ in range(3))))
        self.call(PUT, PLAYER, rng.uniform(-7, 7), rng.uniform(-1.5, 1.5), ecx=feet)

    def is_affected(self):
        rng = self.rng
        self.call(AFFECT, rng.choice((0, 0, 5, 5, rng.randrange(9))), rng.randrange(3), self.now, ecx=PLAYER)

    def is_spotted(self):
        self.call(SPOTTED, self.now, ecx=PLAYER + SPOTS)

    def is_at_something(self):
        if self.rng.random() < 0.5:
            self.program.write(PLAYER + USED, self.uses)

    def has_waiting(self):
        """Somebody waits for their body to have gone its step: with room of their own, or none."""
        self.program.write(PLAYER + MOVED, self.rng.choice((0, OF["who waits"], OF["who waits"] | 1)))

    def changes(self):
        """What else happens in a match."""
        rng, write = self.rng, self.program.write
        number = lambda value: struct.unpack("<I", struct.pack("<f", value))[0]
        for at, value in ((HOW_FAST, number(rng.uniform(0, 6))), (JUMP, rng.randrange(13)), (POSED, max(self.now - rng.randrange(200), 0)),
                          (LEFT_TO_SEE, rng.randrange(9000)), (LEFT_TO_SEE + 4, rng.randrange(3000)), (ACTIONS, rng.getrandbits(29)),
                          (0x32C, rng.getrandbits(32)), (STAGGER + 0xC, number(rng.uniform(-0.6, 0))), (USED, rng.choice((0, self.uses))),
                          (USER + 8, max(self.now - 300, 0)), (0x340, rng.choice((0, 1))), (0xE858, rng.choice((0, 9)))):
            if rng.random() < 0.5:
                write(PLAYER + at, value)
        for n in range(7):
            write(PLAYER + USER + 0xC + 4 * n, number(rng.uniform(-9, 9)))
        if self.is_alive:
            write(PLAYER + ALIVE, 1 | rng.choice((0, 1)) << 8 | rng.choice((0, 1)) << 16 | 1 << 24)
        if rng.random() < 0.6:
            hits = rng.randrange(5)
            self.pours(self.hits, b"".join(struct.pack("<If", self.now - 50 * n, rng.uniform(0, 1)) for n in range(4)))
            write(PLAYER + HITS + 4, self.hits + 8 * hits)
        if rng.random() < 0.6:
            write(PLAYER + HELD, rng.choice((0, *self.held)))
            write(PLAYER + PENDING, rng.choice((0, *self.held)))
        if rng.random() < 0.7:
            self.flesh.ails(rng.choice(self.flesh.parts), self.now)
        if rng.random() < 0.5:
            walks = rng.choice((0, 1))
            self.pours(WALKER + 0x200, bytes((walks, rng.choice((0, 1)), rng.choice((0, 1)), rng.choice((0, 1)), rng.choice((0, 1)),
                                              rng.choice((0, 1)), 0, 0)))
            self.pours(WALKER + 0x2C770, struct.pack("<3f", *(rng.uniform(-8, 8) for _ in range(3))))
            write(WALKER + 0x50, number(rng.uniform(-300, 300)))
        self.has_waiting()

    # what a world has of them

    def is_kept(self):
        """As the game keeps them for itself, or for another."""
        rng, put, call = self.rng, self.program.put, self.call
        mine = rng.random() < 0.6
        writer, saved, wrote = a_writer(self.program, SAVED)
        own, own_saved, own_wrote = a_writer(self.program, 0x80)
        clips = put(bytes(0x10)) + 0x10
        before = put(struct.pack("<8I", 0, 0, 0, 0, rng.choice((1, 2)), 0, 0, 0)) + 0x10
        kept = put(struct.pack("<I", rng.choice((0, before))))
        call(SAVE, writer, own if mine else 0, clips, kept, ecx=PLAYER)
        self.kept = saved, wrote, own_saved if mine else 0, own_wrote, kept, self.is_alive

    def comes_back(self):
        """A world has them, whatever they are now: they go out of the world for it."""
        rng, program = self.rng, self.program
        saved, wrote, own, own_wrote, kept, was_alive = self.kept
        readers = [program.put(struct.pack("<3I", at, at, 0)) for at in (saved, own)]
        for reader, written in zip(readers, (wrote, own_wrote)):
            program.op(calls.COPY, ecx=1, esi=written, edi=reader + 8)
        self.call(REMOVE, 0xAB00, ecx=PLAYER)
        self.flesh.is_watched()
        if own and rng.random() < 0.3:                                       # somebody else is watched
            program.write(self.shown_by + 4, 7)
        self.call(LOAD, readers[0], readers[1] if own else 0, kept, self.now, 0xAB00 | (not own), rng.getrandbits(32), 0, ecx=PLAYER)
        self.call(INSERT, 0xAB00, ecx=PLAYER)
        self.is_alive = was_alive
        program.dump("reader", "how much of a player is read", 12, esi=readers[0])
        program.dump("reader", "how much of what is the game's own is read", 12, esi=readers[1])

    def dump(self):
        super().dump()
        program = self.program
        self.flesh.keep()
        for one, what in ((SIMULATED, "simulated"), (CLIPS, "clips"), (CLIENT, "client")):
            program.dump(what, f"what of a player is {what}", one[1], esi=PLAYER + one[0])
        program.dump("walker", "a walker", 0x210, esi=WALKER)
        program.dump("walker's end", "a walker", 0x90, esi=WALKER + 0x2C700)
        program.gives(program.call(HAS_A_WORLD, ecx=WALKER), "whether a walker is in the physics world", BYTE)
        program.keep("match", "a match", self.match.at + CORE[0], CORE[1])
        for one in self.match.waits:
            program.keep("wait", "who waits for a tick", one, 0x18)
        for one in self.sounds:
            program.keep("sound", "a sound", one, 0x30)
        program.keep("eyes", "what sees for a player", self.eyes + 0x2A8, 8)
        if self.kept:
            program.keep("saved", "what a world has", self.kept[0], SAVED)
            program.dump("wrote", "how much it has", 4, esi=self.kept[1])
            program.dump("copy", "the copy of the clips", 4, COPY_AT, eax=self.kept[4])
            if self.kept[2]:
                program.keep("saved", "what the game has for itself", self.kept[2], 0x80)
        program.dump("told", "all that is told", LOG_SIZE, esi=LOG)
        return program


def of_a_life(rng):
    program = Program("a life")
    life = Life(rng, program)
    life.is_born()
    if rng.random() < 0.5:
        life.changes()
    for _ in range(rng.choice((2, 4, 6))):
        life.passes()
        what = rng.random()
        if not life.in_world:
            life.is_born()
        elif what < 0.25 and life.is_alive:
            life.dies()
        elif what < 0.45:
            life.leaves()
            if rng.random() < 0.3:
                life.begins_again()
        elif what < 0.6:
            life.is_put()
        elif what < 0.75:
            life.is_affected()
        elif what < 0.85:
            life.is_spotted()
        else:
            life.changes()
    return life.dump()


def of_a_world(rng):
    program = Program("a world")
    life = Life(rng, program)
    life.is_born()
    life.changes()
    if rng.random() < 0.2:
        life.dies()
    life.is_kept()
    for _ in range(rng.choice((0, 1, 1))):
        life.passes()
        if life.is_alive and rng.random() < 0.4:
            life.dies()
        else:
            life.changes()
    life.comes_back()
    if rng.random() < 0.3:
        life.leaves()
    return life.dump()


def of_two(rng):
    """Whether one can spot another."""
    program = Program("two players")
    teams = [rng.randrange(2) for _ in range(2)]
    one, other = (program.put(struct.pack("<I", program.put(struct.pack("<I", team)) - TEAM)) - PROFILE for team in teams)
    program.gives(program.call(SPOTTABLE, other, ecx=one + SPOTS), "whether one can be spotted", BYTE)
    return program


CHECK = Check(
    kinds=((of_a_life, 0.5), (of_a_world, 0.48), (of_two, 0.02)),
    own={"model": body.LEFT_OVER, "walker's end": {at - 0x2C700 for at in walk.OWN if at >= 0x2C700},
         # its loose_ptr and its world, which each exe keeps in memory of its own: whether it is in a world is asked apart
         # (HAS_A_WORLD)
         "walker": walk.OWN | {8, 0x14}},
    ported=((0x2D9930, 0x2D997C), (0x2D9980, 0x2D99BC), (0x2D99C0, 0x2D9A50), (0x2DA480, 0x2DA4A4),
            (0x2DA790, 0x2DA84D), (0x2DA850, 0x2DA99A), (0x2DAB70, 0x2DABFC), (0x2DAC00, 0x2DAF52), (0x2DAF60, 0x2DB487),
            (0x2DB490, 0x2DBB4E), (0x2DBED0, 0x2DBF36), (0x2DC0B0, 0x2DC0BD), (0x2DC0C0, 0x2DC0E6), (0x1F28E0, 0x1F2985)),
    entry=BIRTH,
    told=1.0,
    untold=frozenset((
        0x2DAD8D, 0x2DAF34, 0x2DB6BB, 0x2DB6C5,     # how much is moved up from behind the last of a list: nothing
        0x2DAF04, 0x2DBA04,                         # their stamina's number is in the list before what slows them
        0x2DAF1B, 0x2DBA1B,                         # which is the last in it
        0x2DB468,                                   # the memory for a copy of the clips, of which nobody has to grow any
        0x2DB6F7,                                   # a body has parts
        0x2DB8A5,                                   # and a player clips
    )),
    setup=SETUP,
    extra=EXTRA,
    room=live.ROOM + MINE,
    both=inventory.CHECK.both,
    # what other patches have in a world, before a player and after them
    patched=(goes(0x2DAF70, WRITES_BEFORE, "8b8324010000"), goes(0x2DB4BD, READS_BEFORE, "8b8324010000"),
             goes(0x2DB451, WRITES_AFTER, "8d742430e8c650e3ff"), goes(0x2DBA95, READS_AFTER, "8946040f95c0")),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 519, "the built exe's players are born, die and are kept in a world as the original's")
