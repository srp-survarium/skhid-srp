"""Builds the Skhid launcher from the ORIGINAL launcher of Survarium 0.26g
(build 2777): the game's own window, made to work for a game that was only
unpacked, to ask one server only, and to start the Skhid updater.

USAGE (this script never touches the source exe):

    cd srp-026g/client-patches/launcher
    python patch_launcher_026g.py <game>/binaries/x86/survarium_launcher.exe <out>/launcher_skhid.exe
        [--site=https://skhid.link]     the server's web page (HTTPS)
        [--game-exe=survarium_skhid.exe] what PLAY starts, beside the launcher
        [--arguments="-minimum_resources_memory_size=768"]
    python patch_launcher_026g.py <survarium_launcher.exe> --check [...]
        every check and patch in memory, nothing written
    python selftest_launcher_026g.py
        builds it, re-parses and disassembles every patched site

    <survarium_launcher.exe> must be the ORIGINAL 0.26g launcher (the sha256
    is checked); the output must be another file. The new code is
    launcher_values_026g.asm, assembled by every build (code(): NASM, the
    dev shell's).

What is changed and why, patch by patch, with the evidence for every
address: README.md beside this file. Each site is compared with the original
bytes first, so another build or an already patched file is refused.
"""

import hashlib
import os
import re
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import patch_026g as P  # noqa: E402  (Headers, pe_checksum: the same PE helpers)

IMAGE_BASE = 0x10000
EXE_SHA256 = "710956d2347864effb353064dd7beaee1dd2773c74756d3f6677df71431c5266"
EXE_SIZE = 4_740_728

# The names the patched launcher uses, all beside itself in game\binaries\x86.
LAUNCHER_NAME = "launcher_skhid.exe"
UPDATER_NAME = "updater_skhid.exe"
PAGES_DIR = "launcher_skhid"
DEFAULT_SITE = "https://skhid.link"
DEFAULT_GAME_EXE = "survarium_skhid.exe"
DEFAULT_ARGUMENTS = "-minimum_resources_memory_size=768"

# The new section, right after .reloc (the original image ends there).
SECTION_NAME = b".skhid\0\0"
SECTION_RVA = 0x48A000
SECTION_VA = IMAGE_BASE + SECTION_RVA           # 0x49A000, the CAVE of the .bin
SECTION_CHARACTERISTICS = 0x60000020            # code, execute, read (as .text)
SECTION_PAGES = 5                               # its pages at most (the code and the site's addresses)

# launcher_values_026g.bin: the code, three zero-filled ASCII slots, then the
# entries (ENTRIES_AT on), the language code with the generated language
# table and the box's code (patch 15).
SLOTS = {"exe_name": (304, 32), "arguments": (336, 160), "server": (496, 64)}
INSTALL_STATUS_AT = 560
INSTALL_STATUS = 0x16D06

# registry_key::get_string: push ebp / mov ebp,esp / push ecx / lea eax,[esi+esi]
# become a jump to the code of the new section and two nops; the code comes
# back to 0x1402E for every name it does not answer itself.
GET_STRING = (0x14027, bytes.fromhex("558bec518d0436"))
GET_STRING_BACK = 0x1402E

# launcher::execute, the message loop's body: cmp dword [ebp-1Ch],113h
# becomes a jump to `enter_key` of the .bin and two nops. Enter presses PLAY
# there; every other message comes back to the jne after the cmp, and Enter
# goes on to launcher::on_message_processed as a handled message does.
ENTER_KEY = (0x14EF0, bytes.fromhex("817de413010000"))
ENTER_KEY_AT = 224                              # its offset in the .bin
ENTER_KEY_BACK = 0x14EF7
ENTER_KEY_DONE = 0x14F26

# The language is the game's own `localization` line of user.cfg, every
# language of the game in the launcher's menu (launcher_values_026g.asm,
# "The language"). Each site becomes a call or a jump to its entry of
# `language_entries`, 8 bytes each from ENTRIES_AT, in this order;
# the relocations of the replaced instructions are disabled.
# (VA, original bytes, "call" or "jmp", what)
ENTRIES_AT = 0x260
LANGUAGE_HOOKS = [
    (0x19663, "8b04c580820400", "call", "language_menu: the button's label of every language"),
    (0x150B3, "0fb7344598e00300", "call", "on_language_changed: the LANGID of every language"),
    (0x1A84B, "a19c810400", "jmp", "get_language_code: a page's code for every language"),
    (0x1D852, "558bec5151", "jmp", "settings::reload_language: from user.cfg"),
    (0x1D8DA, "558bec56e8", "jmp", "settings::save_language: to user.cfg"),
    (0x19A08, "568b742408", "jmp", "language_menu: the button opens a menu of every language"),
]
LANGUAGE_RELOCATIONS = [0x19666, 0x150B7, 0x1A84C]

# 15. "Allow torrent" is a box on the main window, in the bottom panel left
# of the status line: YouTube's control (gone since 8) with the settings
# window's pictures and text (launcher_values_026g.asm, "Allow torrent"),
# kept in user.cfg as the language is (`enable_torrent_seeding on`/`off`,
# read with it at the start: settings::reload_language's hook above). Their
# entries follow the language's, in this order; no relocation is under any
# of them.
TORRENT_HOOKS = [
    (0x1AD78, "e8c373ffff", "call", "launcher_form: the bottom panel's picture gets the box's text"),
    (0x1AE1F, "e82477ffff", "call", "launcher_form: YouTube's control is the box, ticked as settings+0 says"),
    (0x1B4D9, "e80277ffff", "call", "set_status_texts: the panel's picture made anew, then the box's text"),
    (0x1BD03, "837c240400", "jmp", "YouTube's click is the box's: Allow torrent toggled, saved, told"),
    (0x1AEA3, "e8a076ffff", "call", "launcher_form: Twitter's control, over the box's text, is opaque"),
]
# 16. "Relay: auto / on / off" is a row under "Allow torrent": VK's control
# (gone since 8) with the settings gear's pictures, and a text beside it;
# what it shows is said by the updater (message 0A, the dispatch table's
# entry below), its click opens a menu of the three and the pick is sent to
# the updater (22, 23, 24) (launcher_values_026g.asm, "Relay"). The status line's text of the
# launcher's states 6 and 7 goes through `restart_text`: "Server
# maintenance..." counts the updater's seconds to its next try (message 13h)
# while a server restarts. Their entries follow the torrent's; no relocation
# is under any.
RELAY_HOOKS = [
    (0x1AEE5, "e85e76ffff", "call", "launcher_form: VK's control is the relay button, shown as the updater said"),
    (0x1BD3C, "837c240400", "jmp", "VK's click is the relay button's: the menu, its pick to the updater"),
    (0x1687C, "e827cfffff", "call", "refresh_status: \"Server maintenance...\" counts the updater's seconds to its next try"),
]
# 17. "(5/69)" after the downloading line's "... left": which file of how
# many, as the updater says it (message 0B, the dispatch table's entry
# below). The line's `load_string` call for "%s left" goes through
# `count_text`. No relocation is under it.
COUNT_HOOKS = [
    (0x16ADF, "e8c4ccffff", "call", "refresh_status: \"... left\" says which file of how many"),
]
# 18. "Measure performance": the settings gear is back at its place in the top
# bar, and its click opens a menu of one row, ticked while user.cfg's
# `srp_perf_collect` is on, a pick writing it the other way (exe patch 286
# measures every match and sends the server a summary) (launcher_values_026g.asm,
# "Measure performance"). Its entry follows the file count's; no relocation is under it.
PERF_HOOKS = [
    (0x1B810, "51578b7c24", "jmp", "the settings gear's click is the Measure performance menu"),
]
# 19. OFFLINE, left of PLAY: Facebook's control (gone since 8) with PLAY's
# pictures cut to its size and its caption painted where CREATE ACCOUNT's
# was; its click starts `updater_skhid.exe offline` with PLAY's game
# arguments (offline_tail) and keeps the launcher open through startup
# (launcher_values_026g.asm, "OFFLINE"). Nothing enables or disables it.
# Its entries follow the perf menu's; no relocation is under any.
OFFLINE_HOOKS = [
    (0x1AE61, "e8e276ffff", "call", "launcher_form: Facebook's control is OFFLINE, PLAY's pictures cut to its size"),
    (0x1BD16, "837c240400", "jmp", "Facebook's click is OFFLINE's: updater_skhid.exe offline on the launcher pipe"),
    (0x1BA64, "e8b37dffff", "call", "draw_button_texts: CREATE ACCOUNT's caption is OFFLINE's"),
]
# 20. The bots' data under PLAY: the updater's states 8 and 9 after its 14
# (launcher state 6, PLAY on) or its 22 (7, PLAY off) are launcher state 4,
# which draws the download, PLAY left as it is; at every refresh the bar's
# window of each form is shown while the updater downloads or installs (its
# states 8, 9 and 16 in launcher state 4) and hidden otherwise; a form made anew
# (a language picked) has PLAY as the form shown has it (launcher_values_026g.asm,
# "The bots' data under PLAY"). Their entries follow OFFLINE's; no relocation
# is under them.
DOWNLOAD_HOOKS = [
    (0x16143, "83e805754f", "jmp", "on_updater_state_changed: 8 and 9 after 14 or 22 draw the download"),
    (0x16F67, "e821450000", "call", "refresh_status: the bar's window shown while the updater downloads, else hidden"),
    (0x14FED, "83bbd42d0000068bbbc82d00000f94c00fb6c0", "call",
     "on_message_processed: a form made anew has PLAY as the form shown has it"),
]
# 21. The launcher's own log is made in the game's `logs` folder, not in
# <Documents>\<product>: get_user_data_folder (0x11000), its one source
# (logging::initialize's name and the log's writer), answers `<game>\logs`
# (launcher_values_026g.asm, `log_folder`; exe patch 390). Its entry follows
# the download's; no relocation is under it.
LOG_HOOKS = [
    (0x11000, "558bec81ec", "jmp", "get_user_data_folder: the launcher's log folder is the game's logs"),
]
# 23. Reuse the launcher pipe and download line while starting OFFLINE.
STARTUP_HOOKS = [
    (0x15AE6, "8db7e12d0000", "jmp", "on_updater_connected: OFFLINE pressed while connecting"),
    (0x16213, "83bbd82d00000f", "jmp", "on_updater_disconnect: hand the pipe over to OFFLINE"),
    (0x15752, "8d8514ffffff", "jmp", "start_updater: after accept, run the requested updater"),
    (0x16179, "8bbec42d0000", "jmp", "an update finishing during OFFLINE cannot turn PLAY on"),
]
ENTRY_HOOKS = (LANGUAGE_HOOKS + TORRENT_HOOKS + RELAY_HOOKS + COUNT_HOOKS + PERF_HOOKS + OFFLINE_HOOKS
               + DOWNLOAD_HOOKS + LOG_HOOKS + STARTUP_HOOKS)
# on_updater_message's dispatch table (0x1609E, `jmp [0x1609E + (id-1)*4]`):
# message 0A's entry (it pointed at the handlers' common end, as 0B to 0D
# did) becomes the entry after the hooks' (`route_message`). A
# relocated dword, and it stays one.
ROUTE_TABLE = (0x160C2, 0x16093, "on_updater_message: message 0A is what the relay box shows")
ROUTE_ENTRY = len(ENTRY_HOOKS)
# Message 0B's (`count_message`), the entry after it.
COUNT_TABLE = (0x160C6, 0x16093, "on_updater_message: message 0B is which file of how many")
OFFLINE_TABLE = (0x160CA, 0x16093, "on_updater_message: message 0C is OFFLINE startup progress")
BOTS_TABLE = (0x160CE, 0x16093, "on_updater_message: message 0D is what the OFFLINE button is")
MESSAGE_TABLES = [ROUTE_TABLE, COUNT_TABLE, OFFLINE_TABLE, BOTS_TABLE]     # their entries from ROUTE_ENTRY, in this order
# The relay row's state (launcher_values_026g.asm RELAY_STATE, 0x4A800..
# 0x4A810) is in .data past its last variable: its VirtualSize grows into
# the page that was already there, zero and unused. The file count (FILE_COUNT,
# 0x4A810..0x4A814) follows it, then offline phase and elapsed
# seconds, what the button is, its number, and its tooltip's two windows.
DATA_SECTION = (2, b".data\0\0\0", 0x67FC, 0x6830)

# 19. OFFLINE's place: left of PLAY (694, 9; 189 by 65), as high as PLAY, a
# gap of OFFLINE_GAP between them; the status line ends STATUS_GAP before it.
PLAY_LEFT, PLAY_TOP, PLAY_HEIGHT = 694, 9, 65
OFFLINE_WIDTH, OFFLINE_GAP = 136, 6
OFFLINE_LEFT = PLAY_LEFT - OFFLINE_GAP - OFFLINE_WIDTH
STATUS_LEFT, STATUS_GAP = 200, 16
STATUS_WIDTH = OFFLINE_LEFT - STATUS_GAP - STATUS_LEFT

# (VA, original bytes, new bytes, what): code and read-only data, in place.
PATCHES = [
    # A State message leaves id 2 in the install-info field. The native
    # status formatter only has entries for ids 6..9; guard its stack index.
    (INSTALL_STATUS, "8b86ec510000",
     (b"\xe9" + struct.pack("<i", SECTION_VA + INSTALL_STATUS_AT - INSTALL_STATUS - 5) + b"\x90").hex(),
     "refresh_status: validate install-info id before selecting its format"),
    # 1. Run where it is. The original launcher asks its updater to copy both
    # of them to <install>\temp, starts the copy and ends; only the copy shows
    # a window.
    (0x1474A, "0f8558060000", "e95906000090",
     "run_as_copy: jne (a debugger is present -> no copy) becomes jmp: never a copy"),
    (0x14442, "0f84c5000000", "909090909090",
     "launcher::launcher: je (not the temp copy -> no window) removed"),
    # 2. No hardware warnings before the window (RAM, CPU by registry, video
    # memory by WMI): the game checks what it needs itself.
    (0x145C5, "81ec04", "33c0c3",
     "check_hardware: sub esp,304h becomes xor eax,eax / ret"),
    # 3. Never through "Survarium Update Service" (an old installation's
    # service would start the old updater as SYSTEM).
    (0x15521, "7420", "eb20",
     "run_survarium_executable_as_administrator: je (no service asked) becomes jmp"),
    # 4. The installer's values come from the new code (patch 5), which
    # never looks at the key they are read through, and every name these
    # four functions read is one it answers: they open no key. Each jumps
    # from where it built the key's path straight to its first read, past
    # RegOpenKeyExW and its failure branch, and each RegCloseKey is jumped
    # over with the push of its handle. (A key that must open was the bug of
    # revision 39: nothing makes HKCU's product key once the language is in
    # user.cfg, and start_updater said "Can't open survarium registry key".)
    (0x15223, "e858eeffff", "eb2d909090", "get_local_version: jmp 0x15252, its read, past the open"),
    (0x153FE, "ff75ec", "eb0790", "get_local_version, no version: jmp 0x15407, past RegCloseKey"),
    (0x1541E, "ff75ec", "eb0790", "get_local_version, a version: jmp 0x15427, past RegCloseKey"),
    (0x15997, "e8e4e6ffff", "eb38909090", "start_updater: jmp 0x159D1, its read of update server"),
    (0x15A4D, "ff7508", "eb0790", "start_updater, its end: jmp 0x15A56, past RegCloseKey"),
    (0x162F4, "e887ddffff", "eb27909090", "restart_launcher: jmp 0x1631D, its read of launcher"),
    (0x16338, "ff75f884c07568", "84c07571eb0790",
     "restart_launcher: test al / jne 0x163AD / jmp 0x16345, past both RegCloseKey"),
    (0x1709F, "e8dccfffff", "eb2d909090", "get_game_launch_parameters: jmp 0x170CE, its reads"),
    (0x17123, "ff75fc", "eb0790", "get_game_launch_parameters, failed: jmp 0x1712C, past RegCloseKey"),
    (0x1714F, "ff75fc", "eb0790", "get_game_launch_parameters, done: jmp 0x17158, past RegCloseKey"),
    # 6. Buttons that led to the game's old sites, and SHOP, whose exchange
    # is in the lobby now: they do nothing (and are moved out of sight below).
    (0x1BBEF, "55", "c3", "SHOP click: ret"),
    (0x1BC45, "55", "c3", "CREATE ACCOUNT click: ret"),
    (0x1BD29, "837c", "ebd8", "Twitter click (the box's text, 15): jmp 0x1BD03, the box's"),
    # 15. The box is YouTube's control: the settings window's pictures of
    # its box in the place of YouTube's (unticked, under the pointer,
    # pressed) and of Facebook's first (ticked), and its 20 by 20 pixels.
    (0x1AAFC, "6848010000", "685b010000", "launcher_form: YouTube's picture is PNG 347, the box unticked"),
    (0x1AB0F, "6849010000", "6859010000", "launcher_form: YouTube's under the pointer is PNG 345"),
    (0x1AB22, "684a010000", "685a010000", "launcher_form: YouTube's pressed is PNG 346"),
    (0x1AB35, "684b010000", "6858010000", "launcher_form: Facebook's first picture is PNG 344, the box ticked"),
    (0x3A715, "83c01b", "83c014", "YouTube's rect: add eax,20 (the box's width)"),
    (0x3A722, "83c01b", "83c014", "YouTube's rect: add eax,20 (the box's height)"),
    # Twitter's control lies over the box's text, its rect all static (the
    # widest text, Russian, is 134 pixels; its initializer adds at most 127).
    (0x3A746, "a1", "c3", "Twitter's rect: its initializer returns at once"),
    (0x458CC, "0000000000000000", "bb00000028000000", "Twitter's rect: right 187, bottom 40"),
    # 16. The relay button is VK's control: the settings gear's pictures (the
    # launcher's own: PNG 308, under the pointer 309, pressed 310) in VK's
    # place, and its 20 by 20 pixels.
    (0x1ABA7, "6851010000", "6834010000", "launcher_form: VK's picture is PNG 308, the gear"),
    (0x1ABBA, "6852010000", "6835010000", "launcher_form: VK's under the pointer is PNG 309"),
    (0x1ABCD, "6853010000", "6836010000", "launcher_form: VK's pressed is PNG 310"),
    (0x3A766, "83c01b", "83c014", "VK's rect: add eax,20 (the relay button's width)"),
    (0x3A773, "83c01b", "83c014", "VK's rect: add eax,20 (the relay button's height)"),
    # 19. OFFLINE is Facebook's control: its rect static, as PLAY's height.
    # Its pictures are PLAY's PNGs (315 to 317), loaded into CREATE ACCOUNT's
    # slots (form+A4h, B0h, BCh: PNG, type 2, as PLAY's; the type's string is
    # RELOCATED_OPERANDS'), and CREATE ACCOUNT, out of sight, shows Facebook's
    # unused two (form+170h, 17Ch). The status line is narrower, ending
    # before OFFLINE.
    (0x3A72B, "a1", "c3", "Facebook's rect: its initializer returns at once"),
    (0x458BC, "0000000000000000",
     struct.pack("<ii", OFFLINE_LEFT + OFFLINE_WIDTH, PLAY_TOP + PLAY_HEIGHT).hex(),
     "OFFLINE's rect: its right and bottom"),
    (0x1A9C8, "6a04", "6a02", "launcher_form: CREATE ACCOUNT's slot's picture is a PNG"),
    (0x1A9D5, "6842010000", "683b010000", "launcher_form: ... PLAY's PNG 315"),
    (0x1A9DF, "6a04", "6a02", "launcher_form: CREATE ACCOUNT's slot under the pointer is a PNG"),
    (0x1A9EC, "6843010000", "683c010000", "launcher_form: ... PLAY's PNG 316"),
    (0x1A9F6, "6a04", "6a02", "launcher_form: CREATE ACCOUNT's slot pressed is a PNG"),
    (0x1AA03, "6844010000", "683d010000", "launcher_form: ... PLAY's PNG 317"),
    (0x1ACE0, "8b83bc000000", "8b837c010000", "launcher_form: CREATE ACCOUNT's pressed is Facebook's unused 17Ch"),
    (0x1ACE6, "8b8bb0000000", "8b8b7c010000", "launcher_form: CREATE ACCOUNT's under the pointer, 17Ch"),
    (0x1ACEC, "8b93a4000000", "8b9370010000", "launcher_form: CREATE ACCOUNT's picture, 170h"),
    (0x3A781, "05de010000", "05" + struct.pack("<I", STATUS_WIDTH).hex(),
     "the status bar's rect: its width ends before OFFLINE"),
    # 22. The downloading line (updater state 9) is two texts: "... left" at
    # its left, where "Estimated time < ..." was (no time any more), and
    # "Speed ..." at its right while the progress message has a speed (0:
    # none; the updater sends none once a download's bytes are all in).
    (0x16AA9, "0f86db000000", "0f8658000000", "refresh_status: no total, to the speed's test (0x16B07)"),
    (0x16AF7, "8d842438050000", "8d842438000000", "refresh_status: \"... left\" is the line's left text"),
    (0x16B04, "8b86942b00008b8e902b000083c40c85c0770485c9760e",
     "83c40c8b86902b00000b86942b00000f8413040000eb6f",
     "refresh_status: add esp,0Ch / mov eax,[esi+2B90h] / or eax,[esi+2B94h] / jz 0x16F2C (no speed text) "
     "/ jmp 0x16B8A (\"Speed ...\"): no time left"),
    # 20. The bar's window is DOWNLOAD_HOOKS' `status_texts`' alone: state 6's
    # one line no longer hides it itself.
    (0x1B4E6, "53ff", "eb0b", "set_status_texts: jmp 0x1B4F3, past ShowWindow(the bar, SW_HIDE)"),
]

# (operand VA, original dword, new dword, what): relocated `push <string>`
# operands pointed at another of the launcher's strings; each stays relocated.
PNG_TYPE, JPG_TYPE = 0x3F368, 0x3F4B8           # L"PNG", L"JPG"
RELOCATED_OPERANDS = [
    (0x1A9CB, JPG_TYPE, PNG_TYPE, "launcher_form: CREATE ACCOUNT's slot's picture is PLAY's PNG"),
    (0x1A9E2, JPG_TYPE, PNG_TYPE, "launcher_form: ... under the pointer"),
    (0x1A9F9, JPG_TYPE, PNG_TYPE, "launcher_form: ... pressed"),
]

# 19. OFFLINE's caption is one of the launcher's own texts: its string 0xC3,
# CREATE ACCOUNT's caption (that button is gone since 8), in each of its
# five string tables. draw_button_texts loads it as it loads PLAY's
# (LoadStringW picks the table) and `offline_caption` paints what it loaded.
# Its second line is the word over "OFFLINE" while the files are not there.
# Room for it: SHOP's caption (0xC4; out of sight since 8) is emptied.
# (LANGID, CREATE ACCOUNT's caption, OFFLINE's)
CAPTION, SHOP_CAPTION = 0xC3, 0xC4
CAPTIONS = [
    (0x0409, "CREATE\nACCOUNT", "OFFLINE\nDOWNLOAD"),
    (0x0419, "РЕГИСТРАЦИЯ", "ОФЛАЙН\nСКАЧАТЬ"),
    (0x0422, "РЕЄСТРАЦІЯ", "ОФЛАЙН\nСКАЧАТИ"),
    (0x0407, "REGISTIRIEREN", "OFFLINE\nLADEN"),
    (0x0415, "STWÓRZ KONTO", "OFFLINE\nPOBIERZ"),
]
RT_STRING = 6

# The last OFFLINE_TAIL_SIZE bytes of launcher_values_026g.bin: what OFFLINE's
# command line has after "<folder>\updater_skhid.exe" (ASCII, a zero after it).
OFFLINE_TAIL_SIZE = 192

# start_updater, when no version could be read (the game exe PLAY starts is
# not there): the original shows "Can't retrieve first install version or
# local version" and never starts the updater, which is the one program
# that could bring the missing file. The three pushes of that message box
# become: the version is an empty string, go on.
#     and word [ebp-0ECh],0 / jmp 0x157A4 / nop nop
# Two of the pushes hold relocated addresses; their relocations are disabled.
NO_VERSION = (0x1577A, "6a006844e9030068a0ec0300", "6683a514ffffff00eb209090")
NO_VERSION_GOES_ON = 0x157A4

# (VA, original text, new text, what): UTF-16 strings replaced in place; the
# new one is never longer.
STRINGS = [
    (0x3DF6C, "survarium_updater.exe", UPDATER_NAME,
     "start_updater: the updater's file name"),
    (0x3F514, "\\..\\game\\launcher\\index-", f"\\{PAGES_DIR}\\index-",
     "the local pages: beside the launcher, not the game's own"),
    (0x3EA90, "Can't run survarium_updater from service nor directly",
     f"Cannot start {UPDATER_NAME}. Copy the files again.",
     "the message when the updater cannot be started"),
    # The game keeps its language in user.cfg (Settings, exe patch 79): PLAY
    # passes none, so the choice made there holds; the game falls back to
    # this menu's language until one is made. swprintf ignores the language
    # word it is still given.
    (0x3F1C0, "\"%s\" -localization=%s ", "\"%s\" ",
     "get_game_launch_parameters: PLAY's command line without -localization"),
]

# The title of the box that shows an updater's error text (ASCII).
ERROR_TITLE = (0x3EF80, "Updater error:", "Skhid updater")

# (VA, original text): ASCII strings handed to BugTrap only; emptied.
EMPTIED = [
    (0x3DB6C, "launcher_crash_reports@survarium.com"),
    (0x3DB94, "http://support.survarium.com"),
    (0x3DBB4, "http://crasheat.survarium.com/process.php"),
]

# (VA, original text): UTF-16 addresses of the buttons that are gone; emptied,
# so that no address of the game's old sites is left in the file.
EMPTIED_WIDE = [
    (0x3F58C, "https://shop.survarium.com/"),
    (0x3F5C4, "https://forum.survarium.com/"),
    (0x3F600, "/ucp.php?mode=register"),
    (0x3F660, "http://www.youtube.com/user/vostokgames"),
    (0x3F6B0, "https://www.facebook.com/Survarium"),
    (0x3F6F8, "https://twitter.com/vostokgames"),
    (0x3F738, "http://vk.com/survarium"),
]

# (operand VA, original string VA, original text, what follows the site):
# `push <string>` operands pointed at a new string in the new section. Each
# is a relocated dword, and stays one.
URLS = [
    (0x1AFA2, 0x3F4C0, "http://survarium.com/launcher/v2/", "/launcher/v2/",
     "the page in the window"),
    (0x1BCBA, 0x3F630, "http://survarium.com/", "/?lang=", "PROJECT WEBSITE"),
]

# (rect VA, original left, original top, new left, new top, what): where a
# button is on its panel. 30000 is far outside the panel: the button is
# never drawn and never under the mouse.
GONE = 30000
RECTS = [
    (0x45844, 750, 47, GONE, 47, "SHOP: silver and gold are exchanged in the lobby"),
    (0x45854, 614, 47, GONE, 47, "CREATE ACCOUNT: an account is made by the first sign-in"),
    (0x45864, 478, 47, 750, 47, "PROJECT WEBSITE: moved to SHOP's place, at the right"),
    # The bottom panel's left part, where the social buttons were: the two
    # boxes in line with the page's left column, the pair centred on the
    # status line and PLAY; their text (25 pixels right) ends before the
    # status line (x 200).
    (0x458A4, 32, 28, 28, 20, "YouTube's: the Allow torrent box (15)"),
    (0x458B4, 68, 28, OFFLINE_LEFT, PLAY_TOP, "Facebook's: OFFLINE, left of PLAY (19)"),
    (0x458C4, 104, 28, 53, 20, "Twitter's: over the Allow torrent text, clickable (15)"),
    (0x458D4, 140, 28, 28, 46, "VK's: the relay button (16), hidden until the updater says"),
]


def parse_site(text):
    """`https://host[:port][/path]`, of characters that mean nothing to
    cmd.exe (the launcher opens a button's address with `cmd /c start`).
    Plain http is taken for this computer only (a server under test)."""
    text = text.rstrip("/")
    rest = "(?::[0-9]{1,5})?(?:/[A-Za-z0-9._~/-]*)?"
    if not (re.fullmatch("https://[A-Za-z0-9](?:[A-Za-z0-9.-]{0,61}[A-Za-z0-9])?" + rest, text)
            or re.fullmatch("http://(?:127[.]0[.]0[.]1|localhost)" + rest, text)) or len(text) > 100:
        sys.exit("site must be https://host[:port][/path] (letters, digits, . - _ ~ / only, 100 characters at most)")
    return text


def parse_file_name(text):
    if not re.fullmatch(r"[A-Za-z0-9._-]{1,27}\.exe", text):
        sys.exit("the game exe is a file name of letters, digits, . _ - ending in .exe, 31 characters at most")
    return text


def parse_arguments(text):
    if not re.fullmatch(r"[\x20-\x7e]{0,159}", text):
        sys.exit("the arguments are printable ASCII, 159 characters at most")
    return text


class Image:
    """The file and its section table: addresses to file offsets."""

    def __init__(self, data):
        self.data = data
        self.headers = P.Headers(data)

    def offset(self, va, size):
        for _, rva, vsize, raw, rsize, _ in self.headers.sections(self.data):
            if rva <= va - IMAGE_BASE and va - IMAGE_BASE + size <= rva + min(vsize, rsize):
                return va - IMAGE_BASE - rva + raw
        sys.exit(f"{va:#x}: in no section")

    def expect(self, va, expected, what):
        at = self.offset(va, len(expected))
        found = bytes(self.data[at:at + len(expected)])
        if found != expected:
            sys.exit(f"{va:#x} ({what}): expected {expected.hex()}, found {found.hex()}")
        return at

    def patch(self, va, expected, new, what):
        assert len(new) <= len(expected), what
        at = self.expect(va, expected, what)
        self.data[at:at + len(new)] = new


def relocated(data):
    """The VAs of every dword the loader would adjust (HIGHLOW entries)."""
    headers = P.Headers(data)
    rva, size = struct.unpack_from("<II", data, headers.reloc_at)
    start = next(rva - srva + raw for _, srva, vsize, raw, rsize, _ in headers.sections(data)
                 if srva <= rva < srva + max(vsize, rsize))
    found, at = set(), start
    while at < start + size:
        page, block = struct.unpack_from("<II", data, at)
        if block < 8:
            break
        for (entry,) in struct.iter_unpack("<H", data[at + 8:at + block]):
            if entry >> 12 == 3:
                found.add(IMAGE_BASE + page + (entry & 0xFFF))
        at += block
    return found


def string_block(data, number):
    """The 16 strings of the launcher's string tables that string `number`
    is one of (RT_STRING block number // 16 + 1), by language:
    {LANGID: (file offset, size, [16 texts])}."""
    image = Image(data)
    resources = IMAGE_BASE + struct.unpack_from("<I", data, image.headers.optional + 96 + 8 * 2)[0]

    def entries(directory):
        at = image.offset(resources + (directory & 0x7FFFFFFF), 16)
        named, numbered = struct.unpack_from("<HH", data, at + 12)
        return dict(struct.iter_unpack("<II", bytes(data[at + 16:at + 16 + 8 * (named + numbered)])))

    found = {}
    for langid, entry in entries(entries(entries(0)[RT_STRING])[number // 16 + 1]).items():
        rva, size = struct.unpack_from("<II", data, image.offset(resources + entry, 8))
        at = end = image.offset(IMAGE_BASE + rva, size)
        texts = []
        for _ in range(16):
            length = 2 * struct.unpack_from("<H", data, end)[0]
            texts.append(bytes(data[end + 2:end + 2 + length]).decode("utf-16-le"))
            end += 2 + length
        found[langid] = (at, size, texts)
    return found


def offline_tail(game_exe, arguments):
    """` offline <PLAY's game arguments>`: what follows the updater's name on
    OFFLINE's command line. A relay build's PLAY already starts the updater
    (`play <game arguments>`); its game arguments are the rest."""
    if game_exe == UPDATER_NAME:
        if not arguments.startswith("play "):
            sys.exit(f"PLAY starts {UPDATER_NAME} without `play`: {arguments!r}")
        arguments = arguments[len("play "):]
    tail = " offline " + arguments
    if len(tail) >= OFFLINE_TAIL_SIZE:
        sys.exit(f"OFFLINE's arguments are {len(tail)} characters; {OFFLINE_TAIL_SIZE - 1} fit")
    return tail.encode("ascii")


def utf16(text):
    return text.encode("utf-16-le")


def enter_key_targets(code):
    """Where `enter_key` of the .bin goes on to: (after Enter pressed PLAY,
    for every other message). Its replaced `cmp` and the jump back follow
    the jump of the first."""
    other = code.index(ENTER_KEY[1] + b"\xE9", ENTER_KEY_AT)
    done, back = other - 5, other + len(ENTER_KEY[1])
    if code[done] != 0xE9:
        sys.exit("launcher_values_026g.bin: no jump before enter_key's replaced instruction")
    return tuple(SECTION_VA + at + 5 + struct.unpack_from("<i", code, at + 1)[0] for at in (done, back))


def add_section(data, content):
    """Takes the Authenticode signature off (it cannot be right for a changed
    file, and the launcher never reads it) and appends the .skhid section in
    its place. Returns the new file contents."""
    headers = P.Headers(data)
    sections = headers.sections(data)
    _, last_rva, last_vsize, last_raw, last_rsize, _ = sections[-1]
    align = lambda value, to: (value + to - 1) // to * to
    slot = headers.table + 40 * len(sections)
    if slot + 40 > headers.size_of_headers or any(data[slot:slot + 40]):
        sys.exit("no free section table entry")
    if align(last_rva + last_vsize, headers.section_alignment) != SECTION_RVA \
            or struct.unpack_from("<I", data, headers.size_of_image_at)[0] != SECTION_RVA:
        sys.exit("the image does not end where the new section starts")
    raw = last_raw + last_rsize
    security_offset, security_size = struct.unpack_from("<II", data, headers.security_at)
    # The certificate table is the only thing after the last section.
    if security_offset != raw or security_offset + security_size != len(data) or raw % headers.file_alignment:
        sys.exit("unexpected layout after the last section")
    if len(content) > SECTION_PAGES * headers.section_alignment:
        sys.exit(f"the new section is {len(content)} bytes; {SECTION_PAGES} pages fit")
    raw_size = align(len(content), headers.file_alignment)
    out = bytearray(data[:raw]) + content + b"\0" * (raw_size - len(content))
    out[slot:slot + 40] = SECTION_NAME + struct.pack(
        "<IIIIIIHHI", len(content), SECTION_RVA, raw_size, raw, 0, 0, 0, 0, SECTION_CHARACTERISTICS)
    struct.pack_into("<H", out, headers.count_at, len(sections) + 1)
    struct.pack_into("<I", out, headers.size_of_image_at,
                     align(SECTION_RVA + len(content), headers.section_alignment))
    struct.pack_into("<I", out, headers.size_of_code_at,
                     struct.unpack_from("<I", data, headers.size_of_code_at)[0] + raw_size)
    struct.pack_into("<II", out, headers.security_at, 0, 0)
    return out


def build(original, code, site=DEFAULT_SITE, game_exe=DEFAULT_GAME_EXE, arguments=DEFAULT_ARGUMENTS):
    """Returns (patched file, description). `code` = launcher_values_026g.bin."""
    if len(original) != EXE_SIZE or hashlib.sha256(original).hexdigest() != EXE_SHA256:
        sys.exit("the source is not the original 0.26g survarium_launcher.exe (sha256 mismatch)")
    site, game_exe, arguments = parse_site(site), parse_file_name(game_exe), parse_arguments(arguments)
    image = Image(bytearray(original))
    relocations = relocated(original)

    for va, expected, new, what in PATCHES:
        expected, new = bytes.fromhex(expected), bytes.fromhex(new)
        if any(va <= at + 3 and at < va + len(expected) for at in relocations):
            sys.exit(f"{va:#x} ({what}): a relocation overlaps the patch")
        image.patch(va, expected, new, what)

    va, expected, new = NO_VERSION[0], bytes.fromhex(NO_VERSION[1]), bytes.fromhex(NO_VERSION[2])
    assert va + 8 + 2 + new[9] == NO_VERSION_GOES_ON
    image.patch(va, expected, new, "start_updater: no version")
    disabled = P.neutralize_relocs(image.data, [(va, va + len(expected))])
    if disabled != [va + 3, va + 8]:
        sys.exit(f"{va:#x}: relocations {[hex(at) for at in disabled]} where two pushes were expected")

    va, old, new = ERROR_TITLE
    at = image.expect(va, old.encode("ascii") + b"\0", "the error box's title")
    image.data[at:at + len(old)] = new.encode("ascii") + b"\0" * (len(old) - len(new))

    for va, old, new, what in STRINGS:
        image.patch(va, utf16(old) + b"\0\0", utf16(new) + b"\0\0", what)
        # The rest of the old text goes too: nothing of it is left to find.
        at = image.offset(va, len(utf16(old)))
        image.data[at + len(utf16(new)):at + len(utf16(old))] = b"\0" * (len(utf16(old)) - len(utf16(new)))

    for va, old in EMPTIED:
        at = image.expect(va, old.encode("ascii") + b"\0", "a string for BugTrap")
        image.data[at:at + len(old)] = b"\0" * len(old)

    for va, old in EMPTIED_WIDE:
        at = image.expect(va, utf16(old) + b"\0\0", "the address of a removed button")
        image.data[at:at + len(utf16(old))] = b"\0" * len(utf16(old))

    for va, left, top, new_left, new_top, what in RECTS:
        image.patch(va, struct.pack("<ii", left, top), struct.pack("<ii", new_left, new_top), what)

    # OFFLINE's caption in the string tables: the block's strings after it
    # move up, zeros after the last.
    block = string_block(image.data, CAPTION)
    if sorted(block) != sorted(langid for langid, _, _ in CAPTIONS):
        sys.exit(f"string tables of {[hex(langid) for langid in sorted(block)]}: not the launcher's five")
    for langid, old, new in CAPTIONS:
        at, size, texts = block[langid]
        if texts[CAPTION % 16] != old:
            sys.exit(f"string {CAPTION:#x} of {langid:#06x} is {texts[CAPTION % 16]!r}, not {old!r}")
        texts[CAPTION % 16] = new
        texts[SHOP_CAPTION % 16] = ""
        packed = b"".join(struct.pack("<H", len(text)) + utf16(text) for text in texts)
        if len(packed) > size:
            sys.exit(f"string {CAPTION:#x} of {langid:#06x}: {new!r} does not fit")
        image.data[at:at + size] = packed.ljust(size, b"\0")

    for va, old, new, what in RELOCATED_OPERANDS:
        if va not in relocations:
            sys.exit(f"{va:#x} ({what}): the operand is not a relocated address")
        image.patch(va, struct.pack("<I", old), struct.pack("<I", new), what)

    # The language's sites, and the box's, call or jump to their entries.
    if len(code) < ENTRIES_AT + 8 * len(ENTRY_HOOKS):
        sys.exit(f"launcher_values_026g.bin is {len(code)} bytes: no entries")
    for va, expected, _, what in ENTRY_HOOKS[len(LANGUAGE_HOOKS):]:
        if any(va <= at + 3 and at < va + len(bytes.fromhex(expected)) for at in relocations):
            sys.exit(f"{va:#x} ({what}): a relocation overlaps the hook")
    for number, (va, old, what) in enumerate(MESSAGE_TABLES, ROUTE_ENTRY):
        if len(code) < ENTRIES_AT + 8 * (number + 1) or code[ENTRIES_AT + 8 * number] != 0xE9:
            sys.exit(f"launcher_values_026g.bin: no entry after the hooks' ({what})")
        if va not in relocations:
            sys.exit(f"{va:#x} ({what}): the table's entry is not relocated")
        image.patch(va, struct.pack("<I", old), struct.pack("<I", SECTION_VA + ENTRIES_AT + 8 * number), what)
    for number, (va, expected, kind, what) in enumerate(ENTRY_HOOKS):
        entry = ENTRIES_AT + 8 * number
        if code[entry] != 0xE9:
            sys.exit(f"launcher_values_026g.bin: entry {number} at {entry:#x} is not a jump")
        expected = bytes.fromhex(expected)
        opcode = b"\xE8" if kind == "call" else b"\xE9"
        new = opcode + struct.pack("<i", SECTION_VA + entry - va - 5) + b"\x90" * (len(expected) - 5)
        image.patch(va, expected, new, what)
    disabled = P.neutralize_relocs(image.data, [(va, va + len(bytes.fromhex(expected)))
                                                for va, expected, _, _ in LANGUAGE_HOOKS])
    if sorted(disabled) != sorted(LANGUAGE_RELOCATIONS):
        sys.exit(f"language sites: relocations {[hex(at) for at in disabled]}, "
                 f"not {[hex(at) for at in LANGUAGE_RELOCATIONS]}")

    # The new section: the code with its three slots filled, then the
    # addresses the launcher opens.
    section = bytearray(code)
    host = re.fullmatch("https?://([^/]+).*", site).group(1)
    for name, text in (("exe_name", game_exe), ("arguments", arguments), ("server", host)):
        at, size = SLOTS[name]
        if any(section[at:at + size]):
            sys.exit(f"launcher_values_026g.bin: the {name} slot is not empty")
        if len(text) >= size:
            sys.exit(f"{name} is {len(text)} characters; {size - 1} fit")
        section[at:at + len(text)] = text.encode("ascii")
    tail = offline_tail(game_exe, arguments)
    if any(section[-OFFLINE_TAIL_SIZE:]):
        sys.exit("launcher_values_026g.bin: OFFLINE's tail is not its last bytes, or not empty")
    section[len(section) - OFFLINE_TAIL_SIZE:len(section) - OFFLINE_TAIL_SIZE + len(tail)] = tail
    for operand, old_va, old, suffix, what in URLS:
        image.expect(old_va, utf16(old) + b"\0\0", what)
        if operand not in relocations:
            sys.exit(f"{operand:#x} ({what}): the operand is not a relocated address")
        at = image.expect(operand, struct.pack("<I", old_va), what)
        section += b"\0" * (len(section) % 2)
        struct.pack_into("<I", image.data, at, SECTION_VA + len(section))
        section += utf16(site + suffix) + b"\0\0"
        # The old address is of no use any more: it is emptied.
        old_at = image.offset(old_va, len(utf16(old)))
        image.data[old_at:old_at + len(utf16(old))] = b"\0" * len(utf16(old))

    # registry_key::get_string starts in the new code.
    va, expected = GET_STRING
    if any(va <= at + 3 and at < va + len(expected) for at in relocations):
        sys.exit(f"{va:#x}: a relocation overlaps the hook")
    hook = b"\xE9" + struct.pack("<i", SECTION_VA - va - 5) + b"\x90" * (len(expected) - 5)
    image.patch(va, expected, hook, "registry_key::get_string")
    back = SECTION_VA + code.index(b"\x5B\x55\x89\xE5\x51\x8D\x04\x36\xE9") + 8
    if back + 5 + struct.unpack_from("<i", code, back - SECTION_VA + 1)[0] != GET_STRING_BACK:
        sys.exit("launcher_values_026g.bin does not come back to get_string "
                 f"(was it assembled with -DCAVE={SECTION_VA:#x}?)")

    # The message loop goes through `enter_key`.
    va, expected = ENTER_KEY
    if any(va <= at + 3 and at < va + len(expected) for at in relocations):
        sys.exit(f"{va:#x}: a relocation overlaps the Enter key's hook")
    if code[ENTER_KEY_AT:ENTER_KEY_AT + 7] != bytes.fromhex("817de400010000"):
        sys.exit(f"launcher_values_026g.bin: enter_key is not at {ENTER_KEY_AT}")
    hook = b"\xE9" + struct.pack("<i", SECTION_VA + ENTER_KEY_AT - va - 5) + b"\x90" * (len(expected) - 5)
    image.patch(va, expected, hook, "launcher::execute, the message loop")
    if enter_key_targets(code) != (ENTER_KEY_DONE, ENTER_KEY_BACK):
        sys.exit("launcher_values_026g.bin does not come back to the message loop "
                 f"(was it assembled with -DCAVE={SECTION_VA:#x}?)")

    number, name, old_size, new_size = DATA_SECTION
    headers = P.Headers(image.data)
    entry = headers.table + 40 * number
    if bytes(image.data[entry:entry + 8]) != name or struct.unpack_from("<I", image.data, entry + 8)[0] != old_size:
        sys.exit(".data is not where it was, or not of its size")
    if (old_size + 0xFFF) // 0x1000 != (new_size + 0xFFF) // 0x1000:
        sys.exit(".data would grow into another page")
    struct.pack_into("<I", image.data, entry + 8, new_size)

    data = add_section(image.data, bytes(section))
    headers = P.Headers(data)
    struct.pack_into("<I", data, headers.checksum_at, P.pe_checksum(data, headers.checksum_at))
    return data, (f"runs in place, no hardware warnings, no service, {len(PATCHES)} code sites, "
                  f"the installer's values from {len(code)} bytes of new code in .skhid at {SECTION_VA:#x}, "
                  f"site {site}, PLAY (or Enter) starts {game_exe} {arguments}, updater {UPDATER_NAME}, "
                  f"the language in user.cfg ({len(LANGUAGE_HOOKS)} sites), "
                  f"Allow torrent on the main window ({len(TORRENT_HOOKS)} sites), "
                  f"Relay: auto/on/off under it ({len(RELAY_HOOKS)} sites and message 0A), "
                  f"the file count of a download ({len(COUNT_HOOKS)} site and message 0B), "
                  f"Measure performance in the settings gear's menu ({len(PERF_HOOKS)} site), "
                  f"OFFLINE left of PLAY ({len(OFFLINE_HOOKS)} sites, its caption in {len(CAPTIONS)} string "
                  "tables), "
                  "a download after PLAY drawn with its bar, PLAY on, kept by a language picked "
                  f"({len(DOWNLOAD_HOOKS)} sites), "
                  f"its own log in game\\logs ({len(LOG_HOOKS)} site), "
                  f"local pages in {PAGES_DIR}, {sum(1 for r in RECTS if r[3] == GONE)} buttons removed, "
                  "signature removed")


def code():
    """launcher_values_026g.asm assembled at CAVE by the arena's NASM (link_026g.py's
    toolchain: 2.16, NASM or NASM_DIR), with the game's languages
    (launcher_languages_026g.inc, from localization_026g.py's LANGUAGES)."""
    import localization_026g
    try:
        nasm = P.linker.toolchain()["nasm"]
    except P.linker.LinkError as error:
        sys.exit(f"the launcher's code: {error}")
    with tempfile.TemporaryDirectory(prefix="srp-launcher-") as folder:
        with open(os.path.join(folder, "launcher_languages_026g.inc"), "w", encoding="utf-8") as table:
            table.write(localization_026g.launcher_table())
        out = os.path.join(folder, "launcher_values_026g.bin")
        subprocess.run([nasm, "-f", "bin", f"-DCAVE={SECTION_VA:#x}", "-I", folder + os.sep,
                        os.path.join(HERE, "launcher_values_026g.asm"), "-o", out], check=True)
        with open(out, "rb") as file:
            return file.read()


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--") or a == "--check"]
    options = [a for a in sys.argv[1:] if a.startswith("--") and a != "--check"]
    settings = {}
    for option in options:
        name, _, value = option.partition("=")
        if name == "--site":
            settings["site"] = value
        elif name == "--game-exe":
            settings["game_exe"] = value
        elif name == "--arguments":
            settings["arguments"] = value
        else:
            sys.exit(f"unknown option {option}\n\n{__doc__}")
    if len(args) != 2:
        sys.exit(__doc__)
    source, target = args
    if target != "--check" and os.path.exists(target) and os.path.samefile(source, target):
        sys.exit("the output must not be the original exe")
    with open(source, "rb") as file:
        original = file.read()
    data, description = build(original, code(), **settings)
    if target != "--check":
        with open(target, "wb") as out:
            out.write(data)
    print(f"{target}: {description}")
    print(f"{len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
