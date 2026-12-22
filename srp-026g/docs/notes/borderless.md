# Borderless fullscreen

Players' reports, relayed by the owner: in fullscreen Alt+Tab loses the mouse, leaves the taskbar over the
game or breaks stream capture; in a window Alt+Tab works but the frame rate is lower and frames are uneven.
The owner (2026-12): borderless fullscreen with a flip-model swap chain, "follow modern standards". Exe
patch 275 (`client-patches/rust/patches/src/borderless.rs`); the engine's addresses and the reasoning are in
`client_patch.md` 3.126, the stock fullscreen in `dxvk-option.md` ("The fullscreen window", "The taskbar
after Alt+Tab", "Refresh rate and fullscreen exits").

## The rules

[HDR output](renderer-026g.md#hdr-output) overrides the fullscreen mode while it owns a
flip chain. It uses the borderless placement and focus rules with two buffers and no
tearing flag, including under DXVK. The checkbox retains its startup meaning for SDR.
When HDR setup fails, the rules below apply unchanged.

- **Three modes, one setting.** Fullscreen unticked: a window (the engine's). Fullscreen ticked: the
  exclusive fullscreen (the engine's), or, with "Borderless" ticked, the borderless window. `srp_borderless`
  (user.cfg, off by default) is read once at the start with the Renderer (patch 83); a change applies after a
  restart, the Renderer's note says so. Fullscreen still switches at once: in a run started with Borderless
  ticked, Fullscreen is the borderless window, without it the exclusive one.
- **The window.** WS_POPUP (no caption, no frame), exactly over the monitor the engine's fullscreen output
  is on (r_monitor_index, the Monitor list; its HMONITOR's rectangle; no such output: the primary monitor),
  not topmost. Never SetFullscreenState(TRUE), never a display mode change.
- **Focus.** Losing it is a plain deactivation: the window stays where it is, not minimized, other windows
  over it; coming back is a plain activation. Alt+Enter does nothing (the engine's MakeWindowAssociation).
- **The swap chain.** Made in a borderless run that starts fullscreen with Windows' own DXGI: the flip model,
  FLIP_DISCARD, two buffers, tearing allowed where the system has it (IDXGIFactory5), Present with
  DXGI_PRESENT_ALLOW_TEARING without vsync. Refused (Windows before 10), the engine's own, said once in
  `srp_patches.log`. Under DXVK (the game's own, or one the exe did not load: a Wine prefix's, known by its
  factory answering IDXGIVkMonitorInfo), and in a run started in a window, the engine's own (one buffer:
  DXVK's frame latency stays 1). It is made once: switching Fullscreen in Settings keeps it.
- **Resolution.** The back buffer keeps `r_resolution`; DXGI stretches it over the monitor. The game reads
  the system cursor and the window's size as the back buffer's while the window covers its monitor, as it
  does in a window and in the exclusive fullscreen.
- **Nobody else.** Borderless unticked, the swap chain, the window and every call are the engine's, byte
  for byte. Nothing a match computes: no `simulation_changes.tsv` row.

## The Settings row

Graphics tab, on Fullscreen's row, at the lists' boxes' column (right of Fullscreen's text when that is
longer): "Borderless" (`st_srp_borderless_option`, every language), greyed while Fullscreen is unticked
(as it shows, before Apply). Part of the Renderer's change of the tab: pending until Apply, Cancel puts the
saved one back, "Applies after restart." while the saved one is not the running one
(`flash/main_menu/src/SrpBorderless.as`).

## Known limits

- **Not run on Windows.** Nobody here has a Windows PC: everything about DXGI and the shell is the code and
  Microsoft's documented rules (`client_patch.md` 3.126, "Not proven"). The Unicorn check runs the engine's
  own code with DXGI and user32 stubbed.
- A game that runs DPI-unaware on a monitor scaled above 100 % gets a window in scaled coordinates, which
  the compositor stretches; the exe has no DPI manifest (`CLIENT-FACTS-026G.md`: the game needs the
  HIGHDPIAWARE compatibility flag). Not changed here.
- No ClipCursor: on several monitors the hidden system cursor can leave the game's monitor in the menus
  (the game clamps its own cursor to its window), as in the stock fullscreen.
- A desktop resolution change while the game runs does not move the window (the engine handles no
  WM_DISPLAYCHANGE); Fullscreen unticked and ticked again places it anew.
