#!/usr/bin/env python3
"""Run patch 603, the keys of a mission's talk and notes (rust/patches/src/mission_keys.rs; ../docs/notes/mission_panel.md), in
the default build beside the original exe.

    python check_mission_keys_026g.py <original survarium.exe>

Requires Python `unicorn`. check_hold_keys_026g.py's harness: its player's input handler, binder, keyboard and hud
movie. What runs is the game's own code:

- the keys, frame by frame, through keyboard::process to on_keyboard_action (0x23FE00) and the input builder;
- a mouse button through on_mouse_key_action (0x23FF50);
- a turned wheel from where on_mouse_move asks the binder for the notch (0x241011) to the function's end;
- the hud movie's call (scaleform_callback 0x233D30) and the match's close (close_current_match 0x27A790, its first
  instructions);
- game_world::on_keyboard_action from where it opens the chat (0x25CF18). A running scene is not set up here: that
  the chat stays closed in one is mission_keys/chat.rs's tests.
"""
import os
import struct
import sys

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_hide_ui_026g as hide
import check_hold_keys_026g as holds
import patch_026g as base

CALLBACK, CALLED, ANSWERED = 0x233D30, 0x233D36, 0x233D73
BUTTON = 0x23FF50                                   # on_mouse_key_action (thiscall handler; world, button, kind)
WHEEL = 0x241011                                    # on_mouse_move: cmp dword [ebp+14h],0 (the wheel's turn)
CLOSE, CLOSE_PAST = 0x27A790, 0x27A796              # close_current_match's start
WEAPON_1, WEAPON_2, QUICK_1, QUICK_2, GRENADE, USE, FORWARD = 0x1D, 0x1E, 0x39, 0x3A, 0x20, 0x35, 0x0B
USE_MEDKIT, QUICK_4 = 0x4E, 0x3C
NEXT, PREVIOUS, FIRE, MELEE = 0x24, 0x25, 0x26, 0x21
GFX_NUMBER = 5
PICK, TURN, USED = "root.mission_talk_pick", "root.mission_talk_turn", "root.mission_use"
NOTE_PICK, NOTE_TURN, SHOT = "root.mission_note_pick", "root.mission_note_turn", "root.mission_shot"
CALL_COMPANION, CALLS = 0x63, "root.mission_call"      # patch 611's action, and what the movie hears of it
CALL = holds.MENU + 0x80000
CONFIRM = "root.mission_talk_confirm"
UP, DOWN, ENTER, NUMPAD_ENTER = 0xC8, 0xD0, 0x1C, 0x9C      # DirectInput codes
OPEN_CHAT, CHAT_REFUSED, CHAT_FOCUS = 0x25CF18, 0x25CF0D, 0x209B30


class Game(holds.Game):
    def __init__(self, data):
        super().__init__(data)
        # the close's other hooks read the network client far in: the rest of it, past the harness's pages
        self.emu.mem_map(holds.MENU + 0x90000, 0x200000, UC_PROT_ALL)
        self.said = []                              # the talk's calls of the hud movie, over every run

    def stub(self, emu, address, size, user):
        if address != hide.INVOKE:
            return super().stub(emu, address, size, user)
        movie = emu.reg_read(UC_X86_REG_ECX)
        name, _, values, count = (self.read(emu.reg_read(UC_X86_REG_ESP) + 4 * i) for i in range(1, 5))
        method = self.text(name).decode()
        number = count == 1 and self.read(values + 4) == GFX_NUMBER
        value = struct.unpack("<d", bytes(emu.mem_read(values + 8, 8)))[0] if number else None
        super().stub(emu, address, size, user)
        if movie == hide.HUD_MOVIE and method in (PICK, TURN, USED, NOTE_PICK, NOTE_TURN, SHOT, CALLS, CONFIRM):
            self.said.append((method, [value] if number else list(self.invoked[-1])))

    def start(self):
        """A match with the keys bound as a new player's."""
        self.match()
        for action, name in ((WEAPON_1, b"k1"), (WEAPON_2, b"k2"), (QUICK_1, b"k3"), (GRENADE, b"kG"), (USE, b"kE"),
                             (FORWARD, b"kW"), (NEXT, b"mouse_wheel_up"), (PREVIOUS, b"mouse_wheel_down"),
                             (MELEE, b"mouse4"), (FIRE, b"mouse1")):
            self.bind(action, name)

    def code(self, name):
        return struct.unpack_from("<I", self.data, hide.file_at(self.data, hide.key_entry(self.data, name=name) + 4))[0]

    def press(self, name, frames=((True,), (), (False,))):
        """A key (its name, or its code) down, held a frame, and up: each frame's ring, and what the movie was told."""
        before = len(self.said)
        code = name if isinstance(name, int) else self.code(name)
        out, kept = self.frames([[(code, down) for down in frame] for frame in frames], build=False)
        assert kept, name
        return [ring for ring, _, _ in out], self.said[before:]

    def fresh_ring(self):
        self.word(hide.HANDLER + 0x98, 0)
        self.word(hide.HANDLER + 0x9C, 0)

    def button(self, name, kind):
        """A mouse button's event (0 down, 1 up, 2 held): the ring, what the movie was told."""
        before = len(self.said)
        self.fresh_ring()
        _, popped = self.call_at(BUTTON, (holds.KEYBOARD, self.code(name), kind), {UC_X86_REG_ECX: hide.HANDLER})
        assert popped == 16, popped
        return self.ring(), self.said[before:]

    def wheel(self, turned):
        """The wheel turned by `turned` in a frame: the ring, what the movie was told."""
        before = len(self.said)
        self.fresh_ring()
        sp = hide.STACK + 0x8000
        frame = sp + 0x400
        for i, value in enumerate((0x0B0B0B0B, hide.SENTINEL, holds.KEYBOARD, 0, 0, turned & 0xFFFFFFFF)):
            self.word(frame + 4 * i, value)
        for i, value in enumerate((0x0D0D0D0D, 0x05050505, 0x0B0B0B0B)):
            self.word(sp + 4 * i, value)
        self.word(sp + 0x18, hide.HANDLER)
        _, esp = self.run(WHEEL, (hide.SENTINEL,), sp, {**hide.GAME, UC_X86_REG_EBP: frame})
        assert self.stopped == hide.SENTINEL and esp == frame + 0x18, (self.stopped, esp - frame)
        return self.ring(), self.said[before:]

    def says(self, name, value):
        """The hud movie's ExternalInterface.call(name, value): where the callback's start leaves, and the stack."""
        self.emu.mem_write(CALL, bytes(0x400))
        self.emu.mem_write(CALL + 0x100, name.encode() + b"\0")
        self.word(CALL + 0x200 + 4, 4)                # an unsigned GFx value
        self.word(CALL + 0x200 + 8, value)
        sp = hide.STACK + 0x8000
        for i, word in enumerate((0x3E000F00, hide.HUD_MOVIE, CALL + 0x100, CALL + 0x200, 1)):
            self.word(sp + 4 * i, word)
        _, esp = self.run(CALLBACK, (CALLED, ANSWERED), sp, {**hide.GAME, UC_X86_REG_ECX: hide.HUD})
        return self.stopped, esp - sp

    def opens_chat(self, code):
        """From where the game opens the chat for the key `code`: whether it goes on to chat_handler::focus."""
        sp = hide.STACK + 0x8000
        self.run(OPEN_CHAT, (CHAT_REFUSED, CHAT_FOCUS), sp,
                 {**hide.GAME, UC_X86_REG_ESI: code, UC_X86_REG_EBX: holds.MENU})
        assert self.stopped in (CHAT_REFUSED, CHAT_FOCUS), hex(self.stopped)
        return self.stopped == CHAT_FOCUS

    def close(self):
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        self.run(CLOSE, (CLOSE_PAST,), sp, {**hide.GAME, UC_X86_REG_ECX: holds.CLIENT})
        assert self.stopped == CLOSE_PAST


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Game(original), Game(bytes(built))
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok else ""))

    def as_stock(what, do, told=()):
        """The same ring as the original's, and the movie told `told`."""
        want, _ = do(stock)
        got, said = do(patched)
        case(f"{what}: the game's, as the original" + (f", the movie told {list(told)}" if told else ""),
             want == got and any(want) and said == list(told), f"{want} {got} {said}")

    def taken(what, do, told=()):
        """Nothing for the game (where the original has its events), the movie told `told`."""
        want, _ = do(stock)
        got, said = do(patched)
        case(f"{what}: the panel's, the movie told {list(told)}", any(want) and not any(got) and said == list(told),
             f"{want} {got} {said}")

    for game in (stock, patched):
        game.start()
    used = [(USED, [1]), (USED, [0])]

    print("no talk")
    as_stock("the key 1", lambda game: game.press(b"k1"))
    as_stock("the use key", lambda game: game.press(b"kE"), used)
    as_stock("a side button", lambda game: game.button(b"mouse4", 0))
    game_up = patched.button(b"mouse4", 1)
    stock.button(b"mouse4", 1)
    case("its release: the game's", any(game_up[0]), game_up)
    as_stock("the wheel up", lambda game: game.wheel(120))

    print("a talk open")
    case("the movie says so: answered (0x233D73)", patched.says("srp_mission_talk", 1) == (ANSWERED, 0))
    taken("the key 1", lambda game: game.press(b"k1"), [(PICK, [1])])
    taken("the key 3 (a quick slot's)", lambda game: game.press(b"k3"), [(PICK, [3])])
    taken("the grenade's key", lambda game: game.press(b"kG"))
    taken("the use key", lambda game: game.press(b"kE"), used)
    taken("the wheel up", lambda game: game.wheel(120), [(TURN, [-1.0])])
    taken("the wheel down, two notches at once", lambda game: game.wheel(-240), [(TURN, [1.0])])
    as_stock("forward", lambda game: game.press(b"kW"))
    as_stock("a button bound to the knife", lambda game: game.button(b"mouse4", 0))
    for game in (stock, patched):
        game.button(b"mouse4", 1)
        game.bind(USE, b"mouse4")
    taken("a side button bound to use", lambda game: game.button(b"mouse4", 0), used[:1])
    taken("held", lambda game: game.button(b"mouse4", 2))
    taken("let go", lambda game: game.button(b"mouse4", 1), used[1:])
    for game in (stock, patched):
        game.bind(USE, b"kE")

    print("a list that takes choices")
    case("the movie says so: answered (0x233D73)", patched.says("srp_mission_list", 1) == (ANSWERED, 0))
    for code, told in ((UP, (TURN, [-1.0])), (DOWN, (TURN, [1.0])), (ENTER, (CONFIRM, [])),
                       (NUMPAD_ENTER, (CONFIRM, []))):
        ring, said = patched.press(code)
        case(f"key {code:#x}: the panel's, the movie told {told}", not any(ring) and said == [told], f"{ring} {said}")
    for code in (ENTER, NUMPAD_ENTER):
        case(f"key {code:#x}: the chat stays closed", not patched.opens_chat(code))
    case("a letter bound to the chat: opens it", patched.opens_chat(patched.code(b"kW")))
    patched.says("srp_mission_list", 0)
    for code in (UP, DOWN, ENTER, NUMPAD_ENTER):
        said = patched.press(code)[1]
        case(f"key {code:#x} with no list: the movie told nothing", said == [], f"{said}")
    case("Enter with no list: opens the chat", patched.opens_chat(ENTER))

    print("a talk that opens or ends while a key is down")
    patched.says("srp_mission_talk", 0)
    as_stock("2 pressed before the talk", lambda game: game.press(b"k2", ((True,),)))
    patched.says("srp_mission_talk", 1)
    as_stock("let go in it", lambda game: game.press(b"k2", ((False,),)))
    taken("2 pressed in the talk", lambda game: game.press(b"k2", ((True,),)), [(PICK, [2])])
    patched.says("srp_mission_talk", 0)
    taken("let go after it", lambda game: game.press(b"k2", ((), (False,))))
    as_stock("2 pressed again", lambda game: game.press(b"k2"))

    print("Tab shows a mission's notes")
    patched.says("srp_mission_talk", 0)
    case("the movie says so: answered (0x233D73)", patched.says("srp_mission_page", 1) == (ANSWERED, 0))
    taken("the key 1", lambda game: game.press(b"k1"), [(NOTE_PICK, [1])])
    taken("the key 3 (a quick slot's)", lambda game: game.press(b"k3"), [(NOTE_PICK, [3])])
    taken("the wheel up", lambda game: game.wheel(120), [(NOTE_TURN, [-1.0])])
    taken("the wheel down, two notches at once", lambda game: game.wheel(-240), [(NOTE_TURN, [1.0])])
    as_stock("the grenade's key", lambda game: game.press(b"kG"))
    as_stock("the use key", lambda game: game.press(b"kE"), used)
    patched.says("srp_mission_page", 0)
    as_stock("the key 1 with Tab let go", lambda game: game.press(b"k1"))

    print("the finder's note open")
    case("the movie says so: answered (0x233D73)", patched.says("srp_mission_card", 1) == (ANSWERED, 0))
    taken("the use key", lambda game: game.press(b"kE"), used)
    as_stock("the key 1", lambda game: game.press(b"k1"))
    as_stock("the wheel up", lambda game: game.wheel(120))
    as_stock("a shot", lambda game: game.button(b"mouse1", 0), [(SHOT, [])])
    as_stock("its release", lambda game: game.button(b"mouse1", 1))
    patched.says("srp_mission_card", 0)
    as_stock("a shot with no note open", lambda game: game.button(b"mouse1", 0))
    for game in (stock, patched):
        game.button(b"mouse1", 1)

    print("the call key (patch 611)")
    patched.bind(CALL_COMPANION, b"kB")               # only the build's binder reaches the action
    calls = [(CALLS, [400]), (CALLS, [0])]            # the hold time, the default, at the press; 0 at the release
    for talk in (0, 1):
        patched.says("srp_mission_talk", talk)
        ring, said = patched.press(b"kB")
        events = {action for frame in ring for action, _ in frame}   # the game queues it and has no use for it
        case(f"B with talk {talk}: the movie told {calls}, the game given no other action",
             events <= {CALL_COMPANION} and said == calls, f"{ring} {said}")
    before = len(patched.said)
    held = [[(patched.code(b"kB"), True)], [], []]
    patched.frames(held, build=False)
    case("B held: told once, at the press", patched.said[before:] == calls[:1], f"{patched.said[before:]}")
    patched.frames(["lost", [], []], build=False)
    case("the focus lost while it is down (no release comes): told as let go, once", patched.said[before:] == calls,
         f"{patched.said[before:]}")
    patched.bind(CALL_COMPANION, b"mouse5")
    said = patched.button(b"mouse5", 0)[1] + patched.button(b"mouse5", 1)[1]
    case("a mouse button bound to it: the movie told the same", said == calls, f"{said}")

    print("a use, a weapon, an item and a quick use a key holds (patch 258)")
    patched.menu({})
    for action, key in ((USE, b"kG"), (QUICK_2, b"kF5"), (WEAPON_2, b"kF8"), (USE_MEDKIT, b"kF7"), (QUICK_4, b"k3")):
        patched.callback("srp_bind_hold", f"{action} {patched.code(key)}")
    patched.settle("accept_changes")
    held = ((True,), (), (), (), (), (), (), (False,), ())
    begun, let_go = held[:7], held[7:]

    def holds_down(game, key, frames=held, new_match=True):
        if new_match:
            game.match()
        before = len(game.said)
        out, kept = game.frames([[(game.code(key), down) for down in frame] for frame in frames], ms=100, build=False)
        assert kept, key
        return [event for ring, _, _ in out for event in ring], game.said[before:]

    patched.says("srp_mission_talk", 0)
    ring, said = holds_down(patched, b"kG")
    case("no talk: the held use is the game's, the movie told",
         ring[:1] == [(USE, 0)] and ring[-1:] == [(USE, 1)] and said == used, f"{ring} {said}")
    patched.says("srp_mission_talk", 1)
    ring, said = holds_down(patched, b"kG")
    case("a talk: the held use is the talk's", ring == [] and said == used, f"{ring} {said}")
    for key, what in ((b"kF5", "quick use"), (b"kF8", "weapon"), (b"kF7", "item")):
        patched.says("srp_mission_talk", 0)
        ring, said = holds_down(patched, key)
        case(f"no talk: a held {what} is the game's", len(ring) > 0 and said == [], f"{ring} {said}")
        patched.says("srp_mission_talk", 1)
        ring, said = holds_down(patched, key)
        case(f"a talk: a held {what} does nothing", ring == [] and said == [], f"{ring} {said}")

    ring, said = holds_down(patched, b"k3")
    case("a talk: a number with a hold picks at once, its hold never fires", ring == [] and said == [(PICK, [3])],
         f"{ring} {said}")
    tapped = ((True,), (False,), (), ())
    ring, said = holds_down(patched, b"kG", tapped)
    case("a talk: the tap of a grenade's key that holds use does nothing", ring == [] and said == [], f"{ring} {said}")
    patched.says("srp_mission_talk", 0)
    ring, said = holds_down(patched, b"kG", tapped)
    case("no talk: its tap is the grenade's", ring[:1] == [(GRENADE, 0)] and said == [], f"{ring} {said}")
    ring, _ = holds_down(patched, b"kF8", begun)
    patched.says("srp_mission_talk", 1)
    rest, _ = holds_down(patched, b"kF8", let_go, new_match=False)
    case("a hold begun before the talk: the game has its release too",
         ring[:1] == [(WEAPON_2, 0)] and rest[-1:] == [(WEAPON_2, 1)], f"{ring} {rest}")
    ring, _ = holds_down(patched, b"kF8", begun)
    patched.says("srp_mission_talk", 0)
    rest, _ = holds_down(patched, b"kF8", let_go, new_match=False)
    case("a hold the talk took: no release for the game after it", ring == [] and rest == [], f"{ring} {rest}")

    print("the match's close")
    patched.says("srp_mission_talk", 1)
    patched.says("srp_mission_page", 1)
    patched.close()
    as_stock("the key 1 after it", lambda game: game.press(b"k1"))
    as_stock("the wheel after it", lambda game: game.wheel(-120))

    want, got = stock.says("profile_changed", 1), patched.says("profile_changed", 1)
    case("another call of the hud: on to the callback, as the original", want == got and got[0] == CALLED, f"{want} {got}")
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
