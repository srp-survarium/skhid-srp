#!/usr/bin/env python3
"""Run patch 617 (a mission's carried thing, mission_thing.rs) in the default build on a made-up match: class 482's cook
and rule made and called by the game's own code (check_catch_battery_026g.py's harness), the mission begun through the
options' hook, its rule set through the respawn rule's load site, and the battery's own insert, remove, serialize and
deserialize answered here.

    python check_mission_thing_026g.py <original survarium.exe>

Requires Python `unicorn`. What each case checks is printed.
"""
import os
import struct
import sys

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # the arena below needs a span hook's bytes
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, \
    UC_X86_REG_ESI, UC_X86_REG_ESP

import patch_026g as base
import check_catch_battery_026g as catch
import check_mission_rule_026g as mission
import check_research_026g as research
from check_blackout_026g import STATIC_PAST, STATIC_START, empty_options, srpx

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "scripts", "research-mode"))
import bcw  # noqa: E402

STOP, STACK, CORE, CONFIG, COOKS = research.STOP, research.STACK, research.CORE, research.CONFIG, research.COOKS
CLASS, MODE, FIRST, BODY_PLACE = 482, 200, 120, 3
# victory_item's vtable (raw::image::VICTORY_ITEM_VTABLE), which the patch takes for a battery's, and its own methods
BATTERY_VTABLE = 0xA042AC
METHODS = {0x58: "serialize", 0x5C: "deserialize", 0x9C: "insert", 0xA0: "remove"}
B_ID, B_USER, B_TRANSFORM, B_RULE, B_INSERTED = 0xC, 0x8, 0x204, 0x2AC, 0x2C8
INVENTORY, HELD, PENDING, ALIVE, SELECT = 0x10C, 0x128, 0x12C, 0x33C, 0x33E
CARRIED = 0x178
# the respawn rule's serialize and deserialize ends, where the mission's rule is saved and loaded
SAVE_SITE, LOAD_SITE = 0x316FB8, 0x317038
# mission_rule's state: all zeroes is a mission just begun. After the carried thing's three bytes stand the restarts'
# and the players' row's three, the four of the turned rows, the points of damage on things (4 of them, 5 shooters, two
# bytes each), the players' two sums of two bytes on every body (20 places, 4 players), a byte for what each place
# wears, the recorded lines, five of each place for the work of its hands, three of the guns put away, six of the music and eight of each place for the way
# that eases him, then the sky's light and the squad's night vision.
STATE_BYTES = len(mission.EMPTY)
AT_END = 3 + 3 + 4 + 4 * 5 * 2 + 20 * 4 * 4 + mission.PLACES + 8 * 6 + 20 * 5 + 3 + 6 + 8 * mission.PLACES + 3 * 4 + mission.KEPT + mission.LIGHT + mission.NIGHT
AT_A_POINT, IN_HANDS, LET_GO, TAKEN = 2, 3, 8, 16
# battery can_use and use_info, and tick_active_object's ask before a take: (site, goes on, the patch's answer)
CAN_USE = (0x300715, 0x30071D, 0x30075C)
USE_INFO = (0x300775, 0x30077D, 0x30078B)
MAY_TAKE = (0x2D7668, 0x2D766D, 0x2D767F)
# the gather cook's translate_query with the batteries' options path stored: (site, goes on), and the game's own path
ASK = (0x2F2621, 0x2F262A)
GAME_OPTIONS = 0xA12970
NO_TEXT = 0x9DB708
RECORD = b"BTRY"                # this harness's battery record: the word, then where it is


def config_bytes():
    """A mission's mode config as far as the cook reads it."""
    return bcw.dump({"mode": {"parameters": {"victory_items_count": 1}, "rules": [93, 91, CLASS, 94], "mode": MODE}})


class Run(catch.Run):
    def __init__(self, data):
        super().__init__(data)
        self.done, self.said = [], []
        for offset, name in METHODS.items():
            at = self.read(BATTERY_VTABLE + offset)
            self.emu.hook_add(UC_HOOK_CODE, self.method, user_data=name, begin=at, end=at)
        for site, on, answer in (CAN_USE, USE_INFO, MAY_TAKE):
            for at in (on, answer):
                self.emu.hook_add(UC_HOOK_CODE, self.past, begin=at, end=at)
        # WriteFile: the patches' log lines, kept
        write = self.read(0x870108)
        self.emu.hook_add(UC_HOOK_CODE, self.line, begin=write, end=write)

    def line(self, emu, *_):
        text, length = struct.unpack("<2I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP) + 8, 8))
        self.said.append(bytes(emu.mem_read(text, length)).decode().strip())

    def method(self, emu, address, size, name):
        """The battery's own insert, remove, serialize and deserialize."""
        battery, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        argument = lambda n: self.read(sp + 4 * n)
        position = battery + B_TRANSFORM + 48
        if name == "insert":
            emu.mem_write(battery + B_TRANSFORM, bytes(emu.mem_read(argument(1), 64)))
            emu.mem_write(battery + B_INSERTED, b"\x01")
            self.done.append(("insert", struct.unpack("<3f", emu.mem_read(position, 12))))
            self.ret(0, 4)
        elif name == "remove":
            emu.mem_write(battery + B_INSERTED, b"\x00")
            self.done.append(("remove",))
            self.ret(0, 0)
        elif name == "serialize":
            buffer = self.read(argument(1) + 0x14)
            data, length = self.read(buffer + 4), self.read(buffer + 0xC)
            record = RECORD + bytes(emu.mem_read(position, 12))
            emu.mem_write(data + length, record)
            self.word(buffer + 0xC, length + len(record))
            self.ret(0, 8)
        else:
            reader = argument(1)
            at = self.read(reader + 4)
            record = bytes(emu.mem_read(at, 16))
            assert record[:4] == RECORD, record
            emu.mem_write(position, record[4:])
            emu.mem_write(battery + B_INSERTED, b"\x01")
            self.word(reader + 4, at + 16)
            self.done.append(("deserialize", argument(3)))
            self.ret(0, 0xC)

    def begin(self):
        """The options' hook reads a mission's tables: one point, one character."""
        options, work, world = self.allocate(0x578A0), self.allocate(0x10000), self.allocate(0x10000)
        payload = empty_options(srpx(*mission.mission(1, 1)))
        self.emu.mem_write(work, payload)
        self.word(world, world + 0x8000)
        self.word(world + 0x14, world + 0x1000)
        frame = STACK + 0x7000
        for i, value in enumerate((work, work, len(payload))):
            self.word(frame - 0x2C + 4 * i, value)
        eip, _ = self.span(STATIC_START, STATIC_PAST, {UC_X86_REG_EDI: world, UC_X86_REG_ESI: options - 0xC,
                                                       UC_X86_REG_EBP: frame})
        assert eip == STATIC_PAST, hex(eip)

    def answers(self, site, registers):
        """Whether the patch answers at `site` itself, or the game goes on."""
        start, on, answer = site
        self.stopped = None
        self.span(start, STOP, registers)
        assert self.stopped in (("past", on), ("past", answer)), self.stopped
        return self.stopped == ("past", answer)

    def can_use(self):
        asked = self.allocate(0x10)
        self.word(asked, self.allocate(0x200))
        return self.answers(CAN_USE, {UC_X86_REG_EAX: asked})

    def use_info(self):
        asked = self.allocate(0x10)
        self.word(asked, self.allocate(0x200))
        answered = self.answers(USE_INFO, {UC_X86_REG_EAX: asked})
        return answered and self.emu.reg_read(UC_X86_REG_EAX) == NO_TEXT

    def may_take(self, player, item):
        return self.answers(MAY_TAKE, {UC_X86_REG_ESI: player, UC_X86_REG_ECX: item})

    def asks_for(self):
        """The options that the gather cook goes on to ask the batteries under."""
        frame = self.allocate(0x200) + 0x100
        self.word(frame - 0x80, GAME_OPTIONS)
        start, on = ASK
        eip, _ = self.span(start, on, {UC_X86_REG_EBP: frame})
        assert eip == on, hex(eip)
        return bytes(self.emu.mem_read(self.read(frame - 0x80), 64)).split(b"\0")[0].decode()

    def command(self, what=0, number=0):
        """Loads a mission just begun whose thing the server commanded so."""
        state = bytes(STATE_BYTES - AT_END) + bytes([what]) + struct.pack("<H", number) + bytes(AT_END - 3)
        source, reader = self.allocate(0x1000), self.allocate(0x20)
        self.emu.mem_write(source, state)
        for offset, value in ((0, source), (4, source), (8, len(state) + 16)):
            self.word(reader + offset, value)
        eip, _ = self.span(LOAD_SITE, STOP, {UC_X86_REG_ESI: reader}, [0, 0, 0, 0, STOP, 0, 0])
        assert eip == STOP and self.read(reader + 4) - source == STATE_BYTES, (hex(eip), self.read(reader + 4) - source)

    def thing(self):
        """The mission rule's three bytes of the thing, as the world saves them."""
        writer, buffer, data = self.allocate(0x40), self.allocate(0x10), self.allocate(0x1000)
        self.word(writer + 0x14, buffer)
        self.word(buffer + 4, data)
        self.word(buffer + 8, 0x1000)
        eip, _ = self.span(SAVE_SITE, STOP, {UC_X86_REG_EBX: writer}, [0, 0, 0, 0, 0, STOP, writer])
        assert eip == STOP and self.read(buffer + 0xC) == STATE_BYTES, (hex(eip), self.read(buffer + 0xC))
        what, number = struct.unpack("<BH", self.emu.mem_read(data + STATE_BYTES - AT_END, 3))
        return what, number


def made(run):
    """The match's class 482 rule and its batteries, by the game's gather cook."""
    table = run.allocate(0x206 * 4)
    run.word(COOKS, table)
    run.word(COOKS + 4, table + 0x206 * 4)
    run.word(0x1F1D9C4, run.allocate(0x100))           # the game's allocator
    run.emu.mem_write(CONFIG, research.loaded(config_bytes(), CONFIG))
    game = run.allocate(0x100)
    run.call(0x1E9B4C, regs={UC_X86_REG_EBX: game}, until=STOP)
    cook = run.read(table + 4 * CLASS)
    query, options = run.allocate(0x10), run.allocate(0x60000)
    run.word(query, options)
    run.word(query + 0xC, CONFIG)
    answer, own_query, project = run.allocate(0x40C + 0x2E0), run.allocate(0x100), run.allocate(0x200)
    run.word(answer + 0x20, own_query)
    run.word(answer + 0x38, 2)                          # the project and one battery
    run.word(answer + 0x12C, project + 0x38)
    run.word(project + 0x108, 1)
    battery = run.allocate(0x400)
    run.word(battery, BATTERY_VTABLE)
    run.word(battery + 0x130, 1)
    run.word(answer + 0x40C, battery + 0x60)
    run.call(catch.RESULTS, args=(answer, query), regs={UC_X86_REG_ECX: cook})
    return run.read(battery + B_RULE), battery


def world(run, rule):
    """Twenty places in play and a registry that the batteries join at id 120, the rule alone in its list."""
    players, _ = research.world(run)
    for place, player in enumerate(players):
        run.emu.mem_write(player + 0x114, bytes([place, 0]))
        run.word(player + 0x120, CORE)
    engine, client_game = run.allocate(0x400), run.allocate(0x6000)
    run.word(0x1F1D310, engine)
    run.word(engine + 0x2D0, client_game)
    game_world = client_game + 0x18
    run.word(game_world + 0x4D4C, CORE - 0x1F8)
    run.word(game_world + 0x9C, client_game)
    registry = run.allocate(0x400)
    run.word(CORE + catch.REGISTRY, registry)
    run.word(CORE + catch.REGISTRY + 4, registry + 4 * FIRST)
    run.word(CORE + catch.REGISTRY + 8, registry + 0x400)
    run.word(CORE + research.TICK_LIST, 0)
    rules = run.allocate(8)
    run.word(rules, rule)
    run.word(CORE + research.RULES, rules)
    run.word(CORE + research.RULES + 4, rules + 4)
    return players, registry


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    run = Run(bytes(built))
    results = []

    def check(what, ok, detail=""):
        results.append(ok)
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    check("with no mission the game's own can_use and use_info go on", not run.can_use() and not run.use_info())
    check("with no mission the cook asks for the game's own battery options",
          run.asks_for() == "gameplay/victory_items/default.options", run.asks_for())
    run.begin()
    check("in a mission a battery cannot be used and has no prompt", run.can_use() and run.use_info())

    check("in a mission it asks for the carried thing's", run.asks_for() == "gameplay/victory_items/carried.options",
          run.asks_for())

    rule, battery = made(run)
    vtable = catch.SYMBOLS["catch_battery_rule_vtable"] + 4
    check("the gather cook makes a mission's class 482: our rule with the one battery, which knows it",
          rule != 0 and run.read(rule) == vtable
          and run.read(rule + catch.R_ITEMS + 4) - run.read(rule + catch.R_ITEMS) == 4
          and run.read(run.read(rule + catch.R_ITEMS)) == battery, hex(rule))

    players, registry = world(run, rule)
    carrier = players[BODY_PLACE]
    eip, _ = run.span(0x2D3B2B, 0x2D3B51, {UC_X86_REG_EBP: CORE})
    check("set_core: the battery is the world's object 120, and the tick is in the world's list",
          eip == 0x2D3B51 and run.read(registry + 4 * FIRST) == battery and run.read(battery + B_ID, 1) == FIRST
          and run.read(CORE + research.TICK_LIST) == 1)

    snapshot = research.FAKE
    writer, buffer = snapshot + 0xB7EF0, run.allocate(0x10)

    def saved():
        run.word(writer + 0x14, buffer)
        run.word(buffer + 4, run.allocate(0x200))
        run.word(buffer + 8, 0x200)
        run.word(buffer + 0xC, 0)
        eip, moved = run.span(0x2D2661, 0x2D2688, {UC_X86_REG_EBP: CORE, UC_X86_REG_ESI: snapshot})
        assert eip == 0x2D2688 and moved == 0, (hex(eip), moved)
        return bytes(run.emu.mem_read(run.read(buffer + 4), run.read(buffer + 0xC)))

    def loaded(data):
        source = run.allocate(0x200)
        run.emu.mem_write(source, data)
        run.word(snapshot + 0xB7EE4, source)
        run.word(snapshot + 0xB7EEC, source + len(data))
        eip, moved = run.span(0x2D2B1A, 0x2D2B5F, {UC_X86_REG_EBP: CORE, UC_X86_REG_EBX: snapshot},
                              [0] * 0x21 + [0x7E57])
        assert eip == 0x2D2B5F and moved == 0, (hex(eip), moved)
        return run.read(STACK + 0x6000 + 0x58) - source

    def lies(at=None):
        """The battery in the world at `at`, or out of it; nobody has it."""
        run.word(battery + B_USER, 0)
        run.emu.mem_write(battery + B_INSERTED, bytes([at is not None]))
        run.emu.mem_write(battery + B_TRANSFORM + 48, struct.pack("<3f", *(at or (0, 0, 0))))

    nothing = b"\x00\x01\x00"
    lies()
    check("saved out of the world: no record", saved() == nothing, saved().hex())
    lies((5.0, 1.0, 7.0))
    lying = saved()
    check("saved lying: the flag, its own record, the length of the two",
          lying == b"\x01" + RECORD + struct.pack("<3f", 5.0, 1.0, 7.0) + struct.pack("<H", 17), lying.hex())
    run.word(battery + B_USER, carrier)
    check("saved in somebody's hands: no record, his own state has it", saved() == nothing)
    lies()
    run.done = []
    check("a world with it lying is read back through its own deserialize, with the loop's dword",
          loaded(lying) == len(lying) and run.done == [("deserialize", 0x7E57)] and saved() == lying, str(run.done))
    run.done = []
    check("a world without it takes a lying one out", loaded(nothing) == 3 and run.done == [("remove",)]
          and saved() == nothing, str(run.done))

    now = [30000]

    def tick():
        now[0] += 50
        run.done, run.said = [], []
        run.word(CORE + catch.TIME, now[0])
        run.call(0x2D1D20, args=(CORE + research.TICK_LIST, 50, now[0], 1))

    run.command()
    lies((5.0, 1.0, 7.0))
    tick()
    check("never commanded: a lying one is taken out of the world", run.done == [("remove",)], str(run.done))

    run.command(AT_A_POINT, 0)
    tick()
    laid = [d for d in run.done if d[0] == "insert"]
    check("commanded to a point: laid there, a little above it",
          len(laid) == 1 and all(abs(a - b) < 0.02 for a, b in zip(laid[0][1], (2.0, 0.5, 655.34))), str(run.done))
    tick()
    check("... and left there", run.done == [], str(run.done))

    run.command(IN_HANDS, BODY_PLACE)
    tick()
    check("commanded into a man's hands: his hands are told to switch to it, by the game's own switch",
          run.read(carrier + PENDING) == battery and run.read(carrier + SELECT, 1) == 1
          and any("place 3 takes it" in line for line in run.said), str(run.said))
    check("his hands may take it though nobody used it, no other man's may",
          run.may_take(carrier, battery) and not run.may_take(players[BODY_PLACE + 1], battery))

    inventory = run.allocate(0x200)
    run.word(carrier + INVENTORY, inventory)
    run.word(carrier + HELD, battery)
    run.word(inventory + CARRIED, battery)
    run.word(battery + B_USER, carrier)
    run.emu.mem_write(battery + B_INSERTED, b"\x00")
    tick()
    check("once he carries it the rule has it taken", run.thing() == (IN_HANDS | TAKEN, BODY_PLACE), str(run.thing()))

    run.emu.mem_write(carrier + ALIVE, b"\x00")
    tick()
    check("a carrier who is not up lets it go", run.thing() == (IN_HANDS | LET_GO, BODY_PLACE)
          and any("left place 3" in line for line in run.said), f"{run.thing()} {run.said}")

    failed = results.count(False)
    print(f"{len(results) - failed} of {len(results)} ok" if failed else f"ALL OK ({len(results)})")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
