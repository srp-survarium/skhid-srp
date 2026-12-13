#!/usr/bin/env python3
"""Run patch 390 (rust/patches/src/user_folder.rs, vostok/user_folder.rs: the
game's user folder is <game>\\user, not <Documents>\\survarium) in the
default build, under Unicorn.

    python check_user_folder_026g.py <original survarium.exe>

check_hud_options_026g.py's harness: the process's start (allocate_arenas
0xE9580, its whole chain: patch 147's run, this patch, patch 83's renderer)
with kernel32's and shell32's imports stubbed, the exe at
C:\\Game\\game\\binaries\\x86\\survarium_skhid.exe, then
engine_world::get_user_data_directory (0x18BD0) called as its callers call
it (no argument, `ret`, EAX the folder: abi.tsv's row; the original made
<Documents>\\survarium with SHGetFolderPathA(CSIDL_PERSONAL) at its first call):

- the folder there already: C:\\Game\\game\\user, asked of nothing but
  GetModuleFileNameA (no SHGetFolderPathA, nothing copied), user.cfg read
  from it, every register but EAX and the stack kept, the same string at a
  second call;
- the folder made now: each of the four settings copied from
  <Documents>\\survarium (CopyFileA, never over a file that is there), the
  ones there counted in the log, all before user.cfg is read, so the copy is
  what the start reads; <Documents>\\survarium itself is left as it is: no
  other call names a path in it (kernel32 gives this run no MoveFileExA, and
  shell32's SHFileOperationA has no stub: either would stop the run).
"""
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESP

import patch_026g as base
import check_hide_ui_026g as hide
import check_hud_options_026g as hud

GET_USER_FOLDER = 0x18BD0
SETTINGS = ("user.cfg", "launcher_skhid.route", "launcher_skhid.route_played", "launcher_skhid.torrent_reset")
OLD = hud.DOCUMENTS.decode() + "\\survarium"

# the settings <Documents>\\survarium holds in the run that makes the folder
THERE = ("user.cfg", "launcher_skhid.route_played")

hud.KERNEL_DYNAMIC["CopyFileA"] = 3


class Run(hud.Run):
    def __init__(self, data, made):
        self.made, self.done = made, []
        super().__init__(data)

    def kernel(self, emu, address, size, name):
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda i: self.read(sp + 4 + 4 * i)
        if name == "CreateDirectoryA" and self.text(arg(0)).decode() == hud.USER_FOLDER:
            self.done.append((name, hud.USER_FOLDER))
            emu.reg_write(UC_X86_REG_EAX, int(self.made))
        elif name == "SHGetFolderPathA":
            self.done.append((name, arg(1)))
            super().kernel(emu, address, size, name)
        elif name == "CopyFileA":
            source = self.text(arg(0)).decode()
            self.done.append((name, source, self.text(arg(1)).decode(), arg(2)))
            emu.reg_write(UC_X86_REG_EAX, int(source in {f"{OLD}\\{name}" for name in THERE}))
        else:
            if name == "CreateFileA" and self.text(arg(0)).decode() == hud.USER_CFG:
                self.done.append(("read", hud.USER_CFG))
            super().kernel(emu, address, size, name)


def main():
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    expect = lambda ok, text: print("ok", text) if ok else sys.exit("FAIL " + text)

    there = Run(patched, made=False)
    kept, _ = there.process_start()
    regs, popped = there.call_at(GET_USER_FOLDER, ())
    folder = there.text(regs[UC_X86_REG_EAX]).decode()
    again, _ = there.call_at(GET_USER_FOLDER, ())
    expect(kept and folder == hud.USER_FOLDER and popped == 4 and again[UC_X86_REG_EAX] == regs[UC_X86_REG_EAX]
           and {r: v for r, v in regs.items() if r != UC_X86_REG_EAX}
           == {r: v for r, v in hide.GAME.items() if r != UC_X86_REG_EAX}
           and there.done == [("CreateDirectoryA", hud.USER_FOLDER), ("read", hud.USER_CFG)],
           f"there already: {folder}, the same string again, `ret`, the other registers kept; nothing asked of "
           f"Documents, user.cfg read from it ({there.done})")

    made = Run(patched, made=True)
    kept, calls = made.process_start(user_cfg=b"localization english\r\n")
    regs, _ = made.call_at(GET_USER_FOLDER, ())
    copies = [("CopyFileA", f"{OLD}\\{name}", f"{hud.USER_FOLDER}\\{name}", 1) for name in SETTINGS]
    expect(kept and made.text(regs[UC_X86_REG_EAX]).decode() == hud.USER_FOLDER
           and made.done == [("CreateDirectoryA", hud.USER_FOLDER), ("SHGetFolderPathA", 5)] + copies
           + [("read", hud.USER_CFG)]
           and b"settings copied from Documents: %d\r\n" % len(THERE) in made.logged
           and not [call for call in calls if any(OLD in str(part) for part in call)],
           f"made now: each of the four settings copied from {OLD} (never over a file), the {len(THERE)} there "
           f"counted, then user.cfg read; nothing else names {OLD}, which keeps its files ({made.done})")


if __name__ == "__main__":
    main()
