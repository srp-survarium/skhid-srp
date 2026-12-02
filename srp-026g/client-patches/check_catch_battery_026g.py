#!/usr/bin/env python3
"""Run patch 270 (Catch the Battery, mode 19: catch_battery.rs over
crates/catch-battery-rule) in the default build on made-up games, worlds,
batteries and players (docs/notes/catch-the-battery.md, "The exe"), and the
original where the patch leaves the game's code as it was.

    python check_catch_battery_026g.py <original survarium.exe>

Requires Python `unicorn` (and the research-mode scripts' bcw.py, for a mode
config). check_research_026g.py's harness, as check_artefact_hunt_026g.py:
the built exe's sections loaded as they are, its code run as machine code,
the game's own code where the patch calls it (register_cook 0x102D10, the
gather rule's constructor 0x313970 and set_game_world_core 0x313F50, the
config's look-ups, the field writers, create_rotation 0x725E0) and the game's
own callers of every slot of ours: the gather cook's results 0x2F2880 (slot 9
at 0x2F28B3, slot 20 at 0x2F29FB, the two lohooks at its reads of the
project), its containers' callback (slot 10 at 0x2F308B), the core's loops
over its rules (slot 11 0x2D3B44, slot 13 0x2D5934, slot 15 0x2D2661, slot 16
0x2D2B42) and the tick list's runner (0x2D1D20). Each slot's entry keeps the
return address it was called with, so a case proves the call site.

Intercepted: the allocator (0xE4F90), GetCurrentThreadId, a buffer's resize
(0x7AB30), the statistics' listener (0x2F5D40), the hud's message (0x2375C0),
the movie's Invoke (0x511600), the translator (0x1FF0F0), the rule's items'
push_back when it grows (0x2F31F0: a bigger room, the value appended with its
reference, as its fast path does), set_unmanaged_resource (0xF0080) and
finish_query_impl (0xF0D00), kept with their arguments; and where a hooked
function goes on into the game past the site (query_base_resources 0x1EC176,
the event manager's on_event 0x334AC0, update_minimap_players' compare
0x23950B, on_deactivate 0x1F9525, update_player_icons 0x23AA16). The
batteries are made-up objects whose vtable's insert (+9Ch), remove (+A0h),
serialize (+58h) and deserialize (+5Ch) are answered here and kept (a record
of 5 bytes each): they are the game's objects, the patch only calls them.
What each case checks is printed.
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
B_CORE, B_ID, B_USER, B_USERS, B_RULE, B_ORDER, B_INSERTED, B_TRANSFORM = 0x4, 0xC, 0x8, 0x3C, 0x2AC, 0x2C0, \
    0x2C8, 0x204
REGISTRY = 0x18B4C                               # the core's registry of world objects (begin, end, capacity)
START, SECONDS_TO_WIN, RETURN_MS = 30000, 120, 60000
SPAWNERS = [((0.0, 0.5, 0.0), (0.0, 0.0, 0.0)), ((100.0, 0.5, 0.0), (0.0, 1.5707964, 0.0)),
            ((200.0, 0.5, 50.0), (0.0, 0.0, 0.0)), ((300.0, 0.5, -50.0), (0.0, 0.0, 0.0))]
WELCOME = "Hold a battery for %1$s to win"


def config_bytes():
    """Mode 19's config as the pack makes it: its parameters and the map's
    battery search spawners."""
    return bcw.dump({"mode": {
        "parameters": {"match_time": 900, "wait_time": 5, "countdown_time": 20, "wait_player_percent": 0.6,
                       "respawn_time": 5, "seconds_to_win": SECONDS_TO_WIN, "victory_items_count": 3,
                       "players_per_battery": 6, "return_after_s": RETURN_MS // 1000},
        "catch_battery": {"spawners": [{"position": p, "rotation": r} for p, r in SPAWNERS]},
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
        for address in (QUERY_ON, MANAGER_EVENT, MINIMAP_ON, DEACTIVATE_ON, ICONS_ON):
            emu.hook_add(UC_HOOK_CODE, self.past, begin=address, end=address)
        for address in (PUSH_BACK, SET_RESOURCE, FINISH_QUERY, TRANSLATE):
            emu.hook_add(UC_HOOK_CODE, self.answer, begin=address, end=address)
        self.kept, self.battery_calls, self.reached, self.gfx = [], [], [], []
        # the batteries' methods: one address each, answered by self.battery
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
        """A battery's own method (thiscall, ECX the battery)."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 * n)
        this = emu.reg_read(UC_X86_REG_ECX)
        number = self.batteries.index(this) if this in self.batteries else None
        which = address - self.methods
        if which == 0:                                   # insert(matrix), ret 4
            matrix = struct.unpack("<16f", emu.mem_read(arg(1), 64))
            emu.mem_write(this + B_TRANSFORM, struct.pack("<16f", *matrix))
            emu.mem_write(this + B_INSERTED, b"\x01")
            self.battery_calls.append(("insert", number, matrix))
            self.ret(0, 4)
        elif which == 1:                                 # remove(), ret 0
            emu.mem_write(this + B_INSERTED, b"\x00")
            self.battery_calls.append(("remove", number))
            self.ret(0, 0)
        elif which == 2:                                 # serialize(writer, context), ret 8
            buffer = self.read(arg(1) + 0x14)
            data, used = self.read(buffer + 4), self.read(buffer + 0xC)
            emu.mem_write(data + used, b"BATT" + bytes([number]))
            self.word(buffer + 0xC, used + 5)
            self.battery_calls.append(("serialize", number, arg(1), arg(2)))
            self.ret(0, 8)
        elif which == 3:                                 # deserialize(reader, context, dword), ret 0Ch
            reader = arg(1)
            cursor = self.read(reader + 4)
            record = bytes(emu.mem_read(cursor, 5))
            self.word(reader + 4, cursor + 5)
            emu.mem_write(this + B_INSERTED, b"\x01")      # a lying battery read is put into the world
            self.battery_calls.append(("deserialize", number, reader, arg(2), arg(3), record))
            self.ret(0, 0xC)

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


def decoded(blob):
    """The rule's bytes (catch_battery_rule::wire): its head, the records, m_size."""
    count = blob[0]
    touched = list(struct.unpack_from(f"<{count}I", blob, 1))
    held = list(struct.unpack_from("<20I", blob, 1 + 4 * count))
    at = 1 + 4 * count + 80
    mask = struct.unpack_from("<H", blob, at)[0]
    return {"batteries": count, "touched": touched, "held": held, "mask": mask, "records": blob[at + 2:-2],
            "size": struct.unpack_from("<H", blob, len(blob) - 2)[0]}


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
    check("driven: slot 9 through the gather cook's results 0x2F28B3: the query passed, a rule of type 7 made "
          "with our vtable, tdm's link resolver, the match's seed and the cook's game",
          [c[:2] for c in created] == [(0x2F28B5, query)]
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
          "batteries registered by the native set_game_world_core (ids 0..2, the world's order counter 7..9)",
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
    # the world before the start (the native one inserts one at each spawner).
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
    check("driven: slot 15 through the snapshot's rules loop 0x2D2661: before the start 85 bytes, no battery in "
          "play, m_size the bytes before it", [c[:2] for c in run.came(("rule", 15))[before:]] == [(0x2D2681, writer)]
          and eip == 0x2D2688 and moved == 0 and len(idle) == 85 and got["batteries"] == 0 and got["mask"] == 0
          and got["size"] == 83 and not any(got["held"]), f"esp moved {moved}, {idle.hex()}")

    # 8. Ticks through the list's runner: nothing before play; at the first
    # step in play the wanted batteries (20 places, 6 a battery: 3) each at a
    # spawner of its own, as a spawner puts its battery.
    both()
    now = START - 1000
    run.word(CORE + TIME, now)
    run.call(0x2D1D20, args=(CORE + research.TICK_LIST, 50, now, 1))
    check("a tick before play puts no battery", run.battery_calls == [], str(run.battery_calls))
    run.word(time_rule + 0x148, 3)
    run.word(time_rule + 0x12C, START)
    run.word(CORE + TIME_STATE, 3)
    now = START + 50
    run.word(CORE + TIME, now)
    run.call(0x2D1D20, args=(CORE + research.TICK_LIST, 50, now, 1))
    inserts = [c for c in run.battery_calls if c[0] == "insert"]
    at = [tuple(round(v, 3) for v in c[2][12:15]) for c in inserts]
    spots = [p for p, _ in SPAWNERS]

    def rotation_ok(matrix, angles):
        rows = [matrix[0:3], matrix[4:7], matrix[8:11]]
        unit = all(abs(sum(a * b for a, b in zip(rows[i], rows[j])) - (i == j)) < 1e-5
                   for i in range(3) for j in range(3))
        identity = all(abs(rows[i][j] - (i == j)) < 1e-6 for i in range(3) for j in range(3))
        return unit and matrix[15] == 1.0 and identity == (angles == (0.0, 0.0, 0.0))
    check("the first tick in play puts the three batteries, each at a spawner of its own, its position and its "
          "rotation (create_rotation's, turned only where the spawner is)",
          [c[1] for c in inserts] == [0, 1, 2] and len(set(at)) == 3 and all(a in spots for a in at)
          and all(rotation_ok(c[2], SPAWNERS[spots.index(a)][1]) for c, a in zip(inserts, at)),
          f"{[(c[1], a) for c, a in zip(inserts, at)]}")
    placed = {c[1]: spots.index(a) for c, a in zip(inserts, at)}

    # 9. Place 3 carries battery 0 (out of the world, his inventory's): 10 s
    # held, one score event 20 counted and told.
    carrier, inventory = players[3], run.allocate(0x200)
    run.word(carrier + 0x10C, inventory)
    run.word(inventory + 0x178, batteries[0])
    run.word(batteries[0] + B_USER, carrier)
    run.emu.mem_write(batteries[0] + B_INSERTED, b"\x00")
    run.battery_calls, run.notified = [], []
    for _ in range(20):
        now += 500
        run.word(CORE + TIME, now)
        run.call(0x2D1D20, args=(CORE + research.TICK_LIST, 500, now, 1))
    moves = list(run.battery_calls)
    _, _, blob = serialized()
    got = decoded(blob)
    put = run.read(statistics + EVENTS_AT + 0x1F8 * 3 + 20 * 6, 2)
    check("driven: the tick (dt, time) through the list's runner: the carrier's 10 s held, one put (event 20) "
          "counted for him and told the scoreboard, nothing moved", got["held"][3] == 10000
          and sum(got["held"]) == 10000 and put == 1 and run.notified == [(statistics + LISTENER, 3, 20, 1)]
          and moves == [], f"held {got['held'][3]}, put {put}, {run.notified}, {moves}")
    run.battery_calls = []

    # 10. The lying batteries return 60 s after they were put, each at another
    # spawner; the carried one stays.
    while now < START + 50 + RETURN_MS:
        now += 500
        run.word(CORE + TIME, now)
        run.call(0x2D1D20, args=(CORE + research.TICK_LIST, 500, now, 1))
    returns = list(run.battery_calls)
    moved_to = {c[1]: spots.index(tuple(round(v, 3) for v in c[2][12:15])) for c in returns if c[0] == "insert"}
    check("60 s after they were put the two lying batteries are taken out and put at another spawner each, "
          "turned as it is; the carried one stays (and its carrier's held time goes on: 60 s, six puts)",
          [c[:2] for c in returns] == [("remove", 1), ("insert", 1), ("remove", 2), ("insert", 2)]
          and all(moved_to[n] != placed[n] for n in (1, 2)) and moved_to[1] != moved_to[2]
          and all(rotation_ok(c[2], SPAWNERS[moved_to[c[1]]][1]) for c in returns if c[0] == "insert")
          and decoded(serialized()[2])["held"][3] == 60000
          and run.read(statistics + EVENTS_AT + 0x1F8 * 3 + 20 * 6, 2) == 6,
          f"{[c[:2] for c in returns]}, {placed} -> {moved_to}")

    # 11. The hud (update_player_icons' start, place 3 viewing): the held
    # times and the lying batteries with their returns.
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
    lying = sorted(zip(update[5:5 + 3 * int(update[3]):3], update[6:5 + 3 * int(update[3]):3])) if update else []
    want = sorted((spots[moved_to[n]][0], -spots[moved_to[n]][2]) for n in (1, 2))
    check("the hud's frame: root.catch_battery_update (own 60 s, top 60 s, the goal 120 s, 2 lying, a return's "
          "60 s; each lying battery at x, -z with its return's ms left, the third none) and "
          "root.catch_battery_held (place 3's 60 s)",
          eip == ICONS_ON and update is not None and len(update) == 14
          and update[:5] == [60.0, 60.0, float(SECONDS_TO_WIN), 2.0, float(RETURN_MS)] and lying == want
          and update[7] == update[10] == float(RETURN_MS - 500) and update[11:] == [0.0] * 3
          and held is not None and len(held) == 20 and held[3] == 60 and sum(held) == 60, f"{update}, {held}")

    # 12. Slot 15 in play, slot 16 back through the snapshot's rules loop.
    run.battery_calls = []
    before = len(run.came(("rule", 15)))
    eip, moved, blob = serialized()
    got = decoded(blob)
    check("driven: slot 15 through the snapshot's rules loop 0x2D2661 in play: three in play, the carried one "
          "unmasked, the two lying ones' own records (writer, 0) in order, m_size the bytes before it",
          [c[:2] for c in run.came(("rule", 15))[before:]] == [(0x2D2681, writer)] and eip == 0x2D2688 and moved == 0
          and got["batteries"] == 3 and got["mask"] == 0b110 and got["records"] == b"BATT\x01BATT\x02"
          and got["size"] == len(blob) - 2 and run.battery_calls == [("serialize", 1, writer, 0),
                                                                     ("serialize", 2, writer, 0)],
          f"{got}, {run.battery_calls}")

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
    check("driven: slot 16 through the snapshot's rules loop 0x2D2B42: the reader and the dword, the lying "
          "batteries' records through their own deserialize (reader, 0, dword), the cursor past the rule, the "
          "same state", [c[:3] for c in run.came(("rule", 16))[before:]] == [(0x2D2B58, reader, 0x7E57)]
          and eip == 0x2D2B5F and moved == 0 and read == len(blob)
          and run.battery_calls == [("deserialize", 1, reader, 0, 0x7E57, b"BATT\x01"),
                                    ("deserialize", 2, reader, 0, 0x7E57, b"BATT\x02")]
          and serialized()[2] == blob, f"esp moved {moved}, read {read} of {len(blob)}, {run.battery_calls}")

    # 13. A rollback to before the start: the world's batteries out of it.
    eip, moved, read = deserialize(idle)
    check("a world from before the start read back: the batteries in the world taken out, none in play",
          eip == 0x2D2B5F and moved == 0 and read == len(idle)
          and sorted(c[:2] for c in run.battery_calls) == [("remove", 1), ("remove", 2)]
          and decoded(serialized()[2])["batteries"] == 0, str(run.battery_calls))
    eip, moved, read = deserialize(blob)
    check("and the world in play again: the lying ones put back by their records, the same state",
          read == len(blob) and serialized()[2] == blob, str(run.battery_calls))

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

    # 15. The minimap: the carrier listed for everyone (shown); another enemy
    # the game's own compare.
    def minimap(r, player):
        r.stopped = None
        eip, _ = r.span(0x239505, MINIMAP_SHOWN, {UC_X86_REG_EAX: player, UC_X86_REG_ESI: 0}, [0] * 8)
        return eip if r.stopped is None else r.stopped
    run.word(carrier + 0x348, 0)
    check("update_minimap_players' spotted test of the unspotted carrier: his dot listed (its shown exit)",
          minimap(run, carrier) == MINIMAP_SHOWN, str(run.stopped))
    check("and another enemy's the game's own compare", minimap(run, players[4]) == ("past", MINIMAP_ON))

    # 16. At the viewer's own take, no "bring the battery to your base".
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
          and shown == [("root.set_parameterized_message", ["Hold a battery for 2:00 to win", 0x21, 0x14, 6000])],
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
    old_carrier, old_inventory = old.allocate(0x400), old.allocate(0x200)
    old.word(old_carrier + 0x10C, old_inventory)
    old.word(old_inventory + 0x178, 1)
    check("and the carrier's dot the game's own compare, as in the original",
          minimap(run, carrier) == ("past", MINIMAP_ON) == minimap(old, old_carrier))
    run.gfx = []
    run.span(0x23AA10, ICONS_ON, {}, [0, ui] + [0] * 8)
    check("and the hud is told nothing of ours", not any(n.startswith("root.catch_battery") for n, _ in run.gfx),
          str(run.gfx))
    print(f"{sum(results)}/{len(results)} checks passed")
    sys.exit(0 if all(results) else 1)


if __name__ == "__main__":
    main()
