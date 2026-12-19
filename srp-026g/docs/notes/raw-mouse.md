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
  - A match's own cursor is the system's too, at the exclusive level the match never leaves: the
    game world's input handler (priority 7) takes each move in `on_mouse_move` (0x25D0E0: the
    system's point, [handler+4B70h] slot 0 = 0x25E4B0, into game world +8Ch, +90h through
    `set_pointer` 0x25D160) while the hud's cursor is shown (`show_cursor` 0x23A930, hud +2DCh:
    the kits 0x2383B0, the Tab list's patch 86), and `show_cursor` first puts it at the client's
    centre (client size 0x18D60 halved, 0x23A94F, then game world vtable +3Ch = 0x25D130:
    0x29A680 and set_pointer). The menu of Esc (`game::activate_main_menu` 0x1EDBC0 →
    `game_options::activate` 0x200F50; no set_exclusive) is an input handler at priority 5 whose
    `on_mouse_move` (0x2017A0) gives each move to the scene's handler (a dynamic_cast of
    base_game_scene to vostok::input::handler, slot +0Ch: 0x25D0E0) and draws its pointer at
    game world +8Ch, +90h; it neither centres the cursor nor shows the hud's (+2DCh stays as it
    was) nor changes the level. 0x25E4B0 is the exe's one call of GetCursorPos. So stock 0.26g on
    Windows must have moved the system's cursor at the exclusive level (hidden), or no kit nor the
    Esc menu could be clicked in a match: inferred from the game's needs, not run, and not known
    from DirectInput itself.
  - The login's and the lobby's cursor (`on_mouse_move` 0x26D090, both handlers' slot +0Ch) moves
    by the mouse's counts in fullscreen (the output window's +114h 0) and reads the system's
    cursor only in a window, at the non-exclusive level.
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
  flags): SDL's recipe for Windows (`WIN_RawInputThread`). The window is made once; the
  registration is told again with other flags while the cursor is pinned ("The mouse alone"
  below). A poll takes every report that
  came for that window off its thread's queue, so it has all that came up to the poll, as the
  device's state had. Packets sent to the game's own window would wait for the main thread's next
  frame: up to a frame late, and stalled with it.
- **How a poll takes them.** A WM_INPUT at a time off the polling thread's queue, until it has
  none: PeekMessageW for the inbox's WM_INPUT, GetRawInputData, DefWindowProcA (which frees the
  message's data). Every poll makes at least the one PeekMessageW that finds nothing.
  - **That read of the queue must stay.** The polling thread owns the inbox, and the engine's
    text input runs on it: `keyboard::translate_text` (0x3B92D0) hands ToUnicodeEx the key state
    of GetKeyboardState (0x3B92E9), the calling thread's, and asks GetKeyState(VK_NUMLOCK) after
    it (0x3B9235). On Windows that state follows the keyboard only as the thread reads its
    queue. Revisions 85 and 86 took the packets with GetRawInputBuffer behind a GetQueueStatus
    test and never read the queue: Shift and Caps Lock stayed as they were when the window was
    made, and no capital letter could be typed in the login, the password or the chat (reported
    from revision 85 on; revisions 80 to 84, which read the queue every poll as now, had no such
    report; Wine brings the state up to date at GetKeyState itself, so it never showed here).
    The stock game's polling thread owned no window.
  - The block read was for mice of 1000 to 8000 Hz (a WM_INPUT costs three calls into the
    system, 80 reports in a frame of 10 ms at 8000 Hz). It is gone, with its two record
    layouts and its fallback: one way to read, the one that ran on Windows. A block read
    could come back only together with a read of the queue every poll.
- **What the game gets** is what DirectInput gave it: the mouse's own counts (no pointer
  acceleration), the wheel at 120 a notch, the buttons in DirectInput's order (left, right,
  middle, fourth, fifth; DirectInput's sixth to eighth do not exist in raw input). A pointer that
  reports places, not movement (a remote desktop's, a tablet's), moves by the pixels between its
  places. Nothing a match computes changes: the same input, from another API.
- **The cursor.**
  - One state says where it is wanted while the game is in front (`Wanted`):
    - **Pinned** to the middle pixel of the window's client area (ClipCursor to it): the
      exclusive level (a match; the login and the lobby in fullscreen) with no cursor of a
      match's own. The cursor never rests at a screen edge (an auto-hidden taskbar, a desktop's
      hot corner), and while it is pinned the mouse is raw input's alone, so no click lands on
      any window ("The mouse alone" below).
    - **Confined** to the client area: the exclusive level while a match draws a cursor where
      the system's is (`MatchCursor`): the game world the active scene (+D4h) and the hud's
      cursor shown (+2DCh: the kits, patch 86's Tab list, the replay controls) or the main menu
      shown over it (+44h, its own test: Esc does not set +2DCh). Read at every poll and
      set_exclusive from the static game (`survarium::image::game`, 0xA96848: game::game
      constructs it in place, 0x1E8B33; its world +18h, hud world +1FCh, menu +57F4h), bytes the
      logic thread the poll runs on writes. The mouse moves the cursor there, and the game's
      cursor with it. Over the lobby (the world not active) the menu's cursor moves by counts:
      pinned.
    - **Free** at the non-exclusive level (the login and the lobby in a window): the game's
      cursor follows the system's as before.
  - The first version pinned in every case: a match's cursors stood at the centre (the owner,
    2026-12-02, borderless and not: "cursor is stuck at the center", the Esc menu and Tab+Ctrl).
  - Pinned to confined: `show_cursor` centres the cursor (SetCursorPos, 0x29A680) as it shows it,
    between two polls, so on the pin, which is the client's middle; the next poll confines it
    where it is, and the first move starts there. The Esc menu does not centre: its pointer
    starts at the middle, where the pin kept the system's cursor. A move in the same tick as the
    opening reads the middle. Confined to pinned: Windows pulls the cursor into the pin.
  - In a window the game's point is the frame's width right of and below the system's
    (`window_origin` 0x29A6F0 takes the window's corner and the caption, not the frame): a strip
    that wide along the client's top and left cannot be reached by the game's cursor while it is
    confined (stock imprecision, unchanged).
  - In exclusive fullscreen on a monitor not at the desktop's origin, `window_origin` is 0,0
    (stock), so the game reads the desktop's point less nothing, clamped to its size: there a
    confined cursor sticks at an edge (stock's moved across monitors). Not changed here.
  - set_exclusive keeps, moves or frees it at once, the poll every time it runs with the game in
    front. With another window in front the poll leaves the system's clip alone (another
    program's then, even the same rectangle as ours): Windows drops a clip when the window in
    front changes (an Alt-Tab), and WM_KILLFOCUS frees ours before another window has the
    keyboard (the Start menu's opening, which keeps clips). A clip told in a poll during which
    another window came in front is taken back at once.
  - The buttons are let go at WM_KILLFOCUS and at WM_SETFOCUS (message_processor passes both
    to DefWindowProcA, its table's 0x18444), as the device's state began anew at each Acquire:
    a focus can leave and come back with no other window in front that a poll would see
    (another Wayland window under Wine's Wayland driver: no "another window in front" line).
    Whether Wine's Wayland driver sends either message for a keyboard focus that another
    Wayland window took is not known.
  - Windows cuts a clip to its screen (a window partly off it), and a scaled screen (the game does
    not scale itself) rounds it: the patch keeps what the system made of its clip (GetClipCursor
    right after ClipCursor) when it is what ClipCursor could make of it (not empty, inside the
    rectangle asked give or take 8 pixels an edge), else it asks again at the next poll (an at
    once replaced clip). A ClipCursor that fails leaves the system's clip and the patch's state
    as they were: pinned to confined refused is asked again (the pin is not taken for the
    client area's), confined to pinned refused keeps the client area's clip ours, still freed
    later. The system's clip is the patch's while it is that within two pixels an edge; another
    clip is another program's and is left alone.
- **The mouse alone.** With the registration's flags 0 the system goes on making its own
  messages of the mouse, and a click goes to the window under the cursor: the pinned pixel.
  A window of another program over that pixel takes the click and, unless it refuses to be
  activated, the foreground with it; the game is then behind, gets no raw input and hands the
  game none until the player brings it in front again. A crosshair overlay program is such a
  window: topmost, at the screen's middle, and where its mark is drawn not always
  click-through. The stock game had no such click: its exclusive DirectInput mouse is raw input
  registered with RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE (Wine's `dinput/tests/device8.c` reads
  that registration back on Windows after an exclusive Acquire), no legacy message of the
  mouse to any window and no click that activates one.
  - So, as part of the cursor's state (`Cursor::Kept`'s `clicks`): once the pin is told and
    the system holds it, the mouse is registered again for the same window with those two
    flags (`Clicks::Alone`), and with flags 0 again (`Clicks::Shared`) before the cursor is
    confined or freed, at the game's window's WM_KILLFOCUS (on the main thread: the
    registration is the process's), at a poll with another window in front (a message box of
    the game's own needs the mouse) and around a clip the system lost. Confined and free, the
    pointer is the system's cursor and needs its messages; the engine's window procedure has no
    case for a mouse message, WM_SETCURSOR or WM_MOUSEACTIVATE (its table at 0x184AC: 2, 6, 10h,
    24h; 50h, 51h, 112h, 308h, 30Dh), so playing loses nothing with them. A click on the game
    after an Alt-Tab is made with another program in front, when the flags are 0 again.
  - It is asked for only with no button of the mouse held, by raw input's count and by the
    system's (GetAsyncKeyState): without its messages the system does not see a button's
    release, and would hold it pressed (SDL's warning at `SDL_HINT_WINDOWS_RAW_MOUSE_NOLEGACY`).
    Until then the pin alone holds, as before; once had, it is kept while the cursor is pinned.
  - The cursor still moves without the messages (Wine's `rawinput_tests`, RIDEV_NOLEGACY: the
    cursor 5 to the right), so the pin stays.
  - The system does not see the buttons of a mouse registered so (Wine's server leaves the
    key state alone; not read on Windows here): the log's comparison of the system's buttons
    with raw input's rests while the mouse is alone, and the voice chat's talk key on a mouse
    button, which ends a talk when GetAsyncKeyState says the button is up, asks raw input
    instead while the mouse is alone (`raw_mouse::held_alone`, `voice::talk_held`).
  - The system refusing that registration: `raw_mouse: RegisterRawInputDevices refused the mouse
    without the system's messages, error <n>: a click can reach the window under the pinned
    cursor`, once; the flags stay 0 for the run and the mouse is read as before.
  - Not covered: a click while a match's own cursor is shown (confined, flags 0) lands on a
    window over the cursor as before. The Esc menu's pointer starts at the middle.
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
- **With the frame warp's switch on** (`SKHID_FRAME_WARP=on`, read once; patch 419,
  `frame-warp.md`, "Mouse stream"): the window is the mouse stream's, not the polling thread's.
  One enum of the patch says which (`Feed`), chosen at the mouse's first hook; off, everything
  above is as it was.
  - A thread of its own (time-critical) owns the "Message" window, waits in GetMessageW and puts
    each packet in a ring as it comes, stamped with the performance counter. Every registration of
    the mouse above (flags 0 at the start, the two flags of "The mouse alone" and back, the one
    made again after a silence) is for that window, told from the logic thread or the main
    thread as before.
  - The poll takes the stream's newest mark where it took the inbox's packets and hands the game
    the totals' difference since its last poll: the same move, wheel and buttons held, exact after
    a stall of any length. A press and its release between two polls, which the packets' sum lost,
    is held at the first poll and let go at the next. Letting go (set_exclusive, on_activate, the
    focus messages, another window in front) is as above.
  - The stream not starting (a function missing, no thread, no pages, no window, the
    registration refused) leaves the mouse DirectInput's: `mouse stream: not started: <why>`, then
    `raw_mouse: the mouse stream did not start: the mouse is DirectInput's`. Its thread's wait
    ending makes it DirectInput's at the next poll (`raw_mouse: the mouse stream's thread ended
    its wait: ...`).
  - **The revisions 85 and 86 rule.** The logic thread owns no window then, as in the stock game
    (whose polling thread typed capitals); the stream's thread, which owns the window, reads its
    whole queue and runs no text input. So "That read of the queue must stay" has no thread to hold
    for. Inferred, **not shown: it needs Shift and Caps Lock tried on Windows** (Wine never showed
    the fault).
  - On one core the stream works (the main thread's pump takes only its own windows' messages):
    there the mouse is raw input's with the switch on, DirectInput's without it.
  - None of it run: not under Wine, not on Windows.
- **The log** (`srp_patches.<date>.log`), for a report of a mouse that does nothing:
  - `raw_mouse: the mouse is read from raw input`, once a run, at the mouse's first hook;
  - `raw_mouse: the game in front` and `raw_mouse: another window in front (class <its class>,
    another program's | the game's own): no mouse input, <n> packets so far` (or `no window in
    front: ...`), each time which it is changes (a start has the launcher in front first). The
    class tells an Alt-Tab from a window that took a click or the foreground by itself;
  - `raw_mouse: the mouse's clicks raw input's alone while the cursor is pinned (no message of
    the mouse, no click puts a window in front)`, once a run, at the first pin the system gave
    the mouse alone for; or the refusal's line above;
  - `raw_mouse: the first packet of the mouse`, once a run. The game in front with no such line:
    raw input does not come (another module of the process registered the mouse for itself).
  - `raw_mouse: the system holds the mouse's buttons 0x000000<bits> and raw input has reported
    0x000000<bits>: <n> packets so far, the last <m> polls ago; the mouse's raw input is
    registered for this patch's window | another window (class ...) | the window with the
    keyboard focus | no window: none comes`: with the game in front, the buttons the system holds
    (GetAsyncKeyState, the physical ones) were the ones raw input has reported, and then were
    not for three polls in a row. One line a stretch, at most 20 a run with the two below.
    DirectInput read the buttons' state; raw input tells each press and release once, so this
    line is a press or a release that did not come: with packets still coming, one lost report;
    with none for many polls, the mouse's raw input stopped, and the line's end says whether
    another module of the process took the registration (a process has one window a device
    kind, the last RegisterRawInputDevices'). Nothing is said until the two were the same once
    since the game came in front, a focus message or a level change (a click that brought the
    game in front was the other window's; the buttons are let go on purpose at the other two);
  - `raw_mouse: the system took the cursor's clip and holds another rectangle: <l>,<t> to
    <r>,<b>`: ClipCursor succeeded and GetClipCursor right after is not what it could make of
    the rectangle (said once a rectangle; the clip is asked again every poll and never held as
    ours, so it is not freed by the patch either);
  - the lines of where the cursor is wanted and of a clip told again, at most 40 a run (then
    `raw_mouse: no more lines of the cursor this run`), and the lines of the buttons with a
    match's cursor shown and of the game putting the cursor, at most 40 a run of their own (a
    line a click: they used up the first kind's in a minute of menus while the two shared 40), so
    that a flicker cannot flood the log:
    - `raw_mouse: the cursor free (the non-exclusive level)`, `... pinned at the middle (world
      active <0|1>, hud cursor <0|1>, menu <0|1>)` and `... confined to the window (...)`, each
      time where it is wanted with the game in front changes, with the three bytes of the game
      that made it;
    - `raw_mouse: the system lost the clip: told again`: a poll found the system without the
      clip it holds as ours (Windows or Wine dropped it);
    - `raw_mouse: the buttons held with a match's cursor shown 0x000000<bits>`: the buttons a
      poll hands the game, at each change while the cursor is confined (bit 0 the left, 1 the
      right, 2 the middle, 3 and 4 the fourth and fifth): a click, a drag of the camera, or a
      button held that is not;
    - `raw_mouse: the game put the cursor at <x>,<y>`: mouse_helper::set_cursor_position
      (0x29A680, the exe's one SetCursorPos; hook `cursor.set`, after patch 275's mapping): the
      centring of `show_cursor` when the hud's cursor comes, the end of a drag of the warmup or
      death camera (patches 31 and 46, `drag_end`: back where the drag began), the lobby
      camera's. With the pinned and confined lines it tells a pointer flung by the patch's pin
      from one put back by the game.
  - the state's lines, `raw_mouse: state: ...`, every change, at most 200 a run (then `raw_mouse:
    state: no more lines of the state this run`), so that a mouse that stops leaves what came
    before it:
    - `the game's window lost the keyboard focus (WM_KILLFOCUS)`, `... got the keyboard focus
      (WM_SETFOCUS)`: under Wine's Wayland driver a focus can go and come back with no other
      window in front, which no other line shows;
    - `the cursor kept in <l>,<t> to <r>,<b>` and `the cursor freed`: each ClipCursor the system
      took;
    - `the mouse's clicks raw input's alone (RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE)` and `the mouse's
      clicks the system's too (flags 0)`: each registration the system took;
    - `the game's bytes now world active <0|1>, hud cursor <0|1>, menu <0|1>`: the three bytes
      changed with the cursor wanted where it was (the menu over the lobby: still pinned);
    - `no packet for 300 polls with the game in front; the mouse's raw input is registered for
      ...` (some 5 s), once a silence, and `packets again after <n> polls with none` when it ends:
      a mouse that is still and one whose raw input stopped look the same otherwise. When the
      registration is not the inbox's window, it is made the inbox's again (`the mouse's raw input
      registered for this patch's window again`): a process has one registration a device kind;
    - `the buttons 0x000000<bits> handed the game held for 1800 polls` (some 30 s), once a
      stretch: raw input tells a release once, so one that never came holds the button for good.
      A right button held makes every move in the lobby a turn of its camera (lobby_camera's
      `on_mouse_move` 0x283D30, priority 10, answers 1 while a button of 52h is held), and the
      lobby's cursor (lobby_menu's 0x26D090, priority 100) gets none.
- **The freeze of 2026-12-06** (the owner's local test game, Wine 11.8, Wayland driver, niri,
  fullscreen; the lobby, 12:40:57 to 12:58): "mouse doesn't move, buttons do not work", then "the
  game itself render froze". Not this patch: the logs show the mouse's input reaching the game the
  whole time it was looked at.
  - No line of another window in front and no clip told again: the foreground and the pin held.
  - The five `the game put the cursor at 1280,720` lines (12:55 to 12:56) are the lobby camera's drag
    ends (0x283DE8): each runs on a move after the drag's button was let go, and the drag's start
    reads GetCursorPos, which the pin holds at the middle. Presses, releases and moves came through
    the poll, and the camera turned (texture slots streamed in right after).
  - The keys reached `lobby_menu::on_keyboard_action` throughout (its `root.has_active_window`).
  - What stopped is the picture: from about 2 s after the last click every logic frame took about
    1000 ms for some 10 minutes (the logic waits for the render a frame ahead), then 15 to 20 ms
    again to the end, with the picture still frozen. The same 1 s frames came for a minute earlier
    in that run and in the run of 11:05, each followed by normal frames.
  - None of the state lines above existed then: whether the keyboard focus moved, and whether the
    mouse was silent between 12:41 and 12:55, is not known.
- **The engine's own device, for a player whose mouse stops** (`SKHID_MOUSE=directinput` in the
  game's environment, read at the mouse's first hook; a line says so): the mouse is left to the
  engine's DirectInput device, the game's before revision 80, with its refusals.
- **The report of 2026-12-05** (the mouse stops at times, clicks too, for some players; said
  to be older than revision 85 and worse since it). The players it happens to are said to run
  crosshair overlay programs, which fits a click at the pinned pixel taken by another window
  ("The mouse alone"); no log shows it yet, and the line that names the window in front is
  there to show it (`another window in front (class ..., another program's)` right after a
  click, in a match). What is known besides:
  - no log of a player it happens to; the logs at hand (revisions 84 and 85, five reports) all
    have the first packet;
  - the window and the registration are SDL 3's (`SDL_windowsrawinput.c`), and Wine's tests,
    which pass on Windows, have this very set-up delivered (`rawinput_tests`' "same-process
    foreground": a target window on another thread than the foreground window's gets
    RIM_INPUT);
  - "worse since revision 85" may be that revision's read, which never read the polling
    thread's queue ("How a poll takes them"): a thread that owns a window and does not read
    its queue is one Windows holds to be not responding. Not shown for the mouse;
  - where this patch is not SDL's or the stock game's: its buttons are built from presses and
    releases where
    DirectInput read their state (a lost report is a dead or a stuck button until its next
    press and release: at set_exclusive and on_activate with a button held, at a focus
    message, past the queue's 10,000 messages while the logic thread loads); an exclusive
    DirectInput mouse lets no click reach a window (Wine's dinput, written after the native
    one, registers it with RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE:
    `input_thread_update_device_list`) where this patch's clicks, like SDL's by default, land
    on whatever window is at the pinned pixel, and a window that takes one takes the
    foreground; the log named neither that window nor a game in front that raw input does not
    reach.
  - So the cause is not proven, and the lines above are there to tell: the class of the
    window in front, the system's buttons against raw input's with who holds the registration,
    a clip the system made something else of.
- **Not changed:** the keyboard (DirectInput, non-exclusive, never refused this way), the
  gamepad, the sensitivity and pitch options (patch 112), the cursor's hiding.
- **Proven** in the code and under Unicorn (`check_raw_mouse_026g.py`: the poll, set_exclusive,
  on_activate and the window procedure whole, the device and user32 stubbed: no device call, the
  window made and the mouse registered once, the packets' sum and buttons in the mouse's state,
  what came before a level let go, the clip told and freed as above, the lines, the refused cases
  and the other thread's poll making the original's device calls; pinned while playing,
  confined while the hud's cursor or the menu is shown and pinned again after, both ways at the
  next poll, the menu over the lobby pinned; a match's cursor through the game's 0x29A680 and
  0x25E4B0 in a window with a frame, with a cursor that Windows keeps in the clip: centred on the
  pin, the first move from there, the mouse moving it over the client area and the system's no
  further; with the first version's clip it read 960,540 after every move; a behind poll leaving
  the system's clip, a clip told as another window came in front taken back, a refused clip
  asked again).
- **Played:** the first version (the packets through the game's own window, a frame late) under
  Wine 11.8 (Wayland driver, fullscreen) by the owner on 2026-12-02: the login, the lobby, a match
  and switching windows as before; main's of that day (the pixel's clip) in a match, borderless,
  where the Esc menu's and the Tab list's cursor stood at the centre.
  **The pinned and confined cursor is not played, the mouse alone is not played either (Wine
  takes RIDEV_NOLEGACY and only notes RIDEV_CAPTUREMOUSE as unhandled), and none was run on
  Windows.** Not known on Windows: that the registration with the two flags is taken for a
  window of another thread than the one in front (dinput8's own window is one), that a
  low-level mouse hook still sees a mouse registered so, and what GetAsyncKeyState says of
  its buttons. Not known
  either: what Wine's Wayland driver does with a client-sized clip and a hidden cursor (whether
  the aim's raw motion goes on at its edges; the confined cursor is only the menus', not the
  aim's).
