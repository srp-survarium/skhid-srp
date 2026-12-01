#!/usr/bin/env python3
"""Cook and play nested composites, shaped as 0.69d's guns', in 0.26g: the original exe and the
default build with patch 266 (../docs/notes/room-acoustics.md).

    python check_composite_nesting_026g.py <original survarium.exe> [<retail 0.69d survarium.exe>] [--patched <exe>]

Requires Python `unicorn`. 0.26g's stock content never nests a composite; 0.69d's guns do (a gun's
composite holds a room root, class 257, whose items are tagged by room; in the third view a tagged
item is a composite again). Run here, the game's own code:

- composite_sound_cook's create_resource (0x60860) on each composite's config, its items' sounds
  the query's results (a single sound stands for a collection or a sample; a composite is the one
  cooked before it): the composite's constructor, its items, its master layer index, and in the
  patched exe each item's room;
- composite_sound::emit_sound_propagators (0x63D60) on the outer composite, the children through
  their own vtables (the resource's slot +1Ch, the emitter's slot 0): every level's `enabled`,
  distance window, random start offset and master layer rule, and in the patched exe its room.

Stubs: the memory allocator (0xE4F90), the resource base constructor (0x655E0), the query's end
(0xF0080, 0xF0D00), a resource's deletion (0xE0210, never reached), GetTickCount (the cook's seed),
the listener's and the proxy's positions, and a single sound's emit (0x64280: its arguments
recorded, a propagator linked to the proxy's list as it links one). The resource manager is not
run: that it hands a class 257 request made by the class 257 cook back to that cook is not proven
here (it is one request path for every class, 0x606E0..0x6081A).

The reference is `reference()`, 0.69d's composite_sound::play (0x200635F70) written out. Every
tree at every distance and room must give, in the proxy's order, the same layers with the same
start delays, the same master of each, and the same amplitude through its masters:

- the original exe: as 0.69d with no tag read (every room of a root at once);
- the patched exe: as 0.69d, the room the map's zone at the source (a map with no zones:
  rudnya_outdoor);
- with the retail 0.69d exe given: its own 0x200635F70 run on the same trees (its composites
  built by hand from its reader's layout, 0x200632580: an item 40h bytes, its tag at +1Ah), so the
  reference is checked against the build it describes.
"""
import argparse
import struct
import sys
import zlib

from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_RCX,
                               UC_X86_REG_RDX, UC_X86_REG_R8, UC_X86_REG_R9, UC_X86_REG_RSP)

import patch_026g as base
import check_room_acoustics_026g as rooms
from check_room_acoustics_026g import check, DONE, STACK, STUBS, PROXY, HEAP, GET_EMITTER, PLAY, EMIT

COOK = 0x60860
ALLOCATE, RESOURCE_BASE, RESOURCE_READY, QUERY_FINISHED, DELETE = 0xE4F90, 0x655E0, 0xF0080, 0xF0D00, 0xE0210
TICK_SLOT = 0x870090                    # GetTickCount: the composite's seed (0x6097A)
COMPOSITE_VTABLE = 0x9E1F98             # its slot +1Ch (0x1F17B0) gives the emitter, the composite +108h
OBJECTS = 0x33000000
MASK = 0xFFFFFFFF
NO_MASTER = 0xFFFF


# ---- the trees ----

def item(sound, start=0, most=None, window=None, enabled=True, room=None):
    """A composite's item: its sound (a single sound's name, or a composite), start_offset and
    start_offset_max (ms), its (min_distance, max_distance) or none (0 to 2000 m), enabled, and its
    sound_environment."""
    return {"sound": sound, "start": start, "most": start if most is None else most, "window": window,
            "enabled": enabled, "room": room}


def composite(name, items, master=None):
    return {"name": name, "items": items, "master": master}


def trees():
    # a room's layers in the third view: a composite of its near tail and its distant layers
    rudnya = composite("rudnya_outdoor_3rd", [
        item("rudnya_near", window=(0.0, 21.0)),
        item("rudnya_body", window=(21.0, 2000.0)),
        item("rudnya_core", window=(50.0, 2000.0), start=10, most=30)])
    classroom = composite("school_class_3rd", [
        item("class_close"), item("class_distant", start=15), item("class_core", start=20, most=45)])
    hall = composite("school_hall_3rd", [
        item("hall_close", window=(0.0, 25.0)), item("hall_distant", window=(25.0, 2000.0)),
        item("hall_off", enabled=False), item("hall_core", start=5, most=9)])
    root_3rd = composite("weapons_3rd_view", [
        item(rudnya, room="rudnya_outdoor"), item(classroom, room="school_class"),
        item(hall, room="school_hall", start=7)])
    # a gun's third view: its own layers, the nearest the master while it is in its window
    gun_3rd = composite("ak_m", [
        item("ak_close", window=(0.0, 21.0)), item("ak_loud"), item("ak_shutter", start=55, most=130),
        item(root_3rd)], master=0)
    # the first view: a room's item is its tail; the master item is the room root itself
    # (0.69d's weapons/magnum); one tail untagged (the suppressed root's)
    root_1st = composite("weapons_1st_view", [
        item("rudnya_tail", room="rudnya_outdoor"), item("class_tail", room="school_class", start=60, most=80),
        item("any_tail", start=2)])
    gun_1st = composite("magnum", [item("magnum_base"), item("magnum_layer"), item(root_1st, start=3)], master=2)
    # the master item a composite that plays nothing here: the last layer before it is the master
    only_class = composite("only_class", [item("class_only", room="school_class")])
    master_empty = composite("master_empty", [item("a"), item("b"), item(only_class)], master=2)
    master_none = composite("master_none", [item(only_class), item("a"), item("b")], master=0)
    # an inner master rule, then an outer one whose master item is out of its window: the inner
    # followers keep their master's amplitude, frozen
    inner = composite("inner_master", [item("inner_first"), item("inner_second"), item("inner_third")], master=0)
    frozen = composite("frozen", [item(inner), item("far_only", window=(100.0, 2000.0)), item("tail")], master=1)
    # one layer before an inner master rule is not led by it; two are (0x63D68..0x63D84)
    one_before = composite("one_before", [item("first"), item(inner)])
    two_before = composite("two_before", [item("first"), item("second"), item(inner)])
    # tags and windows at both levels, one composite twice, a master index past the end
    # (0.69d's weapons/hk416)
    mixed = composite("mixed", [
        item("x_any"), item("x_class", room="school_class"), item("x_hall", room="school_hall"),
        item("x_window", window=(10.0, 30.0), start=1, most=4)])
    both = composite("both_levels", [
        item(mixed, room="school_class", window=(0.0, 20.0), start=100),
        item(mixed, start=1000, most=1500), item(mixed, enabled=False)], master=5)
    return [gun_3rd, gun_1st, master_empty, master_none, frozen, one_before, two_before, both]


DISTANCES = (1.0, 10.0, 20.0, 21.0, 21.5, 25.0, 30.0, 60.0, 150.0, 2500.0)


def walk(tree, seen=None):
    """A tree's composites, the inner ones first, each once."""
    seen = {} if seen is None else seen
    for entry in tree["items"]:
        if isinstance(entry["sound"], dict):
            walk(entry["sound"], seen)
    seen.setdefault(tree["name"], tree)
    return seen


def leaves(tree):
    return sorted({e["sound"] for c in walk(tree).values() for e in c["items"] if isinstance(e["sound"], str)})


def seed(name):
    return zlib.crc32(name.encode())


def gain(name):
    """A layer's own gain by distance, made up: told apart from every other's."""
    return (zlib.crc32(name.encode()) % 997 + 1) / 1000.0


# ---- the reference: 0.69d's composite_sound::play (0x200635F70) ----

class Layer:
    def __init__(self, name, start, end):
        self.name, self.start, self.end = name, start, end
        self.gain, self.master, self.frozen = gain(name), None, False

    def root(self):
        return self if self.master is None else self.master.root()


def reference(tree, distance, room):
    """The proxy's propagators after one play of `tree`; `room` None reads no tag."""
    layers = []
    seeds = {name: seed(name) for name in walk(tree)}

    def play(node, start, end):
        # the walk's first: past the proxy's only propagator, if it has exactly one (0x200635FA3)
        first = 1 if len(layers) == 1 else 0
        master = None
        for index, entry in enumerate(node["items"]):
            near, far = entry["window"] or (0.0, 2000.0)
            if not entry["enabled"] or near > distance or distance > far:
                continue
            if room is not None and entry["room"] and entry["room"] != room:
                continue
            offset = entry["start"]
            if entry["most"] != entry["start"]:
                seeds[node["name"]] = (seeds[node["name"]] * 0x8088405 + 1) & MASK
                offset += (seeds[node["name"]] * ((entry["most"] - entry["start"]) & MASK)) >> 32
            if isinstance(entry["sound"], dict):
                play(entry["sound"], (start + offset) & MASK, end)
            else:
                layers.append(Layer(entry["sound"], (start + offset) & MASK, end))
            if node["master"] == index:
                master = layers[-1] if layers else None
        if node["master"] is None:
            return
        for layer in layers[first:]:
            if layer is master:
                continue
            if master is None and layer.master is not None:
                layer.gain, layer.frozen = layer.master.root().gain, True
            layer.master = master

    play(tree, 0, 0)
    return summary(layers)


def summary(layers):
    """What is compared: each layer's sound, start and end delay, its master's place in the list,
    whether its gain is frozen, and the amplitude it plays at (its masters' last one's gain)."""
    return [(l.name, l.start, l.end, None if l.master is None else layers.index(l.master), l.frozen,
             round(l.root().gain, 6)) for l in layers]


# ---- 0.26g ----

class Machine(rooms.Game):
    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(OBJECTS, 0x800000, UC_PROT_ALL)
        self.free, self.seed, self.blocks, self.deleted, self.finished = OBJECTS, 0, [], [], []
        self.word(TICK_SLOT, STUBS + 0xD0)
        emu.mem_write(STUBS + 0xD0, b"\xC3")
        emu.hook_add(UC_HOOK_CODE, lambda emu, *_: emu.reg_write(UC_X86_REG_EAX, self.seed), begin=STUBS + 0xD0,
                     end=STUBS + 0xD0)
        for address in (ALLOCATE, RESOURCE_BASE, RESOURCE_READY, QUERY_FINISHED, DELETE):
            emu.hook_add(UC_HOOK_CODE, self.cook_stub, begin=address, end=address)
        self.singles, self.names, self.cooked, self.every = {}, {}, {}, {}

    def alloc(self, size):
        at = self.free
        self.free += (size + 15) & ~15
        return at

    def cook_stub(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        pops = 0
        if address == ALLOCATE:                  # eax the size, ret 4: eax the memory
            block = self.alloc(emu.reg_read(UC_X86_REG_EAX))
            self.blocks.append(block)
            emu.reg_write(UC_X86_REG_EAX, block)
            pops = 4
        elif address == RESOURCE_READY:
            pops = 0xC
        elif address == QUERY_FINISHED:          # (query, state, 1, 0): 3 a resource made, 5 none
            self.finished.append(self.read(sp + 8))
            pops = 0x10
        elif address == DELETE:
            self.deleted.append(emu.reg_read(UC_X86_REG_ECX))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def single(self, name):
        """A single sound of ours: a resource (its references at +D0h) whose vtable's +1Ch gives its
        emitter (itself), whose emitter's slot 0 is its emit."""
        if name not in self.singles:
            sound = self.alloc(0x100)
            self.word(sound, sound + 0x20)
            self.word(sound + 0x20, PLAY)
            self.word(sound + 0x20 + 0x1C, GET_EMITTER)
            self.word(sound + 0xD0, 1)
            self.singles[name], self.names[sound] = sound, name
        return self.singles[name]

    def cook(self, node):
        """create_resource (0x60860) on the composite's config and its items' sounds: the composite."""
        if node["name"] in self.cooked:
            return self.cooked[node["name"]]
        self.every[node["name"]] = node
        entries = node["items"]
        sounds = [self.cook(e["sound"]) if isinstance(e["sound"], dict) else self.single(e["sound"]) for e in entries]
        results = self.alloc(0x2E0 * max(1, len(entries)))     # the query's results, 2E0h each
        self.word(results + 0x20, self.alloc(0x200))           # its parent query
        self.word(results + 0x38, len(entries))
        for i, sound in enumerate(sounds):
            self.word(results + 0x12C + 0x2E0 * i, sound)
        table = {"sound_items": [self.item_config(e) for e in entries],
                 "use_master_layer_index": 0 if node["master"] is None else 1}
        if node["master"] is not None:
            table["master_layer_index"] = node["master"]
        config = self.alloc(0x200)
        self.word(config + 0xD0, 2)
        self.word(config + 0x108, self.cfg({"composite_sound": table}))
        self.seed, self.blocks, self.finished = seed(node["name"]), [], []
        sp = STACK - 0x8000
        self.emu.mem_write(sp, struct.pack("<III", DONE, results, config))
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(COOK, DONE, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 12, "ret 8"
        assert self.finished == [3] and len(self.blocks) == 1, (node["name"], self.finished)
        self.cooked[node["name"]] = self.blocks[0]
        return self.blocks[0]

    @staticmethod
    def item_config(entry):
        config = {"filename": "x", "resource_type": 257 if isinstance(entry["sound"], dict) else 258,
                  "start_offset": entry["start"]}
        if entry["most"] != entry["start"]:
            config["start_offset_max"] = entry["most"]
        if entry["window"]:
            config["min_distance"], config["max_distance"] = entry["window"]
        if not entry["enabled"]:
            config["enabled"] = 0
        if entry["room"]:
            config["sound_environment"] = entry["room"]
        return config

    def cooked_as(self, node):
        """What the cook left in the composite: its vtables, its master index, its items."""
        at = self.cooked[node["name"]]
        first, end = self.read(at + 0x110), self.read(at + 0x114)
        items = [struct.unpack("<IIIffB", self.read(first + 0x18 * i, 0x15)) for i in range((end - first) // 0x18)]
        return (self.read(at), struct.unpack("<H", self.read(at + 0x10C, 2))[0], self.read(at + 0x11C), items)

    def played(self, emu, *_):
        """A single sound's emit (0x64280): its arguments, and a propagator of ours at the end of
        the proxy's list (+58h first, +5Ch last, +50h their count; a propagator's next at +0)."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        proxy, _user, start, end = struct.unpack("<4I", self.read(sp + 4, 16))
        sound = emu.reg_read(UC_X86_REG_ECX)
        propagator = self.alloc(0x50)
        self.emu.mem_write(propagator, bytes(0x50))
        self.word(propagator + 8, proxy)
        self.word(propagator + 0x1C, start)
        self.word(propagator + 0x20, end)
        if sound in self.names:
            self.emu.mem_write(propagator + 0x4C, struct.pack("<f", gain(self.names[sound])))
        self.word(proxy + 0x50, self.read(proxy + 0x50) + 1)
        if self.read(proxy + 0x58):
            self.word(self.read(proxy + 0x5C), propagator)
        else:
            self.word(proxy + 0x58, propagator)
        self.word(proxy + 0x5C, propagator)
        self.layers.append((propagator, sound))

    def play(self, tree, source, distance, hud=False):
        """emit_sound_propagators on the cooked tree, the listener `distance` from the source."""
        for name in walk(tree):
            self.word(self.cooked[name] + 0x11C, seed(name))
        self.source, self.listener = source, (source[0] + distance, source[1], source[2])
        self.emu.mem_write(PROXY, bytes(0x100))
        self.word(PROXY + 0x68, HEAP + 0x3E000)
        self.word(PROXY + 0x80, 3 if hud else 0)
        sp = STACK - 0x8000
        self.emu.mem_write(sp, struct.pack("<IIIII", DONE, PROXY, 0, 0, 0))
        self.emu.reg_write(UC_X86_REG_ECX, self.cooked[tree["name"]] + 0x108)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.layers, self.plays = [], []
        self.emu.emu_start(EMIT, DONE, count=20_000_000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 0x14, "ret 10h"
        made = {propagator: Layer(self.names[sound], self.read(propagator + 0x1C), self.read(propagator + 0x20))
                for propagator, sound in self.layers}
        listed, at = [], self.read(PROXY + 0x58)
        while at:
            listed.append(at)
            at = self.read(at)
        assert listed == [p for p, _ in self.layers] and self.read(PROXY + 0x5C) == (listed[-1] if listed else 0)
        for propagator, layer in made.items():
            layer.gain = struct.unpack("<f", self.emu.mem_read(propagator + 0x4C, 4))[0]
            layer.frozen = self.read(propagator + 0x35, 1)[0] != 0
            layer.master = made[self.read(propagator + 0x14)] if self.read(propagator + 0x14) else None
        return summary([made[p] for p in listed])


# ---- retail 0.69d ----

class Retail:
    """0.69d's composite_sound::play on composites built by hand (x64, image base 200000000h)."""
    BASE, PLAY = 0x200000000, 0x200635F70
    HEAP, STUBS, STACK = 0x30000000, 0x31000000, 0x32000000
    IDENTITY, SINGLE, DONE = STUBS, STUBS + 0x10, STUBS + 0x20

    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_64)
        pe = struct.unpack_from("<I", data, 0x3C)[0]
        count, optional = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
        assert struct.unpack_from("<Q", data, pe + 24 + 24)[0] == self.BASE
        for i in range(count):
            at = pe + 24 + optional + 40 * i
            name = data[at:at + 8].rstrip(b"\0")
            vsize, rva, rsize, raw = struct.unpack_from("<IIII", data, at + 8)
            if name in (b".text", b".rdata", b".data"):    # .data's file part: its virtual size is 340 MiB
                size = (rsize + 0xFFF) & ~0xFFF if name == b".data" else (max(vsize, rsize) + 0xFFF) & ~0xFFF
                emu.mem_map(self.BASE + rva, size, UC_PROT_ALL)
                emu.mem_write(self.BASE + rva, bytes(data[raw:raw + min(rsize, size)]))
        for at in (self.HEAP, self.STUBS, self.STACK - 0x100000):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        emu.mem_write(self.IDENTITY, b"\x48\x8B\xC1\xC3")      # mov rax,rcx / ret: the resource is its emitter
        emu.mem_write(self.SINGLE, b"\xC3")
        emu.hook_add(UC_HOOK_CODE, self.played, begin=self.SINGLE, end=self.SINGLE)
        self.free = self.HEAP
        self.composite_vtable, self.single_vtable = self.alloc(0x40), self.alloc(0x40)
        self.quad(self.composite_vtable, self.PLAY)            # the emitter's slot 0
        self.quad(self.single_vtable, self.SINGLE)
        for vtable in (self.composite_vtable, self.single_vtable):
            self.quad(vtable + 0x38, self.IDENTITY)            # the resource's slot +38h: its emitter
        self.scene, self.proxy = self.alloc(0x300), self.alloc(0x100)
        self.singles, self.names, self.built = {}, {}, {}

    def alloc(self, size):
        at = self.free
        self.free += (size + 15) & ~15
        self.emu.mem_write(at, bytes(size))
        return at

    def quad(self, at, value):
        self.emu.mem_write(at, struct.pack("<Q", value))

    def read(self, at):
        return struct.unpack("<Q", self.emu.mem_read(at, 8))[0]

    def single(self, name):
        if name not in self.singles:
            sound = self.alloc(0x10)
            self.quad(sound, self.single_vtable)
            self.singles[name], self.names[sound] = sound, name
        return self.singles[name]

    def build(self, node):
        """A composite as 0.69d's reader leaves its emitter (0x200632580..): +8 the master index, +10h
        and +18h its items (40h each: +0 the sound, +8 start, +0Ch its most, +10h and +14h the
        window, +18h enabled, +1Ah the tag), +28h the seed."""
        if node["name"] not in self.built:
            entries = node["items"]
            at, items = self.alloc(0x30), self.alloc(0x40 * max(1, len(entries)))
            for i, entry in enumerate(entries):
                sound = self.build(entry["sound"]) if isinstance(entry["sound"], dict) else self.single(entry["sound"])
                near, far = entry["window"] or (0.0, 2000.0)
                tag = (entry["room"] or "").encode()
                self.emu.mem_write(items + 0x40 * i, struct.pack("<QIIffB", sound, entry["start"], entry["most"],
                                                                 near, far, entry["enabled"]) + b"\0" + tag + b"\0")
            self.quad(at, self.composite_vtable)
            self.emu.mem_write(at + 8, struct.pack("<H", NO_MASTER if node["master"] is None else node["master"]))
            self.quad(at + 0x10, items)
            self.quad(at + 0x18, items + 0x40 * len(entries))
            self.built[node["name"]] = at
        return self.built[node["name"]]

    def played(self, emu, *_):
        """A single sound's play (0x200636490): (this, proxy, user, start delay, end delay); a
        propagator of ours at the end of the proxy's list (+78h first, +80h last, next at +0), its
        amplitude's three factors +74h, +78h, +7Ch."""
        sound, proxy = emu.reg_read(UC_X86_REG_RCX), emu.reg_read(UC_X86_REG_RDX)
        start = emu.reg_read(UC_X86_REG_R9) & MASK
        end = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_RSP) + 0x28, 4))[0]
        propagator = self.alloc(0x80)
        emu.mem_write(propagator + 0x74, struct.pack("<3f", gain(self.names[sound]), 1.0, 1.0))
        if self.read(proxy + 0x78):
            self.quad(self.read(proxy + 0x80), propagator)
        else:
            self.quad(proxy + 0x78, propagator)
        self.quad(proxy + 0x80, propagator)
        self.layers.append((propagator, Layer(self.names[sound], start, end)))

    def play(self, tree, distance, room):
        emu = self.emu
        self.build(tree)
        for name in walk(tree):
            emu.mem_write(self.built[name] + 0x28, struct.pack("<I", seed(name)))
        emu.mem_write(self.proxy, bytes(0x100))
        emu.mem_write(self.proxy + 0x60, struct.pack("<3eH", 0.0, 0.0, 0.0, 0))        # its position, three halves
        self.quad(self.proxy + 0x98, self.scene)
        emu.mem_write(self.proxy + 0xCE, room.encode() + b"\0")                      # its room's name
        emu.mem_write(self.scene + 0x228, struct.pack("<3eH", distance, 0.0, 0.0, 0))  # the listener's
        sp = self.STACK - 0x8008
        self.quad(sp, self.DONE)
        emu.mem_write(sp + 8, bytes(0x40))                                          # the end delay, 0 (rsp+28h)
        for register, value in ((UC_X86_REG_RCX, self.built[tree["name"]]), (UC_X86_REG_RDX, self.proxy),
                                (UC_X86_REG_R8, 0), (UC_X86_REG_R9, 0), (UC_X86_REG_RSP, sp)):
            emu.reg_write(register, value)
        self.layers = []
        emu.emu_start(self.PLAY, self.DONE, count=20_000_000)
        assert emu.reg_read(UC_X86_REG_RSP) == sp + 8
        made = dict(self.layers)
        for propagator, layer in made.items():
            layer.gain, volume, fade = struct.unpack("<3f", emu.mem_read(propagator + 0x74, 12))
            assert volume == fade == 1.0
            layer.frozen = emu.mem_read(propagator + 0x55, 1)[0] != 0
            layer.master = made[self.read(propagator + 0x28)] if self.read(propagator + 0x28) else None
        return summary([layer for _, layer in self.layers])


# ---- the checks ----

# where a placed sound is, by its room, on the map of check_room_acoustics_026g's zones
ZONED = {"school_class": (1.0, 4.5, 1.0), "school_hall": (20.0, 4.5, 1.0), "default": (30.0, 0.0, 30.0)}
UNZONED = {"rudnya_outdoor": (1.0, 4.5, 1.0)}


def compare(what, got, want):
    """One line a tree; the first difference when there is one."""
    bad = [(key, got[key], want[key]) for key in got if got[key] != want[key]]
    check(not bad, f"{what} ({sum(len(g) for g in got.values())} layers in {len(got)} plays)")
    for key, g, w in bad[:1]:
        print(f"      {key}:\n      got  {g}\n      want {w}")


def nested(machine, places, tagged, who):
    for tree in trees():
        got, want = {}, {}
        for room, source in places.items():
            for distance in DISTANCES:
                got[room, distance] = machine.play(tree, source, distance)
                want[room, distance] = reference(tree, distance, room if tagged else None)
        compare(f"{who}: {tree['name']}", got, want)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("original")
    parser.add_argument("retail", nargs="?")
    parser.add_argument("--patched", help="use this prebuilt client image")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    if args.patched:
        built = open(args.patched, "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    old, new = Machine(original), Machine(bytes(built))

    print("the cook (create_resource 0x60860):")
    for machine, who in ((old, "the original"), (new, "the patched exe")):
        for tree in trees():
            machine.cook(tree)
        gun = trees()[0]
        vtable, master, tick, items = machine.cooked_as(gun)
        check(vtable == COMPOSITE_VTABLE and master == 0 and tick == seed(gun["name"]),
              f"{who}: a gun's composite built, its master layer 0 and its seed kept")
        root = machine.cooked["weapons_3rd_view"]
        check([i[:5] for i in items] == [(machine.singles["ak_close"], 0, 0, 0.0, 21.0),
                                         (machine.singles["ak_loud"], 0, 0, 0.0, 2000.0),
                                         (machine.singles["ak_shutter"], 55, 130, 0.0, 2000.0), (root, 0, 0, 0.0, 2000.0)],
              f"{who}: its items as their configs say, the fourth the room root's composite")
        check(machine.cooked_as(walk(gun)["school_hall_3rd"])[3][2][5] == 0
              and machine.cooked_as(walk(gun)["weapons_3rd_view"])[1] == NO_MASTER,
              f"{who}: a nested composite cooked alike (a disabled item, no master layer)")
        held = {}
        for node in machine.every.values():
            for entry in node["items"]:
                sound = entry["sound"]
                at = machine.cooked[sound["name"]] if isinstance(sound, dict) else machine.singles[sound]
                held[at] = held.get(at, 0) + 1
        check(all(machine.read(at + 0xD0) == 1 + count for at, count in held.items()) and not machine.deleted,
              f"{who}: each sound held once more an item of it, a composite as a single sound; nothing deleted")
    tags = [new.read(new.read(new.cooked["weapons_3rd_view"] + 0x110) + 0x18 * i + 0x15, 1)[0] for i in range(3)]
    check(tags[0] == 2 and len(set(tags)) == 3 and 0 not in tags,
          f"the patched exe: the root's items, composites themselves, keep their rooms ({tags})")

    print("the original exe (no tag read: every room of a root at once):")
    nested(old, {"anywhere": (1.0, 4.5, 1.0)}, False, "0.26g")

    print("the patched exe, a map with no zones:")
    nested(new, UNZONED, True, "patch 266")
    tree = trees()[1]
    check(new.play(tree, (1.0, 4.5, 1.0), 10.0, hud=True) == reference(tree, 10.0, "rudnya_outdoor"),
          "a hud sound's nested root: the same room")
    print("the patched exe, a map with zones:")
    check(new.insert(rooms.zones()), "the map's project inserted")
    nested(new, ZONED, True, "patch 266")

    if args.retail:
        print("retail 0.69d (composite_sound::play 0x200635F70):")
        retail = Retail(open(args.retail, "rb").read())
        for tree in trees():
            got, want = {}, {}
            for room in ("rudnya_outdoor", "school_class", "school_hall", "default", ""):
                for distance in DISTANCES:
                    got[room, distance] = retail.play(tree, distance, room)
                    want[room, distance] = reference(tree, distance, room)
            compare(f"0.69d: {tree['name']}", got, want)
    else:
        print("retail 0.69d: not given, the reference not checked against it")

    print("all checks passed" if not rooms.failed else f"{rooms.failed} check(s) FAILED")
    sys.exit(1 if rooms.failed else 0)


if __name__ == "__main__":
    main()
