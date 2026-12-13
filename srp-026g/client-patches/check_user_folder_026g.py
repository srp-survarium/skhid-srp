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
  GetModuleFileNameA (no SHGetFolderPathA, nothing moved or deleted),
  user.cfg read from it, every register but EAX and the stack kept, the same
  string at a second call;
- the folder made now: the four settings moved from <Documents>\\survarium
  (MoveFileExA, MOVEFILE_COPY_ALLOWED) and its streamed_textures deleted
  (SHFileOperationA FO_DELETE, the engine's flags 414h, a double-NUL name),
  all before user.cfg is read, so the moved one is what the start reads.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESP

import patch_026g as base
import check_hide_ui_026g as hide
import check_hud_options_026g as hud

GET_USER_FOLDER = 0x18BD0
SHELL32 = {"SHFileOperationA": (0xAEFE78, 1)}
SETTINGS = ("user.cfg", "launcher_skhid.route", "launcher_skhid.route_played", "launcher_skhid.torrent_reset")
OLD = hud.DOCUMENTS.decode() + "\\survarium"

hud.SLOTS.update(SHELL32)
hud.KERNEL_DYNAMIC["MoveFileExA"] = 3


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
        elif name == "MoveFileExA":
            self.done.append((name, self.text(arg(0)).decode(), self.text(arg(1)).decode(), arg(2)))
            emu.reg_write(UC_X86_REG_EAX, 1)
        elif name == "SHFileOperationA":
            op = bytes(emu.mem_read(arg(0), 30))
            window, function, names, to, flags = struct.unpack_from("<IIIIH", op)
            raw = bytes(emu.mem_read(names, 300))
            self.done.append((name, window, function, raw[:raw.index(b"\0\0") + 2].decode(), to, flags))
            emu.reg_write(UC_X86_REG_EAX, 0)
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
    kept, _ = made.process_start(user_cfg=b"localization english\r\n")
    regs, _ = made.call_at(GET_USER_FOLDER, ())
    moves = [("MoveFileExA", f"{OLD}\\{name}", f"{hud.USER_FOLDER}\\{name}", 2) for name in SETTINGS]
    delete = [("SHFileOperationA", 0, 3, f"{OLD}\\streamed_textures\0\0", 0, 0x414)]
    expect(kept and made.text(regs[UC_X86_REG_EAX]).decode() == hud.USER_FOLDER
           and made.done == [("CreateDirectoryA", hud.USER_FOLDER), ("SHGetFolderPathA", 5)] + moves + delete
           + [("read", hud.USER_CFG)],
           f"made now: the four settings moved from {OLD}, its streamed_textures deleted, then user.cfg read "
           f"({made.done})")


if __name__ == "__main__":
    main()
