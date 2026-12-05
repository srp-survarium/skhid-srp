# The raw mouse and a window over the pinned cursor: a test without the game

Patch 271 (`srp-026g/docs/notes/raw-mouse.md`, "The mouse alone") registers the mouse's raw input
with `RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE` while the cursor is pinned, so that a click cannot
reach a window of another program over the pinned pixel (a crosshair overlay program's) and put it
in front. Nobody here has run that on Windows. These two programs show it on any Windows PC in a
minute, with no game.

- `pin.exe shared | alone`: the game's side. A window over the whole screen on the main thread; on
  a second thread a message-only window the mouse's raw input is registered for, the cursor
  clipped to the middle pixel, and a poll every 16 ms. `shared` registers with flags 0 (revisions
  80 to 86), `alone` with the two flags while its window is in front. `pin.log`, beside it, says
  which window is in front (its class), each press raw input reported, what `GetAsyncKeyState`
  says of the button then, how many presses a low-level mouse hook saw, and each
  `WM_LBUTTONDOWN` its own window got.
- `dot.exe opaque | through | noactivate`: the overlay. A 9 x 9 topmost layered window at the
  screen's middle: hit where it is drawn, click-through (`WS_EX_TRANSPARENT`), or hit and
  `WS_EX_NOACTIVATE`. `dot.log` says each `WM_MOUSEACTIVATE`, `WM_ACTIVATE` and click it got.

Both end by themselves after 60 seconds, or with Esc.

## Build

```sh
i686-w64-mingw32-cc -O1 -Wall -mwindows -static -o pin.exe pin.c
i686-w64-mingw32-cc -O1 -Wall -mwindows -static -o dot.exe dot.c
```

(nixpkgs: `pkgsCross.mingw32.stdenv.cc`; 32-bit, as the game is.)

## On Windows

Start `dot.exe opaque`, then `pin.exe alone`. Click the left button five times, press Esc. Then
the same with `pin.exe shared`. Send `pin.log` and `dot.log`.

| `pin.log` after the clicks | meaning |
| --- | --- |
| `another window in front (class SkhidTestDot, another program's)` | the dot took the click and the foreground |
| `in front: raw input's left button down ...` at every click, no line of another window | the clicks stayed with the game |
| `RegisterRawInputDevices flags 0x230 refused, error <n>` | Windows refuses the registration for this window |
| `the system's left button up` with `alone` | `GetAsyncKeyState` does not see the buttons of a mouse registered so |
| `the low-level hook has seen 0 downs` with `alone` | a low-level mouse hook does not either |

Expected, if the fix does what it is meant to: `shared` loses the foreground at the first click,
`alone` keeps it at all five.

## Under Wine (2026-12-06, Wine 11.8, its virtual desktop on Xvfb, clicks by xdotool)

`wine-case.sh` runs one case.

| pin | dot | result |
| --- | --- | --- |
| shared | opaque | the first click: the dot gets `WM_MOUSEACTIVATE`, is in front; pin gets no more raw input |
| shared | through | every click stays with pin (raw input and `WM_LBUTTONDOWN`) |
| alone | opaque | as shared: the dot takes the click and the foreground |
| alone | none | raw input at every click, no `WM_LBUTTONDOWN` to pin's window; the hook sees every press, `GetAsyncKeyState` says down |
| shared | noactivate | the dot is activated all the same |

So Wine shows the fault (a window that is hit at the pinned pixel takes the foreground with one
click, and the game is deaf until it is in front again) and that a click-through window does not.
It cannot show the fix: Wine logs `RIDEV_CAPTUREMOUSE` as unhandled, and applies
`RIDEV_NOLEGACY` by the process of the window the click lands on (`server/queue.c`,
`find_hardware_message_window` then `get_rawinput_device_flags`), so another program's window
still gets its click. The last row is Wine's too: Windows does not activate a
`WS_EX_NOACTIVATE` window by a click.
