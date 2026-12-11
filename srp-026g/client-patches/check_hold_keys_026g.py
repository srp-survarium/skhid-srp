#!/usr/bin/env python3
"""Run patch 258 (a key's tap and its hold are two bindings: rust/patches/src/hold_keys.rs, the Bindings
window's calls in key_bindings.rs) in the default build on made-up game objects, beside the original.

    python check_hold_keys_026g.py <original survarium.exe>

Written 2026-11-29; first passed 2026-12-11, when two harness faults were found (F6 was use_medkit's and
the harness's next_player's at once, which bind_key never leaves; the hud's movie written over the network
client's local player), neither a state of the game.

Requires Python `unicorn`. The exe's sections are loaded as they are, the arena with them;
check_item_hotkeys_026g.py's harness (the handler, the kit, the builder), with the machine's clock the
harness's (QueryPerformanceCounter, 1000 ticks a second: a tick is a millisecond). The game's own code
runs:

- the Bindings window's calls (game_options::scaleform_callback 0x1FF5D0 to its ret 10h) with a menu
  whose controls' rows have W for forward and 3 for quick_use_1: srp_bind_hold gives a key to a hold
  in the window's table and answers root.srp_keys (its H line the key's name, a P line while it
  waits for Apply); the Settings' cancel_changes throws it away and accept_changes puts it in effect
  (user.cfg saved once), each heard at the callback's site alone; a key whose action is
  held down (W), a mouse button and a code the binder lacks are refused (an R line, nothing bound); a
  key that is another hold's is asked about (a C line, nothing moved) and srp_move_hold moves it;
  srp_unbind_hold clears it; srp_hold_wait shows in the table (a W line) and the next key pressed in
  the menu (game_options::on_keyboard_action 0x2015E0 to its ret 0Ch) is that hold's, the key taken
  (AL 1), Esc ends the wait with no key, a refused key leaves it waiting, a key's up or a press with no
  wait goes on as the original (the site's five bytes, registers kept); the original ignores the
  calls;
- the keys, frame by frame as the input world hands them out (input_world::tick 0x3B7BD0's order): the
  ring emptied and the mask zeroed (on_before_processing 0x241094..0x2410DB), the keyboard's own
  process (0x3B9AF0: each polled event to the handler's on_keyboard_action 0x23FE00, then kind 3 for
  every key down) on a made-up keyboard (its states and events written as keyboard::execute 0x3B8D20
  writes them), on_after_processing's first instructions (0x241170..0x24117B: the frame's hook), then
  process_first_person_mode (0x241250, no keyboard look) and the mask it made (+33Ch):
  - a key with no hold (4, quick_use_2; W, forward; with holds bound on other keys): every frame's
    ring and mask are the original's, event by event: no delay, nothing added;
  - a tap of a key with a hold (3: tap quick_use_1, hold quick_use_4): nothing while it is down, the
    tap's bit in the release's frame and the next (the original's shortest press of 3: down, then up),
    never the hold's;
  - a hold of it: nothing before a held tick at 400 ms, then the hold's bit every frame to the
    release's, as the original's 6 (quick_use_4) pressed at that frame; never the tap's;
  - a release in the frame the time is reached (no held tick saw it): a tap;
  - a hold of spot (on R: tap reload): spot's bit in the frame it fires alone (the builder takes its
    down); a hold of use (on G): its down, its held state every frame and its up in the ring, as a
    key's own (the ring alone: other patches read the world for use's bit at the builder's end);
  - a key with a hold and no action of its own (F5): nothing at a tap, its hold at the time;
  - a key whose own action is held down (W given a hold by a stale table: bound first, its action
    after): the original's frames, its hold never fires;
  - the focus lost while a key with a hold is down (the keyboard's states cleared and no event, as
    execute leaves them, 0x3B9054..0x3B9066): no bit then or after, before or past the time, pressed
    or holding; the key down again with no down event is a press from then;
  - an item key's tap (F6: tap use_medkit, hold reload): the quick bit of its item's slot;
  - the Settings' slider (srp_hold_time: root.srp_slider_option with its label, the saved hundredths
    of a second, 20 to 100 and the default 40; a position set and saved, a text that is no position
    refused) and, at 0.2 s, the hold of 3 two frames in;
  - the hud told root.srp_hold_charge(place, permille): the cell of what the hold fires, never the
    tap's (a quick use's own cell; the crosshair, 6, for
    a hold with none: spot, reload, use) from the press, its fill by the time, 1000 when the hold fires, 0 when a press
    ends without one; nothing for a key with no hold.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EIP, \
    UC_X86_REG_ESP

import patch_026g as base
import check_hide_ui_026g as hide
import check_blackout_026g as blackout
import check_item_hotkeys_026g as items

HOLD_TIME = 400                                     # hold_keys.rs's HOLD_TIME_MS
KEY_ACTION, KEY_SITE, KEY_PAST = 0x23FE00, 0x23FE37, 0x23FE3C   # on_keyboard_action; hold_keys.key
FRAME_SITE, FRAME_PAST = 0x241170, 0x24117B         # on_after_processing's start: hold_keys.frame
PROCESS = 0x3B9AF0                                  # keyboard::process (thiscall keyboard; the handlers; ret 4)
HANDLER_VTABLE = 0xA04048                           # player_input_handler's: slot 0 on_keyboard_action
CALLBACK = 0x1FF5D0                                 # game_options::scaleform_callback (ret 10h)
MENU_KEY, MENU_SITE, MENU_PAST = 0x2015E0, 0x2015E3, 0x2015E8   # game_options::on_keyboard_action; options.key
TRANSLATE, SAVE = 0x1FF0F0, 0x1E9030
CALLER = 0xB07018                                   # the callback's first argument (a static object)
ASSIGN_TABLE, ASSIGN_COUNT = 0x2013C0, 0x20140D     # assign_binding's controls: the table, its count (a byte)
# the menu's objects (their own pages; the kit's are check_item_hotkeys_026g.py's WORLD), and the game's
# network client: its own page, not the kit's at WORLD+200h, where the game world's hud (+1FCh) has its movie
MENU = 0x27000000
GAME, MOVIE, HOLDER, VIEW, ARGS, TEXT, KEYBOARD, HANDLERS, CLIENT = (MENU + 0x10000 * i for i in range(9))
OPTIONS = GAME + 0x57F4                             # the main menu, inside the game; its interface at +4
DOWN, UP, HELD = 1, 2, 3                            # a key's kind (input::enum_keyboard_action)
# actions
FORWARD, RELOAD, SPOT, GRENADE, USE, NEXT_PLAYER = 0x0B, 0x27, 0x22, 0x20, 0x35, 0x17
QUICK_1, QUICK_2, QUICK_4, USE_MEDKIT = 0x39, 0x3A, 0x3C, 0x4E
BIT = {FORWARD: 1, RELOAD: 1 << 6, SPOT: 1 << 28, GRENADE: 1 << 23, USE: 1 << 21,
       QUICK_1: 1 << 14, QUICK_2: 1 << 15, QUICK_4: 1 << 17}
CROSSHAIR = 6                                       # root.srp_hold_charge's place past the six quick slots
HOLDS = list(range(0x39, 0x3F)) + list(range(0x4A, 0x5A)) + [0x20, 0x22, 0x1D, 0x1E, 0x27, 0x35]


class Game(items.Game):
    """A handler that lives from frame to frame, a keyboard that hands it its keys, and the main menu."""

    def __init__(self, data):
        super().__init__(data)
        self.data = data
        self.emu.mem_map(MENU, 0x90000, UC_PROT_ALL)
        self.saves = 0
        for stub in (TRANSLATE, SAVE, hide.SCANF):
            self.emu.hook_add(UC_HOOK_CODE, self.engine, begin=stub, end=stub)
        self.dik = {name: struct.unpack_from("<I", data, hide.file_at(data, hide.key_entry(data, name=name) + 4))[0]
                    for name in (b"k3", b"k4", b"k6", b"kW", b"kR", b"kG", b"kF5", b"kF6", b"kF7", b"kESCAPE")}

    def text(self, at):
        return bytes(self.emu.mem_read(at, 0x2000)).split(b"\0")[0]

    def engine(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        pops = 0
        if address == TRANSLATE:                       # thiscall (translator; key, out), ret 8: the key itself
            emu.mem_write(self.read(sp + 8), self.text(self.read(sp + 4))[:0x1F0] + b"\0")
            pops = 8
        elif address == hide.SCANF:                    # bind_key's sscanf_s(text, "%255s %255s", a, 256, b, 256)
            assert self.text(self.read(sp + 8)) == b"%255s %255s"
            words = self.text(self.read(sp + 4)).split()
            for i, word in enumerate(words[:2]):
                emu.mem_write(self.read(sp + 12 + 8 * i), word[:255] + b"\0")
            emu.reg_write(UC_X86_REG_EAX, min(len(words), 2))
        else:                                          # save_user_config, no arguments
            self.saves += 1
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def call_at(self, start, args, regs=None):
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        for i, value in enumerate(args):
            self.word(sp + 4 + 4 * i, value)
        after, end = self.run(start, (hide.SENTINEL,), sp, {**hide.GAME, **(regs or {})})
        assert self.stopped == hide.SENTINEL, hex(start)
        return after, end - sp

    # ---- the binder ----

    def bind(self, action, name):
        """`bind <action> <name>` as user.cfg and the Controls' Apply run it: the game's bind_key (0x207DC0),
        which gives `action` the key and takes it from every other binding whose kinds meet its own (the
        harness's binder has F6 on next_player, the game's default). Its first run's defaults are set already,
        as in a game past user.cfg."""
        line = self.text(self.read(self.read(hide.BINDER + 12 * action))) + b" " + name
        self.word(hide.DEFAULTS_SET, 1)
        self.emu.mem_write(TEXT + 0x800, line + b"\0")
        _, popped = self.call_at(hide.BIND_KEY, (TEXT + 0x800, 0), {UC_X86_REG_ECX: hide.BINDER})
        assert popped == 12 and self.read(hide.BINDER + 12 * action + 4) == hide.key_entry(self.data, name=name), line

    # ---- the main menu ----

    def menu(self, rows):
        """The game, its main menu (the movie's holder at +0Ch, the game at +34h, shown) and the controls'
        rows' keys as the menu has them: {action: key name}."""
        self.emu.mem_write(GAME, bytes(0x10000))
        self.word(GAME + 0x5344, hide.BINDER)
        self.word(OPTIONS + 0x0C, HOLDER)
        self.word(OPTIONS + 0x34, GAME)
        self.word(OPTIONS + 0x3C, 0x48)                # no key awaited by the stock wait
        self.emu.mem_write(OPTIONS + 0x44, b"\x01")
        self.word(HOLDER + 0x108, VIEW)
        self.word(VIEW + 0x04, MOVIE)
        table, count = self.read(ASSIGN_TABLE), self.read(ASSIGN_COUNT) & 0xFF
        for i in range(count):
            row = table + 0x68 * i
            name = rows.get(self.read(row), b"")
            begin = self.read(row + 0x10)              # the row's key, a buffer_string {begin, end, capacity's end}
            if begin:
                self.emu.mem_write(begin, name + b"\0")
                self.word(row + 0x14, begin + len(name))

    def table(self):
        """The last root.srp_keys the movie was told: its lines of each kind, the K and A lines aside."""
        told = [values for movie, method, values in self.invokes() if (movie, method) == (MOVIE, "root.srp_keys")]
        if not told:
            return None
        lines = [line.split("\t") for line in told[-1][0].split("\n") if line]
        return {kind: [line[1:] for line in lines if line[0] == kind] for kind in "HWRCTP"}

    def callback(self, method, argument=None):
        """scaleform_callback(caller, method, arguments, count) on the menu's interface; the table told."""
        self.emu.mem_write(TEXT, method.encode() + b"\0")
        count = 0
        if argument is not None:
            self.emu.mem_write(TEXT + 0x100, argument.encode() + b"\0")
            self.emu.mem_write(ARGS, struct.pack("<IIIIII", 0, 6, TEXT + 0x100, 0, 0, 0))
            count = 1
        _, popped = self.call_at(CALLBACK, (CALLER, TEXT, ARGS, count), {UC_X86_REG_ECX: OPTIONS + 4})
        assert popped == 4 + 0x10, popped
        return self.table()

    def settle(self, method):
        """The Settings' Apply (accept_changes) or Cancel (cancel_changes) as the patch hears it: the callback's
        site alone (its hook chain, to the six bytes' end; the game's own handling of the call is not run)."""
        self.emu.mem_write(TEXT, method.encode() + b"\0")
        self.emu.mem_write(ARGS, struct.pack("<IIIIII", 0, 3, 1, 0, 0, 0))
        sp = hide.STACK + 0x8000
        for i, value in enumerate((hide.SENTINEL, CALLER, TEXT, ARGS, 1)):
            self.word(sp + 4 * i, value)
        self.run(CALLBACK, (CALLBACK + 6,), sp, {**hide.GAME, UC_X86_REG_ECX: OPTIONS + 4})
        assert self.stopped == CALLBACK + 6, method

    def slider(self, argument=None):
        """The hold time's slider's call (srp_hold_time[, hundredths]): each root.srp_slider_option told."""
        self.callback("srp_hold_time", argument)
        return [values for movie, method, values in self.invokes() if (movie, method) == (MOVIE, "root.srp_slider_option")]

    def menu_key(self, dik, kind=DOWN):
        """game_options::on_keyboard_action with a hold's wait on: AL, the bytes popped, the table told."""
        after, popped = self.call_at(MENU_KEY, (KEYBOARD, dik, kind), {UC_X86_REG_ECX: OPTIONS})
        return after[UC_X86_REG_EAX] & 0xFF, popped, self.table()

    def menu_key_site(self, dik, kind):
        """The site's five bytes alone (cmp dword [ebx+3Ch],48h / push edi): what they leave."""
        sp = hide.STACK + 0x8000
        for i, value in enumerate((0x0B0B0B0B, hide.SENTINEL, KEYBOARD, dik, kind)):
            self.word(sp + 4 * i, value)
        regs, esp = self.run(MENU_SITE, (MENU_PAST,), sp, {**hide.GAME, UC_X86_REG_EBX: OPTIONS})
        return self.stopped, regs, esp - sp, self.read(esp), self.table()

    # ---- the keys ----

    def match(self, kit=items.KITS[0], hud=True):
        """A match's start: the kit, the handler empty (its kinds the player's 4), its game's binder, the
        hud's movie, the keyboard with every key up, the clock at 1000 ms."""
        self.kit(*kit[1:])
        handler = hide.HANDLER
        self.emu.mem_write(handler, bytes(0x1000))
        self.word(handler, HANDLER_VTABLE)
        self.word(handler + 0x334, items.GW)
        self.word(handler + 0x360, 4)
        held = handler + 0x800
        self.word(handler + items.HELD, held)
        self.word(handler + items.HELD + 4, held)
        self.word(items.GAMEOBJ + 0x5344, hide.BINDER)
        self.word(items.GAMEOBJ + 0x53AC, CLIENT)      # its network client, the local player at +4
        self.word(CLIENT + 4, items.PLAYER)
        self.movies(items.GW + 0x1FC, hud, False)
        self.emu.mem_write(KEYBOARD, bytes(0x1000))
        self.word(KEYBOARD + 0x918, 0x77777777)        # the input world it hands the handlers
        self.word(HANDLERS, HANDLERS + 0x10)           # the handlers: begin, end; the player's alone
        self.word(HANDLERS + 4, HANDLERS + 0x14)
        self.word(HANDLERS + 0x10, handler)
        self.ticks = 1000

    def lose_focus(self):
        """keyboard::execute on a lost device (0x3B9054..0x3B9066): Acquire, the states cleared, no event."""
        self.emu.mem_write(KEYBOARD + 4, bytes(0x400))

    def ring(self):
        """The frame's events, oldest first: [(action, state)]."""
        handler = hide.HANDLER
        end, at, out = self.read(handler + 0x98), self.read(handler + 0x9C), []
        while at != end:
            out.append((self.read(handler + 0xA0 + 8 * at), self.read(handler + 0xA4 + 8 * at)))
            at = (at + 1) % 0x41
        return out

    def frame(self, events=(), ms=16, build=True):
        """A frame `ms` after the last: `events` [(DIK, down)] polled, as keyboard::execute leaves them.
        The ring before the builder, the mask (None without `build`: the ring alone, for an action whose
        bit other patches' hooks at the builder's end read the world for), the hud's charges told,
        whether every call came back."""
        handler = hide.HANDLER
        self.ticks += ms
        # on_before_processing (0x241094..0x2410DB): the ring emptied, the mask zeroed
        self.word(handler + 0x98, 0)
        self.word(handler + 0x9C, 0)
        self.word(handler + blackout.INPUT_MASK, 0)
        for i, (dik, down) in enumerate(events):
            data = 0x80 if down else 0
            self.emu.mem_write(KEYBOARD + 0x408 + 0x14 * i, struct.pack("<II", dik, data))
            self.word(KEYBOARD + 4 + 4 * dik, data)
        self.word(KEYBOARD + 0x404, len(events))
        _, popped = self.call_at(PROCESS, (HANDLERS,), {UC_X86_REG_ECX: KEYBOARD})
        told = self.charges()
        kept = popped == 8 and self.read(KEYBOARD + 0x404) == 0
        sp = hide.STACK + 0x8000
        self.run(FRAME_SITE, (FRAME_PAST,), sp, {**hide.GAME, UC_X86_REG_ECX: handler})
        kept = kept and self.stopped == FRAME_PAST
        told += self.charges()
        ring = self.ring()
        if not build:
            return ring, None, told, kept
        for i, value in enumerate((hide.SENTINEL, handler, 0)):
            self.word(sp + 4 * i, value)
        regs, esp = self.run(items.BUILDER, (hide.SENTINEL,), sp, dict(hide.GAME))
        kept = kept and self.stopped == hide.SENTINEL and esp == sp + 12
        return ring, self.read(handler + blackout.INPUT_MASK), told, kept

    def charges(self):
        return [values for movie, method, values in self.invokes()
                if (movie, method) == (hide.HUD_MOVIE, "root.srp_hold_charge")]

    def frames(self, script, ms=16, build=True):
        """Frames of `script`: each a list of (DIK, down) polled, or "lost" (the focus lost before it).
        [(ring, mask, charges)], and whether every call came back."""
        out, kept = [], True
        for events in script:
            if events == "lost":
                self.lose_focus()
                events = ()
            ring, mask, told, back = self.frame(events, ms, build)
            out.append((ring, mask, told))
            kept = kept and back
        return out, kept

    def key_site(self, action, dik, kind):
        """hold_keys.key's five bytes alone (mov edi,eax / cmp edi,49h) for a key: what they leave."""
        frame, sp = hide.STACK + 0xA000, hide.STACK + 0x8000
        self.word(frame + 0x0C, dik)
        self.word(frame + 0x10, kind)
        regs, esp = self.run(KEY_SITE, (KEY_PAST,), sp, {**hide.GAME, UC_X86_REG_EAX: action, UC_X86_REG_EBX: hide.HANDLER,
                                                         UC_X86_REG_EBP: frame})
        return self.stopped, regs, esp - sp


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    stock, ours = Game(original), Game(built)
    key = ours.dik
    k3, k4, k6, w, r, g, f5, f6, f7, esc = (key[name] for name in (b"k3", b"k4", b"k6", b"kW", b"kR", b"kG", b"kF5",
                                                                  b"kF6", b"kF7", b"kESCAPE"))
    # the keys' own bindings, in both games: 3, 4 and 6 the quick uses 1, 2 and 4, W forward, R reload,
    # G the grenade, F6 use_medkit (the build's alone: patch 149's action, F6 taken from next_player); F5
    # and F7 none
    for run in (stock, ours):
        for action, name in ((QUICK_1, b"k3"), (QUICK_2, b"k4"), (QUICK_4, b"k6"), (FORWARD, b"kW"), (RELOAD, b"kR"),
                             (GRENADE, b"kG")):
            run.bind(action, name)
    ours.bind(USE_MEDKIT, b"kF6")
    report(ours.read(hide.BINDER + 12 * NEXT_PLAYER + 4) == 0,
           "bind use_medkit kF6 (bind_key 0x207DC0): F6 taken from next_player, its default, so F6 is use_medkit's")

    print("the Bindings window's calls (scaleform_callback 0x1FF5D0; key_bindings.rs, hold_keys.rs)")
    for run in (stock, ours):
        run.menu({FORWARD: b"kW", QUICK_1: b"k3", RELOAD: b"kR", GRENADE: b"kG", USE_MEDKIT: b"kF6"})
    named = lambda table: {int(action): name for action, name, _ in table["H"] if name}
    table = ours.callback("srp_keys")
    report(table is not None and [(int(action), tap) for action, _, tap in table["H"]]
           == [(action, "0" if action == USE else "1") for action in HOLDS] and named(table) == {}
           and table["T"] == [["hold", "st_srp_hold_row"], ["move", "st_srp_hold_move"], ["key", "st_srp_key_hold"]]
           and not table["W"] and not table["R"] and not table["C"],
           f"srp_keys: the {len(HOLDS)} holds, none bound (each a press a hold key can have as its own action, but "
           "use), the three texts, no wait")
    table = ours.callback("srp_bind_hold", f"{QUICK_4} {k3}")
    report(named(table) == {QUICK_4: "k3"} and ours.saves == 0 and table["P"] and not table["R"] and not table["C"],
           f"srp_bind_hold quick_use_4 on 3 (its own action quick_use_1, a press): the window's, for Apply (a P "
           f"line), nothing saved yet ({named(table)}, {ours.saves})")
    ours.settle("cancel_changes")
    table = ours.callback("srp_keys")
    report(named(table) == {} and not table["P"] and ours.saves == 0, "Cancel (cancel_changes): the window's hold gone")
    ours.callback("srp_bind_hold", f"{QUICK_4} {k3}")
    ours.settle("accept_changes")
    table = ours.callback("srp_keys")
    report(named(table) == {QUICK_4: "k3"} and not table["P"] and ours.saves == 1,
           "Apply (accept_changes): in effect, user.cfg saved once, nothing pending")
    refused = []
    for what, code in (("W, forward: held down for what it does", w), ("a mouse button", 0x151),
                       ("Esc", esc), ("a code the binder lacks", 0xFE)):
        ours.saves = 0
        table = ours.callback("srp_bind_hold", f"{QUICK_2} {code}")
        refused.append(table["R"] == [[str(code)]] and named(table) == {QUICK_4: "k3"} and ours.saves == 0)
    report(all(refused), f"srp_bind_hold refused, an R line and nothing bound or saved: W (forward: held down for "
                         f"what it does), a mouse button, Esc, a code the binder lacks ({refused})")
    table = ours.callback("srp_bind_hold", f"{QUICK_2} {f5}")
    report(named(table) == {QUICK_4: "k3", QUICK_2: "kF5"}, "srp_bind_hold quick_use_2 on F5 (no action of its own): bound")
    ours.saves = 0
    table = ours.callback("srp_bind_hold", f"{QUICK_1} {k3}")
    report(table["C"] == [[str(QUICK_1), str(k3), str(QUICK_4)]] and named(table) == {QUICK_4: "k3", QUICK_2: "kF5"}
           and ours.saves == 0,
           "srp_bind_hold quick_use_1 on 3, quick_use_4's: asked (a C line), nothing moved or saved")
    table = ours.callback("srp_move_hold", f"{QUICK_1} {k3}")
    report(named(table) == {QUICK_1: "k3", QUICK_2: "kF5"} and ours.saves == 0 and not table["C"],
           "srp_move_hold quick_use_1 on 3: moved from quick_use_4, for Apply")
    table = ours.callback("srp_unbind_hold", str(QUICK_1))
    report(named(table) == {QUICK_2: "kF5"}, "srp_unbind_hold quick_use_1: no key")
    for bad in ("", "x", f"{FORWARD} {k4}", f"{QUICK_1}", f"{QUICK_1}  {k4}"):
        table = ours.callback("srp_bind_hold", bad)
        if named(table) != {QUICK_2: "kF5"} or table["R"] or table["C"]:
            report(False, f"srp_bind_hold {bad!r} changed something: {table}")
    report(True, "srp_bind_hold with no text, no number, an action no hold has (forward) or one number: nothing")
    # the wait: the next key pressed in the menu
    table = ours.callback("srp_hold_wait", str(QUICK_4))
    report(table["W"] == [[str(QUICK_4)]], "srp_hold_wait quick_use_4: a W line")
    stopped, regs, moved, top, told = ours.menu_key_site(k3, UP)
    stock_site = stock.menu_key_site(k3, UP)
    report((stopped, regs, moved, top) == stock_site[:4] and told is None,
           "a key's up while it waits: the site's bytes as the original's (registers, stack), nothing told")
    al, popped, table = ours.menu_key(w)
    report((al, popped) == (1, 16) and table["R"] == [[str(w)]] and table["W"] == [[str(QUICK_4)]]
           and named(table) == {QUICK_2: "kF5"},
           "W pressed while it waits: taken (AL 1, ret 0Ch), refused (an R line), still waiting")
    al, popped, table = ours.menu_key(k3)
    report((al, popped) == (1, 16) and named(table) == {QUICK_4: "k3", QUICK_2: "kF5"} and not table["W"],
           "3 pressed while it waits: taken, quick_use_4's hold, the wait over")
    stopped, regs, moved, top, told = ours.menu_key_site(k4, DOWN)
    stock_site = stock.menu_key_site(k4, DOWN)
    report((stopped, regs, moved, top) == stock_site[:4] and told is None,
           "a key pressed with no wait: the site's bytes as the original's, nothing told")
    ours.callback("srp_hold_wait", str(SPOT))
    al, popped, table = ours.menu_key(esc)
    report((al, popped) == (1, 16) and not table["W"] and named(table) == {QUICK_4: "k3", QUICK_2: "kF5"},
           "Esc while it waits: taken, the wait over, nothing bound")
    for action, dik in ((SPOT, r), (USE, g), (RELOAD, f6)):
        ours.callback("srp_bind_hold", f"{action} {dik}")
    ours.settle("accept_changes")
    table = ours.callback("srp_keys")
    report(named(table) == {QUICK_4: "k3", QUICK_2: "kF5", SPOT: "kR", USE: "kG", RELOAD: "kF6"},
           f"the holds for the keys' frames: 3 quick_use_4, F5 quick_use_2, R spot, G use, F6 reload ({named(table)})")
    stock_told = [stock.callback(name, argument) for name, argument in
                  (("srp_bind_hold", f"{QUICK_4} {k3}"), ("srp_hold_wait", str(QUICK_4)), ("srp_unbind_hold", str(QUICK_4)),
                   ("srp_move_hold", f"{QUICK_4} {k3}"))]
    report(stock_told == [None] * 4, "the original ignores the four calls")

    print("the hold time's slider (srp_hold_time; hold_keys.rs's on_time_call)")
    slider_told = lambda saved: [("srp_hold_time", "st_srp_hold_time_option", str(saved), "20", "100", "40")]
    ours.saves = 0
    report(ours.slider() == slider_told(40) and ours.saves == 0,
           "srp_hold_time: root.srp_slider_option with its label, 40 hundredths saved, 20 to 100, 40 the default")
    refused = [ours.slider(bad) == slider_told(40) for bad in ("42", "15", "105", "x", "")]
    report(all(refused) and ours.saves == 0,
           f"srp_hold_time 42, 15, 105, x and no text (no position of the slider): nothing set or saved ({refused})")
    report(ours.slider("20") == slider_told(20) and ours.saves == 1 and ours.slider() == slider_told(20),
           "srp_hold_time 20: set, user.cfg saved once, answered again")
    report(ours.slider("40") == slider_told(40), "srp_hold_time 40: the default again, for the keys' frames")
    report(stock.slider() == [], "the original ignores the call")

    print("the keys, frame by frame (keyboard::process 0x3B9AF0, on_keyboard_action 0x23FE00, the frame's hook "
          "0x241170, process_first_person_mode 0x241250)")
    down, up = lambda dik: (dik, True), lambda dik: (dik, False)

    def both(script, ms=16):
        for run in (stock, ours):
            run.match()
        (a, a_kept), (b, b_kept) = stock.frames(script, ms), ours.frames(script, ms)
        return a, b, a_kept and b_kept

    def played(script, ms=16, run=ours):
        run.match()
        out, kept = run.frames(script, ms)
        return [mask for _, mask, _ in out], [told for _, _, told in out], kept

    # keys with no hold: the original's rings and masks, frame by frame
    for what, dik, action in (("4 (quick_use_2)", k4, QUICK_2), ("W (forward)", w, FORWARD)):
        a, b, kept = both([[down(dik)], [], [], [up(dik)], [], [down(dik), up(dik)], []])
        want = [[(action, 0), (action, 2)], [(action, 2)], [(action, 2)], [(action, 1)], [], [(action, 0), (action, 1)], []]
        report(kept and [(ring, mask) for ring, mask, _ in a] == [(ring, mask) for ring, mask, _ in b]
               and [ring for ring, _, _ in b] == want and all(not told for _, _, told in b)
               and [mask for _, mask, _ in b] == [BIT[action]] * 4 + [0, BIT[action], 0],
               f"{what}, no hold: every frame's events and mask the original's (down, held, held, up, nothing, down "
               f"and up in one frame, nothing), the hud told nothing")
    regs = ours.key_site(QUICK_2, k4, DOWN)
    report(regs == stock.key_site(QUICK_2, k4, DOWN) and regs[0] == KEY_PAST,
           "its site's five bytes alone: registers and stack as the original's")

    # a tap of 3 (tap quick_use_1, hold quick_use_4)
    masks, told, kept = played([[down(k3)], [], [up(k3)], [], []])
    stock_masks, _, _ = played([[down(k3)], [up(k3)], []], run=stock)
    report(kept and masks == [0, 0, BIT[QUICK_1], BIT[QUICK_1], 0] and masks[2:] == stock_masks
           and told == [[(3, 1)], [(3, 40)], [(CROSSHAIR, 0)], [], []],
           f"a tap of 3 (32 ms): nothing while down, quick_use_1's bit in the release's frame and the next, as the "
           f"original's shortest press of 3 ({[hex(m) for m in masks]}); the hud: the hold's cell (quick_use_4's, 4) from the press, its fill, "
           f"then none ({told})")
    masks, _, kept = played([[down(k3), up(k3)], [], []])
    report(kept and masks == [BIT[QUICK_1], BIT[QUICK_1], 0], "3 down and up within one frame: the same two frames")
    # a hold of 3: 100 ms frames, the tick at 400 ms fires
    script = [[down(k3)], [], [], [], [], [], [up(k3)], []]
    masks, told, kept = played(script, ms=100)
    stock_masks, _, _ = played([[], [], [], [], [down(k6)], [], [up(k6)], []], ms=100, run=stock)
    report(kept and masks == [0, 0, 0, 0] + [BIT[QUICK_4]] * 3 + [0] and masks == stock_masks
           and told == [[(3, 1)], [(3, 250)], [(3, 500)], [(3, 750)], [(3, 1000)], [], [], []],
           f"a hold of 3: nothing before the held tick at {HOLD_TIME} ms, then quick_use_4's bit to the release's "
           f"frame, as the original's 6 pressed at that frame; never quick_use_1's ({[hex(m) for m in masks]}); the "
           f"hud: the fill, then 1000 ({told})")
    # released in the frame the time is reached: the up comes before any held tick sees it
    masks, _, kept = played([[down(k3)], [], [], [], [up(k3)], [], []], ms=100)
    report(kept and masks == [0, 0, 0, 0, BIT[QUICK_1], BIT[QUICK_1], 0],
           f"3 released in the frame at {HOLD_TIME} ms: a tap (no gap, no hold)")
    masks, _, kept = played([[down(k3)], [], [], [up(k3)], []], ms=133)
    report(kept and masks == [0, 0, 0, BIT[QUICK_1], BIT[QUICK_1]],
           "3 released at 399 ms, the last held tick at 266 ms: a tap")
    # a hold of spot on R (tap reload), of use on G (tap the grenade)
    masks, _, kept = played([[down(r)], [], [], [], [], [], [up(r)], []], ms=100)
    report(kept and masks == [0, 0, 0, 0, BIT[SPOT], 0, 0, 0],
           f"a hold of R (spot): spot's bit in the frame it fires alone, as a press of Q; never reload's "
           f"({[hex(m) for m in masks]})")
    masks, _, kept = played([[down(r)], [up(r)], [], []])
    report(kept and masks == [0, BIT[RELOAD], BIT[RELOAD], 0], "a tap of R: reload's bit, two frames")
    # (the ring alone: use's bit is read against the world by other patches' hooks at the builder's end)
    ours.match()
    out, kept = ours.frames([[down(g)], [], [], [], [], [], [], [up(g)], []], ms=100, build=False)
    rings, told = [ring for ring, _, _ in out], [told for _, _, told in out]
    report(kept and rings == [[]] * 4 + [[(USE, 0)], [(USE, 2)], [(USE, 2)], [(USE, 1)], []]
           and told[0] == [(CROSSHAIR, 1)] and told[4] == [(CROSSHAIR, 1000)],
           f"a hold of G (use): use's down at the tick at {HOLD_TIME} ms, held every frame, up at the release, as a "
           f"key's own events; never the grenade's; the hud's fill at the crosshair ({rings})")
    # F5: a hold and no action of its own
    masks, told, kept = played([[down(f5)], [up(f5)], [], [down(f5)], [], [], [], [], [up(f5)], []], ms=100)
    report(kept and masks == [0] * 7 + [BIT[QUICK_2]] * 2 + [0] and told[0] == [(1, 1)],
           "F5 (hold quick_use_2, no action of its own): nothing at a tap, quick_use_2's bit at the time")
    # F6: tap use_medkit (an item key: the Medikit's quick slot, the second), hold reload
    masks, told, kept = played([[down(f6)], [up(f6)], [], []])
    report(kept and masks == [0, BIT[QUICK_2], BIT[QUICK_2], 0] and told[0] == [(CROSSHAIR, 1)],
           "a tap of F6 (use_medkit, hold reload): the quick bit of the Medikit's slot; the hud's fill at the "
           "crosshair (reload has no cell), nothing on the Medikit's")
    # the focus lost while 3 is down
    masks, told, kept = played([[down(k3)], [], "lost", [], [], [], [], []], ms=100)
    report(kept and masks == [0] * 8 and told[:3] == [[(3, 1)], [(3, 250)], [(CROSSHAIR, 0)]] and not any(told[3:]),
           "the focus lost 200 ms into a press of 3 (the states cleared, no up): no bit then or after, past the "
           "time too; the hud's fill gone that frame")
    masks, _, kept = played([[down(k3)], [], [], [], [], [], "lost", [], []], ms=100)
    report(kept and masks == [0, 0, 0, 0, BIT[QUICK_4], BIT[QUICK_4], 0, 0, 0],
           "the focus lost while 3's hold is held: its bit ends with the last held tick, no tap")
    a, b, kept = both([[down(k4)], [], "lost", [], []], ms=100)
    report(kept and [(ring, mask) for ring, mask, _ in a] == [(ring, mask) for ring, mask, _ in b],
           "the focus lost while 4 (no hold) is down: the original's frames")
    # 3 down again with no down event (the keyboard's states say so): a press from then
    ours.match()
    out, kept = ours.frames([[down(k3)], [], "lost", []], ms=100)
    ours.word(KEYBOARD + 4 + 4 * k3, 0x80)
    more, kept2 = ours.frames([[], [], [up(k3)], [], []], ms=100)
    masks = [mask for _, mask, _ in out + more]
    report(kept and kept2 and masks == [0] * 6 + [BIT[QUICK_1], BIT[QUICK_1], 0],
           "3 down again with no down event, released 200 ms later: a press from then, a tap")
    # W given a hold by a table made before its action was W's: the game's own frames, no hold
    for run in (stock, ours):
        run.bind(FORWARD, b"kF7")
    ours.callback("srp_bind_hold", f"{GRENADE} {f7}")
    ours.settle("accept_changes")
    report(named(ours.callback("srp_keys")).get(GRENADE) == "kF7",
           "a hold given to F7 while the menu's rows have no action for it")
    a, b, kept = both([[down(f7)], [], [], [], [], [], [up(f7)], []], ms=100)
    report(kept and [(ring, mask) for ring, mask, _ in a] == [(ring, mask) for ring, mask, _ in b]
           and [mask for _, mask, _ in b] == [1] * 7 + [0] and all(not told for _, _, told in b),
           "F7, forward's key with a hold: the original's frames (forward at once, to the release), the hold never "
           "fires, the hud told nothing")
    ours.callback("srp_unbind_hold", str(GRENADE))
    ours.settle("accept_changes")
    # the slider's 0.2 s: the same press of 3 fires two frames in
    ours.slider("20")
    script = [[down(k3)], [], [], [], [], [], [up(k3)], []]
    masks, told_hud, kept = played(script, ms=100)
    report(kept and masks == [0, 0] + [BIT[QUICK_4]] * 5 + [0]
           and told_hud[:3] == [[(3, 1)], [(3, 500)], [(3, 1000)]],
           f"the hold time 0.2 s: 3's hold fires at the held tick at 200 ms, the hud's fill by that time "
           f"({[hex(m) for m in masks]}, {told_hud[:3]})")
    ours.slider("40")

    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
