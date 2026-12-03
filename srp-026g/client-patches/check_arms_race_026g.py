#!/usr/bin/env python3
"""Run patch 279 (Arms Race, mode 20: arms_race.rs over srp_validate::arms_race_rule) and patch
142's part of it in the default build on made-up games (docs/notes/arms-race.md), on
check_free_for_all_026g.py's harness:

    python check_arms_race_026g.py <original survarium.exe>

- the options read (process_static_match_info 0x27B92D) with srp's block's Arms Race entry
  `{11, 91, the ladder}`: patch 142 takes the match as one of own sides with no kill target. Its
  spawn history follows the respawn rule's bytes as a free-for-all's (the respawn rule's
  serialize, 0x3197F0's site), where a match of the two teams (no block) has none, and an entry
  that does not parse (a cut ladder, a gun twice on one item) is no Arms Race;
- the kd rule's death handler (0x3237E0) counts every kill of such a match while nobody has won
  (patch 142's freeze waits for patch 279's outcome);
- Catch the Artifact's `{10, 1, 1}` read after it is mode 19's again: its history too, the kills
  counted.

- the battery rung (check_catch_battery's harness, the class-482 rule made for a mode-20 config
  through the gather cook's results with twenty batteries registered from 120, the rule's state
  read through slot 16): the tick's entry (base_player::tick 0x2DAA60) makes the place's battery
  pending and looks at the switch; tick_active_object (0x2D7650, run whole) answers its two asks
  for it, waits while the gun is not ready and then switches with the game's own calls (the gun's
  deactivate(1) and forget, the battery's set_user, initialize, activate(1)), where the original
  exe's own ask of a battery with no use puts the gun back; a weapon key while it is held is
  undone at the next tick and at tick_active_object's entry; a dead holder is left to the game's
  let-go; a battery laid in the world by its drop is taken out at once (its remove), another
  rule's left; no carrier mark over the holder.

What patch 270's slots do for mode 19 is check_catch_battery_026g.py's, run unchanged.
"""
import struct
import sys

from unicorn import UC_PROT_ALL

import check_blackout_026g as blackout
import check_catch_battery_026g as ctb
import check_free_for_all_026g as ffa
import patch_026g as base

GUNS = 15


def ladder(shared=False):
    """The entry's bytes: version 1, then for each gun its dict id, its ammunition's, the gun's
    item and the ammunition's (gun n item n, the ammunitions after the guns)."""
    out = bytearray([1])
    for n in range(GUNS):
        item = 0 if shared and n == 1 else n
        out += struct.pack("<HHBB", 1000 + n, 2000 + n % 4, item, GUNS + n % 4)
    return bytes(out)


def options(*entries):
    return blackout.empty_options(blackout.srpx(*entries))


ARMS_RACE = options((11, ladder()))
CUT = options((11, ladder()[:-6]))
SHARED = options((11, ladder(shared=True)))
CATCH = options((10, b"\x01"))
TEAMS = blackout.empty_options()


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    r, stock = ffa.Run(bytes(patched)), ffa.Run(original)
    results = []

    def check(what, ok, detail=""):
        results.append(ok)
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    points = [((x, 0, 0), 30) for x in (100, 200, 300, 400, 500, 600)]
    for run in (r, stock):
        for place in range(4):
            run.make_player(place, 4 + place, place, (0, 0, 0))
        run.make_player(20, 30, 10, (0, 0, 0))

    def history(payload):
        """The respawn rule's bytes after a few spawns of a match read with `payload`, and the
        original's."""
        read, _ = r.static_info(payload)
        for event in range(3):
            r.select(points, [0, 1, 2, 3], [20], event * 5_000, fresh=False)
        r.rule(points)
        stock.rule(points)
        return read, r.serialize(), stock.serialize()

    read, world, native = history(ARMS_RACE)
    check("an Arms Race match's options read (the ladder entry): own sides, the spawn history after the "
          "respawn rule's own bytes, as a free-for-all's", read and world[:len(native)] == native
          and len(world) == len(native) + ffa.HISTORY, f"{len(world)} against {len(native)}")
    for name, payload in (("a cut ladder", CUT), ("a gun twice on one item", SHARED)):
        read, world, native = history(payload)
        check(f"{name}: no Arms Race (no own sides: the respawn rule's bytes as the original's)",
              world == native, f"{len(world)} against {len(native)}")
    read, world, native = history(TEAMS)
    check("a match of the two teams after it: the respawn rule's bytes as the original's", world == native)

    def kills(payload):
        """Place 0's kills (the kd rule's records, +110h, 8 bytes a place) after each of three kills, from
        29 (past Free for all's target, which a match without one has not)."""
        r.static_info(payload)
        r.emu.mem_write(ffa.KD_RULE + 0x1B0, bytes([20]))
        records = bytearray(160)
        struct.pack_into("<HH", records, 0, 29, 0)
        r.emu.mem_write(ffa.KD_RULE + 0x110, bytes(records))
        r.hud_state(0, [29], 0, 400)
        counted = []
        for victim in range(1, 4):
            r.kill(0, victim)
            counted.append(struct.unpack("<H", r.emu.mem_read(ffa.KD_RULE + 0x110, 2))[0])
        return counted

    counted = kills(ARMS_RACE)
    check("the kd rule counts every kill of an Arms Race match nobody has won (no kill target: 29 to 32)",
          counted == [30, 31, 32], str(counted))
    read, world, native = history(CATCH)
    check("Catch the Artifact's entry after it: own sides, its history as before",
          len(world) == len(native) + ffa.HISTORY)
    battery_case(original, patched, check)
    print(f"{sum(results)}/{len(results)} checks passed")
    sys.exit(0 if all(results) else 1)


# ---- the battery in the hands (patch 279 over patch 270's class 482, check_catch_battery's harness) ----

BATTERIES = 20
FIRST_BATTERY = 120
OPTIONS_READ, OPTIONS_READ_PAST = 0x27B92D, 0x27B932
PLAYER_TICK, PLAYER_TICK_PAST = 0x2DAA60, 0x2DAA65
TICK_ACTIVE = 0x2D7650
DROPPED, DROPPED_PAST = 0x301098, 0x30109E
MARK, MARK_PAST = 0x1F2D8B, 0x1F2D98
FORGET = 0x3919E0                                   # forget_active_object (EAX player+750h, EDX the object)
HELD, PENDING, SELECT, ALIVE, INSERTED = 0x128, 0x12C, 0x33E, 0x33C, 0x33F


def mode_20_config():
    """Mode 20's config as make.py --arms-race makes it: Free for all's parameters, one battery a
    place, the rules 93, 91, 482, 94; no catch_battery table."""
    return ctb.bcw.dump({"mode": {
        "parameters": {"match_time": 900, "wait_time": 5, "countdown_time": 20, "wait_player_percent": 0.6,
                       "respawn_time": 5, "victory_items_count": BATTERIES},
        "rules": [93, 91, ctb.CLASS, 94], "mode": 20}})


class Hands(ctb.Run):
    """check_catch_battery's run with the objects a switch asks: a gun and the batteries answer
    their vtable slots here (each call kept: the slot, ECX, the arguments)."""

    def __init__(self, data):
        super().__init__(data)
        self.calls, self.answers = [], {}
        self.stubs = self.allocate(0x200)
        self.emu.mem_write(self.stubs, b"\xCC" * 0x200)
        self.emu.hook_add(ctb.UC_HOOK_CODE, self.stub, begin=self.stubs, end=self.stubs + 0x1FF)
        self.emu.hook_add(ctb.UC_HOOK_CODE, self.forget, begin=FORGET, end=FORGET)
        self.emu.mem_map(0x70000000, 0x80000, UC_PROT_ALL)

    # (slot, the bytes its ret pops)
    SLOTS = {0x0: 4, 0x4: 4, 0x10: 4, 0x14: 0, 0x18: 4, 0x1C: 4, 0x2C: 0, 0x30: 0}

    def object_methods(self, name, methods):
        """`methods` (a vtable) answers SLOTS at stubs of `name`'s."""
        base_at = self.stubs + 0x10 * len(self.answers)
        self.answers[base_at] = name
        for n, slot in enumerate(sorted(self.SLOTS)):
            self.word(methods + slot, base_at + n)

    def stub(self, emu, address, size, user):
        base_at = address & ~0xF
        name = self.answers.get(base_at)
        slot = sorted(self.SLOTS)[address - base_at]
        sp = emu.reg_read(ctb.UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(self.SLOTS[slot] // 4)]
        self.calls.append((name, slot, *args))
        value = {0x0: 0, 0x4: 1, 0x30: 1 if getattr(self, "ready", False) else 0}.get(slot, 0)
        self.ret(value, self.SLOTS[slot])

    def forget(self, emu, address, size, user):
        self.calls.append(("forget", emu.reg_read(ctb.UC_X86_REG_EDX)))
        self.ret(0, 0)

    # The client battery's own methods (victory_item 0xA042AC) a switch and a drop reach, by
    # address: (slot, the bytes its ret pops).
    NATIVE = {0x300D40: (0x0, 4), 0x300D70: (0x4, 4), 0x300B00: (0x10, 4), 0x300B20: (0x14, 0),
              0x246A30: (0x18, 4), 0x246AD0: (0x1C, 4), 0x301240: (0x2C, 0), 0x301270: (0x30, 0),
              0x2466E0: (0xA0, 0)}

    def answer_batteries(self, batteries):
        """`batteries` become the game's own (their vtable victory_item's), each of their methods
        answered here (kept as ("battery", n), its slot, its arguments)."""
        self.natives = {b: n for n, b in enumerate(batteries)}
        for battery in batteries:
            self.word(battery, 0xA042AC)
        for address in self.NATIVE:
            self.emu.hook_add(ctb.UC_HOOK_CODE, self.native, begin=address, end=address)

    def native(self, emu, address, size, user):
        slot, pops = self.NATIVE[address]
        sp = emu.reg_read(ctb.UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(pops // 4)]
        self.calls.append((("battery", self.natives.get(emu.reg_read(ctb.UC_X86_REG_ECX))), slot, *args))
        self.ret({0x4: 1}.get(slot, 0), pops)


def battery_case(original, built, check):
    """The battery rung's arming in a mode-20 match: the place's battery made pending at its tick,
    tick_active_object's asks answered for it through the holster and its switch the game's own,
    kept against another pending object, a dropped one taken out of the world, no carrier mark; in
    the original exe the same objects' native asks put the gun back."""
    run, old = Hands(bytes(built)), Hands(original)
    for r in (run, old):
        table = r.allocate(0x206 * 4)
        r.word(ctb.COOKS, table)
        r.word(ctb.COOKS + 4, table + 0x206 * 4)
        r.word(0x1F1D9C4, r.allocate(0x100))
        r.emu.mem_write(ctb.CONFIG, ctb.research.loaded(mode_20_config(), ctb.CONFIG))
    table = run.read(ctb.COOKS)
    game = run.allocate(0x100)
    run.call(0x1E9B4C, regs={ctb.UC_X86_REG_EBX: game}, until=ctb.STOP)
    cook = run.read(table + 4 * ctb.CLASS)

    # The options' read (process_static_match_info's site, every handler of it): srp's block with
    # the ladder, after options of four places.
    options = 0x70000000
    run.emu.mem_write(options, bytes(0x578A0))
    run.emu.mem_write(options + 0x577B5, bytes([4]))
    block = blackout.srpx((11, ladder()))
    payload = 0x70060000
    run.emu.mem_write(payload, block)
    frame = ctb.STACK + 0x7000
    for i, value in enumerate((payload, payload, len(block))):
        run.word(frame - 0x2C + 4 * i, value)
    world = run.allocate(0x10000)
    run.word(world, world + 0x8000)
    run.word(world + 0x14, world + 0x1000)
    eip, _ = run.span(OPTIONS_READ, OPTIONS_READ_PAST, {ctb.UC_X86_REG_ESI: options, ctb.UC_X86_REG_EBP: frame,
                                                       ctb.UC_X86_REG_EDI: world})
    check("the options' read of a mode-20 match's ladder (every handler of the site) goes on", eip == OPTIONS_READ_PAST,
          f"stopped at {eip:#x}")

    # The gather cook's results with our cook: twenty batteries; the rule made is Arms Race's.
    query, match_options = run.allocate(0x10), run.allocate(0x60000)
    run.word(match_options + 0x577B0, 7)
    run.word(query, match_options)
    run.word(query + 0xC, ctb.CONFIG)
    answer, own_query, project = run.allocate(0x40C + BATTERIES * 0x2E0), run.allocate(0x100), run.allocate(0x200)
    run.word(answer + 0x20, own_query)
    run.word(answer + 0x38, BATTERIES + 1)
    run.word(answer + 0x12C, project + 0x38)
    run.word(project + 0x108, 1)
    batteries = [run.make_battery() for _ in range(BATTERIES)]
    for i, battery in enumerate(batteries):
        run.word(answer + 0x40C + 0x2E0 * i, battery + 0x60)
    run.call(ctb.RESULTS, args=(answer, query), regs={ctb.UC_X86_REG_ECX: cook})
    rule = run.read(batteries[0] + ctb.B_RULE)
    check("a mode-20 config through the gather cook's results: the rule of class 482 made with its twenty "
          "batteries (no Catch the Artifact key read)", rule != 0 and run.read(rule + ctb.R_TYPE) == 7
          and all(run.read(b + ctb.B_RULE) == rule for b in batteries), f"rule {rule:#x}")

    # The world: twenty places, the weapons' 120 registry ids taken, the batteries registered after them.
    players, statistics = ctb.research.world(run)
    for place, player in enumerate(players):
        run.emu.mem_write(player + 0x114, bytes([place, 0]))
        run.word(player + 0x120, ctb.CORE)
    engine, client_game = run.allocate(0x400), run.allocate(0x6000)
    run.word(0x1F1D310, engine)
    run.word(engine + 0x2D0, client_game)
    game_world = client_game + 0x18
    run.word(game_world + 0x4D4C, ctb.CORE - 0x1F8)
    run.word(game_world + 0x9C, client_game)
    registry = run.allocate(0x400)
    for n in range(FIRST_BATTERY):
        run.word(registry + 4 * n, 0x0BAD0000 + n)
    run.word(ctb.CORE + ctb.REGISTRY, registry)
    run.word(ctb.CORE + ctb.REGISTRY + 4, registry + 4 * FIRST_BATTERY)
    run.word(ctb.CORE + ctb.REGISTRY + 8, registry + 0x400)
    time_rule, stubs, methods = run.allocate(0x200), run.allocate(0x10), run.allocate(0x60)
    run.emu.mem_write(stubs, b"\xC2\x0C\x00")
    for slot in range(21):
        run.word(methods + 4 * slot, stubs)
    run.word(time_rule, methods)
    run.word(time_rule + ctb.R_TYPE, 2)
    run.word(time_rule + 0x148, 3)                       # in play
    run.word(time_rule + 0x12C, 0)
    run.word(time_rule + 0x138, 900000)
    first = run.allocate(0x18)
    run.word(first, time_rule)
    run.word(first + 4, stubs)
    run.emu.mem_write(first + 0x14, b"\x01")
    run.word(ctb.CORE + ctb.research.TICK_LIST, 1)
    run.word(ctb.CORE + ctb.research.TICK_LIST + 4, first)
    run.word(ctb.CORE + ctb.research.TICK_LIST + 8, first)
    rules = run.allocate(8)
    run.word(rules, rule)
    run.word(ctb.CORE + ctb.research.RULES, rules)
    run.word(ctb.CORE + ctb.research.RULES + 4, rules + 4)
    run.span(0x2D3B2B, 0x2D3B51, {ctb.UC_X86_REG_EBP: ctb.CORE})
    registered = [run.read(registry + 4 * (FIRST_BATTERY + i)) for i in range(BATTERIES)]
    check("the batteries registered by the native set_game_world_core after the places' weapons: place p's at "
          "120 + p", registered == batteries, str([hex(r) for r in registered[:3]]))

    # The rule's state through slot 16 (the snapshot's rules loop): place 3 on the battery rung,
    # place 4 on the last gun.
    snapshot = ctb.research.FAKE
    rungs = [0] * 20
    rungs[3], rungs[4] = 30, 28
    data = bytes(rungs) + b"\0" + struct.pack("<H", 21)
    source = run.allocate(0x200)
    run.emu.mem_write(source, data)
    run.word(snapshot + 0xB7EE4, source)
    run.word(snapshot + 0xB7EEC, source + len(data))
    eip, _ = run.span(0x2D2B1A, 0x2D2B5F, {ctb.UC_X86_REG_EBP: ctb.CORE, ctb.UC_X86_REG_EBX: snapshot},
                      [0] * 0x21 + [0x7E57])
    run.answer_batteries(batteries)
    check("a world's rule state read through slot 16: place 3 on the battery, place 4 on the last gun",
          eip == 0x2D2B5F and run.read(ctb.STACK + 0x6000 + 0x58) - source == len(data))

    # Place 3 (the battery rung) and place 4 (a gun's), each holding its gun.
    def gun(r, name):
        g, methods = r.allocate(0x700), r.allocate(0x100)
        r.word(g, methods)
        r.object_methods(name, methods)
        return g
    holder, other = players[3], players[4]
    guns = {}
    for player, place in ((holder, 3), (other, 4)):
        guns[place] = gun(run, ("gun", place))
        run.word(player + HELD, guns[place])
        run.word(player + PENDING, guns[place])
        run.word(player + 0x10C, run.allocate(0x200))      # an inventory (nothing carried)

    def tick(player):
        run.emu.mem_write(player + SELECT, b"\0")
        eip, _ = run.span(PLAYER_TICK, PLAYER_TICK_PAST, {ctb.UC_X86_REG_ECX: player})
        return eip
    eip = tick(holder)
    tick(other)
    check("the tick's entry (base_player::tick 0x2DAA60): the battery rung's player has his place's battery "
          "pending and the switch looked at now (+33Eh); the last gun's player is left as he was",
          eip == PLAYER_TICK_PAST and run.read(holder + PENDING) == batteries[3] and run.read(holder + SELECT, 1) == 1
          and run.read(holder + HELD) == guns[3] and run.read(other + PENDING) == guns[4]
          and run.read(other + SELECT, 1) == 0)

    # tick_active_object, the gun firing (not ready to be put away): the battery stays pending.
    def active(player, r=run):
        r.calls = []
        r.call(TICK_ACTIVE, args=(0x1234,), regs={ctb.UC_X86_REG_EAX: player})
        return r.calls
    run.ready = False
    calls = active(holder)
    check("tick_active_object with the gun not ready to be put away: the battery not asked (its own ask says "
          "yes only through a use), it stays pending, the gun updated", run.read(holder + PENDING) == batteries[3]
          and run.read(holder + HELD) == guns[3] and not any(c[:2] == (("battery", 3), 0x0) for c in calls)
          and (("gun", 3), 0x2C) in [c[:2] for c in calls], str(calls))

    # The same objects in the original exe: the battery's ask (no use) puts the gun back.
    # The same in the original exe, the battery the game's own (victory_item 0xA042AC): its ask
    # (can_be_activated 0x300D40, no use) says no and the gun is pending again.
    player, native_battery = old.allocate(0x10000), old.allocate(0x400)
    old.word(native_battery, 0xA042AC)
    old_gun = gun(old, ("gun", 3))
    old.emu.mem_write(player + ALIVE, b"\1")
    old.word(player + HELD, old_gun)
    old.word(player + PENDING, native_battery)
    old.ready = False
    calls = active(player, old)
    check("... where the original's own ask of a battery with no use (0x300D40) puts the gun back as pending",
          old.read(player + PENDING) == old_gun and (("gun", 3), 0x2C) in [c[:2] for c in calls], str(calls))
    run.ready = True
    calls = active(holder)
    want = [(("gun", 3), 0x2C), (("gun", 3), 0x30), (("gun", 3), 0x1C, 1), ("forget", guns[3]),
            (("battery", 3), 0x10, holder), (("battery", 3), 0x14), (("battery", 3), 0x18, 1),
            (("battery", 3), 0x2C), (("battery", 3), 0x4, holder)]
    check("... ready: the game's switch, its own calls in its order: the gun put away (deactivate(1), "
          "forget_active_object), the battery held, set_user, initialize (the take), activate(1)",
          calls == want and run.read(holder + HELD) == batteries[3] and run.read(holder + PENDING) == batteries[3],
          str(calls))

    # Kept: a weapon key (the gun pending) at the next tick, and at tick_active_object's entry.
    run.word(holder + PENDING, guns[3])
    tick(holder)
    check("a weapon key while it is held: the battery pending again at the next tick (the switch not looked at "
          "for it)", run.read(holder + PENDING) == batteries[3] and run.read(holder + SELECT, 1) == 0)
    run.word(holder + PENDING, guns[3])
    calls = active(holder)
    check("... and at tick_active_object's entry: nothing asked or put away, the battery updated in hands",
          run.read(holder + HELD) == batteries[3] and run.read(holder + PENDING) == batteries[3]
          and not any(c[1] in (0x1C, 0x10) for c in calls), str(calls))

    # A dead holder: nothing of ours (the native let-go runs).
    run.emu.mem_write(holder + ALIVE, b"\0")
    run.word(holder + PENDING, 0)
    tick(holder)
    check("a dead holder: his tick leaves the hands to the game's let-go", run.read(holder + PENDING) == 0)
    run.emu.mem_write(holder + ALIVE, b"\1")

    # The drop (victory_item_core::deactivate(1) past its vtable +B4h): out of the world at once.
    run.calls = []
    eip, _ = run.span(DROPPED, DROPPED_PAST, {ctb.UC_X86_REG_EDI: batteries[3]})
    check("a battery of the race laid in the world by its drop is taken out of it at once (its own remove, "
          "vtable +A0h: the client's 0x2466E0)", run.calls == [(("battery", 3), 0xA0)] and eip == DROPPED_PAST,
          str(run.calls))
    stranger = run.make_battery()
    run.word(stranger, 0xA042AC)
    run.calls = []
    eip, _ = run.span(DROPPED, DROPPED_PAST, {ctb.UC_X86_REG_EDI: stranger})
    check("... another rule's battery is left where it lies", run.calls == [] and eip == DROPPED_PAST)

    # The icon record's carry test: no carrier mark over the battery's holder.
    inventory = run.read(holder + 0x10C)
    run.word(inventory + 0x178, batteries[3])
    eip, _ = run.span(MARK, MARK_PAST, {ctb.UC_X86_REG_ESI: holder, ctb.UC_X86_REG_EDX: inventory,
                                        ctb.UC_X86_REG_EAX: 3, ctb.UC_X86_REG_ECX: 0xCCCCCCCC})
    out = ctb.regs(run)
    check("the icon's carry test: no carrier mark over the battery's holder (CL 0, EAX the place x 3)",
          eip == MARK_PAST and out["ecx"] & 0xFF == 0 and out["eax"] == 9, f"{out}")

    # The viewer's own take (on_victory_item_put_take 0x237866): no "bring the battery to your base".
    run.messages = []
    eip, _ = run.span(0x237866, 0x23787A, {})
    check("the viewer's own take of his battery: no \"bring the battery to your base\" (the message's call "
          "skipped)", eip == 0x23787A and run.messages == [], str(run.messages))


if __name__ == "__main__":
    main()
