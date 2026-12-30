#!/usr/bin/env python3
"""Patch 506 (the Rust respawn rule over crates/game-core): who comes back when, where and in what, by the original exe and
by the built one, on this machine's CPU (calls_026g.py):

    python check_respawn_rule_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a match of up to twenty places in three kits, some with guns, and its rule with the points of both teams; then a
step of the match, a choice of points, or what the rule is told: deaths, who enters and leaves, spawns, the hud; or the
rule's section of a world saved, and loaded over another. The players, the zones and the statistics are not ported: they
answer here, each with a word of what it was given and of how the guns were then. Compared are the rule, the places, every
player and gun, and those words in their order.

The original is run with what our patches had made of it, in assembly here: a kit chosen before the start is played at once
(patch 31), the guns of a spawn are as new (patches 18 and 20), who has a side of their own is in the first team's (patch
142), and no point within reach of a body is given (patch 414)."""
import struct

import calls_026g as calls
import live_physics_026g as live
from calls_026g import Check, Program
from check_carried_026g import thing
from check_gun_026g import stands_in
from check_zones_026g import GEOMETRY_TABLES, WALKS, ZONES as ZONE_GROUPS

TICK, SET_CORE, EVENT, ENTERED, LEFT, HUD = 0x316820, 0x316A30, 0x316AA0, 0x316BC0, 0x316BE0, 0x316C20
SAVE_BASE, LOAD_BASE, SPAWN, SAVE, LOAD = 0x316C90, 0x316D50, 0x316DA0, 0x316F10, 0x316FC0
INSERT_ZONES, REMOVE_ZONES, SELECT = 0x317120, 0x317180, 0x3171D0
PLACES, KITS, SLOTS, NEVER = 20, 3, 23, 0xFFFFFFFF

# what the check lays out past the room
CORE = calls.BEYOND + live.ROOM
PROFILES, PROFILE = CORE + 0x19000, 0x4600
ENTRIES = PROFILES + PLACES * PROFILE
RULE, RULE_SIZE = ENTRIES + 0x400, 0x1A4
BOARD, COUNTER, STATISTICS, RECORD = RULE + 0x200, RULE + 0x280, RULE + 0x2C0, 0x1F8
INVENTORIES, INVENTORY, MOST_INVENTORIES = STATISTICS + 0x10 + PLACES * RECORD, 0x170, 4
GUNS, GUN, MOST_GUNS = INVENTORIES + MOST_INVENTORIES * INVENTORY, 0x620, 8
PLAYERS, PLAYER = GUNS + MOST_GUNS * GUN, 0x6C0
POINTS, POINT, MOST_POINTS = PLAYERS + PLACES * KITS * PLAYER, 0x38, 48
ZONES, ZONE = POINTS + MOST_POINTS * POINT, 0x28
LOG, LOG_SIZE = ZONES + 2 * MOST_POINTS * ZONE, 0x1000
SAVED, SAVED_SIZE = LOG + LOG_SIZE, 0x400
END = SAVED + SAVED_SIZE
MINE = END - calls.BEYOND
#: a body is in its player, where nothing of the rule's is
BODY = 0x200

#: what stands at EXTRA, each a jump long, and the methods of all that is asked here
LAY, SUM, KIT_STATE, GUN_SEEDS, DUE, CLEAR, TAKEN, WHO, KIT_CHANGE, VARIABLE = (
    calls.EXTRA + 8 * n for n in range(10))
METHODS, IN_WORLD = calls.EXTRA + 0x80, calls.EXTRA + 0x140
#: a zone that counts who of a team is in it: its class; and how a player is known in the physics' world, by whose count
CHECKER, COUNTED_BY, HOLDER_TABLE, BODY_TABLE = 0xA12D24, METHODS, 0xA10B24, 0xA1F2F0
STANDS_IN = {0x101330: "takes", 0x1015E0: "gives", 0x421E7E: "take", 0x420F17: "nothing", 0x405FE0: "takes_of", 0x405F60: "nothing"}
GUN_ITEMS = 0xA0422C, 0xA1114C

#: the exe's imports our own modes ask: GetCurrentThreadId, and GetEnvironmentVariableA for their logs' switches
THREAD_ID, VARIABLE_OF = 0x870118, 0x8701B4
EXTRA = f"""
%macro entry 1
    jmp near %1
    align 8, db 0CCh
%endmacro
    entry lay
    entry sum
    entry kit_state
    entry gun_seeds
    entry due
    entry clear
    entry taken
    entry who
    entry kit_change
    entry variable
    times 0x80 - ($ - lay_entry) db 0
methods:
    dd 0, 0, its_player, 0, 0, 0, 0                                   ; +8
    dd initialized, put_in, taken_out, feet, statistics_told, 0         ; +1Ch, +20h, +24h, +28h, +2Ch
    times 7 dd 0
    dd {TICK:#x}, {SELECT:#x}, 0, {SPAWN:#x}, kit_changed            ; +50h, +54h, +5Ch, +60h
    times 8 dd 0
    times {IN_WORLD - calls.EXTRA} - ($ - lay_entry) db 0
{live.WALKS}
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
variable:                                ; none is set
    xor eax, eax
    ret 12
guns_now:                                ; how the guns are, in a word
    push ecx
    push edx
    push {MOST_GUNS * GUN // 4}
    push {GUNS:#x}
    call sum
    add esp, 8
    log eax
    pop edx
    pop ecx
    ret
initialized:                             ; a player: when, where, two angles
    log 1
    log ecx
    mov edx, [esp + 4]
    log edx
    mov eax, [esp + 8]
    log dword [eax]
    mov eax, [esp + 8]
    log dword [eax + 4]
    mov eax, [esp + 8]
    log dword [eax + 8]
    mov edx, [esp + 12]
    log edx
    mov edx, [esp + 16]
    log edx
    log dword [ecx + {BODY + 0x32C:#x}]
    call guns_now
    ret 16
put_in:                                  ; a player into the world
    log 2
    log ecx
    mov edx, [esp + 4]
    log edx
    call guns_now
    mov byte [ecx + 0x33F], 1
    ret 4
taken_out:                               ; and out of it
    log 3
    log ecx
    mov edx, [esp + 4]
    log edx
    mov byte [ecx + 0x33F], 0
    ret 4
feet:                                    ; the transform of a player's second face
    lea eax, [ecx + 0x40C - 0x118]
    ret
statistics_told:                         ; when, a place, its kit before and now
    log 4
    mov edx, [esp + 4]
    log edx
    movzx edx, byte [esp + 8]
    log edx
    movzx edx, byte [esp + 12]
    log edx
    movzx edx, byte [esp + 16]
    log edx
    ret 16
kit_changed:                             ; the rule's own: a place
    log 5
    log ecx
    movzx edx, byte [esp + 4]
    log edx
    ret 4
its_player:                              ; whose second face this is
    lea eax, [ecx - 0x118]
    ret
takes:                                   ; (bytes), of the heap eax
    mov ecx, [esp + 4]
    jmp bump
takes_of:                                ; (how many bytes)
    mov ecx, [esp + 4]
    mov ecx, [ecx]
    jmp bump
gives: ret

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

; What the patches had put into the original.
kit_change:                              ; patch 31, at the tick's start: ecx the rule
    pushad
    mov ebx, ecx
    mov ebp, [esp + 32 + 8]
    mov esi, [ebx + 0x134]
    mov eax, [esi + 0x18FE4]
    dec eax
    shr eax, 1
    jnz .done
    xor edi, edi
.place:
    call try_place
    inc edi
    cmp edi, 20
    jb .place
.done:
    popad
    push ebp
    mov ebp, esp
    sub esp, 0x34
    push 0x316826
.no:
    ret
try_place:
    imul eax, edi, 0x30
    add eax, [esi + 0x18458]
    cmp eax, [esi + 0x1845C]
    jae kit_change.no
    movzx ecx, byte [eax + 0xD]
    movzx edx, byte [eax + 0xC]
    cmp ecx, edx
    je kit_change.no
    cmp ecx, 3
    jae kit_change.no
    cmp dword [eax + ecx * 4], 0
    je kit_change.no
    mov eax, [eax + edx * 4]
    mov ecx, [eax + 0x33C]
    test cl, cl
    jz kit_change.no
    shr ecx, 24
    jz kit_change.no
    mov edx, [esi + 0x18FA8]
    test edx, edx
    jz kit_change.no
    imul ecx, edi, {RECORD}
    lea edx, [edx + ecx + 8]
    push 0x198 / 4
    pop ecx
.clean:
    cmp dword [edx + ecx * 4 - 4], 0
    jne kit_change.no
    loop .clean
    push eax
    lea ecx, [eax + 0x108]
    mov edx, [ecx]
    call [edx + 8]
    mov eax, [eax]
    mov eax, [eax + 0x32C]
    inc eax
    jz .unprotected
    dec eax
    sub eax, ebp
    ja .protected
.unprotected:
    mov eax, ebp
    not eax
.protected:
    pop ecx
    push eax
    push eax
    push eax
    push dword [ecx + 0x490]
    push dword [ecx + 0x43C + 8]
    push dword [ecx + 0x43C + 4]
    push dword [ecx + 0x43C]
    push eax
    push eax
    mov eax, [ecx]
    push 1
    call [eax + 0x24]
    mov eax, esp
    push ebp
    push eax
    push edi
    mov ecx, ebx
    mov eax, [ebx]
    call [eax + 0x5C]
    add esp, 0x24
    ret
due:                                     ; patch 142: a side of one's own is in the first team's
    mov eax, [ecx + 0x45EC]
    cmp eax, 2
    sbb edx, edx
    and eax, edx
    lea edx, [eax + eax * 2]
    ret
reach:                                   ; patch 414: whether two places, eax and edx, are within a body of each other
    movss xmm0, [edx]
    subss xmm0, [eax]
    movss xmm1, [edx + 8]
    subss xmm1, [eax + 8]
    movss xmm2, [edx + 4]
    subss xmm2, [eax + 4]
    mulss xmm0, xmm0
    mulss xmm1, xmm1
    addss xmm0, xmm1
    movss xmm1, [across]
    comiss xmm1, xmm0
    jbe .no
    andps xmm2, [positive]
    movss xmm1, [height]
    comiss xmm1, xmm2
    jbe .no
    stc
    ret
.no:
    clc
    ret
align 16
positive: dd 0x7FFFFFFF, 0, 0, 0
across: dd 1.0
height: dd 2.0
clear:                                   ; of the point esi (a team, the living): then the game's own test
    push ebx
    push edi
    mov ebx, [esp + 16]
    mov edi, [ebx]
.body:
    cmp edi, [ebx + 4]
    je .its_own
    mov edx, [edi]
    add edx, 0x43C
    lea eax, [esi + 8]
    call reach
    jc .stands
    add edi, 4
    jmp .body
.its_own:
    pop edi
    pop ebx
    push 0x2F4800
    ret
.stands:
    pop edi
    pop ebx
    xor al, al
    ret 8
taken:                                   ; a point more for the vector esi, unless one is near it
    push ebx
    push edi
    mov ebx, [esp + 12]
    mov ebx, [ebx]
    mov edi, [esi]
.other:
    cmp edi, [esi + 4]
    je .its_own
    mov edx, [edi]
    add edx, 8
    lea eax, [ebx + 8]
    call reach
    jc .near
    add edi, 4
    jmp .other
.its_own:
    pop edi
    pop ebx
    push 0x3174C0
    ret
.near:
    pop edi
    pop ebx
    ret 4
kit_state:                               ; before a spawn's initialize: esi the player, the kits further up the stack
    pushad
    mov ecx, [esi + 0x10C]
    test ecx, ecx
    jz .done
    mov al, [esp + 0x34]
    cmp al, [esp + 0x3C]
    setne al
    xor edi, edi
.slot:
    mov edx, [ecx + edi * 4 + 0x10C]
    test edx, edx
    jz .next
    mov ebp, [edx]
    cmp dword [ebp + 0x70], 0x2E30F0
    jne .next
    add edx, 0x594
    or dword [edx], -1
    test al, al
    jz .next
    or dword [edx + 0x04], -1
    xor ebp, ebp
    mov [edx + 0x0D], bp
    mov [edx + 0x41], bp
    mov byte [edx + 0x44], 0
    mov dword [edx + 0x48], 6
    mov byte [edx + 0x4D], 0
    mov byte [edx + 0x51], 0
    mov [edx + 0x58], ebp
    mov [edx + 0x5C], ebp
    mov [edx + 0x60], ebp
    mov [edx + 0x64], ebp
    or dword [edx + 0x68], -1
.next:
    inc edi
    cmp edi, {SLOTS}
    jb .slot
.done:
    popad
    mov edx, [esi]
    mov edx, [edx + 0x1C]
    ret
gun_seeds:                               ; and after it: ebp the time
    pushad
    mov ecx, [esi + 0x10C]
    test ecx, ecx
    jz .done
    xor edi, edi
.slot:
    mov edx, [ecx + edi * 4 + 0x10C]
    test edx, edx
    jz .next
    mov eax, [edx]
    cmp dword [eax + 0x70], 0x2E30F0
    jne .next
    movzx eax, byte [esi + 0x114]
    shl eax, 8
    mov al, [esi + 0x115]
    shl eax, 8
    or eax, edi
    imul eax, eax, -0x7A143595
    push edx
    imul edx, ebp, -0x61C8864F
    xor eax, edx
    mov edx, eax
    shr edx, 15
    xor eax, edx
    push ecx
    xor edx, edx
    mov ecx, 0x7FFFFFFE
    div ecx
    pop ecx
    inc edx
    pop eax
    mov [eax + 0x5AC], edx
.next:
    inc edi
    cmp edi, {SLOTS}
    jb .slot
.done:
    popad
    mov edx, [esi]
    mov eax, [edx + 0x20]
    ret

lay:                                     ; (a match as Match.table has it)
    pushad
    mov byte [0x2260BA0], 1              ; a blackboard's entries are of the type they are read as
    mov edi, {ENTRIES:#x}
    mov ecx, {(LOG - ENTRIES) // 4}
    xor eax, eax
    rep stosd
    mov ecx, {(END - LOG) // 4}
    mov eax, {calls.UNTOUCHED:#x}
    rep stosd
    mov dword [{LOG:#x}], 0
    mov edi, {GUNS:#x}
    mov ecx, {MOST_GUNS * GUN // 4}
    mov eax, 0x5A5A5A5A
    rep stosd
    mov esi, [esp + 36]
    xor ebx, ebx                         ; each place: its team, its kits, then its players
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
    lodsd                                ; the kit, whether in the world, the inventory, 1 for no player or 2 for a live one
    test eax, 0x01000000
    jnz .nobody
    push edi
    lea edi, [ebp + ecx * 4 + {ENTRIES:#x}]
    pop dword [edi]
    mov edi, [edi]
    mov dword [edi], methods
    mov dword [edi + 0x118], methods
    mov dword [edi + 0x108], 0xA10B04    ; its second face, which gives its body
    mov dword [edi + 0xD0], 5
    mov [edi + 0x114], bl
    mov [edi + 0x115], al
    mov [edi + 0x33F], ah
    mov [edi + 0x6B8], edx
    push edx
    lea edx, [edi + {BODY:#x}]
    mov [edi + 0x2E0], edx
    shr eax, 16
    mov [edi + 0x33C], ah
    movzx eax, al
    test eax, eax
    jz .unarmed
    imul eax, eax, {INVENTORY}
    add eax, {INVENTORIES - INVENTORY:#x}
    mov [edi + 0x10C], eax
.unarmed:
    pop edx
    lodsd
    mov [edi + 0x43C], eax
    lodsd
    mov [edi + 0x440], eax
    lodsd
    mov [edi + 0x444], eax
    mov [edi + 0x490], eax
    lodsd
    mov [edi + {BODY + 0x32C:#x}], eax
    mov [edi + {BODY + 0x330:#x}], eax
    jmp .there
.nobody:
    add esi, 16
.there:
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
{live.MEMORY}
align 4
heaps: times 16 dd 0
""".replace("    entry lay\n", "lay_entry:\n    entry lay\n", 1)


def word(value):
    return struct.pack("<f" if isinstance(value, float) else "<I", value)


def shuffled(count, state):
    """Where the rule's shuffle, from this state on, takes each item from."""
    order = list(range(count))
    for at in range(1, count):
        state = (state * 0x08088405 + 1) & 0xFFFFFFFF
        other = state * (at + 1) >> 32
        order[at], order[other] = order[other], order[at]
    return order


def slow(rng, count):
    """Ranks that part an std::sort badly at every step, by one who answers its questions as it asks them: so it comes to
    its heap, with the first of them, and there some are equal."""
    ranks, solid, last = [None] * count, count, 0

    def before(a, b):
        nonlocal solid, last
        if ranks[a] is None and ranks[b] is None:
            ranks[a if a == last else b] = solid
            solid -= 1
        if ranks[a] is None:
            last = a
        elif ranks[b] is None:
            last = b
        return (ranks[a] or 0) < (ranks[b] or 0)

    items, end, parts = list(range(count)), count, 2 * (count.bit_length() - 1)
    while end > 16 and parts:
        parts -= 1
        one, two, three = items[0], items[end // 2], items[end - 1]
        if before(one, two):
            of = two if before(two, three) else three if before(one, three) else one
        else:
            of = one if before(one, three) else three if before(two, three) else two
        low, high = 0, end
        while True:
            while before(items[low], of):
                low += 1
            high -= 1
            while before(of, items[high]):
                high -= 1
            if low >= high:
                break
            items[low], items[high] = items[high], items[low]
            low += 1
        end = low
    many = rng.choice((1, 3, 8, count))
    return [-rng.randrange(many) if rank is None else rank for rank in ranks]


class Match:
    """A match somewhere in it, and its respawn rule."""

    def __init__(self, rng, what):
        self.rng, self.program = rng, Program(what)
        self.now = rng.choice((0, 50, 60_000, rng.randrange(1 << 21), rng.randrange(1 << 32)))
        self.places = rng.choice((1, 6, 10, 16, 20, 20, 20, rng.randrange(1, PLACES + 1)))
        self.state = rng.choice((0, 1, rng.getrandbits(32), rng.getrandbits(32), rng.getrandbits(32)))
        self.size = rng.choice((4.0, 12.0, 30.0, 60.0))
        # two teams, or some who have sides of their own
        alone = rng.random() < 0.15
        self.teams = [rng.randrange(2, 40) if alone and rng.random() < 0.5 else rng.randrange(2) for _ in range(PLACES)]
        self.kits = [rng.randrange(KITS) for _ in range(PLACES)]
        self.next = [rng.choice((kit, rng.randrange(KITS))) for kit in self.kits]
        self.points, self.groups, self.words, self.shapes = [], (0, 0, 0), [], []
        self.are_there = False                                              # its zones, in the physics' world
        self.empty = [set() for _ in range(PLACES)]                         # the kits of a place that nobody is in

    def at(self):
        rng = self.rng
        return tuple(rng.uniform(0, size) for size in (self.size, rng.choice((0.0, 4.0)), self.size))

    def time(self):
        """When a place comes back: now, some other time, or not at all."""
        rng = self.rng
        return rng.choice((self.now, self.now, NEVER, NEVER, NEVER,
                          self.now + 50 & NEVER, self.now - 50 & NEVER, rng.getrandbits(32)))

    def players(self):
        """What `lay` reads of each place."""
        rng = self.rng
        out = []
        for place in range(PLACES):
            out += [self.teams[place], self.kits[place] | self.next[place] << 8 | rng.getrandbits(16) << 16]
            for kit in range(KITS):
                nobody = kit not in (self.kits[place], self.next[place]) and rng.random() < 0.3
                if nobody:
                    self.empty[place].add(kit)
                own = kit if rng.random() < 0.95 else rng.randrange(KITS)
                armed = rng.choice((0, 0, rng.randrange(1, MOST_INVENTORIES + 1)))
                out += [own | rng.choice((0, 1, 0xFF)) << 8 | armed << 16 | (nobody or rng.choice((0, 2, 2))) << 24, *self.near(),
                        rng.choice((0, self.now, NEVER, rng.getrandbits(32)))]
        return out

    def near(self):
        """Where a body is: anywhere, or about a point."""
        rng = self.rng
        if not self.points or rng.random() < 0.6:
            return self.at()
        point = rng.choice(self.points)
        return tuple(at + rng.uniform(-3, 3) for at in point[2:5])

    def put_points(self, counts, apart=False):
        """The points of the three groups, each with its two zones; or all where each may be given."""
        rng = self.rng
        crowded = not apart and rng.random() < 0.3
        plain = apart or rng.random() < 0.2
        most = rng.choice((1, 2, 3, 20, 1 << 32))
        for index in range(sum(counts)):
            zones = [ZONES + (2 * index + n) * ZONE for n in range(2)]
            for zone in zones:
                self.words += [(zone, CHECKER), (zone + 0x1C, rng.randrange(2)), (zone + 0x20, rng.choice((0, 0, 0, 1, 0xFF))),
                               (zone + 0x24, rng.choice((0, 1, 1, 2)))]
            radius = lambda: rng.choice((0.0, 0.349, 1.2, 2.5, 5.0, rng.uniform(0, 9))) if not plain else 0.0
            at = (index * 4.0, 0.0, rng.choice((0.0, 7.0))) if apart else \
                tuple(self.points[-1][2:5]) if crowded and self.points and rng.random() < 0.3 else self.at()
            self.points.append([0, 0, *at, rng.uniform(-4, 4), rng.randrange(most), 0,
                                rng.choice((0, 0, 3000, rng.getrandbits(32))), live.WORLD, *zones, radius(), radius()])
        self.groups = counts

    def some_points(self):
        rng = self.rng
        self.put_points([rng.choice((0, 1, 5, 12, 20, rng.randrange(20))), rng.choice((1, 5, 12, rng.randrange(20))),
                         rng.choice((0, 0, 3))])

    def some_zones(self):
        """Some of the zones have a shape, about their point: a player is in it, or is not."""
        rng, put = self.rng, self.program.put
        points = rng.sample(range(len(self.points)), min(len(self.points), rng.choice((0, 0, 1, 2, 4))))
        for index in points:
            form, place = live.Form(rng, self.program), live.a_place(rng, middle=self.points[index][2:5], around=0.5)
            object_ = live.a_ghost(self.program, form.at, place, 0)
            shape = put(thing(0x40, {0xD0: 1000, 0x108: form.at}, 0xD0)) - 0xD0
            listeners, who = put(b"", 0x10), put(b"", 4 * PLACES)
            area = put(thing(0x24, {0: struct.pack("<2I", *GEOMETRY_TABLES), 0xC: struct.pack("<3I", listeners, listeners, listeners + 0x10),
                                    0x18: put(thing(0x1C, {0x10: shape, 0x18: object_})), 0x20: struct.pack("<2H", *ZONE_GROUPS)}))
            zone = ZONES + (2 * index + rng.randrange(2)) * ZONE
            self.words += [(zone + 8 + 4 * n, at) for n, at in enumerate((who, who, who + 4 * PLACES, put(struct.pack("<I", area)), 1))]
            self.shapes.append((form, place))

    def some_bodies(self):
        """Some of the players walk about there: the zones come into the physics' world before or after them."""
        rng, program, put = self.rng, self.program, self.program.put
        if not self.shapes:
            return
        steps = [self.zones_come] + [lambda place=place: self.a_body(place) for place in rng.sample(range(self.places), min(self.places, 5))
                                     if self.is_somebody(place)]
        rng.shuffle(steps)
        for step in steps:
            step()

    def zones_come(self):
        self.program.call(INSERT_ZONES, 0x1234, ecx=RULE)
        self.are_there = True

    def a_body(self, place):
        program, put, player = self.program, self.program.put, self.player(place)
        body = put(bytes(0x18))
        holder = put(struct.pack("<3I", body + 4, 1000, COUNTED_BY))
        walker = live.Walker(program, live.feet_near(self.rng, self.shapes), put(struct.pack("<2I", 0, holder)), *WALKS, walks=IN_WORLD)
        program.fill(body, struct.pack("<6I", BODY_TABLE, 0, 0, player + 0x118, 0, walker.object))

    def is_somebody(self, place):
        """Whether the place has a player in the kit it is in: `lay` leaves some out."""
        return self.kits[place] not in self.empty[place]

    def lay(self):
        """The match as it is, and its rule."""
        rng = self.rng
        self.some_zones()
        words = self.players()
        first, begins = POINTS, []
        for count in self.groups:
            begins.append(first)
            first += count * POINT
        points = [value for point in self.points for value in point]
        blocks = [(POINTS, points)] if points else []
        blocks += [(at, [value]) for at, value in self.words]
        # the core: its places and who is in the world, no rules, the statistics, the step, a match that goes on
        active = rng.choice((NEVER, NEVER, rng.getrandbits(PLACES)))
        blocks += [(CORE + 0x18458, [ENTRIES, ENTRIES + self.places * 0x30]), (CORE + 0x18824, [0, 0]),
                   (CORE + 0x18FA8, [rng.choice((0, STATISTICS))]), (CORE + 0x18FB0, [COUNTER]), (CORE + 0x18FBC, [50]),
                   (CORE + 0x18FD8, [active]), (CORE + 0x18FE4, [rng.choice((0, 1, 1, 2, 2, 3, 3, 4))]),
                   (STATISTICS, [METHODS]), (COUNTER, [rng.getrandbits(32)]),
                   (CORE + 0x18840, [0, 0, 0])]
        # what a few have done or suffered, or only been told
        blocks += [(STATISTICS + 8 + rng.randrange(PLACES) * RECORD + 4 * rng.choice((
                       rng.randrange(0x198 // 4), rng.randrange(RECORD // 4))),
                    [rng.choice((1, 0x10000))]) for _ in range(rng.choice((0, 3, 9)))]
        # the guns, and who has them
        blocks += [(GUNS + n * GUN + 0x10, [rng.choice((*GUN_ITEMS, *GUN_ITEMS, METHODS))]) for n in range(MOST_GUNS)]
        for inventory in range(MOST_INVENTORIES):
            for slot in rng.sample(range(SLOTS), rng.randrange(1, 5)):
                blocks.append((INVENTORIES + inventory * INVENTORY + 0x10C + 4 * slot,
                              [GUNS + rng.randrange(MOST_GUNS) * GUN + 0x10]))
        self.times = [self.time() for _ in range(PLACES)]
        delay = rng.choice((0, 5_000, 10_000, rng.randrange(60_000), rng.randrange(60_000), 0x80000000 + rng.randrange(1 << 20)))
        blocks += [(RULE, [METHODS]), (BOARD + 8, [rng.choice((0, 1, 0xFF))]), (BOARD + 0x38, [rng.choice((0, 1, 1, 0xABCDEF00))]),
                   (RULE + 0x110, [BOARD, delay, rng.choice((1.0, 1.0, 0.5, 0.0, rng.uniform(0, 3)))]),
                   (RULE + 0x134, [CORE, *self.times]),
                   (RULE + 0x188, [*begins, *self.groups, self.state])]
        for at, values in blocks:
            words += [at, len(values), *values]
        self.program.call(LAY, self.program.put(b"".join(map(word, (*words, 0)))))
        self.some_bodies()

    def ends(self):
        """What is compared of it."""
        program = self.program
        program.dump("rule", "the rule", RULE_SIZE, esi=RULE)
        program.dump("log", "what others hear", 0x800, esi=LOG)
        for what, at, size in (("all that others hear", LOG, LOG_SIZE), ("the players", PLAYERS, PLACES * KITS * PLAYER),
                               ("the guns", GUNS, MOST_GUNS * GUN), ("the places", ENTRIES, PLACES * 0x30),
                               ("the zones", ZONES, 2 * MOST_POINTS * ZONE)):
            program.gives(program.call(SUM, at, size // 4), what)
        return program

    def place(self):
        """A place of the match: the rest of its word is whatever it was."""
        return self.rng.getrandbits(24) << 8 | self.rng.randrange(self.places)

    def player(self, place):
        return PLAYERS + (place * KITS + self.kits[place]) * PLAYER

    # what the rule is told

    def dies(self):
        rng, program = self.rng, self.program
        place = self.place() & 0xFF
        # what the player's skills make of the time, in whichever kit they are
        words = []
        for kit in range(KITS):
            modifiers = PROFILES + place * PROFILE + 0xF4 + kit * 0x704
            last = program.put(struct.pack("<3If", 0, 0, 0, rng.uniform(-0.3, 0.3)))
            words += [(modifiers + 4 * 60, rng.choice((0.0, 0.0, -0.25, rng.uniform(-1.5, 1.5)))),
                      (modifiers + 0x5C4, rng.choice((0, last))), (modifiers + 0x5D0, 1)]
        for at, value in words:
            program.write(at, struct.unpack("<I", word(value))[0])
        event = 1 if rng.random() < 0.93 else rng.choice((0, 2, 3))
        killed = program.put(bytes((rng.choice((rng.randrange(PLACES), 0xFF)), place, 0xCC, 0xCC)))
        program.call(EVENT, event, killed, rng.choice((self.now, rng.getrandbits(32))), ecx=RULE)

    def enters(self):
        self.program.call(ENTERED, self.place(), self.time(), ecx=RULE)

    def leaves(self):
        self.program.call(LEFT, self.place(), self.now, ecx=RULE)

    def shown(self):
        rng, program = self.rng, self.program
        hud = program.put(struct.pack("<3I", 0xCCCCCC00 | rng.choice((0xFF, *range(self.places))), 0xCCCCCCCC, 0xCCCCCCCC))
        near = rng.choice((self.now, self.now - rng.randrange(20_000) & NEVER, self.now + 50 & NEVER, 0))
        program.call(HUD, hud, near, ecx=RULE)
        program.keep("hud", "the hud's seconds", hud, 12)

    def comes_back(self):
        if self.points:
            self.program.call(SPAWN, self.place(), POINTS + self.rng.randrange(len(self.points)) * POINT, self.now, ecx=RULE)

    def taken_in(self):
        """The core takes the rule in, after others or first."""
        rng, program = self.rng, self.program
        others = [program.put(struct.pack("<6I", 0, 0, 0x11, 0x22, rng.randrange(9), 1)) for _ in range(2)]
        if rng.random() < 0.7:
            for at, value in zip((0, 4, 8), (2, *others)):
                program.write(CORE + 0x18840 + at, value)
        program.call(SET_CORE, CORE, ecx=RULE)
        program.keep("others", "who is asked before it", others[0], 24)
        program.keep("others", "who is asked before it", others[1], 24)
        program.dump("core", "who is asked at a step", 12, esi=CORE + 0x18840)
        program.dump("core", "how many were taken in", 4, esi=COUNTER)

    def zones(self):
        if self.are_there:
            self.program.call(REMOVE_ZONES, ecx=RULE)
            self.are_there = False
        else:
            self.zones_come()

    TELLS = ((enters, 1), (leaves, 1), (shown, 3), (comes_back, 4), (zones, 1))


def of_a_step(rng):
    match = Match(rng, "a match's step")
    match.some_points()
    match.lay()
    match.program.call(TICK, rng.choice((50, 0, rng.getrandbits(32))), match.now, 0x77, ecx=RULE)
    return match.ends()


def of_a_choice(rng, what="a choice of points"):
    match = Match(rng, what)
    apart = what != "a choice of points"
    if apart:
        match.put_points((rng.randrange(34, MOST_POINTS + 1), 0, 0), True)
        if what == "a choice of points badly sorted":
            for at, rank in zip(shuffled(match.groups[0], match.state), slow(rng, match.groups[0])):
                match.points[at][6] = 1000 - rank
    else:
        match.some_points()
    match.lay()
    program = match.program
    everyone = [match.player(place) for place in range(PLACES)]
    many = PLACES if apart else rng.choice((0, 1, 2, 5, rng.randrange(PLACES)))
    due = program.put(struct.pack(f"<{PLACES}I", *everyone))
    living = program.put(struct.pack(f"<{PLACES}I", *rng.sample(everyone, PLACES)))
    chosen = program.put(b"", 4 * PLACES)
    vectors = [program.put(struct.pack("<3I", at, at + 4 * count, at + 4 * PLACES))
               for at, count in ((due, many), (living, 0 if apart else rng.randrange(PLACES + 1)), (chosen, 0))]
    program.call(SELECT, 0 if apart else rng.randrange(2), vectors[0], vectors[1], rng.choice((50, 7)),
                 match.now, vectors[2], ecx=RULE)
    program.keep("chosen", "the points chosen", chosen, 4 * PLACES)
    program.keep("chosen", "how many are chosen", vectors[2], 12)
    return match.ends()


def of_many_points(rng):
    return of_a_choice(rng, "a choice of many points")


def of_a_slow_choice(rng):
    return of_a_choice(rng, "a choice of points badly sorted")


def of_what_happens(rng):
    match = Match(rng, "what the rule is told")
    match.some_points()
    match.lay()
    what = rng.random()
    if what < 0.45:
        match.dies()
    elif what < 0.55:
        match.taken_in()
    tells, shares = zip(*match.TELLS)
    for tell in rng.choices(tells, shares, k=rng.choice((1, 3))):
        tell(match)
    return match.ends()


def of_a_world(rng):
    match = Match(rng, "a world")
    match.some_points()
    match.lay()
    program = match.program
    packet = program.put(struct.pack("<4I", 0, SAVED, SAVED_SIZE, 0))
    save, load = rng.choice(((SAVE, LOAD), (SAVE, LOAD), (SAVE_BASE, LOAD_BASE)))
    program.call(save, program.put(struct.pack("<6I", 0, 0, 0, 0, 0, packet)), ecx=RULE)
    program.gives(program.call(SUM, SAVED, SAVED_SIZE // 4), "a saved world")
    program.dump("saved", "how long a saved world is", 4, esi=packet + 12)
    program.dump("saved", "a saved world's start", 0x100, esi=SAVED)
    # over others, and in part another world's
    for _ in range(3):
        program.write(RULE + rng.choice((0x1A0, *range(0x138, 0x188, 4))), rng.getrandbits(32))
    for index in range(min(len(match.points), 3)):
        program.write(ZONES + (2 * index + rng.randrange(2)) * ZONE + 0x20, 0x99)
    if rng.random() < 0.3:
        program.write(SAVED, rng.getrandbits(32))
    reader = program.put(struct.pack("<3I", SAVED, SAVED, SAVED_SIZE))
    program.call(load, reader, 0, ecx=RULE)
    program.keep("reader", "how far a world was read", reader, 12)
    return match.ends()


def answered(va, at):
    """A function of the exe that is one at EXTRA instead."""
    return va, b"\xE9" + struct.pack("<i", at - va - 5)


def called(va, was, at, how=b"\xE8"):
    """Where a patch of ours had the original call us, or jump to us: (address, its bytes, ours)."""
    was = bytes.fromhex(was)
    return va, was, (how + struct.pack("<i", at - va - 5)).ljust(len(was), b"\x90")


CHECK = Check(
    kinds=((of_a_step, 0.36), (of_a_choice, 0.12), (of_many_points, 0.06), (of_a_slow_choice, 0.08), (of_what_happens, 0.26),
           (of_a_world, 0.12)),
    own={},
    ported=((0x2F4800, 0x2F48CA), (0x316820, 0x316A24), (0x316A30, 0x316A9A), (0x316AA0, 0x316BB1), (0x316BC0, 0x316BD3),
            (0x316BE0, 0x316C17), (0x316C20, 0x316C83), (0x316C90, 0x316D49), (0x316D50, 0x316D98), (0x316DA0, 0x316EB3),
            (0x316F10, 0x316FC0), (0x316FC0, 0x31703F), (0x317120, 0x31717A), (0x317180, 0x3171CF), (0x3171D0, 0x317360),
            (0x3175C0, 0x31760F), (0x3177A0, 0x31785C), (0x3178E0, 0x317924), (0x317930, 0x3179B2), (0x317A10, 0x317A85),
            (0x317A90, 0x317AD2), (0x317BC0, 0x317C02), (0x317C50, 0x317CA4), (0x317CB0, 0x317D24)),
    entry=TICK,
    told=1.0,
    # a heap's loop over what is past its middle: the sort heaps all it has left, so there is nothing
    untold=frozenset((0x317A41, 0x317A4D, 0x317A6C)),
    setup=live.SETUP + "    mov dword [0x1F1D9C4], heaps\n" + "".join(stands_in(at, by) for at, by in STANDS_IN.items()),
    extra=EXTRA,
    room=MINE,
    both=((THREAD_ID, struct.pack("<I", WHO)),
          (VARIABLE_OF, struct.pack("<I", VARIABLE))),
    patched=(called(TICK, "558bec83ec34", KIT_CHANGE, b"\xE9"),
             called(0x3168C8, "8b81ec4500008d1440", DUE), called(0x316E57, "8b168b521c", KIT_STATE),
             called(0x316EA0, "8b168b4220", GUN_SEEDS),
             called(0x317258, "e8a3d5fdff", CLEAR), called(0x317344, "e877010000", TAKEN)),
)

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 506, "the built exe's respawn rule is the original's")
