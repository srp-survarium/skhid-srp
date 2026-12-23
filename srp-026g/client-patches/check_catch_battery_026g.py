#!/usr/bin/env python3
"""Run patch 270 (Catch the Artifact, mode 19; Catch the Battery until
revision 81: catch_battery.rs over crates/catch-battery-rule) in the default
build on made-up games, worlds and players (docs/notes/catch-the-battery.md,
"The exe"), and the original where the patch leaves the game's code as it was.

    python check_catch_battery_026g.py <original survarium.exe>

Requires Python `unicorn` (and the research-mode scripts' bcw.py, for a mode
config). check_research_026g.py's harness, as check_artefact_hunt_026g.py:
the built exe's sections loaded as they are, its code run as machine code,
the game's own code where the patch calls it (register_cook 0x102D10, the
gather rule's constructor 0x313970 and set_game_world_core 0x313F50, the
config's look-ups, the field writers) and the game's own callers of every
slot of ours: the gather cook's results 0x2F2880 (slot 9 at 0x2F28B3, slot 20
at 0x2F29FB, the two lohooks at its reads of the project), its containers'
callback (slot 10 at 0x2F308B), the core's loops over its rules (slot 11
0x2D3B44, slot 13 0x2D5934, slot 15 0x2D2661, slot 16 0x2D2B42), the tick
list's runner (0x2D1D20) and apply_new_input's entry 0x2D86E0 (patch 78's
carry.input: the take and the Drop key). Each slot's entry keeps the return
address it was called with, so a case proves the call site.

Intercepted: the allocator (0xE4F90), GetCurrentThreadId, a buffer's resize
(0x7AB30), the statistics' listener (0x2F5D40), the hud's message (0x2375C0),
the movie's Invoke (0x511600), the translator (0x1FF0F0), the rule's items'
push_back when it grows (0x2F31F0: a bigger room, the value appended with its
reference, as its fast path does), set_unmanaged_resource (0xF0080) and
finish_query_impl (0xF0D00), and the presentation's query (0xE5B60) and
renderer calls (0x21CD0, 0x21F40, 0x22280, 0x22660, 0x229D0, 0x22B30), kept
with their arguments; and where a hooked
function goes on into the game past the site (query_base_resources 0x1EC176,
the event manager's on_event 0x334AC0, update_minimap_players' compare
0x23950B, on_deactivate 0x1F9525, update_player_icons 0x23AA16,
apply_new_input 0x2D86E6). The gather cook's batteries are made-up objects
whose vtable's insert (+9Ch), remove (+A0h), serialize (+58h) and
deserialize (+5Ch) are answered here: the patch must never call them (its
artefacts are its rule's own). What each case checks is printed.
"""
import os
import struct
import sys

from unicorn import UcError, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EBX, UC_X86_REG_EDX, UC_X86_REG_ESP, \
    UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # the arena below needs a span hook's bytes
import patch_026g as base
import check_research_026g as research
from check_ragdoll_026g import DEATH_QUERIES, METRO_ASSET_QUERIES, METRO_SOUND_QUERIES

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "scripts", "research-mode"))
import bcw  # noqa: E402

ARENA = base.arena()
SYMBOLS = {name: va for name, va in ARENA.symbols.items() if name.startswith("catch_battery")}
CLASS, HUNT_CLASS = 482, 481
STOP, STACK, CORE, CONFIG = research.STOP, research.STACK, research.CORE, research.CONFIG
COOKS, EVENTS_AT, LISTENER = research.COOKS, research.EVENTS_AT, research.LISTENER
TIME, TIME_STATE = 0x18FC0, 0x18FE4
# where a hooked function goes on into the game after our site's replay
QUERY_ON, MINIMAP_ON, MINIMAP_SHOWN, DEACTIVATE_ON, ICONS_ON = 0x1EC176, 0x23950B, 0x23951B, 0x1F9525, 0x23AA16
INPUT_ON = 0x2D86E6
AFTER_MOVE_ON = 0x1F7C41                         # game_world::tick after the move, past our site
# the game's functions the presentation calls: answered here, each call kept
QUERY_ONE, ADD_MODEL, REMOVE_MODEL, UPDATE_MODEL = 0xE5B60, 0x21CD0, 0x21F40, 0x22280
PLAY_PARTICLE, REMOVE_PARTICLE, MOVE_PARTICLE = 0x22660, 0x229D0, 0x22B30
CLEANUPS = {ADD_MODEL: 16, REMOVE_MODEL: 8, UPDATE_MODEL: 16, PLAY_PARTICLE: 28, REMOVE_PARTICLE: 12,
            MOVE_PARTICLE: 20}
IN_SCENE = 0x10D                                 # a model instance's in-scene byte
MANAGER_EVENT = 0x334AC0                         # the battery event manager's on_event (0x2F55E1's call)
# the gather cook: its results (slot 11 of its vtable), the containers' callback's finish, the game's own
RESULTS, FINISH_FROM, FINISH_DONE, GATHER_COOK = 0x2F2880, 0x2F3082, 0x2F30F3, 0x2261B9C
SPAWNERS_SITE, SPAWNERS_NEXT, CONTAINERS_SITE, CONTAINERS_NEXT = 0x2F2900, 0x2F2914, 0x2F2AD9, 0x2F2ADF
PUSH_BACK, SET_RESOURCE, FINISH_QUERY, TRANSLATE = 0x2F31F0, 0xF0080, 0xF0D00, 0x1FF0F0
UNMANAGED_ALLOCATOR, TDM_RESOLVER = 0x21E76C8, 0xA06D10
STATISTICS_SITE, BRING_SITE, BRING_ON, WELCOME_SITE, WELCOME_ON = 0x2F5570, 0x237866, 0x23787A, 0x23B36A, 0x23B371
# the rule object (fields_026g.tsv's survarium::ctb_rule)
R_RESOLVER, R_TYPE, R_ITEMS, R_SEED, R_CORE, R_GAME, R_TICK, R_SIZE = 0x108, 0x10C, 0x110, 0x140, 0x158, 0x168, \
    0x170, 0x188
R_REFS = 0xD0
# a battery (survarium::victory_item_core): its resource is it + 60h
B_CORE, B_ID, B_RULE, B_ORDER = 0x4, 0xC, 0x2AC, 0x2C0
REGISTRY = 0x18B4C                               # the core's registry of world objects (begin, end, capacity)
START, SECONDS_TO_WIN, RETURN_MS = 30000, 120, 60000
SPAWNERS = [(0.0, 0.5, 0.0), (100.0, 0.5, 0.0), (200.0, 0.5, 50.0), (300.0, 0.5, -50.0)]
DROP_LIFT = 0.13
WELCOME = "Hold an artifact for %1$s to win"
USE, DROP = 1 << 21, 1 << 22


def config_bytes():
    """Mode 19's config as the generator makes it: its parameters, Artifact
    Hunt's artefact and the map's places."""
    return bcw.dump({"mode": {
        "parameters": {"match_time": 900, "wait_time": 5, "countdown_time": 20, "wait_player_percent": 0.6,
                       "respawn_time": 5, "seconds_to_win": SECONDS_TO_WIN, "victory_items_count": 3,
                       "players_per_battery": 6, "return_after_s": RETURN_MS // 1000},
        "catch_battery": {
            "item": {"model": "item/artefacts/artefact_shining_forest", "particle_idle": "fx/artifacts/wood_shain_idle",
                     "carrier_particle": "fx/artifacts/human_wood_shine",
                     "carrier_particle_fp": "fx/artifacts/human_wood_shine_fp",
                     "usable_radius": 0.3, "drop_lift": DROP_LIFT},
            "spawners": [{"position": p} for p in SPAWNERS]},
        "rules": [93, 91, CLASS, 94], "mode": 19}})


class Run(research.Run):
    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(CORE - 0x1000, 0x1000)              # the pvp_match below its core (+1F8h)
        emu.mem_map(STACK - 0x40000, 0x40000)          # other handlers' frames below the span's stack
        # QueryPerformanceCounter and -Frequency: 1 to the out-pointer
        clock = self.allocate(0x40)
        for n, iat in enumerate((0x870158, 0x870150)):
            self.word(iat, clock + 0x20 * n)
            emu.mem_write(clock + 0x20 * n, bytes.fromhex("8b442404c70001000000c7400400000000b801000000c20400"))
        # the patches' log: GetCurrentProcessId, CreateFileA, WriteFile, CloseHandle; GetEnvironmentVariableA unset
        files = self.allocate(0x50)
        for n, (iat, code) in enumerate(((0x8701B8, "b82a000000c3"), (0x870048, "b844000000c21c00"),
                                         (0x870108, "b801000000c21400"), (0x870040, "b801000000c20400"),
                                         (0x8701B4, "31c0c20c00"))):
            self.word(iat, files + 0x10 * n)
            emu.mem_write(files + 0x10 * n, bytes.fromhex(code))
        for address in (QUERY_ON, MANAGER_EVENT, MINIMAP_ON, DEACTIVATE_ON, ICONS_ON, INPUT_ON, AFTER_MOVE_ON):
            emu.hook_add(UC_HOOK_CODE, self.past, begin=address, end=address)
        self.drawn, self.queries = [], []
        for address in (QUERY_ONE, ADD_MODEL, REMOVE_MODEL, UPDATE_MODEL, PLAY_PARTICLE, REMOVE_PARTICLE,
                        MOVE_PARTICLE):
            emu.hook_add(UC_HOOK_CODE, self.present, begin=address, end=address)
        for address in (PUSH_BACK, SET_RESOURCE, FINISH_QUERY, TRANSLATE):
            emu.hook_add(UC_HOOK_CODE, self.answer, begin=address, end=address)
        self.kept, self.battery_calls, self.reached, self.gfx = [], [], [], []
        # the batteries' methods: one address each, kept if ever called
        self.methods = self.allocate(0x10)
        self.emu.mem_write(self.methods, b"\xCC" * 0x10)
        emu.hook_add(UC_HOOK_CODE, self.battery, begin=self.methods, end=self.methods + 3)
        self.batteries = []

    def intercept(self, emu, address, size, user):
        # the constructor's call goes on into our hook at 0x1EC170, the icons' update into the hud's
        if address in (research.CTOR_CALL, research.PLAYER_ICONS):
            return
        if address == research.INVOKE:
            sp = emu.reg_read(UC_X86_REG_ESP)
            args, count = self.read(sp + 0xC), self.read(sp + 0x10)
            values = []
            for i in range(count):
                at = args + 0x18 * i
                kind = self.read(at + 4) & 0x3F
                values.append(struct.unpack("<d", emu.mem_read(at + 8, 8))[0] if kind == 5
                              else self.string(self.read(at + 8)) if kind == 6 else self.read(at + 8))
            self.gfx.append((self.string(self.read(sp + 4)), values))
            self.ret(1, 0x10)
            return
        super().intercept(emu, address, size, user)

    def present(self, emu, address, size, user):
        """The renderer's and the resources' calls of the presentation: kept, each its own ret."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 * n)
        if address == QUERY_ONE:
            requests, count = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ECX)
            self.queries.append([(self.string(self.read(requests + 8 * i)), self.read(requests + 8 * i + 4))
                                 for i in range(count)])
            self.ret(0, 0)
            return
        if address in (ADD_MODEL, UPDATE_MODEL):
            reference = emu.reg_read(UC_X86_REG_EAX)
            emu.mem_write(self.read(reference) + IN_SCENE, b"\x01")
            self.drawn.append(("model+", reference))
        elif address == REMOVE_MODEL:
            reference = emu.reg_read(UC_X86_REG_EAX)
            emu.mem_write(self.read(reference) + IN_SCENE, b"\x00")
            self.drawn.append(("model-", reference))
        elif address == PLAY_PARTICLE:
            # the particle, the matrix's translation and the two attachment slots' values: the
            # animated object and the skeleton model instance
            at = struct.unpack("<3f", emu.mem_read(arg(4) + 48, 12))
            self.drawn.append(("particle+", arg(3), at, self.read(arg(6)), self.read(arg(7))))
        elif address == REMOVE_PARTICLE:
            self.drawn.append(("particle-", self.read(arg(3))))
        elif address == MOVE_PARTICLE:
            at = struct.unpack("<3f", emu.mem_read(arg(4) + 48, 12))
            self.drawn.append(("particle~", self.read(arg(3)), at))
        self.ret(0, CLEANUPS[address])

    def past(self, emu, address, size, user):
        self.stopped = ("past", address)
        emu.emu_stop()

    def answer(self, emu, address, size, user):
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 * n)
        if address == PUSH_BACK:
            # (vector, where, &value), ret 0Ch: the value at the end, a bigger room
            vector, value = arg(1), self.read(arg(3))
            begin, end = self.read(vector), self.read(vector + 4)
            room = self.allocate(end - begin + 0x40)
            emu.mem_write(room, bytes(emu.mem_read(begin, end - begin)) if end > begin else b"")
            self.word(room + end - begin, value)
            self.word(value + 0x130, self.read(value + 0x130) + 1)
            self.word(vector, room)
            self.word(vector + 4, room + end - begin + 4)
            self.word(vector + 0xC, room + end - begin + 0x40)
            self.ret(0, 0xC)
        elif address == SET_RESOURCE:
            rule = arg(1)
            self.kept.append(("set_unmanaged_resource", emu.reg_read(UC_X86_REG_EDX), rule, arg(2), arg(3)))
            self.ret(0, 0xC)
        elif address == FINISH_QUERY:
            query = arg(1)
            self.kept.append(("finish_query", query, arg(2), arg(3), arg(4)))
            self.ret(0, 0x10)
        elif address == TRANSLATE:
            key = self.string(arg(1))
            text = WELCOME if key == "st_start_match_welcome_message_19" else key
            emu.mem_write(arg(2), text.encode() + b"\0")
            self.ret(0, 8)

    def battery(self, emu, address, size, user):
        """A battery's own method: never the patch's (kept, and the run stopped)."""
        self.battery_calls.append(address - self.methods)
        emu.emu_stop()

    def make_battery(self):
        """A battery: its vtable's four methods ours, the rest none."""
        battery, methods = self.allocate(0x400), self.allocate(0x100)
        self.word(battery, methods)
        for slot, which in ((0x9C, 0), (0xA0, 1), (0x58, 2), (0x5C, 3)):
            self.word(methods + slot, self.methods + which)
        self.word(battery + 0x130, 1)                    # the query's result's reference
        self.batteries.append(battery)
        return battery

    def watch(self, address, slot):
        """Keep each call of our slot's entry: (slot, return address, its first two arguments)."""
        def keep(emu, at, size, user):
            sp = emu.reg_read(UC_X86_REG_ESP)
            self.reached.append((slot, self.read(sp), self.read(sp + 4), self.read(sp + 8)))
        self.emu.hook_add(UC_HOOK_CODE, keep, begin=address, end=address)

    def came(self, slot):
        return [r[1:] for r in self.reached if r[0] == slot]


def regs(run):
    return {name: run.emu.reg_read(reg) for name, reg in (
        ("eax", UC_X86_REG_EAX), ("ecx", UC_X86_REG_ECX), ("edx", UC_X86_REG_EDX), ("ebx", UC_X86_REG_EBX),
        ("esp", UC_X86_REG_ESP), ("ebp", UC_X86_REG_EBP), ("esi", UC_X86_REG_ESI), ("edi", UC_X86_REG_EDI),
        ("eip", UC_X86_REG_EIP))}


def mm(metres):
    """A position of the game's in whole mm, as the rule keeps it (towards zero)."""
    return tuple(int(struct.unpack("<f", struct.pack("<f", v * 1000.0))[0]) for v in
                 (struct.unpack("<f", struct.pack("<f", m))[0] for m in metres))



def dropped(feet):
    """Where an artefact let go of over `feet` lies, as the rule puts it: the
    ground's whole mm, drop_lift's whole mm higher."""
    x, y, z = mm(feet)
    return (x, y + mm((0.0, DROP_LIFT, 0.0))[1], z)


def decoded(blob):
    """The rule's bytes (catch_battery_rule::wire): each artefact in play
    ("lying", (x, y, z) mm, since) or ("carried", place), the held times,
    m_size."""
    count, at, artefacts = blob[0], 1, []
    for _ in range(count):
        kind = blob[at]
        if kind == 0:
            x, y, z, since = struct.unpack_from("<iiiI", blob, at + 1)
            artefacts.append(("lying", (x, y, z), since))
            at += 17
        else:
            artefacts.append(("carried", blob[at + 1]))
            at += 2
    held = list(struct.unpack_from("<20I", blob, at))
    return {"artefacts": artefacts, "held": held, "size": struct.unpack_from("<H", blob, len(blob) - 2)[0],
            "length": at + 80 + 2}


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    run, old = Run(bytes(built)), Run(original)
    results = []

    def check(what, ok, detail=""):
        results.append(ok)
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    for r in (run, old):
        table = r.allocate(0x206 * 4)
        r.word(COOKS, table)
        r.word(COOKS + 4, table + 0x206 * 4)
        r.word(0x1F1D9C4, r.allocate(0x100))           # the game's allocator (set before any cook)
        r.emu.mem_write(CONFIG, research.loaded(config_bytes(), CONFIG))

    # 1. The game's constructor (Research's registration tail-jumps to
    # query_base_resources): the cook at 482, after Artifact Hunt's 481.
    table = run.read(COOKS)
    game = run.allocate(0x100)
    run.call(0x1E9B4C, regs={UC_X86_REG_EBX: game}, until=STOP)
    cook = run.read(table + 4 * CLASS)
    check("the constructor registers the cook at class 482 after Artifact Hunt's 481 and Research's, as the "
          "game's rule cooks ({vtable, class, -1, thread, 8, the game}); query_base_resources goes on",
          run.stopped == ("past", QUERY_ON) and cook != 0 and run.read(cook) == SYMBOLS["catch_battery_cook_vtable"] + 4
          and run.read(cook + 8) == CLASS and run.read(cook + 0x10) == 0xFFFFFFFF and run.read(cook + 0x14) == 0x77
          and run.read(cook + 0x18) == 8 and run.read(cook + 0x20) == game
          and run.read(table + 4 * HUNT_CLASS) != 0 and run.read(table + 4 * base.RESEARCH_CLASS) != 0,
          f"stopped {run.stopped}, cook {cook:#x}")
    run.word(table + 4 * CLASS, 0)
    run.call(0x1E9B4C, regs={UC_X86_REG_EBX: game}, until=STOP)
    check("a second construction registers nothing", run.read(table + 4 * CLASS) == 0)
    run.word(table + 4 * CLASS, cook)
    taken = Run(bytes(built))
    other = taken.allocate(0x206 * 4)
    taken.word(COOKS, other)
    taken.word(COOKS + 4, other + 0x206 * 4)
    taken.word(other + 4 * CLASS, 0x12345678)
    taken.call(0x1E9B4C, regs={UC_X86_REG_EBX: game}, until=STOP)
    check("a taken class is left to its cook", taken.read(other + 4 * CLASS) == 0x12345678
          and taken.stopped == ("past", QUERY_ON))
    del taken

    for slot in (9, 10):
        run.watch(research.vtable(run, cook, slot), ("cook", slot))
    rule_methods = SYMBOLS["catch_battery_rule_vtable"] + 4
    for slot in (11, 13, 15, 16, 20):
        run.watch(run.read(rule_methods + 4 * slot), ("rule", slot))

    # 2. The gather cook's results (0x2F2880, its vtable's slot 11) with our
    # cook: the project and three batteries came; the project's config is
    # unreadable here (a read of it faults), as no key of it is ours.
    query, options = run.allocate(0x10), run.allocate(0x60000)
    run.word(options + 0x577B0, 7)                       # the match's seed
    run.word(query, options)
    run.word(query + 0xC, CONFIG)
    answer, own_query, project = run.allocate(0x40C + 3 * 0x2E0), run.allocate(0x100), run.allocate(0x200)
    run.word(answer + 0x20, own_query)
    run.word(answer + 0x38, 4)                           # the project and three batteries
    run.word(answer + 0x12C, project + 0x38)             # the project's resource (its object + 38h)
    run.word(project + 0x108, 1)
    run.word(project + 0x17C, 0)                         # its config: none to read
    batteries = [run.make_battery() for _ in range(3)]
    for i, battery in enumerate(batteries):
        run.word(answer + 0x40C + 0x2E0 * i, battery + 0x60)
    _, cleanup = run.call(RESULTS, args=(answer, query), regs={UC_X86_REG_ECX: cook})
    created = run.came(("cook", 9))
    rule = run.read(batteries[0] + B_RULE) or None       # the rule the results gave the batteries
    begin, end = (run.read(rule + R_ITEMS), run.read(rule + R_ITEMS + 4)) if rule else (0, 0)
    items = [run.read(begin + 4 * i) for i in range((end - begin) // 4)]
    check("driven: slot 9 through the gather cook's results 0x2F28B3: the query passed, the config's item and "
          "places read, a rule of type 7 made with our vtable, tdm's link resolver, the match's seed and the "
          "cook's game", [c[:2] for c in created] == [(0x2F28B5, query)]
          and rule is not None and run.read(rule) == rule_methods and run.read(rule + R_RESOLVER) == TDM_RESOLVER
          and run.read(rule + R_TYPE) == 7 and run.read(rule + R_SEED) == 7 and run.read(rule + R_GAME) == game
          and run.read(rule + R_CORE) == 0 and run.read(rule + R_TICK + 0x14, 1) == 0,
          f"reached {[(hex(a), hex(b)) for a, b, _ in created]}, rule {rule and hex(rule)}")
    chosen = run.came(("rule", 20))
    check("driven: slot 20 through the gather cook's results 0x2F29FB: called with the batteries' count (3), "
          "nothing chosen (no spawners read)", [c[:2] for c in chosen] == [(0x2F29FD, 3)]
          and run.read(rule + 0x148) == 0 and run.read(rule + 0x14C) == 0, str([tuple(map(hex, c)) for c in chosen]))
    check("the results' own loop takes the three batteries into the rule's items, each knowing its rule and "
          "keeping the rule's reference", items == batteries
          and all(run.read(b + B_RULE) == rule and run.read(b + 0x130) == 2 for b in batteries),
          f"items {[hex(i) for i in items]}, refs {[run.read(b + 0x130) for b in batteries]}")
    ours = list(run.kept)
    check("the containers' site finishes our query as the containers' callback does: the rule the query's "
          "resource (the image's allocator, our size, one reference), success (3, 1, 0)",
          ours == [("set_unmanaged_resource", own_query, rule, UNMANAGED_ALLOCATOR, R_SIZE),
                   ("finish_query", own_query, 3, 1, 0)] and run.read(rule + R_REFS) == 1,
          f"{ours}, refs {run.read(rule + R_REFS)}")
    check("the results return to their caller (ret 8) with the project's reference let go, no project key read",
          run.emu.reg_read(UC_X86_REG_EIP) == STOP and cleanup == 8 and run.read(project + 0x108) == 1,
          f"cleanup {cleanup}, project refs {run.read(project + 0x108)}")

    # 2b. The game's own gather cook at the two sites goes on as in the
    # original: each site's replayed instructions, the same registers after.
    def site_of(r, start, until, frame_cook):
        frame = STACK + 0x7000
        r.word(frame - 0x40, frame_cook)
        holder, config = r.allocate(0x200), r.allocate(0x200)
        r.word(frame - 0x10, holder)
        r.word(holder + 0x17C, config)
        r.word(config + 0x108, 0x5A5A0000)
        eip, moved = r.span(start, until, {UC_X86_REG_EBP: frame, UC_X86_REG_EAX: 0x1234, UC_X86_REG_EDI: 0},
                            [0x11, 0x22, 0x33])
        out = regs(r)
        return eip, moved, out["eax"], out["edx"] - holder, out["edi"], r.read(out["esp"]), r.stopped
    for name, start, until in (("spawners", SPAWNERS_SITE, SPAWNERS_NEXT), ("containers", CONTAINERS_SITE,
                                                                           CONTAINERS_NEXT)):
        mine, theirs = site_of(run, start, until, GATHER_COOK), site_of(old, start, until, GATHER_COOK)
        check(f"the game's gather cook at the {name}' site ({start:#x}) goes on as the original's",
              mine == theirs and mine[0] == until, f"{mine} against {theirs}")

    # 3. Slot 10 through the containers' callback's finish (0x2F3082..): the
    # cook's size, the rule the query's resource as ours made it.
    run.kept = []
    run.word(rule + R_REFS, 0)
    frame = STACK + 0x7000
    run.word(frame + 0x10, rule)
    stack = [0] * 6 + [cook, own_query] + [0] * 4
    eip, moved = run.span(FINISH_FROM, FINISH_DONE, {UC_X86_REG_EBP: frame}, stack)
    sized = run.came(("cook", 10))
    check("driven: slot 10, the rule's size, through the gather cook's finish 0x2F308B: 188h, and that finish "
          "makes the query what our site made it",
          [s[0] for s in sized] == [0x2F308D] and eip == FINISH_DONE and moved == 0
          and run.kept == ours and run.read(rule + R_REFS) == 1, f"{[hex(s[0]) for s in sized]}, {run.kept}")
    run.word(rule + R_REFS, 1)

    # 4. The world: twenty places in play, the time rule's delegate first.
    players, statistics = research.world(run)
    for place, player in enumerate(players):
        run.emu.mem_write(player + 0x114, bytes([place, 0]))     # its place, kit 0
        run.word(player + 0x120, CORE)                            # its world core
        run.word(player + 0x350, 0)                               # no physics world: no level ray
    run.word(statistics + LISTENER, 1)
    engine, client_game = run.allocate(0x400), run.allocate(0x6000)
    run.word(0x1F1D310, engine)
    run.word(engine + 0x2D0, client_game)
    game_world = client_game + 0x18
    run.word(game_world + 0x4D4C, CORE - 0x1F8)
    run.word(game_world + 0x9C, client_game)
    registry = run.allocate(0x400)
    run.word(CORE + REGISTRY, registry)
    run.word(CORE + REGISTRY + 4, registry)
    run.word(CORE + REGISTRY + 8, registry + 0x400)
    time_rule = run.allocate(0x200)
    stubs, methods = run.allocate(0x10), run.allocate(0x60)
    run.emu.mem_write(stubs, b"\xC2\x0C\x00")
    for slot in range(21):
        run.word(methods + 4 * slot, stubs)
    run.word(time_rule, methods)
    run.word(time_rule + R_TYPE, 2)
    run.word(time_rule + 0x148, 2)                       # pregame
    run.word(time_rule + 0x12C, 0xFFFFFFFF)
    run.word(time_rule + 0x138, 900000)
    first = run.allocate(0x18)
    run.word(first, time_rule)
    run.word(first + 4, stubs)
    run.emu.mem_write(first + 0x14, b"\x01")
    run.word(CORE + research.TICK_LIST, 1)
    run.word(CORE + research.TICK_LIST + 4, first)
    run.word(CORE + research.TICK_LIST + 8, first)
    rules = run.allocate(8)

    def only_ours():
        run.word(rules, rule)
        run.word(CORE + research.RULES, rules)
        run.word(CORE + research.RULES + 4, rules + 4)

    def both():
        run.word(rules, time_rule)
        run.word(rules + 4, rule)
        run.word(CORE + research.RULES, rules)
        run.word(CORE + research.RULES + 4, rules + 8)

    # 5. Slot 11 through the core's loop (0x2D3B2B..0x2D3B51): the native
    # registration of the batteries, then our tick at the list's end.
    only_ours()
    counter = run.read(CORE + 0x18FB0)
    order = run.read(counter)
    eip, moved = run.span(0x2D3B2B, 0x2D3B51, {UC_X86_REG_EBP: CORE})
    tick = rule + R_TICK
    registered = [run.read(registry + 4 * i) for i in range((run.read(CORE + REGISTRY + 4) - registry) // 4)]
    check("driven: slot 11 through the world's loop 0x2D3B44: the core given (the return 0x2D3B4A), the "
          "cook's batteries registered by the native set_game_world_core (ids 0..2, the world's order counter "
          "7..9), as the world check's registry has them",
          [c[:2] for c in run.came(("rule", 11))] == [(0x2D3B4A, CORE)] and eip == 0x2D3B51 and moved == 0
          and run.read(rule + R_CORE) == CORE and registered == batteries
          and [run.read(b + B_ID, 1) for b in batteries] == [0, 1, 2]
          and all(run.read(b + B_CORE) == CORE for b in batteries)
          and [run.read(b + B_ORDER) for b in batteries] == [order, order + 1, order + 2],
          f"esp moved {moved}, registered {[hex(r) for r in registered]}")
    check("... then the tick a delegate after the time rule's, in the counter's next order, enabled",
          run.read(CORE + research.TICK_LIST) == 2 and run.read(CORE + research.TICK_LIST + 8) == tick
          and run.read(first + 0xC) == tick and run.read(tick + 8) == first and run.read(tick) == rule
          and run.read(tick + 4) == SYMBOLS["catch_battery_on_tick"] and run.read(tick + 0x10) == order + 3
          and run.read(tick + 0x14, 1) == 1 and run.read(counter) == order + 4)

    # 6. Slot 13 through the rules loop (0x2D5917..0x2D5941): no battery in
    # the world (the native one inserts one at each spawner).
    match = run.allocate(0x191C0)
    run.word(match + 0x108, rules)
    run.word(match + 0x10C, rules + 4)
    run.word(match + 0x191B4, 0x4321)
    run.battery_calls = []
    eip, moved = run.span(0x2D5917, 0x2D5941, {UC_X86_REG_EBX: match})
    check("driven: slot 13 through the rules loop 0x2D5934: the match's time passed, no battery inserted, the "
          "loop goes on", [c[:2] for c in run.came(("rule", 13))] == [(0x2D593A, 0x4321)] and eip == 0x2D5941
          and moved == 0 and run.battery_calls == [], f"{run.battery_calls}, esp moved {moved}")

    # 7. Slot 15 through the snapshot's rules loop: the state before the start.
    snapshot = research.FAKE
    writer, buffer = snapshot + 0xB7EF0, run.allocate(0x10)

    def serialized():
        only_ours()
        run.emu.mem_write(writer, bytes(0x20))
        run.word(writer + 0x14, buffer)
        run.word(buffer + 4, run.allocate(0x200))
        run.word(buffer + 8, 0x200)
        run.word(buffer + 0xC, 0)
        eip, moved = run.span(0x2D2661, 0x2D2688, {UC_X86_REG_EBP: CORE, UC_X86_REG_ESI: snapshot})
        both()
        return eip, moved, bytes(run.emu.mem_read(run.read(buffer + 4), run.read(buffer + 0xC)))
    before = len(run.came(("rule", 15)))
    eip, moved, idle = serialized()
    got = decoded(idle)
    check("driven: slot 15 through the snapshot's rules loop 0x2D2661: before the start 83 bytes, no artefact "
          "in play, m_size the bytes before it", [c[:2] for c in run.came(("rule", 15))[before:]] == [(0x2D2681, writer)]
          and eip == 0x2D2688 and moved == 0 and len(idle) == 83 and got["artefacts"] == []
          and got["size"] == 81 and not any(got["held"]), f"esp moved {moved}, {idle.hex()}")

    def state():
        return decoded(serialized()[2])

    def step(now, dt=50):
        run.word(CORE + TIME, now)
        run.call(0x2D1D20, args=(CORE + research.TICK_LIST, dt, now, 1))

    # 8. Ticks through the list's runner: nothing before play; at the first
    # step in play the wanted artefacts (20 places, 6 an artefact: 3) each at a
    # place of its own, the battery objects untouched.
    both()
    now = START - 1000
    step(now)
    check("a tick before play puts no artefact", state()["artefacts"] == [] and run.battery_calls == [])
    run.word(time_rule + 0x148, 3)
    run.word(time_rule + 0x12C, START)
    run.word(CORE + TIME_STATE, 3)
    now = START + 50
    step(now)
    spots = [mm(p) for p in SPAWNERS]
    got = state()
    lying = got["artefacts"]
    check("the first tick in play puts the three artefacts, each lying still at a place of its own (the "
          "config's position, mm), its clock the step's; no battery object called",
          len(lying) == 3 and all(a[0] == "lying" and a[1] in spots and a[2] == now for a in lying)
          and len({a[1] for a in lying}) == 3 and run.battery_calls == [], str(got["artefacts"]))
    placed = {n: spots.index(a[1]) for n, a in enumerate(lying)}

    # 9. Place 3 takes artefact 0 with the use key through apply_new_input's
    # entry (patch 78's carry.input), looking at it from 1.5 m; then 10 s
    # held, one score event 20 counted and told.
    def look(player, eye, forward):
        matrix = [1.0, 0, 0, 0, 0, 1.0, 0, 0, *forward, 0, *eye, 1.0]
        run.emu.mem_write(player + 0x44C, struct.pack("<16f", *matrix))
        run.emu.mem_write(player + 0x43C, struct.pack("<3f", eye[0], eye[1] - 1.5, eye[2]))

    def press(player, actions, time):
        packet = run.allocate(8)
        run.word(packet, 0)
        run.word(packet + 4, actions)
        run.stopped = None
        run.call(0x2D86E0, args=(time, packet), regs={UC_X86_REG_ECX: player}, until=STOP)
        return run.stopped

    carrier = players[3]

    def look_at(player, spot):
        x, y, z = SPAWNERS[spot]
        look(player, (x - 1.5, y + 1.0, z), (1.5 / 1.8028, -1.0 / 1.8028, 0.0))
    look_at(carrier, placed[0])
    look(players[4], (5000.0, 1.5, 5000.0), (1.0, 0.0, 0.0))
    stopped = press(players[4], USE, now)
    check("the use key with the view on no artefact: nothing taken, the input goes on into the game",
          [a[0] for a in state()["artefacts"]] == ["lying"] * 3 and stopped == ("past", INPUT_ON), str(stopped))
    stopped = press(carrier, USE, now)
    got = state()
    check("the use key's press on a lying artefact within 2 m along the view: place 3 carries artefact 0, the "
          "others lie; the input goes on into the game (patch 78's site)",
          got["artefacts"][0] == ("carried", 3) and [a[0] for a in got["artefacts"][1:]] == ["lying"] * 2
          and stopped == ("past", INPUT_ON), f"{got['artefacts']}, {stopped}")
    press(carrier, 0, now)
    look_at(carrier, placed[2])
    press(carrier, USE, now)
    look_at(players[5], placed[1])
    press(players[5], USE, now)
    got = state()
    check("one at a time: a carrier's press on another lying artefact takes nothing; artefact 1 is place 5's",
          got["artefacts"][0] == ("carried", 3) and got["artefacts"][1] == ("carried", 5)
          and got["artefacts"][2][0] == "lying", str(got["artefacts"]))
    # Place 5 lets it go (the Drop key): it lies over the ground under his feet (no physics world here: his feet).
    feet = struct.unpack("<3f", run.emu.mem_read(players[5] + 0x43C, 12))
    press(players[5], 0, now)
    press(players[5], DROP, now + 10)
    got = state()
    check("the Drop key lets the carried artefact go: it lies drop_lift over the ground under him, its clock "
          "the input's time", got["artefacts"][1] == ("lying", dropped(feet), now + 10),
          f"{got['artefacts'][1]} against {feet}")

    # 9b. The carriers' glows, drawn by this game after the move (game_world::tick's site): the
    # assets asked set by set at the first frames, then place 3's glow played at his transform on
    # his hit model (+498h) and model (+F290h), as the effects' presenter plays one on a player
    # (play_effect 0x2AC290): its emitters are body-shaped, and without his bones every one starts
    # at his feet. The lying artefacts' idle particles on no body.
    renderer, scene_renderer = run.allocate(0x200100), run.allocate(0x100)
    run.word(client_game + 0x5360, renderer)
    run.word(renderer + 0x200064, scene_renderer)
    hit_model, body_model = 0x0BAD0498, 0x0BADF290
    run.word(carrier + 0x498, hit_model)
    run.word(carrier + 0xF290, body_model)

    def frame():
        run.drawn = []
        run.span(0x1F7C3C, AFTER_MOVE_ON, {UC_X86_REG_EBX: game_world}, [0] * 8)
        return run.drawn
    sets = []
    run.queries = []
    frame()
    for number in range(3):
        # the item's sets: all but what any match asks for
        asked = [q for q in run.queries if q not in DEATH_QUERIES + METRO_ASSET_QUERIES + METRO_SOUND_QUERIES]
        count = 4 if number == 0 else 3
        check(f"the assets' set {number + 1} asked (the model, the idle particle and the glow"
              + (", the first-person glow too), at the first frame" if number == 0 else "), as the last one came"),
              [len(q) for q in asked] == [count], str(run.queries))
        run.queries = []
        answer = run.allocate(0x12C + count * 0x2E0)
        run.word(answer + 0x38, count)
        model, particles = run.allocate(0x200), [run.allocate(0x100) for _ in range(count - 1)]
        run.word(model + 0x108, run.allocate(0x200))
        for i, resource in enumerate([model] + particles):
            run.word(answer + 0x12C + 0x2E0 * i, resource)
        run.call(SYMBOLS["catch_battery_on_loaded"], args=(answer, 3))
        sets.append(particles)
    drawn = frame()
    carrier_feet = struct.unpack("<3f", run.emu.mem_read(carrier + 0x43C, 12))
    glows = [d[1:] for d in drawn if d[0] == "particle+" and d[1] == sets[0][1]]
    idles = [d for d in drawn if d[0] == "particle+" and d[1] in (sets[1][0], sets[2][0])]
    check("the carrier's glow played at his transform on his hit model and model, so its body-shaped emitters "
          "follow his bones (each game draws it itself, never in the simulation)",
          glows == [(sets[0][1], carrier_feet, hit_model, body_model)], str(drawn))
    check("the lying artefacts' idle particles played on no body", len(idles) == 2
          and all(d[3:] == (0, 0) for d in idles), str(idles))
    check("the next frame moves the glow with him, nothing played again",
          [d[1] for d in frame() if d[0] in ("particle+", "particle~")] == [sets[0][1]])

    run.battery_calls, run.notified = [], []
    for _ in range(20):
        now += 500
        step(now, 500)
    got = state()
    put = run.read(statistics + EVENTS_AT + 0x1F8 * 3 + 20 * 6, 2)
    check("driven: the tick (dt, time) through the list's runner: the carrier's 10 s held, one put (event 20) "
          "counted for him and told the scoreboard", got["held"][3] == 10000
          and sum(got["held"]) == 10000 and put == 1 and run.notified == [(statistics + LISTENER, 3, 20, 1)]
          and run.battery_calls == [], f"held {got['held'][3]}, put {put}, {run.notified}")

    # 10. A lying artefact returns 60 s after its clock, at another place.
    returned = {}
    while now < START + 50 + RETURN_MS:
        now += 500
        step(now, 500)
    got = state()
    two = got["artefacts"][2]
    check("60 s after it was put the untouched artefact 2 lies at another place, the dropped one (its clock "
          "the drop's) still where it fell; the carried one stays (and its carrier's held time goes on: 60 s, six "
          "puts)", two[0] == "lying" and two[1] in spots and spots.index(two[1]) != placed[2]
          and two[2] >= START + 50 + RETURN_MS - 500
          and got["artefacts"][1] == ("lying", dropped(feet), START + 50 + 10)
          and got["artefacts"][0] == ("carried", 3) and got["held"][3] == 60000
          and run.read(statistics + EVENTS_AT + 0x1F8 * 3 + 20 * 6, 2) == 6, str(got["artefacts"]))
    returned[2] = spots.index(two[1])

    # 11. The hud (update_player_icons' start, place 3 viewing): the held
    # times, the lying artefacts with their returns, the carriers.
    ui, holder, view, movie = run.allocate(0x400), run.allocate(0x200), run.allocate(0x10), run.allocate(0x40)
    run.word(ui + 0x18, game_world)
    run.word(ui + 8, holder)
    run.word(holder + 0x108, view)
    run.word(view + 4, movie)
    run.emu.mem_write(ui + 0x24, bytes([3]))
    now += 500
    run.word(CORE + TIME, now)
    run.gfx = []
    eip, _ = run.span(0x23AA10, ICONS_ON, {}, [0, ui] + [0] * 8)
    update = next((v for n, v in run.gfx if n == "root.catch_battery_update"), None)
    held = next((v for n, v in run.gfx if n == "root.catch_battery_held"), None)
    offer = next((v for n, v in run.gfx if n == "root.show_artefact_offer"), None)
    check("the hud's frame: root.catch_battery_update's 18 numbers (own 60 s, top 60 s, the goal 120 s, 2 "
          "lying, a return's 60 s; each lying artefact at x, -z with its return's ms left, the third none; one "
          "carried, by place 3), root.catch_battery_held (place 3's 60 s), no take offered to the carrier",
          eip == ICONS_ON and update is not None and len(update) == 18
          and update[:5] == [60.0, 60.0, float(SECONDS_TO_WIN), 2.0, float(RETURN_MS)]
          and update[11:14] == [0.0] * 3 and update[14:] == [1.0, 3.0, 0.0, 0.0]
          and held is not None and len(held) == 20 and held[3] == 60 and sum(held) == 60 and offer == [""],
          f"{update}, {held}, {offer}")

    # 11b. The minimap: an unspotted carrier listed for everyone; another enemy
    # the game's own compare.
    def minimap(r, player):
        r.stopped = None
        eip, _ = r.span(0x239505, MINIMAP_SHOWN, {UC_X86_REG_EAX: player, UC_X86_REG_ESI: 0}, [0] * 8)
        return eip if r.stopped is None else r.stopped
    run.word(carrier + 0x348, 0)
    check("update_minimap_players' spotted test of the unspotted carrier: his dot listed (its shown exit)",
          minimap(run, carrier) == MINIMAP_SHOWN, str(run.stopped))
    check("and another enemy's the game's own compare", minimap(run, players[4]) == ("past", MINIMAP_ON))

    # 12. Slot 15 in play, slot 16 back through the snapshot's rules loop.
    before = len(run.came(("rule", 15)))
    eip, moved, blob = serialized()
    got = decoded(blob)
    check("driven: slot 15 through the snapshot's rules loop 0x2D2661 in play: three in play (one carried, "
          "two lying), m_size the bytes before it, nothing else", [c[:2] for c in run.came(("rule", 15))[before:]]
          == [(0x2D2681, writer)] and eip == 0x2D2688 and moved == 0 and len(got["artefacts"]) == 3
          and got["length"] == len(blob) == 1 + 2 + 17 + 17 + 80 + 2 and got["size"] == len(blob) - 2, str(got))

    def deserialize(data):
        only_ours()
        source = run.allocate(0x200)
        run.emu.mem_write(source, data)
        run.word(snapshot + 0xB7EE4, source)
        run.word(snapshot + 0xB7EEC, source + len(data))
        run.battery_calls = []
        eip, moved = run.span(0x2D2B1A, 0x2D2B5F, {UC_X86_REG_EBP: CORE, UC_X86_REG_EBX: snapshot},
                              [0] * 0x21 + [0x7E57])       # [esp+84h]: the dword the loop passes on
        both()
        return eip, moved, run.read(STACK + 0x6000 + 0x58) - source
    before = len(run.came(("rule", 16)))
    eip, moved, read = deserialize(blob)
    reader = STACK + 0x6000 + 0x54
    check("driven: slot 16 through the snapshot's rules loop 0x2D2B42: the reader and the dword, the cursor "
          "past the rule, the same state, no battery called",
          [c[:3] for c in run.came(("rule", 16))[before:]] == [(0x2D2B58, reader, 0x7E57)]
          and eip == 0x2D2B5F and moved == 0 and read == len(blob) and run.battery_calls == []
          and serialized()[2] == blob, f"esp moved {moved}, read {read} of {len(blob)}")

    # 13. A rollback to before the start, and back.
    eip, moved, read = deserialize(idle)
    check("a world from before the start read back: none in play", eip == 0x2D2B5F and moved == 0
          and read == len(idle) and state()["artefacts"] == [])
    eip, moved, read = deserialize(blob)
    check("and the world in play again: the same state", read == len(blob) and serialized()[2] == blob)

    # 13b. A fallen carrier (alive no more, in the world): his artefact lies
    # over the ground under him at the next step.
    run.emu.mem_write(carrier + 0x33C, b"\x00")
    feet = struct.unpack("<3f", run.emu.mem_read(carrier + 0x43C, 12))
    now += 50
    step(now)
    got = state()
    check("a carrier no longer alive: artefact 0 lies drop_lift over the ground under his feet, its clock the "
          "step's; his held time stays", got["artefacts"][0] == ("lying", dropped(feet),
                                                                 now) and got["held"][3] == 60000,
          f"{got['artefacts'][0]} against {feet}")
    run.emu.mem_write(carrier + 0x33C, b"\x01")

    # 14. The statistics' battery event (0x2F5570): with no battery rule
    # (+3198h 0) it returns at once; with one it goes on to the event
    # manager as the original does.
    def statistics_event(r, with_rule, kind):
        stats = r.allocate(0x3300)
        r.word(stats + 0x3198, 1 if with_rule else 0)
        before = bytes(r.emu.mem_read(stats, 0x3300))
        try:
            _, cleanup = r.call(STATISTICS_SITE, args=(0x11, kind, 0x22), regs={UC_X86_REG_EAX: stats,
                                                                               UC_X86_REG_EDX: 3})
        except (UcError, AssertionError) as error:
            return ("error", str(error))
        out = regs(r)
        return (r.stopped, cleanup if r.stopped is None else None,
                bytes(r.emu.mem_read(stats, 0x3300)) == before, out["esp"] if r.stopped else None,
                [r.read(out["esp"] + 4 * i) for i in range(4)] if r.stopped else None)
    quiet = [statistics_event(run, False, kind) for kind in (0, 2)]
    check("the statistics' battery event with no battery rule: its own ret 0Ch, nothing counted, the manager "
          "not reached (a take, kind 0, and a spot)", quiet == [(None, 12, True, None, None)] * 2, str(quiet))
    mine, theirs = statistics_event(run, True, 2), statistics_event(old, True, 2)
    check("with a battery rule it goes on to the manager's on_event as the original", mine == theirs
          and mine[0] == ("past", MANAGER_EVENT), f"{mine} against {theirs}")
    check("the original reaches the manager without a rule too (what the site keeps out of reach)",
          statistics_event(old, False, 2)[0] == ("past", MANAGER_EVENT))

    # 15. No carrier now: the fallen one's dot is the game's own compare.
    check("with nobody carrying, the unspotted fallen carrier's dot is the game's own compare",
          minimap(run, carrier) == ("past", MINIMAP_ON))

    # 16. At a viewer's own battery take (none in this mode): no "bring the
    # battery to your base".
    def bring(r):
        r.messages = []
        eip, moved = r.span(BRING_SITE, BRING_ON, {UC_X86_REG_ESI: 0x5E5E}, [0] * 8)
        return eip, moved, r.messages
    eip, moved, said = bring(run)
    check("on_victory_item_put_take at the viewer's own take: past the message's call, nothing shown",
          eip == BRING_ON and moved == 0 and said == [], str(said))

    # 17. The welcome, as the countdown ends: the start line with the goal.
    def welcome(r):
        r.gfx = []
        r.emu.mem_write(ui + 0x370, b"\x00")
        eip, moved = r.span(WELCOME_SITE, WELCOME_ON, {UC_X86_REG_EDI: ui}, [0] * 8)
        return eip, moved, r.read(ui + 0x370, 1), r.gfx
    eip, moved, mark, shown = welcome(run)
    check("update_ui's welcome: the start line with the goal (2:00), 6 s, and the welcome marked shown",
          eip == WELCOME_ON and moved == 0 and mark == 1
          and shown == [("root.set_parameterized_message", ["Hold an artifact for 2:00 to win", 0x21, 0x14, 6000])],
          str(shown))

    # 18. The match's scene left: the rule forgotten; the sites are the
    # game's again, as in the original.
    eip, _ = run.span(0x1F9520, DEACTIVATE_ON, {UC_X86_REG_ECX: game_world}, [0] * 8)
    check("the match's scene left (on_deactivate goes on)", eip == DEACTIVATE_ON, f"{eip:#x}")
    old_ui = old.allocate(0x400)
    for r, u in ((run, ui), (old, old_ui)):
        r.emu.mem_write(u + 0x370, b"\x00")
    mine, theirs = bring(run), bring(old)
    check("then the take's message is shown as in the original (st_bring_item_to_base, 3 s)",
          mine == theirs and len(mine[2]) == 1 and mine[0] == BRING_ON, f"{mine} against {theirs}")
    look_at(players[6], returned[2])
    stopped = press(players[6], USE, now)
    check("and the use key is the game's again (nothing taken, the input goes on)", stopped == ("past", INPUT_ON))
    run.gfx = []
    run.span(0x23AA10, ICONS_ON, {}, [0, ui] + [0] * 8)
    check("and the hud is told nothing of ours", not any(n.startswith("root.catch_battery") for n, _ in run.gfx),
          str(run.gfx))
    check("no battery object of the cook's was ever called", run.battery_calls == [], str(run.battery_calls))
    print(f"{sum(results)}/{len(results)} checks passed")
    sys.exit(0 if all(results) else 1)


if __name__ == "__main__":
    main()
