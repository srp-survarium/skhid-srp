# The mouse read from raw input (patch 270)

The rules that the code and the check follow. Code: the Rust patch `raw_mouse`
(`client-patches/rust/patches/src/raw_mouse.rs`, `vostok/raw_mouse.rs`). Check:
`check_raw_mouse_026g.py` (`tools/check raw-mouse`). Patch 202 (`mouse_acquire`, `client_patch.md`
3.106) is the diagnostic this grew from.

- **The reports:** players whose mouse is dead in the game alone, until they restart the PC (two on
  revision 72, in matches; one on revision 79, 2026-12-01, from the login screen on: his keyboard
  worked, so the game was in front, and patch 202's line said `cannot take the mouse:
  DIERR_OTHERAPPHASPRIO (0x80070005), exclusive` with no `taken again` after it).
- **Stock 0.26g.** The platform mouse (`vostok::input::platform::mouse`, vtable 0xA25518) is a
  DirectInput device, always at the foreground level:
  - `on_activate` (0x3B95B0) Acquires it (`input_world::tick`
    0x3B7BD0 for a pending `input_world::acquire` 0x3B7D40);
  - `set_exclusive` (0x3B9800) sets the exclusive level for a scene that wants it (a match) and the
    non-exclusive one otherwise, and Acquires again;
  - `execute` (0x3B9680), the poll, reads its state (GetDeviceState, a DIMOUSESTATE2) and, when the
    device was lost, Acquires and reads once more. A refused Acquire ends the poll with no input.
  - Windows gives the exclusive level to one window of the machine at a time. Whatever holds it (or
    whatever state DirectInput is left in), every ask of the game's is refused, every poll is
    empty, and the engine does nothing else. Who held it on those players' PCs is not known.
  - The window procedure (`message_processor` 0x181E0) has no case for a mouse message. It hides
    the system's cursor while the window is active (ShowCursor in its WM_ACTIVATE, 0x182C0); the
    game's own cursor is drawn where the system's is (`GetCursorPos`, 0x25E4B0), which the game
    also moves (`SetCursorPos`, 0x29A680: the lobby's camera drag puts it back, 0x283DE8).
- **The patch.** The device is created as before and never acquired. Four hooks:
  - `mouse.poll` (0x3B96CC, before GetDeviceState): the state is the raw input since the last
    poll (the movement's and the wheel's sum, the buttons held now); `execute` goes on at its own
    copy of a read state (0x3B96DE).
  - `mouse.level` (0x3B9821, set_exclusive with its flag kept) and `mouse.activate` (0x3B95C6,
    on_activate): no Unacquire, SetCooperativeLevel or Acquire; they return as after a success.
  - `window.unhandled` (0x18444, a message on its way to DefWindowProcA; its entry calls the
    handler for WM_INPUT and WM_KILLFOCUS alone): a WM_INPUT's mouse packet is added to what the
    next poll hands over; the message still goes to DefWindowProcA.
  - The first of them asks Windows for the mouse's raw input for the mouse's window
    (RegisterRawInputDevices: usage page 1, usage 2, no flags), once.
- **What the game gets** is what DirectInput gave it: the mouse's own counts (no pointer
  acceleration), the wheel at 120 a notch, the buttons in DirectInput's order (left, right,
  middle, fourth, fifth; DirectInput's sixth to eighth do not exist in raw input). A pointer that
  reports places, not movement (a remote desktop's, a tablet's), moves by the pixels between its
  places. Nothing a match computes changes: the same input, from another API.
- **The cursor.**
  - Exclusive level wanted (a match) and the game in front: the system's cursor is kept at the
    middle of the window's client area (ClipCursor to that pixel), as DirectInput's exclusive
    level kept it still, so no click lands outside the game. The poll tells the system again only
    when the system no longer has that clip (a window move, another program).
  - Otherwise (the menus, the lobby) it is free, and the game's cursor follows it as before.
  - set_exclusive frees or keeps it at once, the poll every time it runs, WM_KILLFOCUS frees it
    before another window has the keyboard. A clip that is not the patch's own is left alone.
- **Another window in front:** raw input stops by itself (no input sink); the poll hands the game
  nothing and lets go of the buttons (their release goes to the other window).
- **Windows refuses raw input** (RegisterRawInputDevices fails, or user32 lacks a function): one
  line (`raw_mouse: RegisterRawInputDevices refused, error <n>: the mouse is DirectInput's`), and
  every hook lets the engine's own code run, as without the patch (patch 202's lines then tell
  what the device answers).
- **The log:** `srp: raw_mouse: the mouse is read from WM_INPUT`, once a run, at the first poll.
- **Not changed:** the keyboard (DirectInput, non-exclusive, never refused this way), the
  gamepad, the sensitivity and pitch options (patch 112), the cursor's hiding.
- **Proven** in the code and under Unicorn (`check_raw_mouse_026g.py`: the poll, set_exclusive,
  on_activate and the window procedure whole, the device and user32 stubbed: no device call, the
  packets' sum and buttons in the mouse's state, the clip told and freed as above, the refused
  case making the original's device calls). **Played** under Wine 11.8 (Wayland driver, fullscreen) by the
  owner on 2026-12-02: the lobby, a match and switching windows as before. **Not run on Windows.**
