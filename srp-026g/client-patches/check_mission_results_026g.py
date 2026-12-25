#!/usr/bin/env python3
"""Run patch 615, a mission's report on the results screen (rust/patches/src/mission_results.rs;
../docs/notes/mission_report.md), in the default build beside the original exe.

    python check_mission_results_026g.py <original survarium.exe>

Requires Python `unicorn`. check_upgrade_value_026g.py's harness (the lobby menu and client, kernel32's log calls
stubbed), the lobby movie's Invoke recorded by its base harness (check_hide_ui_026g.py), the game's allocator
stubbed, the items dictionary's lookup (0x1F0090) and the drop item's builder (0x29F140) stood in for; the game's own
item constructor and reader run. The message's bytes are written here from the note.

- **The id**: the lobby's transport takes A8 (in the range its table object is built with, of the reliable,
  ordered class), so no transport patch is needed for it.
- **The message** (lobby_client::on_message_received 0x274A00, from its start): an A8 is taken before the jump
  table, whole or not, and the function returns (`ret 8`, EBX, ESI, EDI, EBP as at the entry), where the original
  reaches the table's jump (0x274A3F) for its premium store; an 8B and an AA reach the jump in both with the
  original's registers.
- **The call** (lobby_menu::scaleform_callback 0x28C2C0): srp_mission_report(<match>) of the report kept gives
  the movie root.srp_mission_report with its ten values, then root.srp_mission_task with seven for each task, in
  the message's order, and returns without the native dispatch; of another match, with no argument, or after an A8
  that is no report it gives nothing and returns the same way; another method reaches the native dispatch.
- **A stash's items:** after the tasks each is read by the client's inventory_item_descr::deserialize (0x1F1350)
  into a record the builder is given with the menu and its rarity; bytes that are no whole item of the dictionary's
  reach neither, and the next item still goes.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EBP, \
    UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EIP

import patch_026g as base
import check_hide_ui_026g as hide
import check_upgrade_value_026g as uv

ON_MESSAGE, JUMP = 0x274A00, 0x274A3F
MESSAGE = 0xA8
# the lobby transport's table object as its constructor writes it (mov byte [esi+5],<last id>), and its class byte
# per id (transport.md §4.1): 2 and 3 are reliable, unique and ordered
RANGE, CLASSES = 0x26F15B, 0x26E2F0
# the game's heap, where the report is kept: the allocator's slot, its malloc (ESI the allocator, EAX the size;
# `ret 4`) and free (ECX the allocator, EAX the memory)
ALLOCATOR, MALLOC, FREE = 0x1F1D9C4, 0x0E4F90, 0x1539D0
HEAP = 0x40A00000
EXTRA = 0x40900000
READER, HOLDER, VIEW, MOVIE, BODY = EXTRA + 0x100, EXTRA + 0x1000, EXTRA + 0x2000, EXTRA + 0x3000, EXTRA + 0x4000
MATCH = 0x80000123                  # past a signed 32-bit number
ASK = "srp_mission_report"
HEAD, TASK = "root.srp_mission_report", "root.srp_mission_task"


def string(text):
    raw = text.encode()
    return bytes([len(raw)]) + raw


def part(tag, content):
    return struct.pack("<BH", tag, len(content)) + content


# the lookup and the builder; the game's dictionary pointer and two entries of it (the stack flag at +22Ah)
LOOKUP, BUILDER = 0x1F0090, 0x29F140
DICTIONARY, ENTRIES = 0x40900000 + 0x6000, {18: 0x40900000 + 0x7000, 50: 0x40900000 + 0x8000}
STACKS = {18: 0, 50: 1}


def stash(rarity, item):
    content = bytes([rarity]) + item
    return struct.pack("<H", len(content)) + content


# a stack of 30, and a weapon with one modification, in the lobby's form
ROUNDS = struct.pack("<IHIBB", 7, 50, 30, 0, 0)
WEAPON = struct.pack("<IHIIIBIBB", 8, 18, 1000000, 0, 0, 1, 1290, 0, 0)
# the dictionary's two tables of modification rows (+140h and +148h, 2Ch each, the id first): state 0 and the rest
MODIFICATIONS, DEFECTS, ROW = 0x40900000 + 0x9000, 0x40900000 + 0x9800, 0x2C
ROLLED, DEFECT = [1290], [77]


def weapon(modification, state):
    return struct.pack("<IHIIIBIBB", 8, 18, 1000000, 0, 0, 1, modification, state, 0)


# a weapon with a defect
DEFECTIVE = weapon(77, 1)
# what never reaches the game: a dict id its dictionary lacks, an item a byte short, a modification its table of
# that state lacks (an unknown id; a modification's id as a defect; a defect's id as a modification)
BAD = [struct.pack("<IHIBB", 9, 999, 1, 0, 0), WEAPON[:-1], weapon(1291, 0), weapon(1290, 1), weapon(77, 0)]


def task(state, flags, done, of, title, why, words=""):
    content = bytes([state, flags, done, of]) + string(title) + bytes([why]) + string(words)
    return struct.pack("<H", len(content)) + content


TITLE = "Кур'єр " + "ї" * 120            # a title near the most a string holds
LONG = "g" * 255
TASKS = [task(1, 0, 0, 0, "Find the guide", 0), task(2, 2, 3, 5, LONG, 3, "Hawk"), task(0, 1, 0, 0, "Search", 0)]
REPORT = struct.pack("<I", MATCH) \
    + part(1, string(TITLE) + string("level_01") + bytes([2, 4]) + string("The guide is dead")) \
    + part(2, struct.pack("<IBB", 872, 1, 2)) \
    + part(3, bytes([len(TASKS)]) + b"".join(TASKS)) \
    + part(4, bytes([3, 3]) + stash(1, ROUNDS) + stash(3, WEAPON) + stash(2, DEFECTIVE))
# the same bytes' places taken by those, one report each (a report holds three)
REFUSED = [struct.pack("<I", MATCH) + part(4, bytes([1, 3]) + stash(4, item)) for item in BAD]
# what the builder is given: rarity, item id, dict id, count or condition, the modifications
BUILT = [(1, 7, 50, 30, []), (3, 8, 18, 1000000, [(1290, 0)]), (2, 8, 18, 1000000, [(77, 1)])]
TOLD = [
    (HEAD, [TITLE, "level_01", "2", "4", "The guide is dead", "872", "1", "2", "3", "3"]),
    (TASK, ["1", "0", "0", "0", "Find the guide", "0", ""]),
    (TASK, ["2", "2", "3", "5", LONG, "3", "Hawk"]),
    (TASK, ["0", "1", "0", "0", "Search", "0", ""]),
]
# a report of a head alone, after the first: nothing of the first one's stays
SHORT = struct.pack("<I", 7) + part(1, string("") + string("level_01") + bytes([0, 1]) + string(""))
SHORT_TOLD = [(HEAD, ["", "level_01", "0", "1", "", "", "", "", "", ""])]


class Run(uv.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(EXTRA, 0x10000, UC_PROT_ALL)
        self.emu.mem_map(HEAP, 0x100000, UC_PROT_ALL)
        self.word(ALLOCATOR, HEAP)
        self.next_block, self.live = HEAP + 0x100, {}
        for at in (MALLOC, FREE):
            self.emu.hook_add(UC_HOOK_CODE, self.heap, begin=at, end=at)
        self.built = []
        for at in (LOOKUP, BUILDER):
            self.emu.hook_add(UC_HOOK_CODE, self.item, begin=at, end=at)

    def item(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        argument = self.read(sp + 4)
        if address == LOOKUP:
            assert emu.reg_read(UC_X86_REG_EAX) == DICTIONARY, "the lookup in another dictionary"
            emu.reg_write(UC_X86_REG_EAX, ENTRIES.get(argument & 0xFFFF, 0))
        else:
            record = emu.reg_read(UC_X86_REG_EAX)
            assert emu.reg_read(UC_X86_REG_EDI) == uv.MENU, "the builder without the menu"
            begin, end = self.read(record + 0x14), self.read(record + 0x18)
            modifications = [(self.read(at), self.emu.mem_read(at + 4, 1)[0]) for at in range(begin, end, 8)]
            self.built.append((argument & 0xFF, self.read(record), self.read(record + 4) & 0xFFFF,
                               self.read(record + 8), modifications))
        emu.reg_write(UC_X86_REG_ESP, sp + 8)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def dictionary(self):
        self.word(self.read(uv.MENU + 0x9C) + 0x53A4, DICTIONARY)
        for at, ids, table in ((0x140, ROLLED, MODIFICATIONS), (0x148, DEFECT, DEFECTS)):
            self.word(DICTIONARY + at, table)
            self.word(DICTIONARY + at + 4, len(ids))
            for row, one in enumerate(ids):
                self.word(table + row * ROW, one)
        for dict_id, entry in ENTRIES.items():
            self.emu.mem_write(entry + 0x22A, bytes([STACKS[dict_id]]))

    def heap(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == MALLOC:
            length = emu.reg_read(UC_X86_REG_EAX)
            self.live[self.next_block] = length
            emu.reg_write(UC_X86_REG_EAX, self.next_block)
            self.next_block += (length + 0xF) & ~0xF
            pops = 4
        else:
            assert self.live.pop(emu.reg_read(UC_X86_REG_EAX), None) is not None, "freed twice"
            pops = 0
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def movie(self):
        self.word(uv.MENU + 0x690, HOLDER)
        self.word(HOLDER + 0x108, VIEW)
        self.word(VIEW + 4, MOVIE)

    def text(self, at):
        """A C string, up to the longest a report holds (the base harness's stops at 64)."""
        return bytes(self.emu.mem_read(at, 512)).split(b"\0")[0]

    def dispatch(self, id, body):
        """on_message_received(id, reader) from its start: where it stopped, what it popped, the registers."""
        self.emu.mem_write(BODY, body)
        self.emu.mem_write(READER, struct.pack("<III", BODY, BODY, len(body)))
        sp = hide.STACK + 0x8000
        self.emu.mem_write(hide.STACK, bytes(0x10000))
        for i, word in enumerate((hide.SENTINEL, id, READER)):
            self.word(sp + 4 * i, word)
        regs, esp = self.run(ON_MESSAGE, (hide.SENTINEL, JUMP), sp, {**hide.GAME, UC_X86_REG_ECX: uv.LOBBY})
        return self.stopped, esp - sp, regs

    def ask(self, arguments, method=ASK):
        popped, regs, events, begun, sent, applied, copies, _ = self.call(method, arguments)
        told = self.invokes()                             # (the movie, the function, its values)
        assert all(movie == MOVIE for movie, _, _ in told), told
        return popped, regs, events, (begun, sent, applied, copies), [(name, list(v)) for _, name, v in told]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, ours = Run(original), Run(bytes(built))
    for r in (stock, ours):
        r.lobby(uv.inventory())
        r.movie()
        r.dictionary()
    failed = 0

    def report(ok, what, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    kept = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)
    entry = tuple(hide.GAME[r] for r in kept)

    print("the message (lobby_client::on_message_received 0x274A00)")

    def message_case(what, id, body, taken):
        a, b = stock.dispatch(id, body), ours.dispatch(id, body)
        stock_jumps = a[0] == JUMP and a[2][UC_X86_REG_ECX] == id - 0x80
        if taken:
            ok = b[0] == hide.SENTINEL and b[1] == 4 + 8 and tuple(b[2][r] for r in kept) == entry
        else:
            ok = b[0] == JUMP and a[1] == b[1] and all(a[2][r] == b[2][r] for r in a[2])
        report(ok and stock_jumps, what, f"{hex(b[0])} {b[1]}")

    message_case("8B (the money) to its case, as the original", 0x8B, b"\x10\x27\0\0", False)
    message_case("AA (signed out) to its case, as the original", 0xAA, b"", False)

    ranged = bytes(ours.emu.mem_read(RANGE, 16))
    first, last = (ranged[ranged.index(b"\xc6\x46" + bytes([at])) + 3] for at in (4, 5))
    group = ours.emu.mem_read(CLASSES + MESSAGE - 0x2E, 1)[0]
    report(first <= MESSAGE <= last and group in (2, 3), "the transport takes A8, reliable and ordered",
           f"range {first:#x}..{last:#x}, class {group}")

    print("the call (lobby_menu::scaleform_callback 0x28C2C0)")
    uint = lambda n: (uv.GFX_UINT, n)

    def ask_case(what, arguments, want):
        popped, regs, events, sent, told = ours.ask(arguments)
        ok = popped == 4 + 0x10 and regs[UC_X86_REG_EAX] == 1 and tuple(regs[r] for r in kept) == entry \
            and events == [] and not any(sent)
        report(ok and told == want, f"{what}: {len(told)} calls of the movie", told if told != want else (popped, events))

    ask_case("before any report: nothing", (uint(MATCH),), [])
    message_case("A8 (a report) taken; the original goes to its premium store", MESSAGE, REPORT, True)
    ask_case("its match's ask: the head, then each task", (uint(MATCH),), TOLD)
    report(ours.built == BUILT, "then each stash's item, read by the game, to its builder", str(ours.built))
    ours.built.clear()
    for number, refused in enumerate(REFUSED):
        ours.dispatch(MESSAGE, refused)
        ours.ask((uint(MATCH),))
        report(ours.built == [], f"item {number} that is not the game's: not to its reader or builder", str(ours.built))
        ours.built.clear()
    ours.dispatch(MESSAGE, REPORT)
    ask_case("asked again, as a Number", ((uv.GFX_NUMBER, float(MATCH)),), TOLD)
    ask_case("another match's ask: nothing", (uint(MATCH + 1),), [])
    ask_case("no argument: nothing", (), [])
    message_case("A8 (a head alone) taken", MESSAGE, SHORT, True)
    ask_case("its match's ask: the head, nothing of the report before", (uint(7),), SHORT_TOLD)
    ask_case("the match before: gone", (uint(MATCH),), [])
    report(list(ours.live.values()) == [len(SHORT)], "one report on the game's heap, the one before freed",
           str(ours.live))
    message_case("A8 one byte short taken", MESSAGE, REPORT[:-1], True)
    ask_case("its match's ask: nothing", (uint(MATCH),), [])

    results = [r.ask((uint(MATCH),), "start_decal_edit") for r in (stock, ours)]
    (a_popped, a_regs, a_events, _, a_told), (b_popped, b_regs, b_events, _, b_told) = results
    report(a_popped == b_popped and a_events == b_events and len(a_events) == 1 and a_regs == b_regs
           and a_told == b_told == [], "another method: on to the native dispatch as in the original")

    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
