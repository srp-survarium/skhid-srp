#!/usr/bin/env python3
"""Patch 407 (minimap_on_change): the minimap's players are sent to the hud movie only when what
it would be sent changed, in Unicorn on the built exe.

    python check_minimap_on_change_026g.py ORIGINAL_EXE

update_ui's 40 ms pass calls update_minimap_local_player (0x239A30) and then
update_minimap_players (0x239420); here both run, in that order, once a gated frame, on a made-up
match (a hud, its movie, a network client with 20 places, players with their transforms,
profiles, inventories and squads), in three exes: the original, the build without patch 407's
four sites (their original bytes put back: every other patch as built) and the build. Scaleform
is stubbed (Movie::CreateArray, CreateObject and Invoke, the AS3 values' SetMember, SetElement,
ObjectRelease and AddRef): the stubs keep the values the game holds and what each movie was told.
The game's own code runs for the rest (the transform's angles 0xEE370, the values' helpers
0x2AF770 / 0x2AF840 / 0x2AF880, the smart pointers' release, memset).

The movie, as srp-026g/flash/hud's Minimap keeps it: root.update_local_player gives it the local
team (Minimap.updatePlayerPos: _my_team); root.update_players gives it the players' array, from
which, and from the team it has then, it draws every icon (setData: the icon's kind, place,
carry, frozen, revealed, name); root.reset (initialize_match) clears the players (clear_minimap).
So what a movie shows of its players is (the last array it was given, the team it had then), or
nothing after a reset. After every frame that is the same in the build as in the two others,
for every movie, and:

- an unchanged frame sends nothing (no Array, no Object, no Invoke);
- a frame whose array differs, or whose local team (what update_local_player gave, or none when
  it gave nothing) differs, sends it on that frame, the same calls the game makes, in its order;
- the first frame after initialize_match's memset of the icon rows (0x234AAA, before its
  root.reset) or with another movie sends it, whatever it is;
- every value the game or the patch made is released by the frame's end (none held);
- the recorder's two slots are reached through the game's own calls: "driven: slot 5,
  SetMember(object, name, value, display), through update_minimap_players 0x2395D4" and "driven:
  slot 13, SetElement(array, index, value), through update_minimap_players 0x239901".

Then the gain: the calls into the movie, the values made and the instructions run a gated frame
for a standing-still match and for one whose players move, the build against the build without
patch 407.
"""
import math
import random
from collections import Counter
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

import patch_026g as base
import check_hide_ui_026g as hide

LOCAL_PLAYER, PLAYERS = 0x239A30, 0x239420          # update_minimap_local_player, update_minimap_players
SITES = (0x23947E, 0x239591, 0x2399B5, 0x234AAA)    # patch 407's (sites_026g.tsv)
ROWS_SITE, ROWS_BACK = 0x234AAA, 0x234AAF           # initialize_match's memset of the icon rows
CREATE_ARRAY, CREATE_OBJECT, INVOKE = 0x511710, 0x511700, 0x511600
SET_MEMBER, SET_ELEMENT, RELEASE, ADD_REF = 0x7C6A20, 0x798340, 0x78E610, 0x78C200
AS3_VTABLE = 0x8FC288                               # Scaleform::GFx::AS3ValueObjectInterface's

UI, HOLDER, MOVIE_UI, WORLD, GAME, CLIENT = 0x20000000, 0x20010000, 0x20011000, 0x20020000, 0x20021000, 0x20022000
STUBS, IFACE, MOVIES, CORE = 0x20030000, 0x20031000, 0x20040000, 0x20100000
PLAYER_BLOCKS, PROFILES, STACK, SENTINEL, HANDLES = 0x20200000, 0x20800000, 0x21000000, 0x22000000, 0x30000000
PLACES = 20
CLIENT_VT, TRANSFORM_VT = STUBS + 0x100, STUBS + 0x200
ACTIVE, SQUADS_ON, CORE_OF, MATRIX = STUBS, STUBS + 0x10, STUBS + 0x20, STUBS + 0x30
CALLEE_KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
               UC_X86_REG_EBP: 0x0019FF00}
TEXTS = (b"root.update_players", b"root.update_local_player")


def player_at(place):
    return PLAYER_BLOCKS + 0x10000 * place


class Place:
    """A place's player as the made-up match has it."""
    def __init__(self, place, team):
        self.place, self.team = place, team
        self.inserted, self.alive, self.spotted, self.carried, self.squad = 1, 1, 0, 0, 0
        self.x, self.y, self.z, self.yaw = 10.0 + place, 2.0, -5.0 - 2 * place, 0.25 * place


class Match:
    """The made-up match: places, the local player (place 0), squads, the hud's movie."""
    def __init__(self):
        self.places = {p: Place(p, 0 if p < 5 else 1) for p in range(10)}
        self.squads = 0
        self.movie = MOVIES


class Exe:
    """An exe in Unicorn with the made-up match and Scaleform stubbed."""
    def __init__(self, data, name):
        self.name = name
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((UI, 0x60000), (CORE, 0x60000), (PLAYER_BLOCKS, 0x10000 * PLACES),
                         (PROFILES, 0x5000 * PLACES), (STACK, 0x10000), (SENTINEL, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_map(hide.IMPORTS, 0x1000, UC_PROT_ALL)
        for i, (slot, code) in enumerate(hide.IMPORT_STUBS):
            emu.mem_write(hide.IMPORTS + 0x40 * i, code)
            emu.mem_write(slot, struct.pack("<I", hide.IMPORTS + 0x40 * i))
        self.stubs = {CREATE_ARRAY: self.create_array, CREATE_OBJECT: self.create_object, INVOKE: self.invoke,
                      SET_MEMBER: self.set_member, SET_ELEMENT: self.set_element, RELEASE: self.release,
                      ADD_REF: self.add_ref, ACTIVE: self.active, SQUADS_ON: self.squads_on, CORE_OF: self.core_of,
                      MATRIX: self.matrix}
        for at in self.stubs:
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=at, end=at)
        emu.hook_add(UC_HOOK_CODE, self.count)
        self.counted = 0
        self.word(UI + 8, HOLDER)
        self.word(HOLDER + 0x108, MOVIE_UI)
        self.word(UI + 0x18, WORLD)
        self.word(WORLD + 0x9C, GAME)
        self.word(GAME + 0x53AC, CLIENT)
        self.word(CLIENT, CLIENT_VT)
        self.word(CLIENT + 4, player_at(0))
        for slot, stub in ((0x20, SQUADS_ON), (0x34, CORE_OF), (0x50, ACTIVE)):
            self.word(CLIENT_VT + slot, stub)
        self.word(TRANSFORM_VT + 0x28, MATRIX)
        self.word(IFACE, AS3_VTABLE)
        self.values = {}            # a value's data (its handle) -> what it is
        self.held = 0               # values the game (or the patch) holds: made, not released
        self.told = {}              # a movie -> {"team", "shown"}
        self.calls = []             # this frame's calls into the movie
        self.match = None
        self.callers = {}           # a recorder slot -> the return addresses it was called with

    def watch(self, slots):
        """Record who calls the recorder's slots {VA: slot}."""
        def called(emu, address, size, _):
            self.callers.setdefault(slots[address], set()).add(self.read(emu.reg_read(UC_X86_REG_ESP)))
        for at in slots:
            self.emu.hook_add(UC_HOOK_CODE, called, begin=at, end=at)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def text(self, at):
        return bytes(self.emu.mem_read(at, 64)).split(b"\0")[0]

    # -- the match into memory
    def load(self, match):
        self.match = match
        self.word(MOVIE_UI + 4, match.movie)
        self.emu.mem_write(CORE + 0x5782C, bytes(0x20))
        for p in range(PLACES):
            at = player_at(p)
            place = match.places.get(p)
            if place is None:
                continue
            self.word(at + 0xD0, 0x1000)            # references: never the last one here
            self.emu.mem_write(at + 0x114, bytes([p]))
            self.emu.mem_write(at + 0x33C, bytes([place.alive]))
            self.emu.mem_write(at + 0x33F, bytes([place.inserted]))
            self.word(at + 0x348, place.spotted)
            self.word(at + 0x6B8, PROFILES + 0x5000 * p)
            self.word(PROFILES + 0x5000 * p + 0x45EC, place.team)
            self.word(at + 0x10C, at + 0x900)       # the inventory, +178h the carried battery
            self.word(at + 0x900 + 0x178, 0x40404040 if place.carried else 0)
            self.word(at + 0x118, TRANSFORM_VT)
            c, s = math.cos(place.yaw), math.sin(place.yaw)
            self.emu.mem_write(at + 0xA00, struct.pack("<16f", c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0,
                                                       place.x, place.y, place.z, 1))
            self.word(at + 0xF474, 0)                # no game world: the other patches' verdicts the game's
            self.emu.mem_write(CORE + 0x5782C + p, bytes([place.squad]))

    # -- the stubs: (ECX, the stack's arguments) -> the bytes popped
    def stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        pops = self.stubs[address](emu.reg_read(UC_X86_REG_ECX), args)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def count(self, emu, address, size, _):
        if address not in self.stubs:
            self.counted += 1

    def new_value(self, at, kind, type_):
        handle = HANDLES + 0x10 * (len(self.values) + 1)
        self.values[handle] = {"kind": kind, "members": [], "elements": {}}
        self.emu.mem_write(at, struct.pack("<III", IFACE, type_, handle))
        self.held += 1
        return handle

    def create_array(self, movie, args):
        self.calls.append(("CreateArray", movie))
        self.new_value(args[0], "array", 0x49)          # VT_Array, managed
        return 4

    def create_object(self, movie, args):
        self.calls.append(("CreateObject", movie, args[1], args[2], args[3]))
        self.new_value(args[0], "object", 0x48)         # VT_Object, managed
        return 16

    def member(self, at):
        kind = self.read(at + 4)
        if kind == 2:
            return kind, self.emu.mem_read(at + 8, 1)[0]
        if kind == 4:
            return kind, self.read(at + 8)
        if kind == 5:
            return kind, struct.unpack("<Q", self.emu.mem_read(at + 8, 8))[0]
        raise AssertionError(f"{self.name}: a member of type {kind:#x}")

    def set_member(self, interface, args):
        data, name, value, display = args[:4]
        assert interface == IFACE and data in self.values, (self.name, hex(interface), hex(data))
        member = (self.text(name).decode(), *self.member(value))
        self.values[data]["members"].append(member)
        self.calls.append(("SetMember", data, member, display & 0xFF))
        self.emu.reg_write(UC_X86_REG_EAX, 1)
        return 16

    def set_element(self, interface, args):
        data, index, value = args[:3]
        assert interface == IFACE and data in self.values
        self.values[data]["elements"][index] = self.read(value + 8)
        self.calls.append(("SetElement", data, index))
        self.emu.reg_write(UC_X86_REG_EAX, 1)
        return 12

    def release(self, interface, args):
        assert interface == IFACE and args[1] in self.values
        self.calls.append(("Release", args[1]))
        self.held -= 1
        return 8

    def add_ref(self, interface, args):
        raise AssertionError(f"{self.name}: AddRef")

    def invoke(self, movie, args):
        name, result, values, count = args[:4]
        text = self.text(name)
        assert text in TEXTS and result == 0, (self.name, text)
        argv = [(self.read(values + 24 * i + 4), values + 24 * i) for i in range(count)]
        told = self.told.setdefault(movie, {"team": None, "shown": None})
        if text == b"root.update_players":
            assert count == 1 and argv[0][0] == 0x49
            content = self.content(self.read(argv[0][1] + 8))
            told["shown"] = (content, told["team"])
            self.calls.append(("Invoke", movie, text, content))
        else:
            got = tuple(self.member(at) for _, at in argv)
            told["team"] = got[3][1]
            self.calls.append(("Invoke", movie, text, got))
        self.emu.reg_write(UC_X86_REG_EAX, 1)
        return 16

    def content(self, array):
        elements = self.values[array]["elements"]
        assert sorted(elements) == list(range(len(elements)))
        return tuple(tuple(self.values[elements[i]]["members"]) for i in range(len(elements)))

    # client +50h get_active_player(out, place): the place's player, a reference added; ret 8
    def active(self, client, args):
        out, place = args[0], args[1] & 0xFF
        here = self.match.places.get(place)
        self.word(out, player_at(place) if here is not None else 0)
        if here is not None:
            self.word(player_at(place) + 0xD0, self.read(player_at(place) + 0xD0) + 1)
        return 8

    def squads_on(self, client, args):
        self.emu.reg_write(UC_X86_REG_EAX, self.match.squads)
        return 0

    def core_of(self, client, args):
        self.emu.reg_write(UC_X86_REG_EAX, CORE)
        return 0

    def matrix(self, transform, args):                  # the player's +118h, vtable +28h
        self.emu.reg_write(UC_X86_REG_EAX, transform - 0x118 + 0xA00)
        return 0

    # -- runs
    def call(self, function):
        """function(ui), stdcall, ret 4, from a sentinel return."""
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        self.word(sp + 4, UI)
        for reg, value in CALLEE_KEPT.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(function, SENTINEL, count=2000000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == SENTINEL, f"{self.name}: {function:#x} did not return"
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 8, f"{self.name}: {function:#x} esp"
        for reg, value in CALLEE_KEPT.items():
            assert self.emu.reg_read(reg) == value, f"{self.name}: {function:#x} lost a register"

    def frame(self, match):
        """A gated frame: update_minimap_local_player, then update_minimap_players. The calls into
        the movie, the instructions run in update_minimap_players."""
        self.load(match)
        self.calls = []
        self.call(LOCAL_PLAYER)
        before = self.counted
        self.call(PLAYERS)
        assert self.held == 0, f"{self.name}: {self.held} values held after the frame"
        return list(self.calls), self.counted - before

    def match_start(self):
        """initialize_match's memset of the icon rows, then (the movie's side) its root.reset."""
        sp = STACK + 0x8000 - 12
        for i, value in enumerate((UI + 0x374, 0, 0x17E8)):
            self.word(sp + 4 * i, value)
        self.word(UI + 0x374, 0x55555555)
        for reg, value in CALLEE_KEPT.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(ROWS_SITE, ROWS_BACK, count=200000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp and self.read(UI + 0x374) == 0 \
            and self.read(UI + 0x374 + 0x17E4) == 0, f"{self.name}: the memset"
        for reg, value in CALLEE_KEPT.items():
            assert self.emu.reg_read(reg) == value, f"{self.name}: the memset lost a register"
        self.told.setdefault(self.match.movie, {"team": None, "shown": None})["shown"] = None

    def shown(self, movie):
        return self.told.get(movie, {}).get("shown")


def normal(calls):
    """The calls with each value's handle replaced by its order of first use in the frame."""
    order = {}

    def handle(value):
        return order.setdefault(value, len(order)) if HANDLES <= value < HANDLES + 0x10000000 else value
    out = []
    for call in calls:
        out.append(tuple(handle(v) if isinstance(v, int) else v for v in call))
    return out


def sends(calls):
    return [call for call in calls if call[0] == "Invoke" and call[2] == b"root.update_players"]


def movie_calls(calls):
    """The calls of update_minimap_players into the movie (update_local_player's Invoke left out)."""
    return [call for call in calls if not (call[0] == "Invoke" and call[2] == b"root.update_local_player")]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    without = bytearray(built)
    for va in SITES:
        at = hide.file_at(original, va)
        assert built[at] == 0xE8 and built[at:at + 5] != original[at:at + 5], f"{va:#x}: not patch 407's call"
        without[at:at + 5] = original[at:at + 5]
    exes = {"original": Exe(original, "original"), "without": Exe(bytes(without), "without 407"),
            "build": Exe(built, "build")}
    vtable = base.arena_symbols(base.arena())["patches.code"]["minimap_on_change_recorder_vtable"] + 4
    slots = {exes["build"].read(vtable + 4 * slot): slot for slot in (5, 13)}
    exes["build"].watch(slots)
    failed = 0

    def check(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    frames = {"same": 0, "differs": 0}
    counts = {}

    def run(match, label=None, want_send=None):
        """A gated frame in the three exes: the same calls in the original and without 407, the
        same shown in all three; the build's send as wanted (None: whatever)."""
        out = {name: exe.frame(match) for name, exe in exes.items()}
        same = out["original"][0] == out["without"][0]
        shown = {name: exe.shown(match.movie) for name, exe in exes.items()}
        agree = shown["original"] == shown["without"] == shown["build"] and shown["build"] is not None
        sent = sends(out["build"][0])
        if sent:
            frames["differs"] += 1
            agree = agree and normal(movie_calls(out["build"][0])) == normal(movie_calls(out["without"][0]))
        else:
            frames["same"] += 1
            agree = agree and movie_calls(out["build"][0]) == []
        ok = same and agree and (want_send is None or bool(sent) == want_send)
        if label is not None or not ok:
            check(ok, f"{label or 'frame'}: the build {'sends' if sent else 'sends nothing'}"
                  + ("" if want_send is None else f" (wanted: {'a send' if want_send else 'none'})")
                  + ("" if same else "; the original and the build without 407 differ")
                  + ("" if agree else "; what the movie shows differs"))
        if label is not None:
            counts[label] = {name: (len(movie_calls(calls)), sum(c[0] in ("CreateArray", "CreateObject")
                                                                   for c in calls), instructions,
                                    sorted(Counter(c[0] for c in movie_calls(calls)).items()))
                             for name, (calls, instructions) in out.items()}
        return out

    match = Match()
    print("a standing-still match: 8 players listed (the local one, 4 teammates, 3 spotted enemies)")
    for p in (5, 6, 7):
        match.places[p].spotted = 1500
    run(match, "the first frame", True)
    for _ in range(48):
        run(match, None, False)
    run(match, "standing still, a frame of 49 more", False)

    print("one change a frame (each sent on its frame)")
    steps = (("a teammate moves", lambda m: setattr(m.places[2], "x", m.places[2].x + 0.25)),
             ("a teammate turns", lambda m: setattr(m.places[3], "yaw", m.places[3].yaw + 0.01)),
             ("an enemy spotted", lambda m: setattr(m.places[8], "spotted", 900)),
             ("an enemy no longer spotted", lambda m: setattr(m.places[5], "spotted", 0)),
             ("a teammate dies", lambda m: setattr(m.places[1], "alive", 0)),
             ("a teammate leaves the world", lambda m: setattr(m.places[2], "inserted", 0)),
             ("a teammate carries", lambda m: setattr(m.places[3], "carried", 1)),
             ("the match's squads", lambda m: setattr(m, "squads", 1)),
             ("the local player's squad", lambda m: setattr(m.places[0], "squad", 3)),
             ("a teammate in that squad", lambda m: setattr(m.places[4], "squad", 3)),
             ("a new place", lambda m: m.places.__setitem__(12, Place(12, 0))),
             ("a place gone", lambda m: m.places.pop(12)))
    for label, step in steps:
        step(match)
        run(match, label, True)
        run(match, f"{label}, the frame after", False)
    match.places[4].y += 0.5
    run(match, "a teammate steps up: its height is not sent (player_pos_y is the map's, -z)", False)

    print("the local team the movie has (update_local_player's), the array the same")
    for place in match.places.values():
        place.spotted = 1500                         # every enemy listed: the same array whatever the team
    run(match, "every enemy spotted", True)
    match.places[0].alive = 0
    run(match, "the local player dead (in the world: update_local_player still called, not listed)", True)
    match.places[0].team = 1
    run(match, "its team changes: the same array, the movie given another team", True)
    run(match, "the frame after", False)
    match.places[0].inserted = 0
    run(match, "the local player out of the world: update_local_player gives nothing", True)
    run(match, "out of the world, the frame after", False)
    match.places[0].team = 0
    run(match, "its team changes out of the world: the movie is not told, the same array", False)
    match.places[0].inserted = 1
    run(match, "back in the world: the movie given the new team", True)
    run(match, "back, the frame after", False)
    match.places[0].alive = 1
    run(match, "alive again", True)

    print("a match's start, another movie, the hud not updated a while")
    for exe in exes.values():
        exe.match_start()
    run(match, "after initialize_match's memset (its root.reset cleared the minimap)", True)
    run(match, "the frame after", False)
    match.movie = MOVIES + 0x100
    run(match, "another movie", True)
    run(match, "another movie, the frame after", False)
    match.movie = MOVIES
    run(match, "the first movie again", True)
    run(match, "the first movie, the frame after", False)
    # the hud hidden (game_world::show_ui: no update_ui), shown again: the movie kept its players
    run(match, "the hud shown again, nothing changed meanwhile", False)
    match.places[3].x += 3.0
    run(match, "the hud shown again, a teammate moved meanwhile", True)

    print("a match whose players move: every listed player a step each frame")
    for i in range(50):
        for place in match.places.values():
            place.x += 0.0625
            place.yaw += 0.003
        run(match, "moving, a frame of 50" if i == 49 else None, True)

    print("random frames (seeded): a change in a frame of three, each kind")
    rng = random.Random(407)
    changes = (
        lambda m, p: setattr(p, "x", p.x + rng.choice((0.125, -0.125))),
        lambda m, p: setattr(p, "z", p.z + rng.choice((0.125, -0.125))),
        lambda m, p: setattr(p, "yaw", p.yaw + rng.choice((0.02, -0.02))),
        lambda m, p: setattr(p, "alive", 1 - p.alive),
        lambda m, p: setattr(p, "inserted", 1 - p.inserted),
        lambda m, p: setattr(p, "spotted", 0 if p.spotted else 700),
        lambda m, p: setattr(p, "carried", 1 - p.carried),
        lambda m, p: setattr(p, "squad", rng.choice((0, 1, 2))),
        lambda m, p: setattr(p, "team", 1 - p.team),
        lambda m, p: setattr(m, "squads", 1 - m.squads),
    )
    before = dict(frames)
    for i in range(400):
        roll = rng.random()
        if roll < 0.33:
            rng.choice(changes)(match, match.places[rng.choice(sorted(match.places))])
        elif roll < 0.35:
            for exe in exes.values():
                exe.match_start()
        elif roll < 0.36:
            match.movie = MOVIES + 0x100 * rng.choice((0, 1, 2))
        run(match)
    print(f"  400 random frames: the build sent {frames['differs'] - before['differs']}, "
          f"nothing {frames['same'] - before['same']}; each checked as the others")

    # each `call edx` of a member (0x2395D4 .. 0x239871) and is_squad_player's through 0x2AF880;
    # the one SetElement (0x239901): the return addresses
    members = {0x2395D6, 0x239646, 0x2396AD, 0x239710, 0x2397A4, 0x239812, 0x239873, 0x2AF8AC}
    callers = exes["build"].callers
    check(callers.get(5) == members,
          "driven: slot 5, SetMember(object, name, value, display), through update_minimap_players 0x2395D4"
          f" (returns to {sorted(hex(a) for a in callers.get(5, ()))})")
    check(callers.get(13) == {0x239903},
          "driven: slot 13, SetElement(array, index, value), through update_minimap_players 0x239901"
          f" (returns to {sorted(hex(a) for a in callers.get(13, ()))})")

    print("the gain, a gated frame, 25 a second (calls into the movie, values made, instructions run in")
    print("update_minimap_players and ours, the movie's own functions stubbed and not counted):")
    for label in ("standing still, a frame of 49 more", "moving, a frame of 50"):
        w, b = counts[label]["without"], counts[label]["build"]
        print(f"  {label}: without 407 {w[0]} calls ({25 * w[0]}/s), {w[1]} values ({25 * w[1]}/s), "
              f"{w[2]} instructions; the build {b[0]} calls ({25 * b[0]}/s), {b[1]} values ({25 * b[1]}/s), "
              f"{b[2]} instructions")
    print("  the calls of a frame without 407: " + ", ".join(f"{kind} {n}" for kind, n in
                                                          counts["standing still, a frame of 49 more"]["without"][3]))
    print(f"  frames: the build sent {frames['differs']}, nothing {frames['same']}")
    if failed:
        sys.exit(f"{failed} failed")
    print("all ok")


if __name__ == "__main__":
    main()
