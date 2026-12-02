# The mouse read from raw input (patch 271)

The rules that the code and the check follow. Code: the Rust patch `raw_mouse`
(`client-patches/rust/patches/src/raw_mouse.rs`, `vostok/raw_mouse.rs`). Check:
`check_raw_mouse_026g.py` (`tools/check raw-mouse`). Patch 202 (`mouse_acquire`, `client_patch.md`
3.106) is the diagnostic this grew from.

- **The reports:** players whose mouse is dead in the game alone, until they restart the PC (two on
  revision 72, in matches; one on revision 79, 2026-12-01, from the login screen on: patch 202's
  line at the start said `cannot take the mouse: DIERR_OTHERAPPHASPRIO (0x80070005), exclusive,
  another window in front`, as every start's does with the launcher in front, with no `taken
  again` after it for the whole run).
- **What is not known:** why the device stayed refused. DirectInput gives that code both to a
  window that is not in front and to one that asks for the exclusive level while another window
  of the machine has it; patch 202 says which window was in front at the first refusal only. The
  player said his keyboard worked (the same device kind, not exclusive, for the same window),
  which points at the exclusive level. If instead Windows never held the game's window to be in
  front, this patch hands the game no input either, and its log says so (below).
- **Stock 0.26g.** The platform mouse (`vostok::input::platform::mouse`, vtable 0xA25518) is a
  DirectInput device, always at the foreground level:
  - `on_activate` (0x3B95B0) Acquires it (`input_world::tick`
    0x3B7BD0 for a pending `input_world::acquire` 0x3B7D40);
  - `set_exclusive` (0x3B9800) sets the level a scene wants at its `on_activate` and Acquires
    again: a match always the exclusive one (0x372420), the login and the lobby the exclusive one
    when the game is fullscreen (0x23DA80: the renderer's +114h is 0), where their cursor moves by
    the mouse's counts (0x26D090), and the non-exclusive one in a window, where it follows the
    system's;
  - `execute` (0x3B9680), the poll, reads its state (GetDeviceState, a DIMOUSESTATE2) and, when the
    device was lost, Acquires and reads once more. A refused Acquire ends the poll with no input.
  - Windows gives the exclusive level to one window of the machine at a time. Whatever holds it (or
    whatever state DirectInput is left in), every ask of the game's is refused, every poll is
    empty, and the engine does nothing else.
  - The three run on the thread of the game's logic (`game::tick` 0x1EC890, from
    `engine_world::logic` 0x1A390; the main thread's with one core): the device's state is as
    fresh as the poll. The window's messages are taken on the main thread, once a frame it draws
    (`engine_world::run` 0x18B30: `process_messages` 0x18AC0, then `tick` 0x13CA0).
  - The window procedure (`message_processor` 0x181E0) has no case for a mouse message. It hides
    the system's cursor while the window is active (ShowCursor in its WM_ACTIVATE, 0x182C0); in a
    window the game's own cursor is drawn where the system's is (`GetCursorPos`, 0x25E4B0), which
    the game also moves (`SetCursorPos`, 0x29A680: the lobby's camera drag puts it back, 0x283DE8).
- **The patch.** The device is created as before and never acquired. Four hooks:
  - `mouse.poll` (0x3B96CC, before GetDeviceState): the state is the raw input since the last
    poll (the movement's and the wheel's sum, the buttons held now); `execute` goes on at its own
    copy of a read state (0x3B96DE).
  - `mouse.level` (0x3B9821, set_exclusive with its flag kept) and `mouse.activate` (0x3B95C6,
    on_activate): no Unacquire, SetCooperativeLevel or Acquire; they return as after a success,
    and what came before them is let go (the movement, the wheel, the buttons), as the device's
    state began anew at each Acquire.
  - `window.unhandled` (0x18444, a message of the game's window on its way to DefWindowProcA; its
    entry calls the handler for WM_KILLFOCUS alone): the cursor freed, the buttons let go.
- **Where the packets come.** The first of the mouse's three hooks makes a window of its own
  thread's that only gets messages (the system's class "Message" under HWND_MESSAGE) and asks
  Windows for the mouse's raw input for it (RegisterRawInputDevices: usage page 1, usage 2, no
  flags), once: SDL's recipe for Windows (`WIN_RawInputThread`). A poll takes every WM_INPUT of
  that window off its thread's queue (PeekMessageW, GetRawInputData, DefWindowProcA), so it has
  all that came up to the poll, as the device's state had. Packets sent to the game's own window
  would wait for the main thread's next frame: up to a frame late, and stalled with it.
- **What the game gets** is what DirectInput gave it: the mouse's own counts (no pointer
  acceleration), the wheel at 120 a notch, the buttons in DirectInput's order (left, right,
  middle, fourth, fifth; DirectInput's sixth to eighth do not exist in raw input). A pointer that
  reports places, not movement (a remote desktop's, a tablet's), moves by the pixels between its
  places. Nothing a match computes changes: the same input, from another API.
- **The cursor.**
  - Exclusive level wanted (a match; the login and the lobby in fullscreen) and the game in
    front: the system's cursor is kept at the middle of the window's client area (ClipCursor to
    that pixel), as DirectInput's exclusive level kept it still, so no click lands outside the
    game. The poll tells the system again only when the system no longer has that clip (a window
    move, a loss of the focus, another program).
  - Otherwise (the login and the lobby in a window) it is free, and the game's cursor follows it
    as before.
  - set_exclusive frees or keeps it at once, the poll every time it runs, WM_KILLFOCUS frees it
    before another window has the keyboard (Windows drops a clip at an Alt-Tab, not at the Start
    menu's opening).
  - The game does not scale itself for a scaled screen, so Windows gives it the screen in its own
    pixels and may round a clip it is told: the system's clip is the patch's within two pixels an
    edge, and a cursor of the patch's is freed while the system pins it at all (a few pixels each
    way). A wider clip is another program's and is left alone.
- **Another window in front:** raw input stops by itself for another program's window (no input
  sink); the poll takes what comes, hands the game nothing and lets go of the buttons (their
  release goes to the other window).
- **Windows refuses raw input** (no window made, RegisterRawInputDevices fails, or user32 lacks a
  function): one line (`raw_mouse: RegisterRawInputDevices refused, error <n>: the mouse is
  DirectInput's`), and every hook lets the engine's own code run, as without the patch (patch
  202's lines then tell what the device answers). The same when a poll runs on another thread
  than the one raw input was asked on (the engine's do not): its queue is not that thread's.
- **The game on one core** (one logical processor, `-core_affinity` of one, `debug_single_thread`)
  polls the mouse on the main thread, whose pump takes the messages of every window of its own
  (PeekMessageA with no window, 0x18AC0), the packets among them, before a poll could: the mouse
  stays DirectInput's there, with a line saying so.
- **The log** (`srp_patches.<date>.log`), for a report of a mouse that does nothing:
  - `raw_mouse: the mouse is read from raw input`, once a run, at the mouse's first hook;
  - `raw_mouse: the game in front` and `raw_mouse: another window in front: no mouse input, <n>
    packets so far`, each time which it is changes (a start has the launcher in front first);
  - `raw_mouse: the first packet of the mouse`, once a run. The game in front with no such line:
    raw input does not come (another module of the process registered the mouse for itself).
- **Not changed:** the keyboard (DirectInput, non-exclusive, never refused this way), the
  gamepad, the sensitivity and pitch options (patch 112), the cursor's hiding.
- **Proven** in the code and under Unicorn (`check_raw_mouse_026g.py`: the poll, set_exclusive,
  on_activate and the window procedure whole, the device and user32 stubbed: no device call, the
  window made and the mouse registered once, the packets' sum and buttons in the mouse's state,
  what came before a level let go, the clip told and freed as above, the lines, the refused cases
  and the other thread's poll making the original's device calls).
- **Played** under Wine 11.8 (Wayland driver, fullscreen) by the owner on 2026-12-02, this version
  and the first one (the packets through the game's own window, a frame late): the login, the
  lobby, a match and switching windows as before; the log had the three lines. **Not run on
  Windows.**
