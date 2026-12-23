; The values the 0.26g launcher (build 2777) read from the installer's
; registry key, worked out from where the launcher itself is.
;
; Assembled at CAVE=0x49A000 by every build (patch_launcher_026g.py, code()).
;
; The launcher reads five strings of HKLM\Software\Vostok Games\Survarium
; through registry_key::get_string (0x14027): `file to execute`, `arguments`
; and `working folder` when PLAY is pressed, `file to execute` again to read
; the game's version out of it, `update server` before it starts the updater
; and `launcher` when it restarts itself. Only the game's installer wrote
; them. A game that was unpacked has none, and the launcher then shows
; "Error" and never enables PLAY.
;
; patch_launcher_026g.py makes the first seven bytes of get_string a jump to
; `hook` below. For those five names the hook fills the caller's buffer
; itself; every other name goes on to the original code and the registry.
;
;   file to execute   <the launcher's folder>\<exe_name>
;   working folder    <the launcher's folder>
;   launcher          the launcher's own path
;   arguments         <arguments>
;   update server     <server>
;
; exe_name, arguments and server are the three zero-filled slots at the end,
; ASCII with a zero at the end, filled in by patch_launcher_026g.py.
;
; registry_key::get_string, as its callers use it (docs/notes/launcher.md, 2 and 6):
;   edi          the buffer, UTF-16
;   esi          its size in characters
;   [esp+4]      the open key (not used here)
;   [esp+8]      the value's name, UTF-16
;   returns al = 1 when the buffer holds the string, 0 when not; `ret 8`.
;
; The code never names an address of its own: it finds where it was loaded
; (call/pop) and adds that to the two image addresses it uses, so it also
; works when Windows or Wine loads the launcher at another base.
;
; `enter_key`, after it, makes Enter press PLAY: patch_launcher_026g.py
; makes the first instruction of the message loop's body a jump to it (see
; there).

bits 32
org CAVE

GET_STRING_BACK         equ 0x1402E     ; get_string after its first 7 bytes
IAT_GetModuleFileNameW  equ 0x3B0BC

EXE_NAME_SIZE           equ 32
ARGUMENTS_SIZE          equ 160
SERVER_SIZE             equ 64

%define NAME(first, third) (((first) << 8) | (third))

hook:
        push    ebx
        call    .here
.here:  pop     ebx
        sub     ebx, .here              ; ebx = where it is loaded - CAVE's image
        mov     eax, [esp+12]           ; the value's name
        movzx   ecx, word [eax]
        movzx   edx, word [eax+4]
        shl     ecx, 8
        or      ecx, edx                ; its first and third letters
        cmp     ecx, NAME('f', 'l')     ; "file to execute" ("first install version" is f, r)
        je      .exe
        cmp     ecx, NAME('w', 'r')     ; "working folder"
        je      .folder
        cmp     ecx, NAME('l', 'u')     ; "launcher"
        je      .self
        cmp     ecx, NAME('a', 'g')     ; "arguments"
        je      .arguments
        cmp     ecx, NAME('u', 'd')     ; "update server" ("UninstallString" has a capital U)
        je      .server

        ; Any other name: the instructions the jump replaced, then the rest
        ; of get_string. (Its `push ecx` only makes room for a local.)
        pop     ebx
        push    ebp
        mov     ebp, esp
        push    ecx
        lea     eax, [esi+esi]
        jmp     GET_STRING_BACK

.exe:   push    1
        jmp     .path
.folder:
        push    2
        jmp     .path
.self:  push    0
.path:  push    esi                     ; GetModuleFileNameW(NULL, buffer, size)
        push    edi
        push    0
        call    [ebx + IAT_GetModuleFileNameW]
        pop     edx                     ; 1, 2 or 0, pushed above
        test    eax, eax
        jz      .fail
        cmp     eax, esi                ; the size itself: the path was cut
        jae     .fail
        test    edx, edx
        jz      .ok                     ; "launcher": the whole path
        lea     ecx, [edi+eax*2]
.back:  sub     ecx, 2                  ; back to the last backslash
        cmp     ecx, edi
        jb      .fail
        cmp     word [ecx], 0x5C
        jne     .back
        cmp     edx, 2
        jne     .name
        mov     word [ecx], 0           ; "working folder": cut there
        jmp     .ok
.name:  lea     eax, [ecx+2]            ; "file to execute": the name goes after it
        mov     edx, eax
        sub     edx, edi
        shr     edx, 1                  ; characters before the name
        add     edx, EXE_NAME_SIZE
        cmp     edx, esi
        ja      .fail
        lea     edx, [ebx + exe_name]
        jmp     .copy

.arguments:
        lea     edx, [ebx + arguments]
        mov     ecx, ARGUMENTS_SIZE
        jmp     .whole
.server:
        lea     edx, [ebx + server]
        mov     ecx, SERVER_SIZE
.whole: cmp     esi, ecx                ; room for the whole slot
        jb      .fail
        mov     eax, edi

.copy:  movzx   ecx, byte [edx]         ; ASCII at edx to UTF-16 at eax, zero included
        mov     [eax], cx
        inc     edx
        add     eax, 2
        test    ecx, ecx
        jnz     .copy
.ok:    mov     al, 1
        jmp     .done
.fail:  xor     al, al
.done:  pop     ebx
        ret     8

; Enter presses PLAY. launcher::execute (0x14DB1) runs the window's message
; loop itself, with the launcher in edi and the MSG at [ebp-20h]: hwnd,
; message, wParam, lParam. Its body starts at 0x14EF0 with
; `cmp dword [ebp-1Ch], 113h` (WM_TIMER), which patch_launcher_026g.py makes
; a jump here. The key is looked at before TranslateMessage, so it works
; wherever the focus is in the window, the server's page included (the
; embedded browser would otherwise take it).
;
; PLAY is the image button at form+620h; while it is enabled its click
; callback (form+638h) is launch_survarium (0x1B893) with the form as its
; context (form+63Ch), and while it is disabled both are 0
; (launcher_form::set_play_button_active, 0x1B5E9). Enter calls that
; callback as a click does (0x1275B), so it does exactly what PLAY does and
; nothing while PLAY is off. A held Enter (lParam bit 30, the key was down
; already) presses it once. Every other message, and Enter while PLAY is
; off, goes on to the loop as before.

LOOP_TIMER_JNE          equ 0x14EF7     ; `jne` after the replaced `cmp`
LOOP_PROCESSED          equ 0x14F26     ; launcher::on_message_processed, then GetMessageW
LAUNCHER_FORM           equ 0x2DC4      ; launcher: the form shown
PLAY_CALLBACK           equ 0x638       ; form: PLAY's click callback, 0 while disabled
PLAY_CONTEXT            equ 0x63C       ; form: its argument
WM_KEYDOWN              equ 0x100
VK_RETURN               equ 0x0D

        align   16, db 0xCC
enter_key:
        cmp     dword [ebp-1Ch], WM_KEYDOWN
        jne     .other
        cmp     dword [ebp-18h], VK_RETURN
        jne     .other
        test    dword [ebp-14h], 1 << 30        ; a repeat of a held key
        jnz     .other
        mov     eax, [edi+LAUNCHER_FORM]
        test    eax, eax
        jz      .other
        mov     ecx, [eax+PLAY_CALLBACK]
        test    ecx, ecx
        jz      .other
        push    dword [eax+PLAY_CONTEXT]
        call    ecx
        pop     ecx
        jmp     LOOP_PROCESSED                  ; the key is not handed on

.other: cmp     dword [ebp-1Ch], 113h           ; the replaced instruction
        jmp     LOOP_TIMER_JNE

        align   16, db 0xCC
exe_name:
        times EXE_NAME_SIZE db 0
arguments:
        times ARGUMENTS_SIZE db 0
server:
        times SERVER_SIZE db 0

; refresh_status indexes four install format strings with pipe ids 6..9.
; State messages set the id to 2. A filename left by an earlier install
; then made the next install read a string id from unrelated stack locals.
install_status:
        mov     eax, [esi+0x51EC]
        cmp     eax, 6
        jb      .generic
        cmp     eax, 9
        ja      .generic
        jmp     0x16D0C
.generic:
        ; Bound and temporary destination are already on the stack. Use
        ; the actual status buffer, as the native generic path at 16CED.
        lea     eax, [esp+0x38]
        mov     [esp], eax
        push    dword 0xA9
        call    0x137A8
        jmp     0x16D4B

; ---------------------------------------------------------------------------
; The language: the game's own choice, `localization <name>` in
; <game>\user\user.cfg (the line the game's Settings write, exe
; patch 79, docs/notes/language-option.md), is the launcher's too. Its menu
; lists every language of the game (launcher_languages_026g.inc, generated
; from localization_026g.py's LANGUAGES) and writes that line; at its start
; it shows the line's language, or, without one, the language the game will
; start in (its Windows user locale's, else English). The registry's
; `language` value is no longer read or written.
;
; settings.language (settings+1Ch, the launcher's +1A64h) is the index in
; LANGUAGES: 0..LANGUAGE_COUNT-1. Every place the launcher reads it by its
; five original languages goes through one of these, by the jumps at
; `language_entries` (patch_launcher_026g.py LANGUAGE_HOOKS):
;
;   language_label    0x19663  the menu button's label (it was the 5-entry table 0x48280)
;   language_langid   0x150B3  the LANGID of the launcher's texts (0x3E098)
;   language_page     0x1A84B  get_language_code: the page's ?lang= and index-<code>.html
;   reload_language   0x1D852  settings::reload_language: from user.cfg, not the registry
;   save_language     0x1D8DA  settings::save_language: to user.cfg, not the registry
;   pick_language     0x19A08  the button's click: a menu of every language (it opened
;                              the five-row drop-down)
;
; user.cfg is in the game's user folder, `<game>\user` (config_path, exe
; patch 390; client_patch.md, the user folder); paths are UTF-16 here, so
; that a folder outside the ANSI code page works.

IAT_CloseHandle         equ 0x3B098
IAT_ReadFile            equ 0x3B0EC
IAT_WriteFile           equ 0x3B0F8
IAT_GetProcessHeap      equ 0x3B118
IAT_HeapFree            equ 0x3B238
IAT_HeapAlloc           equ 0x3B23C
IAT_GetModuleHandleA    equ 0x3B258
IAT_GetProcAddress      equ 0x3B1D8
IAT_GetLastError        equ 0x3B218
IAT_GetWindowRect       equ 0x3B394
IAT_GetFileAttributesW  equ 0x3B1BC
IAT_CreateFileW         equ 0x3B12C

LANGUAGE_GLOBAL         equ 0x4819C     ; the index get_language_code reads
LANGUAGE_SELECTED       equ 0x19A20     ; language_menu::language_selected({menu, index})
SETTINGS_LANGUAGE       equ 0x1C        ; settings: the index
MENU_WINDOW             equ 0x4         ; language_menu: its window
MENU_SETTINGS           equ 0x154       ; language_menu: the settings

CFG_SIZE                equ 0x10000     ; a user.cfg up to this is read (the game's is ~3 KB)
PATH_SIZE               equ 640         ; bytes: MAX_PATH and the names after it, UTF-16
CSIDL_PERSONAL          equ 5
TPM_FLAGS               equ 0x180       ; TPM_RETURNCMD | TPM_NONOTIFY
MF_CHECKED              equ 8

%macro DELTA 0                          ; ebx = where the code is loaded - CAVE's image
        call    %%here
%%here: pop     ebx
        sub     ebx, %%here
%endmacro

        align   16, db 0xCC
language_entries:                       ; patch_launcher_026g.py: 8 bytes each, in this order
        jmp     near language_label
        align   8, db 0xCC
        jmp     near language_langid
        align   8, db 0xCC
        jmp     near language_page
        align   8, db 0xCC
        jmp     near reload_language
        align   8, db 0xCC
        jmp     near save_language
        align   8, db 0xCC
        jmp     near pick_language
        align   8, db 0xCC
                                        ; then TORRENT_HOOKS, in this order ("Allow torrent", at the end)
        jmp     near panel_made
        align   8, db 0xCC
        jmp     near box_made
        align   8, db 0xCC
        jmp     near panel_restored
        align   8, db 0xCC
        jmp     near torrent_click
        align   8, db 0xCC
        jmp     near label_made
        align   8, db 0xCC
                                        ; then RELAY_HOOKS ("Relay", patch 16)
        jmp     near relay_made
        align   8, db 0xCC
        jmp     near relay_click
        align   8, db 0xCC
        jmp     near restart_text
        align   8, db 0xCC
                                        ; then COUNT_HOOKS ("(5/69)", patch 17)
        jmp     near count_text
        align   8, db 0xCC
                                        ; then PERF_HOOKS ("Measure performance", patch 18)
        jmp     near perf_click
        align   8, db 0xCC
                                        ; then OFFLINE_HOOKS ("OFFLINE", patch 19)
        jmp     near offline_made
        align   8, db 0xCC
        jmp     near offline_click
        align   8, db 0xCC
        jmp     near offline_caption
        align   8, db 0xCC
                                        ; then DOWNLOAD_HOOKS (the bots' data under PLAY, patch 20)
        jmp     near download_state
        align   8, db 0xCC
        jmp     near status_texts
        align   8, db 0xCC
        jmp     near play_kept
        align   8, db 0xCC
                                        ; then LOG_HOOKS (the launcher's own log in game\logs)
        jmp     near log_folder
        align   8, db 0xCC
                                        ; STARTUP_HOOKS (OFFLINE on the download line, patch 23)
        jmp     near offline_connected
        align   8, db 0xCC
        jmp     near offline_disconnected
        align   8, db 0xCC
        jmp     near offline_accepted
        align   8, db 0xCC
        jmp     near offline_play
        align   8, db 0xCC
                                        ; the dispatch table's entries of messages 0A to 0D
        jmp     near route_message
        align   8, db 0xCC
        jmp     near count_message
        align   8, db 0xCC
        jmp     near offline_message
        align   8, db 0xCC
        jmp     near bots_message
        align   8, db 0xCC

; eax = index -> eax = its label (UTF-16). Called in place of
; `mov eax, [eax*8+48280h]`; every other register kept.
language_label:
        push    ebx
        DELTA
        cmp     eax, LANGUAGE_COUNT
        jb      .ok
        xor     eax, eax
.ok:    lea     eax, [ebx + language_labels + eax*8]
        pop     ebx
        ret

; eax = index -> esi = the LANGID of the launcher's texts. Called in place of
; `movzx esi, word [eax*2+3E098h]`; every other register kept.
language_langid:
        push    ebx
        DELTA
        mov     esi, eax
        cmp     esi, LANGUAGE_COUNT
        jb      .ok
        xor     esi, esi
.ok:    movzx   esi, word [ebx + language_ui + esi*2]
        pop     ebx
        ret

; get_language_code: eax = the code of the launcher's page (UTF-16).
language_page:
        push    ebx
        DELTA
        mov     eax, [ebx + LANGUAGE_GLOBAL]
        cmp     eax, LANGUAGE_COUNT
        jb      .ok
        xor     eax, eax
.ok:    lea     eax, [ebx + language_pages + eax*8]
        pop     ebx
        ret

; edi = a PATH_SIZE buffer -> the path of user.cfg in it, eax = 1; eax = 0
; when Windows does not say where the launcher is. The folder is the game's
; user folder, `user` in the game folder two above the launcher's
; `binaries\x86` (exe patch 390's); made when it is not there, and then the
; settings an earlier game kept in <Documents>\survarium copied into it
; (copy_settings). edi kept.
config_path:
        push    esi
        push    PATH_SIZE / 2
        push    edi
        push    0
        call    [ebx + IAT_GetModuleFileNameW]
        cmp     eax, PATH_SIZE / 2 - 8  ; 0, or no room for the longest name
        jae     .fail
        test    eax, eax
        jz      .fail
        lea     ecx, [edi + eax*2]
        mov     edx, 3                  ; <game>\binaries\x86\<launcher>: three names off
.back:  sub     ecx, 2
        cmp     ecx, edi
        jb      .fail
        cmp     word [ecx], 0x5C
        jne     .back
        dec     edx
        jnz     .back
        lea     edx, [ebx + user_name]
        call    append                  ; ecx = the folder's zero
        push    ecx
        push    edi
        lea     esi, [ebx + shell32_name]
        lea     edi, [ebx + make_folder_name]
        call    procedure               ; SHCreateDirectoryExW
        pop     edi
        push    0
        push    edi
        push    0
        call    eax                     ; 0: made now; ERROR_ALREADY_EXISTS: there
        test    eax, eax
        mov     ecx, [esp]
        jnz     .file
        call    copy_settings
.file:  pop     ecx
        lea     edx, [ebx + file_name]
        call    append
        mov     eax, 1
        pop     esi
        ret
.fail:  xor     eax, eax
        pop     esi
        ret

; edi = the user folder, made now, ecx = its zero: the settings of
; <Documents>\survarium (settings_names) copied into it, each that is there
; (CopyFileW, never over a file that is there). A copy, never a move: it
; reads through a link (under Wine user.cfg there is a link to the player's
; own file, which a move would take away) and leaves Documents as it is, for
; an earlier build that still reads it and for another Survarium build that
; shares the folder. No Documents folder: nothing. Every register kept.
COPY_FROM               equ 0                   ; locals: the path in Documents
COPY_END                equ PATH_SIZE           ; the folder's zero
COPY_FUNCTION           equ PATH_SIZE + 4       ; CopyFileW
COPY_LOCALS             equ PATH_SIZE + 8

copy_settings:
        pushad
        sub     esp, COPY_LOCALS
        mov     ebp, esp
        mov     [ebp + COPY_END], ecx
        lea     esi, [ebx + shell32_name]
        lea     edi, [ebx + folder_path_name]
        call    procedure               ; SHGetFolderPathW
        lea     ecx, [ebp + COPY_FROM]
        push    ecx
        push    0
        push    0
        push    CSIDL_PERSONAL
        push    0
        call    eax
        test    eax, eax
        jnz     .done
        lea     ecx, [ebp + COPY_FROM]
.end:   cmp     word [ecx], 0
        je      .documents
        add     ecx, 2
        jmp     .end
.documents:
        lea     edx, [ebx + folder_name]
        call    append                  ; <Documents>\survarium
        mov     word [ecx], 0x5C
        add     ecx, 2
        mov     esi, ecx                ; where a name goes
        mov     edi, [ebp + COPY_END]
        mov     word [edi], 0x5C
        push    esi
        lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + copy_name]
        call    procedure               ; CopyFileW
        pop     esi
        mov     [ebp + COPY_FUNCTION], eax
        lea     edi, [ebx + settings_names]
.copy:  cmp     word [edi], 0
        je      .copied
        mov     ecx, esi
        mov     edx, edi
        call    append                  ; <Documents>\survarium\<name>
        mov     ecx, [ebp + COPY_END]
        add     ecx, 2
        mov     edx, edi
        call    append                  ; <user folder>\<name>; edx = the name's zero
        lea     edi, [edx + 2]          ; the next name
        push    1                       ; never over a file that is there
        push    dword [ebp + COPY_LOCALS]       ; pushad's edi: the folder
        lea     eax, [ebp + COPY_FROM]
        push    eax
        call    [ebp + COPY_FUNCTION]
        jmp     .copy
.copied:
        mov     edi, [ebp + COPY_END]
        mov     word [edi], 0           ; the folder's path again
.done:  add     esp, COPY_LOCALS
        popad
        ret

; get_user_data_folder (0x11000), where the launcher makes its own log
; (logging::initialize 0x1DFFB, its name made at 0x1DE16; the log's writer
; 0x11443): `<game>\logs`, the run logs' folder two above the launcher's
; `binaries\x86`, not <Documents>\<product>. -> eax = the folder (ANSI, in the
; launcher's own static, worked out at the first call as the original's
; was). Every other register kept.
LOG_FOLDER              equ 0x488E0     ; the original's static, MAX_PATH bytes
LOG_FOLDER_MADE         equ 0x47044     ; its flag: the static is made
IAT_GetModuleFileNameA  equ 0x3B1A4

log_folder:
        push    ebx
        push    ecx
        push    edx
        DELTA
        lea     eax, [ebx + LOG_FOLDER]
        cmp     byte [ebx + LOG_FOLDER_MADE], 0
        jne     .done
        push    260 - 8                 ; room for \logs past the three names off
        push    eax
        push    0
        call    [ebx + IAT_GetModuleFileNameA]
        lea     ecx, [ebx + LOG_FOLDER + eax]
        mov     edx, 3                  ; <game>\binaries\x86\<launcher>: three names off
.back:  dec     ecx
        cmp     byte [ecx], 0x5C
        jne     .back
        dec     edx
        jnz     .back
        mov     dword [ecx], '\log'
        mov     word [ecx + 4], 's'
        mov     byte [ebx + LOG_FOLDER_MADE], 1
        lea     eax, [ebx + LOG_FOLDER]
.done:  pop     edx
        pop     ecx
        pop     ebx
        ret

; The zero-ended UTF-16 text at edx to ecx, its zero included; ecx = that zero.
append: mov     ax, [edx]
        mov     [ecx], ax
        test    ax, ax
        jz      .done
        add     edx, 2
        add     ecx, 2
        jmp     append
.done:  ret

; edi = the path -> esi = a CFG_SIZE+128 buffer (0: no memory), ecx = the
; bytes read, edx = 0 when that is the whole file or there is no file, 1
; when the file could not be read whole (too big, locked) or there is no
; buffer. The buffer is the caller's to free.
load_config:
        call    [ebx + IAT_GetProcessHeap]
        push    CFG_SIZE + 128
        push    0
        push    eax
        call    [ebx + IAT_HeapAlloc]
        mov     esi, eax
        xor     ecx, ecx
        mov     edx, 1
        test    eax, eax
        jz      .done
        push    0
        push    0x80                    ; FILE_ATTRIBUTE_NORMAL
        push    3                       ; OPEN_EXISTING
        push    0
        push    3                       ; FILE_SHARE_READ | FILE_SHARE_WRITE
        push    0x80000000              ; GENERIC_READ
        push    edi
        call    [ebx + IAT_CreateFileW]
        cmp     eax, -1
        je      .no_file
        push    eax                     ; the handle
        push    0                       ; the bytes read
        mov     ecx, esp
        push    0
        push    ecx
        push    CFG_SIZE
        push    esi
        push    eax
        call    [ebx + IAT_ReadFile]
        pop     ecx
        pop     edx
        push    eax
        push    ecx
        push    edx
        call    [ebx + IAT_CloseHandle]
        pop     ecx
        pop     eax
        xor     edx, edx
        test    eax, eax
        jz      .partial
        cmp     ecx, CFG_SIZE
        jb      .done
.partial:
        mov     edx, 1
.done:  ret
.no_file:
        call    [ebx + IAT_GetLastError]
        xor     ecx, ecx
        xor     edx, edx
        cmp     eax, 2                  ; ERROR_FILE_NOT_FOUND
        je      .done
        cmp     eax, 3                  ; ERROR_PATH_NOT_FOUND
        je      .done
        inc     edx                     ; there, but not to be read
        ret

; esi = the file, ecx = its length, [esp+4] = a key (its length in a byte,
; then its letters: `setting_key`, `torrent_key`); `ret 4` -> eax = the
; start of the key's line or -1; then edx = the value's start, edi = its
; end, ebp = the line's end (its CR or LF, or the length). Offsets in the
; file.
find_setting:
        xor     eax, eax
.line:  cmp     eax, ecx
        jae     .none
        mov     edi, [esp + 4]
        movzx   edx, byte [edi]
        add     edx, eax                ; past the key
        cmp     edx, ecx
        jae     .next
        push    ecx
        push    esi
        lea     esi, [esi + eax]
        movzx   ecx, byte [edi]
        inc     edi
        repe    cmpsb
        pop     esi
        pop     ecx
        jne     .next
        movzx   edi, byte [esi + edx]
        cmp     edi, ' '
        je      .skip
        cmp     edi, 9
        jne     .next
.skip:  cmp     edx, ecx                ; the blanks before the value
        jae     .value
        cmp     byte [esi + edx], ' '
        je      .skip_one
        cmp     byte [esi + edx], 9
        jne     .value
.skip_one:
        inc     edx
        jmp     .skip
.value: mov     edi, edx
.word:  cmp     edi, ecx
        jae     .end
        movzx   ebp, byte [esi + edi]
        cmp     ebp, ' '
        jbe     .end                    ; a blank, CR, LF or a control
        inc     edi
        jmp     .word
.end:   mov     ebp, edi
.rest:  cmp     ebp, ecx
        jae     .found
        cmp     byte [esi + ebp], 13
        je      .found
        cmp     byte [esi + ebp], 10
        je      .found
        inc     ebp
        jmp     .rest
.found: ret     4
.next:  cmp     eax, ecx                ; past the next LF
        jae     .none
        cmp     byte [esi + eax], 10
        je      .after
        inc     eax
        jmp     .next
.after: inc     eax
        jmp     .line
.none:  mov     eax, -1
        ret     4

; edx = a name, ecx = its length -> eax = its index in LANGUAGES, or -1.
match_name:
        push    esi
        push    edi
        cmp     ecx, 15
        ja      .none
        xor     eax, eax
.each:  cmp     eax, LANGUAGE_COUNT
        jae     .none
        mov     edi, eax
        shl     edi, 4
        lea     edi, [ebx + language_names + edi]
        cmp     byte [edi + ecx], 0     ; as long as the name
        jne     .other
        push    ecx
        mov     esi, edx
        repe    cmpsb
        pop     ecx
        je      .done
.other: inc     eax
        jmp     .each
.none:  mov     eax, -1
.done:  pop     edi
        pop     esi
        ret

; Frees the buffer at esi (none when 0).
free_buffer:
        test    esi, esi
        jz      .done
        call    [ebx + IAT_GetProcessHeap]
        push    esi
        push    0
        push    eax
        call    [ebx + IAT_HeapFree]
.done:  ret

; esi = a module's name, edi = a function's name (ASCII) -> eax = its address or 0.
procedure:
        push    esi
        call    [ebx + IAT_GetModuleHandleA]
        test    eax, eax
        jz      .done
        push    edi
        push    eax
        call    [ebx + IAT_GetProcAddress]
.done:  ret

; settings::reload_language, eax = the settings: the index of user.cfg's
; language, else of the Windows user locale's, else English. Nothing written.
reload_language:
        pushad
        DELTA
        sub     esp, PATH_SIZE
        mov     edi, esp
        call    config_path
        test    eax, eax
        jz      .locale
        call    load_config
        test    esi, esi
        jz      .locale
        lea     eax, [ebx + setting_key]
        push    eax
        call    find_setting
        cmp     eax, -1
        je      .free
        mov     ecx, edi
        sub     ecx, edx                ; the value's length
        add     edx, esi                ; the value
        call    match_name
        push    eax
        call    free_buffer
        pop     eax
        cmp     eax, -1
        jne     .set
        jmp     .locale
.free:  call    free_buffer
.locale:
        lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + lcid_name]
        call    procedure
        test    eax, eax
        jz      .english
        call    eax                     ; GetUserDefaultLCID
        lea     esi, [ebx + language_windows]
        mov     ecx, WINDOWS_RULE_COUNT
.each:  movzx   edx, word [esi]          ; exact LANGID first, then primary
        and     edx, eax
        cmp     dx, [esi + 2]
        je      .this
        add     esi, 6
        loop    .each
        jmp     .english
.this:  movzx   eax, word [esi + 4]      ; registered language index
        jmp     .set
.english:
        xor     eax, eax
.set:   add     esp, PATH_SIZE
        mov     ecx, [esp + 28]         ; pushad's eax: the settings
        mov     [ecx + SETTINGS_LANGUAGE], eax
        mov     eax, ecx
        call    reload_torrent          ; and "Allow torrent", from the same file
        popad
        ret

; eax = the settings: "Allow torrent" (settings+0 current, +1 last saved) is
; on only for user.cfg's `enable_torrent_seeding on` once the one-time reset
; is done, in the place of the registry's `download_type`. Every register kept.
reload_torrent:
        pushad
        DELTA
        call    torrent_reset
        sub     esp, PATH_SIZE
        push    0                       ; off
        test    eax, eax
        jz      .set                    ; no reset: the line is not the player's
        lea     edi, [esp + 4]
        call    config_path
        test    eax, eax
        jz      .set
        call    load_config
        test    esi, esi
        jz      .set
        lea     eax, [ebx + torrent_key]
        push    eax
        call    find_setting
        cmp     eax, -1
        je      .free
        sub     edi, edx                ; the value's length
        cmp     edi, 2
        jne     .free
        cmp     word [esi + edx], 'on'
        jne     .free
        mov     dword [esp], 1
.free:  call    free_buffer
.set:   pop     eax
        add     esp, PATH_SIZE
        mov     ecx, [esp + 28]         ; pushad's eax: the settings
        mov     [ecx], al
        mov     [ecx + 1], al
        popad
        ret

; The one-time reset: the original game saved `enable_torrent_seeding on` for
; every player. RESET_NAME beside user.cfg (in the game's user folder) says
; the line was written `off` once; it is made first and removed again when the
; line cannot be written, so the next start tries again. -> eax = 1 when the
; reset is done; every other register kept.
torrent_reset:
        pushad
        DELTA
        sub     esp, PATH_SIZE
        mov     edi, esp
        call    marker_path
        test    eax, eax
        jz      .done
        push    edi
        call    [ebx + IAT_GetFileAttributesW]
        cmp     eax, -1
        jne     .reset                  ; there: done before
        call    [ebx + IAT_GetLastError]
        cmp     eax, 2                  ; ERROR_FILE_NOT_FOUND
        jne     .not
        push    0
        push    0x80                    ; FILE_ATTRIBUTE_NORMAL
        push    1                       ; CREATE_NEW
        push    0
        push    0
        push    0x40000000              ; GENERIC_WRITE
        push    edi
        call    [ebx + IAT_CreateFileW]
        cmp     eax, -1
        je      .not
        push    eax
        call    [ebx + IAT_CloseHandle]
        lea     eax, [ebx + off_text]
        push    eax
        lea     eax, [ebx + torrent_key]
        push    eax
        call    save_setting
        test    eax, eax
        jnz     .reset
        mov     ebp, edi
        lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + delete_name]
        call    procedure
        test    eax, eax
        jz      .not
        push    ebp
        call    eax                     ; DeleteFileW(the marker)
.not:   xor     eax, eax
        jmp     .done
.reset: mov     eax, 1
.done:  add     esp, PATH_SIZE
        mov     [esp + 28], eax         ; popad's eax
        popad
        ret

; edi = a PATH_SIZE buffer -> RESET_NAME's path beside user.cfg, eax = 1;
; eax = 0 when config_path's is 0.
marker_path:
        call    config_path
        test    eax, eax
        jz      .done
        mov     ecx, edi                ; user.cfg's name becomes RESET_NAME
.end:   cmp     word [ecx], 0
        je      .back
        add     ecx, 2
        jmp     .end
.back:  sub     ecx, 2
        cmp     word [ecx], 0x5C
        jne     .back
        add     ecx, 2
        lea     edx, [ebx + reset_name]
        call    append
        mov     eax, 1
.done:  ret

; al = "Allow torrent" -> user.cfg's `enable_torrent_seeding` line `on` or
; `off`, as the game writes it; eax = 1 when written, else 0. Every other
; register kept.
save_torrent:
        pushad
        DELTA
        lea     ecx, [ebx + off_text]
        test    al, al
        jz      .save
        lea     ecx, [ebx + on_text]
.save:  push    ecx
        lea     eax, [ebx + torrent_key]
        push    eax
        call    save_setting
        mov     [esp + 28], eax         ; popad's eax
        popad
        ret

; settings::save_language(settings), `ret 4`: user.cfg's `localization` line
; becomes the settings' language.
save_language:
        pushad
        DELTA
        mov     eax, [esp + 36]         ; the settings
        mov     eax, [eax + SETTINGS_LANGUAGE]
        cmp     eax, LANGUAGE_COUNT
        jae     .out
        shl     eax, 4
        lea     eax, [ebx + language_names + eax]
        push    eax
        lea     eax, [ebx + setting_key]
        push    eax
        call    save_setting
.out:   popad
        ret     4

; save_setting(key, value), `ret 8` -> eax = 1 when written, else 0:
; user.cfg's line of the key (as find_setting takes it) becomes
; `<key> <value>` (value: zero-ended ASCII),
; replaced where it is, added at the end when there is none, the file (and
; its folder) made when there is none. A file that cannot be read whole is
; left as it is. Written beside it and renamed over it, so it is never left
; half written.
SAVE_PATH               equ 0           ; locals, after `sub esp`: the path
SAVE_NEW                equ PATH_SIZE   ; the path of the new file
SAVE_VALUE              equ 2*PATH_SIZE ; the value
SAVE_OUT                equ 2*PATH_SIZE + 4   ; the new file's buffer
SAVE_KEY                equ 2*PATH_SIZE + 8   ; the key
SAVE_DONE               equ 2*PATH_SIZE + 12  ; 1 once written
SAVE_LOCALS             equ 2*PATH_SIZE + 16

save_setting:
        pushad
        DELTA
        sub     esp, SAVE_LOCALS
        mov     eax, [esp + SAVE_LOCALS + 36]
        mov     [esp + SAVE_KEY], eax
        mov     eax, [esp + SAVE_LOCALS + 40]
        mov     [esp + SAVE_VALUE], eax
        mov     dword [esp + SAVE_DONE], 0
        lea     edi, [esp + SAVE_PATH]
        call    config_path
        test    eax, eax
        jz      .done
        lea     edi, [esp + SAVE_PATH]
        call    load_config             ; esi buffer, ecx length, edx 0 whole
        test    edx, edx
        jnz     .free_in
        push    ecx
        call    [ebx + IAT_GetProcessHeap]
        push    CFG_SIZE + 128
        push    0
        push    eax
        call    [ebx + IAT_HeapAlloc]
        pop     ecx
        mov     [esp + SAVE_OUT], eax
        test    eax, eax
        jz      .free_in
        push    ecx
        push    dword [esp + 4 + SAVE_KEY]
        call    find_setting            ; eax line, edx value, edi value end, ebp line end
        pop     ecx
        push    ecx                     ; [esp] = the length, while the new text is made
        mov     edx, ebp                ; where the old text goes on
        mov     edi, [esp + 4 + SAVE_OUT]
        cmp     eax, -1
        jne     .replace
        ; No line: the file, a line end if its last line has none, the line.
        push    esi
        rep     movsb
        pop     esi
        mov     ecx, [esp]
        test    ecx, ecx
        jz      .add
        cmp     byte [esi + ecx - 1], 10
        je      .add
        mov     word [edi], 0x0A0D
        add     edi, 2
.add:   call    .line
        mov     word [edi], 0x0A0D
        add     edi, 2
        jmp     .write
.replace:
        ; Before the line, the line, the rest from the old line's end.
        push    esi
        mov     ecx, eax
        rep     movsb
        pop     esi
        call    .line
        push    esi
        mov     ecx, [esp + 4]          ; the length
        sub     ecx, edx
        add     esi, edx
        rep     movsb
        pop     esi
.write: pop     ecx                     ; the length (no longer needed)
        sub     edi, [esp + SAVE_OUT]   ; the new file's length
        mov     ebp, edi
        call    free_buffer             ; the old file's buffer
        ; <path>.new, written whole, then renamed over the file.
        lea     edi, [esp + SAVE_NEW]
        lea     edx, [esp + SAVE_PATH]
        mov     ecx, edi
        call    append
        lea     edx, [ebx + new_suffix]
        call    append
        push    0
        push    0x80
        push    2                       ; CREATE_ALWAYS
        push    0
        push    0
        push    0x40000000              ; GENERIC_WRITE
        push    edi
        call    [ebx + IAT_CreateFileW]
        cmp     eax, -1
        je      .free_out
        mov     esi, eax
        push    0
        mov     ecx, esp
        push    0
        push    ecx
        push    ebp
        push    dword [esp + 16 + SAVE_OUT]
        push    esi
        call    [ebx + IAT_WriteFile]
        pop     ecx                     ; the bytes written
        push    eax
        push    ecx
        push    esi
        call    [ebx + IAT_CloseHandle]
        pop     ecx
        pop     eax
        test    eax, eax
        jz      .drop
        cmp     ecx, ebp
        jne     .drop
        lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + move_name]
        call    procedure
        test    eax, eax
        jz      .drop
        push    1                       ; MOVEFILE_REPLACE_EXISTING
        lea     ecx, [esp + 4 + SAVE_PATH]
        push    ecx
        lea     ecx, [esp + 8 + SAVE_NEW]
        push    ecx
        call    eax                     ; MoveFileExW(new, path)
        test    eax, eax
        jz      .drop
        mov     dword [esp + SAVE_DONE], 1
        jmp     .free_out
.drop:  lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + delete_name]
        call    procedure
        test    eax, eax
        jz      .free_out
        lea     ecx, [esp + SAVE_NEW]
        push    ecx
        call    eax                     ; DeleteFileW(new)
.free_out:
        mov     esi, [esp + SAVE_OUT]
        call    free_buffer
        jmp     .done
.free_in:
        call    free_buffer
.done:  mov     eax, [esp + SAVE_DONE]
        add     esp, SAVE_LOCALS
        mov     [esp + 28], eax         ; popad's eax
        popad
        ret     8

; edi = where -> "<key> <value>" there, edi after it. The key and the value
; are at [esp + 4 (this call) + 4 (the length pushed) + SAVE_KEY, SAVE_VALUE].
.line:  push    esi
        mov     esi, [esp + 12 + SAVE_KEY]
        movzx   ecx, byte [esi]
        inc     esi
        rep     movsb
        mov     byte [edi], ' '
        inc     edi
        mov     esi, [esp + 12 + SAVE_VALUE]
.name:  lodsb
        test    al, al
        jz      .named
        stosb
        jmp     .name
.named: pop     esi
        ret

; The button's click (cdecl, the menu): a menu of every language by its own
; name, the current one checked, under the button; a pick is what a row of
; the drop-down did (language_selected: the settings saved, the window made
; again in that language).
PICK_CREATE             equ 0           ; locals: CreatePopupMenu
PICK_APPEND             equ 4           ; AppendMenuW
PICK_TRACK              equ 8           ; TrackPopupMenu
PICK_DESTROY            equ 12          ; DestroyMenu
PICK_MENU               equ 16          ; the menu made
PICK_RECT               equ 20          ; the button's rectangle: left, top, right, bottom
PICK_LOCALS             equ 36

pick_language:
        pushad
        DELTA
        mov     ebp, [esp + 36]         ; the language menu
        sub     esp, PICK_LOCALS
        lea     esi, [ebx + user32_name]
        lea     edi, [ebx + create_name]
        call    procedure
        mov     [esp + PICK_CREATE], eax
        lea     edi, [ebx + append_name]
        call    procedure
        mov     [esp + PICK_APPEND], eax
        lea     edi, [ebx + track_name]
        call    procedure
        mov     [esp + PICK_TRACK], eax
        lea     edi, [ebx + destroy_name]
        call    procedure
        mov     [esp + PICK_DESTROY], eax
        cmp     dword [esp + PICK_CREATE], 0
        je      .done
        cmp     dword [esp + PICK_APPEND], 0
        je      .done
        cmp     dword [esp + PICK_TRACK], 0
        je      .done
        cmp     dword [esp + PICK_DESTROY], 0
        je      .done
        call    [esp + PICK_CREATE]
        mov     [esp + PICK_MENU], eax
        test    eax, eax
        jz      .done
        mov     eax, [ebp + MENU_SETTINGS]
        mov     edx, [eax + SETTINGS_LANGUAGE]
        xor     esi, esi
.row:   push    edx                     ; kept over the call
        mov     eax, esi
        shl     eax, 5
        lea     eax, [ebx + language_natives + eax]
        push    eax                     ; its own name
        lea     eax, [esi + 1]
        push    eax                     ; the command: index + 1
        xor     eax, eax
        cmp     esi, edx
        jne     .unchecked
        mov     eax, MF_CHECKED
.unchecked:
        push    eax
        push    dword [esp + 16 + PICK_MENU]
        call    [esp + 20 + PICK_APPEND]
        pop     edx
        inc     esi
        cmp     esi, LANGUAGE_COUNT
        jb      .row
        lea     eax, [esp + PICK_RECT]
        push    eax
        push    dword [ebp + MENU_WINDOW]
        call    [ebx + IAT_GetWindowRect]
        push    0
        push    dword [ebp + MENU_WINDOW]
        push    0
        push    dword [esp + 12 + PICK_RECT + 12]       ; bottom
        push    dword [esp + 16 + PICK_RECT]            ; left
        push    TPM_FLAGS
        push    dword [esp + 24 + PICK_MENU]
        call    [esp + 28 + PICK_TRACK]
        mov     esi, eax                ; 0, or the index + 1
        push    dword [esp + PICK_MENU]
        call    [esp + 4 + PICK_DESTROY]
        test    esi, esi
        jz      .done
        dec     esi
        push    esi                     ; {menu, index}
        push    ebp
        push    esp
        call    LANGUAGE_SELECTED
        add     esp, 12
.done:  add     esp, PICK_LOCALS
        popad
        ret

; ---------------------------------------------------------------------------
; "Allow torrent" on the main window (patch 15; README.md there has the
; sites): YouTube's control, out of sight since patch 8, is the box, with the
; settings window's pictures and text. The text is painted into the bottom
; panel's picture whenever that picture is made anew (`panel_made`,
; `panel_restored`). The box's pictures are made opaque over the panel
; (`bake_box`): under Wine a transparent control keeps what its window last
; showed, so an unticked box would keep the check. The text is clickable too:
; Twitter's control lies over it, showing the panel's own pixels there
; (`bake_label`, `label_made`), and its click is the box's.
;
; The setting is user.cfg's `enable_torrent_seeding on` / `off`, kept as the
; language is (`reload_torrent`, `save_torrent`). A click writes the line
; first; only a written line changes the box and tells the updater (1A).

TRANSPARENT_CONTROL     equ 0x12548     ; transparent_control::transparent_control
IMAGE_WINDOW            equ 0x12140     ; image_window::image_window
SET_PICTURE             equ 0x125CE     ; transparent_control: eax = it, ecx = its picture (and repaint)
COPY_PICTURE            equ 0x12BE0     ; (destination, source, &point), eax = the rectangle; cdecl
                                        ;   (AlphaBlend: the source's alpha over the destination)
CROP_PICTURE            equ 0x12051     ; (bitmap), eax = a rectangle of it -> a new bitmap of it; cdecl
FUNCTION0_CALL          equ 0x17522     ; boost::function0::operator(), eax = the function
SETTINGS_TORRENT_CHANGED equ 0x28       ; settings: the "download type changed" callback
LOAD_STRING             equ 0x137A8     ; load_string(id, buffer, size), cdecl
MAKE_FONT               equ 0x11CC7     ; [esi] = CreateFontW(height, weight, face); ret 0Ch
DRAW_TEXT               equ 0x137C3     ; into a picture: (text, bitmap, &font, colour, format,
                                        ;   left, right margin, top); cdecl
IAT_DeleteObject        equ 0x3B07C
CALIBRI                 equ 0x3F480     ; L"Calibri", the settings window's font
BOX_RECT                equ 0x458A4     ; the box's place in the panel: left, top (YouTube's rect)
LABEL_RECT              equ 0x458C4     ; the text's: Twitter's rect, all four static

FORM_PANEL_PICTURE      equ 0xEC        ; launcher_form: the bottom panel's picture (HBITMAP)
FORM_UNTICKED           equ 0x140       ; the box's pictures: YouTube's first, second
FORM_UNTICKED_HOVER     equ 0x14C
FORM_PRESSED            equ 0x158       ; YouTube's third
FORM_TICKED             equ 0x164       ; Facebook's first
FORM_BOX                equ 0x648       ; YouTube's control
FORM_LABEL_PICTURES     equ 0x188       ; Twitter's three pictures, 0Ch apart
FORM_SETTINGS           equ 0xB40       ; settings_window (form+6E8h) + 458h: the settings
CONTROL_HOVER           equ 0xC         ; transparent_control: the picture under the pointer
CONTROL_OPAQUE          equ 0x24        ;   BitBlt, not AlphaBlend

TORRENT_TEXT            equ 0xD3        ; "Allow torrent"
TEXT_CHARS              equ 64
TEXT_HEIGHT             equ 18          ; the settings window's text, where it is beside its box
TEXT_RIGHT              equ 25          ;   (0x1C38E, 0x3A96C): 25 pixels right of the box's left,
TEXT_DOWN               equ 1           ;   1 below its top
FONT_BOLD               equ 700
WHITE                   equ 0xFFFFFF
LABEL_FONT              equ 0           ; paint_label's locals
LABEL_TEXT              equ 4
LABEL_LOCALS            equ 4 + 2*TEXT_CHARS

; eax = the form: the box's text painted into the panel's picture. Every
; register kept.
paint_label:
        pushad
        mov     esi, eax                ; the form
        DELTA
        sub     esp, LABEL_LOCALS
        push    TEXT_CHARS
        lea     eax, [esp + 4 + LABEL_TEXT]
        push    eax
        push    TORRENT_TEXT
        call    LOAD_STRING
        add     esp, 12
        push    esi
        lea     esi, [esp + 4 + LABEL_FONT]
        lea     eax, [ebx + CALIBRI]
        push    eax
        push    FONT_BOLD
        push    TEXT_HEIGHT
        call    MAKE_FONT
        pop     esi
        mov     eax, [ebx + BOX_RECT + 4]
        add     eax, TEXT_DOWN
        push    eax                     ; top
        push    0                       ; right margin
        mov     eax, [ebx + BOX_RECT]
        add     eax, TEXT_RIGHT
        push    eax                     ; left
        push    0                       ; DT_LEFT | DT_TOP, as the settings window's
        push    WHITE
        lea     eax, [esp + 20 + LABEL_FONT]
        push    eax
        push    dword [esi + FORM_PANEL_PICTURE]
        lea     eax, [esp + 28 + LABEL_TEXT]
        push    eax
        call    DRAW_TEXT
        add     esp, 32
        call    relay_text              ; and the relay box's (patch 16), while it is shown
        test    eax, eax
        jz      .font
        mov     ecx, [ebx + RELAY_RECT + 4]
        add     ecx, TEXT_DOWN
        push    ecx                     ; top
        push    0                       ; right margin
        mov     ecx, [ebx + RELAY_RECT]
        add     ecx, TEXT_RIGHT
        push    ecx                     ; left
        push    0
        push    WHITE
        lea     ecx, [esp + 20 + LABEL_FONT]
        push    ecx
        push    dword [esi + FORM_PANEL_PICTURE]
        push    eax
        call    DRAW_TEXT
        add     esp, 32
.font:  push    dword [esp + LABEL_FONT]
        call    [ebx + IAT_DeleteObject]
        add     esp, LABEL_LOCALS
        popad
        ret

; eax = the form: each of the box's four pictures replaced by itself over
; the panel's picture where the box is (BOX_RECT): opaque, of the box's
; size. The PNG's bitmap is deleted; the form deletes the new one as it did
; the PNG's (0x1B328). Every register kept. `bake_relay_box`: the same for
; the relay box (patch 16).
BAKE_RECT               equ 0           ; locals: 0, 0, the box's width, height
BAKE_POINT              equ 16          ; 0, 0
BAKE_AT                 equ 24          ; the box's rect in the panel
BAKE_LOCALS             equ 28

bake_box:
        pushad
        mov     esi, eax                ; the form
        DELTA
        lea     ecx, [ebx + BOX_RECT]
        lea     edx, [ebx + box_pictures]
        mov     eax, 4
        call    bake_pictures
        popad
        ret

bake_relay_box:
        pushad
        mov     esi, eax                ; the form
        DELTA
        lea     ecx, [ebx + RELAY_RECT]
        lea     edx, [ebx + relay_pictures]
        mov     eax, 3
        call    bake_pictures
        popad
        ret

; esi = the form, ebx = DELTA, ecx = the box's rect, edx = its pictures'
; places in the form, eax = how many. ebp, edi changed too.
bake_pictures:
        mov     ebp, eax
        sub     esp, BAKE_LOCALS
        mov     [esp + BAKE_AT], ecx
        xor     eax, eax
        mov     [esp + BAKE_RECT], eax
        mov     [esp + BAKE_RECT + 4], eax
        mov     [esp + BAKE_POINT], eax
        mov     [esp + BAKE_POINT + 4], eax
        mov     eax, [ecx + 8]
        sub     eax, [ecx]
        mov     [esp + BAKE_RECT + 8], eax
        mov     eax, [ecx + 12]
        sub     eax, [ecx + 4]
        mov     [esp + BAKE_RECT + 12], eax
        mov     edi, edx
.each:  push    dword [esi + FORM_PANEL_PICTURE]
        mov     eax, [esp + 4 + BAKE_AT]
        call    CROP_PICTURE            ; the panel where the box is
        add     esp, 4
        test    eax, eax
        jz      .next                   ; none: the PNG's stays
        mov     edx, [edi]
        push    eax                     ; the new bitmap, kept
        lea     ecx, [esp + 4 + BAKE_POINT]
        push    ecx
        push    dword [esi + edx]       ; the PNG's
        push    eax
        lea     eax, [esp + 16 + BAKE_RECT]
        call    COPY_PICTURE            ; the PNG over it
        add     esp, 12
        mov     edx, [edi]
        push    dword [esi + edx]
        call    [ebx + IAT_DeleteObject]
        pop     eax
        mov     edx, [edi]
        mov     [esi + edx], eax
.next:  add     edi, 4
        dec     ebp
        jnz     .each
        add     esp, BAKE_LOCALS
        ret

box_pictures:   dd FORM_UNTICKED, FORM_UNTICKED_HOVER, FORM_PRESSED, FORM_TICKED
relay_pictures: dd FORM_RELAY_BUTTON, FORM_RELAY_HOVER, FORM_RELAY_PRESSED

; eax = the form, its text painted: each of Twitter's three pictures replaced
; by the panel's picture where the text is (LABEL_RECT), the PNG's deleted.
; Every register kept.
bake_label:
        pushad
        mov     esi, eax                ; the form
        DELTA
        mov     edi, FORM_LABEL_PICTURES
        mov     ebp, 3
.each:  push    dword [esi + FORM_PANEL_PICTURE]
        lea     eax, [ebx + LABEL_RECT]
        call    CROP_PICTURE
        add     esp, 4
        test    eax, eax
        jz      .next                   ; none: the PNG's stays
        xchg    eax, [esi + edi]
        push    eax
        call    [ebx + IAT_DeleteObject]
.next:  add     edi, 0xC
        dec     ebp
        jnz     .each
        popad
        ret

; In place of image_window::image_window for the bottom panel (0x1AD78):
; ebx = the form; edi, esi and the stack are image_window's. The pictures
; are loaded (0x1AAFC..) and not yet given to their controls (0x1ADE2..).
panel_made:
        mov     eax, ebx
        call    paint_label
        call    bake_box
        call    bake_label
        call    bake_relay_box
        jmp     IMAGE_WINDOW

; In place of transparent_control::transparent_control for YouTube's
; control, the box (0x1AE1F): ebx = the form, ebp its constructor's frame
; ([ebp+0Ch] = the settings); edi, esi and the eight arguments on the stack
; are the control's. Ticked, its picture and the one under the pointer are
; the ticked one.
box_made:
        mov     eax, [ebp + 0Ch]
        cmp     byte [eax], 0
        je      .made
        mov     eax, [ebx + FORM_TICKED]
        mov     [esp + 4 + 12], eax     ; its picture
        mov     [esp + 4 + 16], eax     ; under the pointer
.made:  jmp     TRANSPARENT_CONTROL

; In place of transparent_control::transparent_control for Twitter's
; control, over the text (0x1AEA3): made with its eight arguments, then
; opaque, so that it shows its pictures (the panel there) exactly.
label_made:
%rep 8
        push    dword [esp + 32]
%endrep
        call    TRANSPARENT_CONTROL
        mov     byte [eax + CONTROL_OPAQUE], 1
        ret     32

; In place of the copy of the panel's picture from its resource in
; set_status_texts (0x1B4D9): the copy (its three arguments copied, eax the
; rectangle), then the box's text again. edi = the form.
panel_restored:
        push    dword [esp + 12]
        push    dword [esp + 12]
        push    dword [esp + 12]
        call    COPY_PICTURE
        add     esp, 12
        mov     eax, edi
        jmp     paint_label

; The box's click (cdecl, the form): YouTube's click handler (0x1BD03)
; jumps here, and Twitter's (the text's, 0x1BD29) to it.
torrent_click:
        push    ebx
        push    esi
        mov     ebx, [esp + 12]         ; the form
        mov     esi, [ebx + FORM_SETTINGS]
        cmp     byte [esi], 0
        sete    al
        push    eax
        call    save_torrent
        test    eax, eax
        pop     eax
        jz      .done                   ; not saved: the box stays as it is
        mov     [esi], al
        mov     [esi + 1], al           ; saved
        cmp     dword [esi + SETTINGS_TORRENT_CHANGED], 0
        je      .show
        lea     eax, [esi + SETTINGS_TORRENT_CHANGED]
        call    FUNCTION0_CALL          ; 1A while the updater is connected
.show:  mov     ecx, [ebx + FORM_UNTICKED]
        mov     edx, [ebx + FORM_UNTICKED_HOVER]
        cmp     byte [esi], 0
        je      .picture
        mov     ecx, [ebx + FORM_TICKED]
        mov     edx, ecx
.picture:
        lea     eax, [ebx + FORM_BOX]
        mov     [eax + CONTROL_HOVER], edx
        call    SET_PICTURE
.done:  pop     esi
        pop     ebx
        ret

; ---------------------------------------------------------------------------
; "Relay" (patch 16; README.md there has the sites): VK's control, out of
; sight since patch 8, is a button under "Allow torrent" with the settings
; gear's pictures (the launcher's own, off its top panel since patch 8), and
; beside it a text painted into the panel as that box's is: "Relay: auto",
; "Relay: on", "Relay: off", and in auto what the probe picked, "Relay: auto
; (on)" or "(off)". Three states, so no tick box (the owner, 2026-11-20). The
; updater owns the route (client/updater, updater_logic::route): its message
; 0A says what the row shows (RELAY_VIEW: 1 auto probing, 2 auto direct, 3
; auto relay, 4 auto neither, 5 on, 6 off). A click on the button opens a
; menu of the three, the chosen one checked, as the language's menu is; a
; pick sends the updater 22h, 23h or 24h (auto, on, off), which it answers
; with the next 0A. Until the first 0A (an updater without a relay, or an
; older one) the button and its text stay hidden. A tooltip (comctl32's)
; says what the relay is, the three choices and the row's now.
;
; Its state is in .data past the launcher's last variable (its VirtualSize
; made 0x6810 by patch_launcher_026g.py; the page was there, zero, unused):
; the launcher (for the pipe), the view, the tooltip and the button it is for.

RELAY_STATE             equ 0x4A800
RELAY_LAUNCHER          equ RELAY_STATE         ; the launcher, from 0A
RELAY_VIEW              equ RELAY_STATE + 4     ; byte: 0 hidden, 1..6
RELAY_TIP               equ RELAY_STATE + 8     ; the tooltip's window
RELAY_TIP_TOOL          equ RELAY_STATE + 12    ; the button's window it is for
RELAY_RECT              equ 0x458D4     ; the button's place in the panel (VK's rect)
FORM_RELAY_BOX          equ 0x6C0       ; VK's control
FORM_RELAY_BUTTON       equ 0x1AC       ; VK's pictures: first, second, third
FORM_RELAY_HOVER        equ 0x1B8
FORM_RELAY_PRESSED      equ 0x1C4
REFRESH_STATUS          equ 0x16811     ; launcher::refresh_status, esi = the launcher
MESSAGE_DONE            equ 0x16093     ; on_updater_message's end
SEND_SIMPLE             equ 0x1749F     ; send_simple_message(launcher, id): al = sent; ret 8
PIPE_STATE              equ 0x2B70      ; launcher: 3 while the updater is connected
ROUTE_CHOSEN            equ 0x22        ; 22h auto, 23h on, 24h off
VIEWS                   equ 6
RELAY_LANGUAGES         equ 5
SW_HIDE                 equ 0
SW_SHOWNA               equ 8
TTM_ACTIVATE            equ 0x401
TTM_SETDELAYTIME        equ 0x403
TTM_SETMAXTIPWIDTH      equ 0x418
TTM_ADDTOOLW            equ 0x432
TTM_UPDATETIPTEXTW      equ 0x439
TTDT_AUTOPOP            equ 2
TIP_INFO                equ 0           ; relay_tip's locals: TOOLINFOW (its first 44 bytes)
TIP_SEND                equ 44          ; SendMessageW
TIP_TEXT                equ 48
TIP_CHARS               equ 640
TIP_LOCALS              equ TIP_TEXT + 2*TIP_CHARS

; on_updater_message's jump for message 0A (the dispatch table's entry):
; ebx = the launcher, the message after its id at [esp+18h]. Every register
; as it was; on to the handlers' common end.
route_message:
        pushad
        mov     esi, ebx                ; the launcher
        mov     eax, [esp + 32 + 0x18]
        movzx   edi, byte [eax]         ; the view
        DELTA
        lea     eax, [edi - 1]
        cmp     eax, VIEWS
        jae     .out                    ; 1..6 only
        mov     [ebx + RELAY_LAUNCHER], esi
        mov     eax, edi
        mov     [ebx + RELAY_VIEW], al
        mov     eax, [esi + LAUNCHER_FORM]
        test    eax, eax
        jz      .out
        call    relay_apply
        call    REFRESH_STATUS          ; the panel's picture anew, the row's text with it
.out:   popad
        jmp     MESSAGE_DONE

; In place of transparent_control::transparent_control for VK's control, the
; box (0x1AEE5): made with its eight arguments, then shown as the view says
; (a window made again, in another language, keeps it).
relay_made:
%rep 8
        push    dword [esp + 32]
%endrep
        call    TRANSPARENT_CONTROL
        push    eax
        mov     eax, ebx                ; the form
        call    relay_apply
        pop     eax
        ret     32

; The button's click (cdecl, the form): VK's click handler (0x1BD3C) jumps
; here. A menu of the three, auto, on and off, the chosen one checked, under
; the button, as the language's (`pick_language`); a pick is 22h, 23h or 24h
; to the updater, which answers with the new view. Nothing while the row is
; hidden or no updater is connected. The tooltip is off while the menu is
; open: the pointer rests on the button, and the tooltip came up over the
; menu (seen in the launcher, 2026-11-20).
RELAY_CREATE            equ 0           ; locals: CreatePopupMenu
RELAY_APPEND            equ 4           ; AppendMenuW
RELAY_TRACK             equ 8           ; TrackPopupMenu
RELAY_DESTROY           equ 12          ; DestroyMenu
RELAY_MENU              equ 16          ; the menu made
RELAY_BUTTON            equ 20          ; the button's rectangle: left, top, right, bottom
RELAY_LOCALS            equ 36
RELAY_ROWS              equ 3

relay_click:
        pushad
        DELTA
        mov     ebp, [esp + 36]         ; the form
        sub     esp, RELAY_LOCALS
        mov     eax, [ebx + RELAY_LAUNCHER]
        test    eax, eax
        jz      .done
        cmp     byte [ebx + RELAY_VIEW], 0
        je      .done
        cmp     dword [eax + PIPE_STATE], 3
        jne     .done
        lea     esi, [ebx + user32_name]
        lea     edi, [ebx + create_name]
        call    procedure
        mov     [esp + RELAY_CREATE], eax
        lea     edi, [ebx + append_name]
        call    procedure
        mov     [esp + RELAY_APPEND], eax
        lea     edi, [ebx + track_name]
        call    procedure
        mov     [esp + RELAY_TRACK], eax
        lea     edi, [ebx + destroy_name]
        call    procedure
        mov     [esp + RELAY_DESTROY], eax
        cmp     dword [esp + RELAY_CREATE], 0
        je      .done
        cmp     dword [esp + RELAY_APPEND], 0
        je      .done
        cmp     dword [esp + RELAY_TRACK], 0
        je      .done
        cmp     dword [esp + RELAY_DESTROY], 0
        je      .done
        call    [esp + RELAY_CREATE]
        mov     [esp + RELAY_MENU], eax
        test    eax, eax
        jz      .done
        call    relay_language
        lea     edi, [eax + eax*2]      ; the language's three rows
        movzx   edx, byte [ebx + RELAY_VIEW]
        sub     edx, 4                  ; the row chosen: 1 on (view 5), 2 off (6),
        jg      .rows
        xor     edx, edx                ;   0 auto (1..4)
.rows:  xor     esi, esi
.row:   push    edx                     ; kept over the call
        lea     eax, [edi + esi]
        mov     eax, [ebx + relay_rows + eax*4]
        add     eax, ebx
        push    eax                     ; its text
        lea     eax, [esi + 1]
        push    eax                     ; the command: row + 1
        xor     eax, eax
        cmp     esi, edx
        jne     .unchecked
        mov     eax, MF_CHECKED
.unchecked:
        push    eax
        push    dword [esp + 16 + RELAY_MENU]
        call    [esp + 20 + RELAY_APPEND]
        pop     edx
        inc     esi
        cmp     esi, RELAY_ROWS
        jb      .row
        xor     ecx, ecx
        call    relay_tip_active
        lea     eax, [esp + RELAY_BUTTON]
        push    eax
        push    dword [ebp + FORM_RELAY_BOX + 4]
        call    [ebx + IAT_GetWindowRect]
        push    0
        push    dword [ebp + FORM_RELAY_BOX + 4]
        push    0
        push    dword [esp + 12 + RELAY_BUTTON + 12]    ; bottom
        push    dword [esp + 16 + RELAY_BUTTON]         ; left
        push    TPM_FLAGS
        push    dword [esp + 24 + RELAY_MENU]
        call    [esp + 28 + RELAY_TRACK]
        mov     esi, eax                ; 0, or the row + 1
        push    dword [esp + RELAY_MENU]
        call    [esp + 4 + RELAY_DESTROY]
        mov     ecx, 1
        call    relay_tip_active
        test    esi, esi
        jz      .done
        add     esi, ROUTE_CHOSEN - 1
        push    esi
        push    dword [ebx + RELAY_LAUNCHER]
        call    SEND_SIMPLE
.done:  add     esp, RELAY_LOCALS
        popad
        ret

; ecx = 1 or 0: the row's tooltip, if it is made, on or off (TTM_ACTIVATE;
; off hides it at once). ebx = DELTA; eax, ecx, edx changed.
relay_tip_active:
        push    ecx
        lea     edx, [ebx + send_name]
        call    user32_proc
        pop     ecx
        test    eax, eax
        jz      .done
        mov     edx, [ebx + RELAY_TIP]
        test    edx, edx
        jz      .done
        push    0
        push    ecx
        push    TTM_ACTIVATE
        push    edx
        call    eax                     ; SendMessageW
.done:  ret

; In place of load_string's call for the status line of the launcher's
; states 6 and 7 (refresh_status 0x1687C; cdecl: the id, the buffer, its
; size, 128 characters; esi = the launcher). "Server maintenance..."
; (MAINTENANCE_TEXT) while the updater counts the seconds to its next try
; (its message 13h, the launcher's RETRY_SECONDS; 0: it counts none): the
; server restarts, said with the count in the row's language. Any other
; text is load_string's own.
MAINTENANCE_TEXT        equ 0xB2
RETRY_SECONDS           equ 0x2BA0      ; launcher: message 13h's byte

restart_text:
        cmp     dword [esp + 4], MAINTENANCE_TEXT
        jne     near LOAD_STRING
        cmp     byte [esi + RETRY_SECONDS], 0
        je      near LOAD_STRING
        push    ebx
        push    edi
        push    ebp
        DELTA
        call    relay_language
        mov     ebp, eax
        mov     ecx, [esp + 12 + 8]     ; the buffer
        mov     edx, [ebx + restart_before + ebp*4]
        add     edx, ebx
        call    append
        movzx   eax, byte [esi + RETRY_SECONDS]
        mov     edi, 10
        push    0                       ; under the digits
.split: xor     edx, edx
        div     edi
        add     edx, '0'
        push    edx
        test    eax, eax
        jnz     .split
.digit: pop     eax
        test    eax, eax
        jz      .after
        mov     [ecx], ax
        add     ecx, 2
        jmp     .digit
.after: mov     edx, [ebx + restart_after + ebp*4]
        add     edx, ebx
        call    append
        mov     eax, 1
        pop     ebp
        pop     edi
        pop     ebx
        ret

; Patch 17: which file of how many is being downloaded, "(5/69)" after the
; downloading line's "... left". The updater says it (message 0B: two
; 16-bit numbers, the file and how many; 0 of 0: none), kept past the relay
; row's state in .data.
FILE_COUNT              equ RELAY_STATE + 16    ; word: the file; word: of how many (0: none)
COUNT_ROOM              equ 16                  ; characters of " (65535/65535)" and its zero

; on_updater_message's jump for message 0B (the dispatch table's entry):
; the message after its id at [esp+18h]. A file past the last is none.
; Every register as it was; on to the handlers' common end.
count_message:
        pushad
        mov     eax, [esp + 32 + 0x18]
        mov     eax, [eax]
        movzx   ecx, ax                 ; the file
        dec     ecx
        shr     eax, 16                 ; of how many
        cmp     ecx, eax
        jb      .keep
        xor     eax, eax
        xor     ecx, ecx
        dec     ecx
.keep:  inc     ecx
        shl     eax, 16
        or      eax, ecx
        DELTA
        mov     [ebx + FILE_COUNT], eax
        popad
        jmp     MESSAGE_DONE

; In place of load_string's call for "%s left" of the downloading line
; (refresh_status 0x16ADF; cdecl: the id, the buffer, its size in
; characters): load_string's own, then " (5/69)" after it while the updater
; counts files. eax is load_string's; ecx, edx changed, as it may.
count_text:
        push    dword [esp + 12]
        push    dword [esp + 12]
        push    dword [esp + 12]
        call    LOAD_STRING
        add     esp, 12
        push    eax
        push    ebx
        push    edi
        DELTA
        mov     edi, [ebx + FILE_COUNT]
        test    edi, 0xFFFF0000
        jz      .done
        mov     ecx, [esp + 12 + 8]     ; the buffer
        mov     edx, [esp + 12 + 12]    ; its size
        sub     edx, COUNT_ROOM
        jbe     .done
.end:   cmp     word [ecx], 0
        je      .room
        add     ecx, 2
        dec     edx
        jnz     .end
        jmp     .done                   ; no room after the text
.room:  mov     dword [ecx], ' ' | ('(' << 16)
        add     ecx, 4
        movzx   eax, di
        call    count_digits
        mov     word [ecx], '/'
        add     ecx, 2
        mov     eax, edi
        shr     eax, 16
        call    count_digits
        mov     dword [ecx], ')'        ; and the zero
.done:  pop     edi
        pop     ebx
        pop     eax
        ret

; eax = a number -> its decimal digits (UTF-16) at ecx; ecx = past them.
; eax, edx changed.
count_digits:
        push    ebx
        mov     ebx, 10
        push    0                       ; under the digits
.split: xor     edx, edx
        div     ebx
        add     edx, '0'
        push    edx
        test    eax, eax
        jnz     .split
.digit: pop     eax
        test    eax, eax
        jz      .out
        mov     [ecx], ax
        add     ecx, 2
        jmp     .digit
.out:   pop     ebx
        ret

; ebx = DELTA -> eax = the relay row's language: 0 English, 1 Russian, 2
; Ukrainian, 3 German, 4 Polish (the launcher's texts' LANGID; English for
; any other). ecx, edx changed.
relay_language:
        mov     eax, [ebx + LANGUAGE_GLOBAL]
        cmp     eax, LANGUAGE_COUNT
        jb      .known
        xor     eax, eax
.known: movzx   eax, word [ebx + language_ui + eax*2]
        xor     edx, edx
.each:  inc     edx
        cmp     edx, RELAY_LANGUAGES
        jae     .english
        cmp     ax, [ebx + relay_langids + edx*2]
        jne     .each
        mov     eax, edx
        ret
.english:
        xor     eax, eax
        ret

; ebx = DELTA -> eax = the row's text (UTF-16), or 0 while it is hidden.
; ecx, edx changed.
relay_text:
        movzx   ecx, byte [ebx + RELAY_VIEW]
        xor     eax, eax
        test    ecx, ecx
        jz      .done
        push    ecx
        call    relay_language
        pop     ecx
        imul    eax, eax, VIEWS
        lea     eax, [eax + ecx - 1]
        mov     eax, [ebx + relay_labels + eax*4]
        add     eax, ebx
.done:  ret

; edx = a function of user32 (its name, ASCII) -> eax = it, or 0. ebx =
; DELTA; ecx, edx changed.
user32_proc:
        push    esi
        push    edi
        lea     esi, [ebx + user32_name]
        mov     edi, edx
        call    procedure
        pop     edi
        pop     esi
        ret

; eax = the form: the button as RELAY_VIEW says: hidden while 0; else its
; tooltip, shown (its row's text is the panel's, `paint_label`). Every
; register kept.
relay_apply:
        pushad
        mov     esi, eax                ; the form
        DELTA
        lea     edi, [esi + FORM_RELAY_BOX]
        movzx   eax, byte [ebx + RELAY_VIEW]
        mov     ebp, SW_HIDE
        test    eax, eax
        jz      .show
        call    relay_tip
        mov     ebp, SW_SHOWNA
.show:  lea     edx, [ebx + show_name]
        call    user32_proc
        test    eax, eax
        jz      .done
        push    ebp
        push    dword [edi + 4]         ; the button's window
        call    eax                     ; ShowWindow
.done:  popad
        ret

; edi = the button (shown), ebx = DELTA: its tooltip, its text what the relay
; is and what the row is now. eax, ecx, edx, esi, ebp changed.
relay_tip:
        sub     esp, TIP_LOCALS
        lea     edx, [ebx + send_name]
        call    user32_proc
        test    eax, eax
        jz      tip_show.out
        mov     [esp + TIP_SEND], eax
        ; The text: what the relay is, then what the row is now.
        call    relay_language
        mov     esi, eax
        lea     ecx, [esp + TIP_TEXT]
        mov     edx, [ebx + relay_tips + esi*4]
        add     edx, ebx
        call    append
        movzx   eax, byte [ebx + RELAY_VIEW]
        dec     eax
        imul    esi, esi, VIEWS
        add     esi, eax
        mov     edx, [ebx + relay_now + esi*4]
        add     edx, ebx
        call    append
        lea     ebp, [ebx + RELAY_TIP]
; ebp = where a tooltip's window and its button's are kept, edi = the button,
; TIP_LOCALS on the stack with SendMessageW and the text: the tooltip made
; once for the button's window (and the one of a button made before it
; destroyed), with that text. Takes the locals off and returns.
tip_show:
        ; TOOLINFOW: the button's window is the tool, its parent the window.
        lea     edx, [ebx + parent_name]
        call    user32_proc
        test    eax, eax
        jz      .out
        push    dword [edi + 4]
        call    eax                     ; GetParent
        mov     [esp + TIP_INFO + 8], eax
        mov     dword [esp + TIP_INFO], 44              ; cbSize (TTTOOLINFOW_V2_SIZE)
        mov     dword [esp + TIP_INFO + 4], 0x11        ; TTF_IDISHWND | TTF_SUBCLASS
        mov     eax, [edi + 4]
        mov     [esp + TIP_INFO + 12], eax              ; uId
        xor     eax, eax
        mov     [esp + TIP_INFO + 16], eax              ; rect
        mov     [esp + TIP_INFO + 20], eax
        mov     [esp + TIP_INFO + 24], eax
        mov     [esp + TIP_INFO + 28], eax
        mov     [esp + TIP_INFO + 32], eax              ; hinst
        mov     [esp + TIP_INFO + 40], eax              ; lParam
        lea     eax, [esp + TIP_TEXT]
        mov     [esp + TIP_INFO + 36], eax              ; lpszText
        mov     eax, [edi + 4]
        cmp     eax, [ebp + 4]
        jne     .make
        cmp     dword [ebp], 0
        je      .make
        lea     eax, [esp + TIP_INFO]
        push    eax
        push    0
        push    TTM_UPDATETIPTEXTW
        push    dword [ebp]
        call    [esp + 16 + TIP_SEND]
        jmp     .out
.make:  mov     eax, [ebp]  ; an earlier button's (the window made again)
        test    eax, eax
        jz      .new
        lea     edx, [ebx + destroy_window_name]
        call    user32_proc
        test    eax, eax
        jz      .new
        push    dword [ebp]
        call    eax                     ; DestroyWindow
.new:   xor     eax, eax
        mov     [ebp], eax
        mov     [ebp + 4], eax
        call    common_controls
        test    eax, eax
        jz      .out
        lea     edx, [ebx + create_window_name]
        call    user32_proc
        test    eax, eax
        jz      .out
        push    0                       ; lpParam
        push    0                       ; hInstance
        push    0                       ; hMenu
        push    dword [esp + 12 + TIP_INFO + 8]         ; the button's parent
        push    0x80000000              ; CW_USEDEFAULT: height, width, y, x
        push    0x80000000
        push    0x80000000
        push    0x80000000
        push    0x80000003              ; WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP
        push    0
        lea     ecx, [ebx + tooltips_class]
        push    ecx
        push    8                       ; WS_EX_TOPMOST
        call    eax                     ; CreateWindowExW
        test    eax, eax
        jz      .out
        mov     [ebp], eax
        mov     ecx, [edi + 4]
        mov     [ebp + 4], ecx
        push    360
        push    0
        push    TTM_SETMAXTIPWIDTH
        push    eax
        call    [esp + 16 + TIP_SEND]
        push    30000                   ; shown 30 s
        push    TTDT_AUTOPOP
        push    TTM_SETDELAYTIME
        push    dword [ebp]
        call    [esp + 16 + TIP_SEND]
        lea     eax, [esp + TIP_INFO]
        push    eax
        push    0
        push    TTM_ADDTOOLW
        push    dword [ebp]
        call    [esp + 16 + TIP_SEND]
.out:   add     esp, TIP_LOCALS
        ret

; ebx = DELTA -> eax = 1 once comctl32 is loaded and its tooltip class
; registered (InitCommonControlsEx, ICC_BAR_CLASSES), else 0. ecx, edx, esi
; changed; edi kept.
common_controls:
        push    edi
        lea     esi, [ebx + kernel32_name]
        lea     edi, [ebx + load_library_name]
        call    procedure
        test    eax, eax
        jz      .no
        lea     ecx, [ebx + comctl32_wide]
        push    ecx
        call    eax                     ; LoadLibraryW
        test    eax, eax
        jz      .no
        lea     esi, [ebx + comctl32_name]
        lea     edi, [ebx + init_controls_name]
        call    procedure
        test    eax, eax
        jz      .no
        push    4                       ; dwICC: ICC_BAR_CLASSES
        push    8                       ; dwSize
        push    esp
        call    eax                     ; InitCommonControlsEx
        add     esp, 8
        mov     eax, 1
        jmp     .out
.no:    xor     eax, eax
.out:   pop     edi
        ret

; ---------------------------------------------------------------------------
; "Measure performance": the settings gear (form+1DCh, at its own place in the
; top bar again, its rect 0x45814 819, 12) opens a menu of one row, ticked
; while user.cfg says `srp_perf_collect on`; a pick writes the line the other
; way (the game, exe patch 286, then writes each match's seconds to game\logs
; and sends the server a summary: the row says so). The gear's click
; (0x1B810, its callback, the form at [esp+4]) comes here; nothing is kept but
; the line.
FORM_GEAR               equ 0x1DC       ; the settings gear's control
PERF_CREATE             equ 0           ; locals: CreatePopupMenu
PERF_APPEND             equ 4           ; AppendMenuW
PERF_TRACK              equ 8           ; TrackPopupMenu
PERF_DESTROY            equ 12          ; DestroyMenu
PERF_MENU               equ 16          ; the menu made
PERF_ON                 equ 20          ; 1 while the line says on
PERF_BUTTON             equ 24          ; the gear's rectangle: left, top, right, bottom
PERF_PATH               equ 40          ; user.cfg's path
PERF_LOCALS             equ 40 + PATH_SIZE

perf_click:
        pushad
        DELTA
        sub     esp, PERF_LOCALS
        mov     dword [esp + PERF_ON], 0
        lea     edi, [esp + PERF_PATH]
        call    config_path
        test    eax, eax
        jz      .menu
        call    load_config
        test    esi, esi
        jz      .menu
        lea     eax, [ebx + perf_key]
        push    eax
        call    find_setting
        cmp     eax, -1
        je      .free
        sub     edi, edx                ; the value's length
        cmp     edi, 2
        jne     .free
        cmp     word [esi + edx], 'on'
        jne     .free
        mov     dword [esp + PERF_ON], 1
.free:  call    free_buffer
.menu:  mov     ebp, [esp + PERF_LOCALS + 36]   ; the form (find_setting takes ebp)
        lea     esi, [ebx + user32_name]
        lea     edi, [ebx + create_name]
        call    procedure
        mov     [esp + PERF_CREATE], eax
        lea     edi, [ebx + append_name]
        call    procedure
        mov     [esp + PERF_APPEND], eax
        lea     edi, [ebx + track_name]
        call    procedure
        mov     [esp + PERF_TRACK], eax
        lea     edi, [ebx + destroy_name]
        call    procedure
        mov     [esp + PERF_DESTROY], eax
        cmp     dword [esp + PERF_CREATE], 0
        je      .done
        cmp     dword [esp + PERF_APPEND], 0
        je      .done
        cmp     dword [esp + PERF_TRACK], 0
        je      .done
        cmp     dword [esp + PERF_DESTROY], 0
        je      .done
        call    [esp + PERF_CREATE]
        mov     [esp + PERF_MENU], eax
        test    eax, eax
        jz      .done
        call    relay_language          ; the launcher's five texts' language
        mov     eax, [ebx + perf_rows + eax*4]
        add     eax, ebx
        push    eax                     ; its text
        push    1                       ; the command
        xor     eax, eax
        cmp     dword [esp + 8 + PERF_ON], 0
        je      .unchecked
        mov     eax, MF_CHECKED
.unchecked:
        push    eax
        push    dword [esp + 12 + PERF_MENU]
        call    [esp + 16 + PERF_APPEND]
        lea     eax, [esp + PERF_BUTTON]
        push    eax
        push    dword [ebp + FORM_GEAR + 4]
        call    [ebx + IAT_GetWindowRect]
        push    0
        push    dword [ebp + FORM_GEAR + 4]
        push    0
        push    dword [esp + 12 + PERF_BUTTON + 12]     ; bottom
        push    dword [esp + 16 + PERF_BUTTON]          ; left
        push    TPM_FLAGS
        push    dword [esp + 24 + PERF_MENU]
        call    [esp + 28 + PERF_TRACK]
        mov     esi, eax                ; 0, or 1: the row picked
        push    dword [esp + PERF_MENU]
        call    [esp + 4 + PERF_DESTROY]
        test    esi, esi
        jz      .done
        lea     ecx, [ebx + on_text]
        cmp     dword [esp + PERF_ON], 0
        je      .save
        lea     ecx, [ebx + off_text]
.save:  push    ecx
        lea     eax, [ebx + perf_key]
        push    eax
        call    save_setting
.done:  add     esp, PERF_LOCALS
        popad
        ret

; ---------------------------------------------------------------------------
; OFFLINE (patch 19, docs/notes/offline-mode.md): a button left of PLAY, in
; PLAY's style and smaller, always enabled, that starts
; `updater_skhid.exe offline <PLAY's game arguments>` beside the launcher and
; shows its progress (patch 23). The updater runs the local server
; (srp_offline.exe) and the game; the launcher only starts it.
;
; Facebook's control (form+670h, out of sight since patch 8) is the button,
; in the bottom panel at its rect (OFFLINE_RECT, static: patch_launcher_026g.py).
; Its pictures are PLAY's three PNGs (315 to 317), loaded into CREATE
; ACCOUNT's slots (CREATE ACCOUNT, out of sight too, takes Facebook's unused
; two), each cut to the button's size (`offline_made`: PLAY's pictures are
; the same in every column between their frames, FRAME_COLUMNS wide). Its
; caption is the launcher's string that was CREATE ACCOUNT's (0C3h), painted
; where draw_button_texts painted that (`offline_caption`), centred in
; PLAY's colour as PLAY's, in the smaller font of its "UPDATING...". Nothing
; enables or disables it: it is there whatever the updater says, servers
; down included. Until offline mode's files are there it says so in two lines
; of the same font, "DOWNLOAD / OFFLINE", then "42 % / OFFLINE" (message 0D,
; `bots_message`; the updater's `bot_data::Button`).

FORM_OFFLINE            equ 0x670       ; Facebook's control
OFFLINE_RECT            equ 0x458B4     ; its place in the bottom panel: left, top, right, bottom
PLAY_RECT               equ 0x45894     ; PLAY's: its pictures' width
FRAME_COLUMNS           equ 6           ; PLAY's pictures: their right frame
CAPTION_HEIGHT          equ 28          ; draw_button_texts' font of "UPDATING..."
PLAY_COLOUR             equ 0xD1D1D3    ; draw_button_texts' PLAY
CENTRED                 equ 0x25        ; DT_CENTER | DT_VCENTER | DT_SINGLELINE, as PLAY's
DRAW_CONTROL_TEXT       equ 0x1381C     ; esi = a control: (text, &font, colour, format, left,
                                        ;   right margin, top) into its three pictures; cdecl
SRCCOPY                 equ 0xCC0020
MB_ICONERROR            equ 0x10
MAX_PATH                equ 260
IAT_CreateCompatibleDC  equ 0x3B070
IAT_SelectObject        equ 0x3B06C
IAT_BitBlt              equ 0x3B060
IAT_DeleteDC            equ 0x3B05C
IAT_CreateProcessW      equ 0x3B0DC
IAT_MessageBoxW         equ 0x3B388
UPDATER_FILE            equ 0x3DF6C     ; L"updater_skhid.exe" (patch 6)
CANNOT_START            equ 0x3EA90     ; L"Cannot start updater_skhid.exe. Copy the files again." (patch 10)
LAUNCHER_TITLE          equ 0x3E944     ; L"Launcher": the title of the launcher's own boxes

; In place of transparent_control::transparent_control for Facebook's
; control (0x1AE61): ebx = the form, the control's eight arguments on the
; stack. Its picture, the one under the pointer and the pressed one are
; PLAY's, cut to the button's size; the form keeps them (and deletes them as
; it deleted the PNGs').
offline_made:
        pushad
        mov     esi, ebx                ; the form
        DELTA
        xor     edi, edi
.each:  mov     ebp, [ebx + offline_slots + edi*4]
        mov     eax, [esi + ebp]
        call    offline_picture
        xchg    eax, [esi + ebp]
        push    eax
        call    [ebx + IAT_DeleteObject]
        mov     eax, [esi + ebp]
        mov     [esp + 32 + 4 + 12 + edi*4], eax
        inc     edi
        cmp     edi, 3
        jb      .each
        popad
        jmp     TRANSPARENT_CONTROL

; eax = one of PLAY's pictures, ebx = DELTA -> eax = a new picture of the
; button's size (OFFLINE_RECT): PLAY's left part, and PLAY's right frame
; where the button ends. esi, edi, ebp kept.
CUT_RECT                equ 0           ; locals: 0, 0, the button's width, height
CUT_SOURCE              equ 16          ; PLAY's picture
CUT_NEW                 equ 20
CUT_FROM                equ 24          ; the two DCs
CUT_TO                  equ 28
CUT_LOCALS              equ 32

offline_picture:
        push    esi
        push    edi
        push    ebp
        sub     esp, CUT_LOCALS
        mov     [esp + CUT_SOURCE], eax
        xor     ecx, ecx
        mov     [esp + CUT_RECT], ecx
        mov     [esp + CUT_RECT + 4], ecx
        mov     ecx, [ebx + OFFLINE_RECT + 8]
        sub     ecx, [ebx + OFFLINE_RECT]
        mov     [esp + CUT_RECT + 8], ecx
        mov     ecx, [ebx + OFFLINE_RECT + 12]
        sub     ecx, [ebx + OFFLINE_RECT + 4]
        mov     [esp + CUT_RECT + 12], ecx
        push    eax
        lea     eax, [esp + 4 + CUT_RECT]
        call    CROP_PICTURE            ; the left part
        add     esp, 4
        mov     [esp + CUT_NEW], eax
        push    0
        call    [ebx + IAT_CreateCompatibleDC]
        mov     [esp + CUT_FROM], eax
        push    0
        call    [ebx + IAT_CreateCompatibleDC]
        mov     [esp + CUT_TO], eax
        push    dword [esp + CUT_SOURCE]
        push    dword [esp + 4 + CUT_FROM]
        call    [ebx + IAT_SelectObject]
        mov     esi, eax                ; the DCs' own, put back after
        push    dword [esp + CUT_NEW]
        push    dword [esp + 4 + CUT_TO]
        call    [ebx + IAT_SelectObject]
        mov     edi, eax
        push    SRCCOPY                 ; every byte, the alpha too
        push    0
        mov     eax, [ebx + PLAY_RECT + 8]
        sub     eax, [ebx + PLAY_RECT]
        sub     eax, FRAME_COLUMNS
        push    eax                     ; PLAY's right frame
        push    dword [esp + 12 + CUT_FROM]
        push    dword [esp + 16 + CUT_RECT + 12]
        push    FRAME_COLUMNS
        push    0
        mov     eax, [esp + 28 + CUT_RECT + 8]
        sub     eax, FRAME_COLUMNS
        push    eax                     ; where the button ends
        push    dword [esp + 32 + CUT_TO]
        call    [ebx + IAT_BitBlt]
        push    edi
        push    dword [esp + 4 + CUT_TO]
        call    [ebx + IAT_SelectObject]
        push    esi
        push    dword [esp + 4 + CUT_FROM]
        call    [ebx + IAT_SelectObject]
        push    dword [esp + CUT_TO]
        call    [ebx + IAT_DeleteDC]
        push    dword [esp + CUT_FROM]
        call    [ebx + IAT_DeleteDC]
        mov     eax, [esp + CUT_NEW]
        add     esp, CUT_LOCALS
        pop     ebp
        pop     edi
        pop     esi
        ret

; In place of draw_button_texts' painting of CREATE ACCOUNT's caption
; (0x1BA64; the caller takes the arguments off): OFFLINE's into its three
; pictures. The text is the launcher's string 0C3h in each of its five string
; tables (patch_launcher_026g.py CAPTIONS), loaded as PLAY's is: in the
; language of the launcher's other texts. edi = the form. Every register kept.
OFFLINE_CAPTION         equ 0xC3
offline_caption:
        pushad
        mov     ebp, edi                ; the form
        DELTA
        call    offline_paint
        call    offline_tip
        popad
        ret

; Message 0D: what the button is (byte), and its number (u64). Kept past the
; startup's state; the pictures of the form (and of one being made) painted anew.
BOTS_KIND               equ RELAY_STATE + 28
BOTS_NUMBER             equ RELAY_STATE + 32    ; 64 bits
OFFLINE_TIP             equ RELAY_STATE + 40    ; the tooltip's window, then its button's
BOTS_PLAY               equ 0           ; OFFLINE
BOTS_GET                equ 1           ; not there; its size not known
BOTS_GET_SIZED          equ 2           ; not there; the number: its bytes
BOTS_WAITING            equ 3           ; asked for, not downloading yet
BOTS_GETTING            equ 4           ; the number: per cent there
IAT_InvalidateRect      equ 0x3B2F0
FORMAT_SIZE             equ 0x1DA4B     ; (u64, buffer): "5.7 GB", as "... left" says it; cdecl

bots_message:
        pushad
        mov     esi, ebx                ; the launcher
        DELTA
        mov     edx, [esp + 32 + 0x18]
        movzx   eax, byte [edx]
        cmp     eax, BOTS_GETTING
        ja      .done
        mov     [ebx + BOTS_KIND], eax
        mov     eax, [edx + 1]
        mov     [ebx + BOTS_NUMBER], eax
        mov     eax, [edx + 5]
        mov     [ebx + BOTS_NUMBER + 4], eax
        mov     ebp, [esi + LAUNCHER_FORM_NEW]
        call    offline_repaint
        mov     ebp, [esi + LAUNCHER_FORM]
        call    offline_repaint
.done:  popad
        jmp     MESSAGE_DONE

; ebp = a form or 0, ebx = DELTA: its OFFLINE as message 0D says. esi kept.
offline_repaint:
        test    ebp, ebp
        jz      .done
        push    esi
        mov     esi, 2
.clean: push    dword [ebp + FORM_OFFLINE + 8 + esi*4]
        call    offline_clean
        dec     esi
        jns     .clean
        call    offline_paint
        call    offline_tip
        push    0
        push    0
        push    dword [ebp + FORM_OFFLINE + 4]
        call    [ebx + IAT_InvalidateRect]
        pop     esi
.done:  ret

; (one of the button's pictures): its caption off. The picture is the same in
; every column between its frames, which no caption reaches: the first of them
; over the others. ebx = DELTA; eax, ecx, edx, edi changed.
offline_clean:
        push    esi
        push    ebp
        push    0
        call    [ebx + IAT_CreateCompatibleDC]
        mov     edi, eax
        push    dword [esp + 12]
        push    edi
        call    [ebx + IAT_SelectObject]
        mov     ebp, eax                ; the DC's own, put back after
        mov     esi, [ebx + OFFLINE_RECT + 8]
        sub     esi, [ebx + OFFLINE_RECT]
        sub     esi, FRAME_COLUMNS + 1
.column:
        push    SRCCOPY
        push    0
        push    FRAME_COLUMNS
        push    edi
        mov     eax, [ebx + OFFLINE_RECT + 12]
        sub     eax, [ebx + OFFLINE_RECT + 4]
        push    eax
        push    1
        push    0
        push    esi
        push    edi
        call    [ebx + IAT_BitBlt]
        dec     esi
        cmp     esi, FRAME_COLUMNS
        ja      .column
        push    ebp
        push    edi
        call    [ebx + IAT_SelectObject]
        push    edi
        call    [ebx + IAT_DeleteDC]
        pop     ebp
        pop     esi
        ret     4

; ebp = the form, ebx = DELTA: the caption into the button's three clean
; pictures: "OFFLINE", or over it "DOWNLOAD", "..." or "42 %". String 0C3h
; has the two words, a line each. The font is Calibri; where another stands
; in for it (Wine) and "DOWNLOAD" is too wide, the same one narrower, of the
; same height, whatever the button says now. eax, ecx, edx, esi, edi changed.
LINE                    equ 0x21        ; DT_CENTER | DT_SINGLELINE
UPPER                   equ 6           ; the two lines' tops
LOWER                   equ 31
CAPTION_FONT            equ 0           ; locals
CAPTION_NUMBER          equ 4           ; "100 %"
CAPTION_TEXT            equ 20
CAPTION_CHARS           equ 64
CAPTION_SIZE            equ CAPTION_TEXT + 2*CAPTION_CHARS
CAPTION_DC              equ CAPTION_SIZE + 8
CAPTION_LENGTH          equ CAPTION_DC + 4
CAPTION_LOCALS          equ CAPTION_LENGTH + 4
CAPTION_ROOM            equ 122         ; of the 124 pixels between the frames
WIDEST                  equ 14          ; the first average character width tried
IAT_CreateFontW         equ 0x3B080
IAT_GetTextExtentPoint32W equ 0x3B040

offline_paint:
        sub     esp, CAPTION_LOCALS
        lea     eax, [esp + CAPTION_TEXT]
        mov     edi, eax
        push    CAPTION_CHARS
        push    eax
        push    OFFLINE_CAPTION
        call    LOAD_STRING
        add     esp, 12
.word:  add     edi, 2
        cmp     word [edi], 10
        jne     .word
        mov     word [edi], 0
        add     edi, 2                  ; the second word
        or      eax, -1
.char:  inc     eax
        cmp     word [edi + eax*2], 0
        jne     .char
        mov     [esp + CAPTION_LENGTH], eax
        push    0
        call    [ebx + IAT_CreateCompatibleDC]
        mov     [esp + CAPTION_DC], eax
        xor     esi, esi                ; the font's own width
.font:  lea     eax, [ebx + CALIBRI]
        push    eax                     ; as MAKE_FONT, but for the width
        xor     eax, eax
        push    eax
        push    6
        push    eax
        push    eax
        push    1
        push    eax
        push    eax
        push    eax
        push    FONT_BOLD
        push    eax
        push    eax
        push    esi
        push    CAPTION_HEIGHT
        call    [ebx + IAT_CreateFontW]
        mov     [esp + CAPTION_FONT], eax
        push    eax
        push    dword [esp + 4 + CAPTION_DC]
        call    [ebx + IAT_SelectObject]
        push    eax                     ; the DC's own, put back after
        and     dword [esp + 4 + CAPTION_SIZE], 0
        lea     eax, [esp + 4 + CAPTION_SIZE]
        push    eax
        push    dword [esp + 8 + CAPTION_LENGTH]
        push    edi
        push    dword [esp + 16 + CAPTION_DC]
        call    [ebx + IAT_GetTextExtentPoint32W]
        push    dword [esp + 4 + CAPTION_DC]
        call    [ebx + IAT_SelectObject]
        cmp     dword [esp + CAPTION_SIZE], CAPTION_ROOM
        jle     .fits
        push    dword [esp + CAPTION_FONT]
        call    [ebx + IAT_DeleteObject]
        test    esi, esi
        jnz     .less
        mov     esi, WIDEST + 1
.less:  dec     esi
        jmp     .font
.fits:  push    dword [esp + CAPTION_DC]
        call    [ebx + IAT_DeleteDC]
        lea     ecx, [esp + CAPTION_FONT]
        lea     edx, [esp + CAPTION_TEXT]
        mov     eax, [ebx + BOTS_KIND]
        cmp     eax, BOTS_PLAY
        je      .one
        cmp     eax, BOTS_WAITING
        jb      .two
        lea     edi, [ebx + bots_waiting]
        je      .two
        lea     edi, [esp + CAPTION_NUMBER]
        push    ecx
        push    edx
        mov     ecx, edi
        mov     eax, [ebx + BOTS_NUMBER]
        call    count_digits
        mov     dword [ecx], ' ' | ('%' << 16)
        mov     word [ecx + 4], 0
        pop     edx
        pop     ecx
.two:   push    ecx
        push    edx
        push    UPPER
        push    LINE
        push    ecx
        push    edi
        call    offline_line
        pop     edx
        pop     ecx
        push    LOWER
        push    LINE
        jmp     .last
.one:   push    0
        push    CENTRED
.last:  push    ecx
        push    edx
        call    offline_line
        push    dword [esp + CAPTION_FONT]
        call    [ebx + IAT_DeleteObject]
        add     esp, CAPTION_LOCALS
        ret

; (text, &font, format, top): into the button's three pictures; ebp = the form.
; Takes its arguments off; ebx, esi, edi, ebp kept.
offline_line:
        push    esi
        lea     esi, [ebp + FORM_OFFLINE]
        push    dword [esp + 8 + 12]    ; top
        push    0                       ; right margin
        push    0                       ; left
        push    dword [esp + 8 + 20]    ; format
        push    PLAY_COLOUR
        push    dword [esp + 8 + 24]    ; the font
        push    dword [esp + 8 + 24]    ; the text
        call    DRAW_CONTROL_TEXT
        add     esp, 28
        pop     esi
        ret     16

; ebp = the form, ebx = DELTA: the button's tooltip: while offline mode's
; files are not there, what the button gets and its size; none otherwise (a
; tooltip whose text is empty is not shown). eax, ecx, edx, esi, edi changed.
offline_tip:
        lea     edi, [ebp + FORM_OFFLINE]
        mov     esi, [ebx + BOTS_KIND]
        dec     esi
        cmp     esi, BOTS_GET_SIZED - 1
        jbe     .shown
        mov     eax, [ebx + OFFLINE_TIP + 4]
        test    eax, eax
        jz      .none                   ; none made
        cmp     eax, [edi + 4]
        je      .shown
.none:  ret
.shown: push    ebp
        call    .tip
        pop     ebp
        ret
.tip:   sub     esp, TIP_LOCALS
        lea     edx, [ebx + send_name]
        call    user32_proc
        mov     [esp + TIP_SEND], eax
        lea     ecx, [esp + TIP_TEXT]
        mov     word [ecx], 0
        cmp     esi, BOTS_GET_SIZED - 1
        ja      .text
        push    ecx
        call    relay_language
        pop     ecx
        mov     edx, [ebx + offline_tips + eax*4]
        add     edx, ebx
        call    append
        test    esi, esi
        jz      .text                   ; its size not known
        mov     dword [ecx], ':' | (' ' << 16)
        add     ecx, 4
        push    ecx
        push    dword [ebx + BOTS_NUMBER + 4]
        push    dword [ebx + BOTS_NUMBER]
        call    FORMAT_SIZE
        add     esp, 12
.text:  lea     ebp, [ebx + OFFLINE_TIP]
        jmp     tip_show

; OFFLINE uses the same pipe and status line as a download (patch 23).
; One owner at a time: request the ordinary updater's stop, wait for
; disconnect, then start the offline updater on a fresh instance of the
; launcher's pipe. Window close cancels through the usual 1B and EOF.
OFFLINE_PHASE           equ RELAY_STATE + 20
OFFLINE_SECONDS         equ RELAY_STATE + 24
REQUESTED               equ 1           ; waiting for the ordinary updater to leave
PREPARING               equ 2           ; offline updater checking the folder
SYNCING                 equ 3           ; offline message 0C 01
STARTING                equ 4           ; offline message 0C 02
START_UPDATER           equ 0x15693
SET_PLAY                equ 0x1B5E9
LAUNCHER_SETTINGS       equ 0x1A48

; Facebook's click (cdecl, the form). The form's settings are embedded
; in the launcher. Ignore a second click until a failure restores updates.
offline_click:
        pushad
        DELTA
        cmp     dword [ebx + BOTS_KIND], BOTS_GETTING
        je      .out                    ; it is downloading
        cmp     dword [ebx + OFFLINE_PHASE], 0
        jne     .out
        mov     edi, [esp + 36]
        mov     esi, [edi + FORM_SETTINGS]
        sub     esi, LAUNCHER_SETTINGS
        mov     dword [ebx + OFFLINE_PHASE], REQUESTED
        push    0
        call    SET_PLAY                ; both the button and Enter
        call    REFRESH_STATUS
        cmp     dword [esi + PIPE_STATE], 3
        je      .stop
        cmp     dword [esi + LAUNCHER_STATE], 3
        je      .out                    ; still connecting: offline_connected will stop it
        push    esi                     ; no updater (e.g. after a disconnect)
        call    START_UPDATER
        jmp     .out
.stop:  push    0x1B
        push    esi
        call    SEND_SIMPLE             ; even a failed write posts a disconnect
.out:   popad
        ret

; on_updater_connected, edi = launcher. Only the original update can
; connect while REQUESTED. The offline child starts in PREPARING.
offline_connected:
        push    ebx
        DELTA
        cmp     dword [ebx + OFFLINE_PHASE], REQUESTED
        pop     ebx
        jne     .normal
        push    0x1B
        push    edi
        call    SEND_SIMPLE
        jmp     0x15AFB
.normal:
        lea     esi, [edi + 0x2DE1]
        jmp     0x15AEC

; on_updater_state_changed: even a late 14 cannot reopen PLAY.
offline_play:
        push    ebx
        DELTA
        cmp     dword [ebx + OFFLINE_PHASE], 0
        pop     ebx
        je      .normal
        mov     dword [esp], 0
.normal:
        mov     edi, [esi + LAUNCHER_FORM]
        jmp     0x1617F

; on_updater_disconnect, ebx = launcher. A successful game spawn sends
; 02 0F and disconnects for the normal quit. A startup failure disconnects
; without 0F: restore the ordinary update and allow retry.
offline_disconnected:
        mov     esi, ebx
        DELTA
        mov     eax, [ebx + OFFLINE_PHASE]
        test    eax, eax
        jz      .normal
        cmp     eax, REQUESTED
        je      .restart
        cmp     dword [esi + UPDATER_STATE], 15
        je      .normal
        mov     dword [ebx + OFFLINE_PHASE], 0
.restart:
        mov     ebx, esi
        mov     byte [ebx + 0x2DE1], 0
        mov     dword [ebx + UPDATER_STATE], 0
        push    ebx
        call    START_UPDATER
        jmp     0x16254
.normal:
        mov     ebx, esi
        cmp     dword [ebx + UPDATER_STATE], 15
        jmp     0x1621A

; start_updater after pipe::accept. ebx = launcher, [ebp-6FCh] =
; pipe name, up to MAX_PATH characters. Use the normal return path.
offline_accepted:
        mov     esi, ebx
        DELTA
        cmp     dword [ebx + OFFLINE_PHASE], REQUESTED
        je      .offline
        mov     ebx, esi
        lea     eax, [ebp - 0xEC]
        jmp     0x15758
.offline:
        cmp     dword [esi + PIPE_STATE], 2
        jne     .failed
        lea     eax, [ebp - 0x6FC]
        push    eax
        call    offline_spawn
        pop     ecx
        test    eax, eax
        jz      .failed
        mov     dword [ebx + OFFLINE_PHASE], PREPARING
        mov     ebx, esi
        jmp     0x15A3C                 ; launcher state 3
.failed:
        mov     dword [ebx + OFFLINE_PHASE], 0
        push    MB_ICONERROR
        lea     eax, [ebx + LAUNCHER_TITLE]
        push    eax
        lea     eax, [ebx + CANNOT_START]
        push    eax
        mov     eax, [esi + LAUNCHER_FORM]
        push    dword [eax + 4]
        call    [ebx + IAT_MessageBoxW]
        mov     ebx, esi
        jmp     0x159FD                 ; launcher state 8

; (pipe name) -> eax = started. The updater's folder is the launcher's.
CLICK_FOLDER            equ 0                   ; the launcher's folder, UTF-16
CLICK_LINE              equ 2*MAX_PATH          ; the command line, UTF-16
CLICK_LINE_CHARS        equ 1024        ; folder, updater, 192-char tail, quoted pipe
CLICK_STARTUP           equ CLICK_LINE + 2*CLICK_LINE_CHARS     ; STARTUPINFOW
STARTUP_SIZE            equ 68
CLICK_PROCESS           equ CLICK_STARTUP + STARTUP_SIZE        ; PROCESS_INFORMATION
CLICK_LOCALS            equ CLICK_PROCESS + 16

offline_spawn:
        push    esi
        push    edi
        sub     esp, CLICK_LOCALS
        lea     edi, [esp + CLICK_FOLDER]
        push    MAX_PATH
        push    edi
        push    0
        call    [ebx + IAT_GetModuleFileNameW]
        test    eax, eax
        jz      .failed
        cmp     eax, MAX_PATH
        jae     .failed                 ; cut short
        lea     ecx, [edi + eax*2]
.back:  sub     ecx, 2
        cmp     word [ecx], '\'
        jne     .back
        mov     word [ecx], 0           ; the folder
        lea     edx, [esp + CLICK_LINE]
        mov     word [edx], '"'
        add     edx, 2
        mov     esi, edi
        call    copy_wide
        mov     word [edx], '\'
        add     edx, 2
        lea     esi, [ebx + UPDATER_FILE]
        call    copy_wide
        mov     word [edx], '"'
        add     edx, 2
        lea     esi, [ebx + offline_tail]
.tail:  movzx   eax, byte [esi]         ; ASCII, its zero too
        mov     [edx], ax
        inc     esi
        add     edx, 2
        test    eax, eax
        jnz     .tail
        mov     dword [edx - 2], ' ' | ('"' << 16)
        add     edx, 2
        mov     esi, [esp + CLICK_LOCALS + 12]
        call    copy_wide
        mov     dword [edx], '"'        ; and the zero
        lea     edi, [esp + CLICK_STARTUP]
        xor     eax, eax
        mov     ecx, (STARTUP_SIZE + 16) / 4
        rep     stosd
        mov     dword [esp + CLICK_STARTUP], STARTUP_SIZE
        lea     eax, [esp + CLICK_PROCESS]
        push    eax
        lea     eax, [esp + 4 + CLICK_STARTUP]
        push    eax
        lea     eax, [esp + 8 + CLICK_FOLDER]
        push    eax                     ; its folder: the launcher's
        push    0                       ; the launcher's environment
        push    0                       ; no flags
        push    0                       ; no handle inherited
        push    0
        push    0
        lea     eax, [esp + 32 + CLICK_LINE]
        push    eax
        push    0
        call    [ebx + IAT_CreateProcessW]
        test    eax, eax
        jz      .failed
        push    dword [esp + CLICK_PROCESS + 4]
        call    [ebx + IAT_CloseHandle]         ; its thread
        push    dword [esp + CLICK_PROCESS]
        call    [ebx + IAT_CloseHandle]         ; and the process
        mov     eax, 1
        jmp     .done
.failed:
        xor     eax, eax
.done:  add     esp, CLICK_LOCALS
        pop     edi
        pop     esi
        ret

; Message 0C: phase (1 sync, 2 server), elapsed seconds (u32). As
; for 0A and 0B the payload pointer follows the message id.
offline_message:
        pushad
        mov     esi, ebx
        DELTA
        cmp     dword [ebx + OFFLINE_PHASE], PREPARING
        jb      .done
        mov     edx, [esp + 32 + 0x18]
        movzx   eax, byte [edx]
        dec     eax
        cmp     eax, 1
        ja      .done
        add     eax, SYNCING
        mov     [ebx + OFFLINE_PHASE], eax
        mov     eax, [edx + 1]
        mov     [ebx + OFFLINE_SECONDS], eax
        call    REFRESH_STATUS
.done:  popad
        jmp     MESSAGE_DONE

; esi = a UTF-16 text -> copied to edx, without its zero; edx past it. eax changed.
copy_wide:
        mov     ax, [esi]
        test    ax, ax
        jz      .done
        mov     [edx], ax
        add     esi, 2
        add     edx, 2
        jmp     copy_wide
.done:  ret

; ---------------------------------------------------------------------------
; The bots' data under PLAY (patch 20): after "The latest version of the game
; is installed" (launcher state 6, PLAY on) the updater downloads offline
; mode's bot data and says so with its states 8 and 9 and their progress,
; which the launcher draws only in its state 4. on_updater_state_changed's
; branch of the states it does nothing for (`sub eax,5 / jnz` at 0x16143,
; after 13, 14 and 17) comes here: 8 or 9 in launcher state 6 is launcher
; state 4, its bar (`status_texts` below) and lines drawn by refresh_status
; as for any download. PLAY is not touched (only 14 and 22 set it), so it
; stays on; the updater's 14 at the end is state 6 again. The same in
; launcher state 7 ("Server maintenance...", PLAY off): a launcher opened
; while the server restarts downloads the release once it answers
; (client/updater main.rs: 22, the wait, the update again), and the download
; is drawn; PLAY stays off until the 14 at its end, and a 22 (the server
; gone again: the updater says it at each wait) is state 7 again. Every
; other state is as it was.
LAUNCHER_STATE          equ 0x2DD4
UPDATER_STATE           equ 0x2DD8
STATE_MAINTENANCE       equ 0x16148     ; on_updater_state_changed: its 22
STATE_CHANGED_END       equ 0x16197

download_state:
        sub     eax, 5                  ; the replaced instruction: 22?
        jz      STATE_MAINTENANCE
        mov     eax, [esi + UPDATER_STATE]
        cmp     eax, 8                  ; checking downloaded files
        jb      .done
        cmp     eax, 9                  ; downloading
        ja      .done
        mov     eax, [esi + LAUNCHER_STATE]
        sub     eax, 6                  ; up to date
        cmp     eax, 7 - 6              ; "Server maintenance..."
        ja      .done
        mov     dword [esi + LAUNCHER_STATE], 4
.done:  jmp     STATE_CHANGED_END

; The bar's window (the status bar, form+4E8h, its window at +4) at every
; refresh: shown while the updater downloads or installs (launcher state 4,
; updater state 8 checking downloaded files, 9 downloading, 16 installing:
; the states with a progress), hidden otherwise: while it checks (4), retries
; (5, 10), says its errors (1) or "Download complete" (12), before it
; answers, and in launcher states 6, 7 and 8. The original hid it only in
; set_status_texts for state 6's one line (0x1B4E6, now jumped over) and
; showed it nowhere: from the first 6 on, a download drew its texts without
; the bar. refresh_status' call of set_status_texts (0x16F67) comes here for
; each of its forms: edi the form, esi the launcher, set_status_texts' four
; arguments on the stack. Every register kept.
SET_STATUS_TEXTS        equ 0x1B48D
FORM_STATUS_BAR         equ 0x4E8
IAT_ShowWindow          equ 0x3B358

status_texts:
        pushad
        DELTA
        mov     eax, [ebx + OFFLINE_PHASE]
        test    eax, eax
        jnz     .offline
        mov     ecx, SW_HIDE
        cmp     dword [esi + LAUNCHER_STATE], 4
        jne     .show
        mov     eax, [esi + UPDATER_STATE]
        cmp     eax, 16                 ; installing
        je      .shown
        sub     eax, 8                  ; checking downloaded files
        cmp     eax, 9 - 8              ; downloading
        ja      .show
.shown: mov     ecx, SW_SHOWNA
        jmp     .show

; Draw the current phase and elapsed time into the download line. No
; percentage is known. Discard any old file count, speed and bar.
.offline:
        mov     edi, eax
        call    relay_language
        cmp     edi, SYNCING
        je      .label
        add     eax, RELAY_LANGUAGES
        cmp     edi, STARTING
        je      .label
        cmp     dword [ebx + BOTS_KIND], BOTS_PLAY
        je      .label
        add     eax, RELAY_LANGUAGES    ; it asks for the files, and starts nothing
.label: mov     eax, [ebx + offline_labels + eax*4]
        add     eax, ebx
        mov     [esp + 32 + 4], eax
        mov     eax, [esp + 32 + 8]
        mov     word [eax], 0
        mov     dword [esp + 32 + 16], 0
        mov     ecx, [esp + 32 + 12]
        mov     word [ecx], 0
        cmp     edi, SYNCING
        jb      .hide
        mov     eax, [ebx + OFFLINE_SECONDS]
        xor     edx, edx
        mov     edi, 60
        div     edi
        push    edx
        call    count_digits
        mov     word [ecx], ':'
        add     ecx, 2
        pop     eax
        cmp     eax, 10
        jae     .seconds
        mov     word [ecx], '0'
        add     ecx, 2
.seconds:
        call    count_digits
        mov     word [ecx], 0
.hide:  mov     edi, [esp]              ; pushad's form
        mov     ecx, SW_HIDE
.show:  push    ecx
        push    dword [edi + FORM_STATUS_BAR + 4]
        call    [ebx + IAT_ShowWindow]
        popad
        jmp     SET_STATUS_TEXTS

; A form made anew (a language picked, or restart_launcher's rebuild:
; launcher::on_message_processed, 0x14FED) gets PLAY as the form shown has
; it: on while its click callback is there (the updater's 14 set it, its 22
; took it off). The original gave it "launcher state 6", and the bots' data
; downloads in state 4 with PLAY on: a language picked then turned PLAY off
; until the download ended. In place of `cmp dword [ebx+2DD4h],6 / mov
; edi,[ebx+2DC8h] / sete al / movzx eax,al`, before set_play_button_active's
; `push eax`: ebx = the launcher -> edi = the new form, eax = 1 while the
; form shown has PLAY on, else 0. Every other register kept.
LAUNCHER_FORM_NEW       equ 0x2DC8

play_kept:
        mov     eax, [ebx + LAUNCHER_FORM]
        mov     edi, [ebx + LAUNCHER_FORM_NEW]
        cmp     dword [eax + PLAY_CALLBACK], 1
        sbb     eax, eax                ; -1 while PLAY is off
        inc     eax
        ret

        align   4, db 0
offline_slots:  dd 0xA4, 0xB0, 0xBC     ; CREATE ACCOUNT's: PLAY's PNGs 315, 316, 317

offline_labels: dd sync_en, sync_ru, sync_uk, sync_de, sync_pl
                dd start_en, start_ru, start_uk, start_de, start_pl
                dd get_en, get_ru, get_uk, get_de, get_pl
offline_tips:   dd bots_en, bots_ru, bots_uk, bots_de, bots_pl
sync_en:        dw __utf16__('Syncing offline rewards...'), 0
sync_ru:        dw __utf16__('Синхронизация наград...'), 0
sync_uk:        dw __utf16__('Синхронізація нагород...'), 0
sync_de:        dw __utf16__('Belohnungen synchronisieren...'), 0
sync_pl:        dw __utf16__('Synchronizacja nagród...'), 0
start_en:       dw __utf16__('Starting offline server...'), 0
start_ru:       dw __utf16__('Запуск офлайн-сервера...'), 0
start_uk:       dw __utf16__('Запуск офлайн-сервера...'), 0
start_de:       dw __utf16__('Offlineserver wird gestartet...'), 0
start_pl:       dw __utf16__('Uruchamianie serwera offline...'), 0
get_en:         dw __utf16__('Preparing the offline download...'), 0
get_ru:         dw __utf16__('Подготовка к скачиванию...'), 0
get_uk:         dw __utf16__('Підготовка до завантаження...'), 0
get_de:         dw __utf16__('Offline-Download wird vorbereitet...'), 0
get_pl:         dw __utf16__('Przygotowanie pobierania...'), 0
bots_en:        dw __utf16__('Bot matches without a connection. Needs a download'), 0
bots_ru:        dw __utf16__('Матчи с ботами без сети. Нужно скачать'), 0
bots_uk:        dw __utf16__('Матчі з ботами без мережі. Треба завантажити'), 0
bots_de:        dw __utf16__('Bot-Matches ohne Verbindung. Download nötig'), 0
bots_pl:        dw __utf16__('Mecze z botami bez sieci. Trzeba pobrać'), 0
bots_waiting:   dw __utf16__('...'), 0

        align   4, db 0
perf_rows:      dd perf_en, perf_ru, perf_uk, perf_de, perf_pl
perf_en:        dw __utf16__('Measure performance (sent to the server)'), 0
perf_ru:        dw __utf16__('Замерять производительность (отправляется на сервер)'), 0
perf_uk:        dw __utf16__('Вимірювати продуктивність (надсилається на сервер)'), 0
perf_de:        dw __utf16__('Leistung messen (wird an den Server gesendet)'), 0
perf_pl:        dw __utf16__('Mierz wydajność (wysyłane na serwer)'), 0
perf_key:       db 16, 'srp_perf_collect'

relay_langids:  dw 0x0409, 0x0419, 0x0422, 0x0407, 0x0415

; The texts, every language of the launcher's own (English for the others).
; Short: the row's in the panel left of the status line (x 200), the widest
; ("Релей: авто (увімк)") about 140 pixels from x 53.
        align   4, db 0
relay_labels:   dd lbl_en_auto, lbl_en_auto_off, lbl_en_auto_on, lbl_en_auto, lbl_en_on, lbl_en_off
                dd lbl_ru_auto, lbl_ru_auto_off, lbl_ru_auto_on, lbl_ru_auto, lbl_ru_on, lbl_ru_off
                dd lbl_ru_auto, lbl_uk_auto_off, lbl_uk_auto_on, lbl_ru_auto, lbl_uk_on, lbl_uk_off
                dd lbl_en_auto, lbl_de_auto_off, lbl_de_auto_on, lbl_en_auto, lbl_de_on, lbl_de_off
                dd lbl_en_auto, lbl_pl_auto_off, lbl_pl_auto_on, lbl_en_auto, lbl_pl_on, lbl_pl_off
relay_rows:     dd row_en_auto, row_en_on, row_en_off
                dd row_ru_auto, row_ru_on, row_ru_off
                dd row_uk_auto, row_uk_on, row_uk_off
                dd row_de_auto, row_de_on, row_de_off
                dd row_pl_auto, row_pl_on, row_pl_off
relay_tips:     dd tip_en, tip_ru, tip_uk, tip_de, tip_pl
restart_before: dd restart_en, restart_ru, restart_uk, restart_de, restart_pl
restart_after:  dd seconds_en, seconds_ru, seconds_ru, seconds_en, seconds_en
relay_now:      dd now_en_1, now_en_2, now_en_3, now_en_4, now_en_5, now_en_6
                dd now_ru_1, now_ru_2, now_ru_3, now_ru_4, now_ru_5, now_ru_6
                dd now_uk_1, now_uk_2, now_uk_3, now_uk_4, now_uk_5, now_uk_6
                dd now_de_1, now_de_2, now_de_3, now_de_4, now_de_5, now_de_6
                dd now_pl_1, now_pl_2, now_pl_3, now_pl_4, now_pl_5, now_pl_6

lbl_en_auto:     dw __utf16__('Relay: auto'), 0
lbl_en_auto_off: dw __utf16__('Relay: auto (off)'), 0
lbl_en_auto_on:  dw __utf16__('Relay: auto (on)'), 0
lbl_en_on:       dw __utf16__('Relay: on'), 0
lbl_en_off:      dw __utf16__('Relay: off'), 0
lbl_ru_auto:     dw __utf16__('Релей: авто'), 0
lbl_ru_auto_off: dw __utf16__('Релей: авто (выкл)'), 0
lbl_ru_auto_on:  dw __utf16__('Релей: авто (вкл)'), 0
lbl_ru_on:       dw __utf16__('Релей: вкл'), 0
lbl_ru_off:      dw __utf16__('Релей: выкл'), 0
lbl_uk_auto_off: dw __utf16__('Релей: авто (вимк)'), 0
lbl_uk_auto_on:  dw __utf16__('Релей: авто (увімк)'), 0
lbl_uk_on:       dw __utf16__('Релей: увімк'), 0
lbl_uk_off:      dw __utf16__('Релей: вимк'), 0
lbl_de_auto_off: dw __utf16__('Relay: auto (aus)'), 0
lbl_de_auto_on:  dw __utf16__('Relay: auto (an)'), 0
lbl_de_on:       dw __utf16__('Relay: an'), 0
lbl_de_off:      dw __utf16__('Relay: aus'), 0
lbl_pl_auto_off: dw __utf16__('Relay: auto (wył.)'), 0
lbl_pl_auto_on:  dw __utf16__('Relay: auto (wł.)'), 0
lbl_pl_on:       dw __utf16__('Relay: wł.'), 0
lbl_pl_off:      dw __utf16__('Relay: wył.'), 0

row_en_auto:    dw __utf16__('Auto: only when blocked'), 0
row_en_on:      dw __utf16__('On: always through the relay'), 0
row_en_off:     dw __utf16__('Off: never'), 0
row_ru_auto:    dw __utf16__('Авто: только при блокировке'), 0
row_ru_on:      dw __utf16__('Вкл: всегда через релей'), 0
row_ru_off:     dw __utf16__('Выкл: никогда'), 0
row_uk_auto:    dw __utf16__('Авто: лише при блокуванні'), 0
row_uk_on:      dw __utf16__('Увімк: завжди через релей'), 0
row_uk_off:     dw __utf16__('Вимк: ніколи'), 0
row_de_auto:    dw __utf16__('Auto: nur bei Sperre'), 0
row_de_on:      dw __utf16__('An: immer über das Relay'), 0
row_de_off:     dw __utf16__('Aus: nie'), 0
row_pl_auto:    dw __utf16__('Auto: tylko przy blokadzie'), 0
row_pl_on:      dw __utf16__('Wł.: zawsze przez relay'), 0
row_pl_off:     dw __utf16__('Wył.: nigdy'), 0

restart_en:     dw __utf16__('The server is restarting. Next try in '), 0
restart_ru:     dw __utf16__('Сервер перезапускается. Повтор через '), 0
restart_uk:     dw __utf16__('Сервер перезапускається. Повтор через '), 0
restart_de:     dw __utf16__('Der Server startet neu. Nächster Versuch in '), 0
restart_pl:     dw __utf16__('Serwer uruchamia się ponownie. Kolejna próba za '), 0
seconds_en:     dw __utf16__(' s.'), 0
seconds_ru:     dw __utf16__(' с.'), 0

tip_en: dw __utf16__(`The relay is a second server that forwards your game when your provider blocks ours.\r\nAuto: through the relay only when the direct way is blocked.\r\nOn: always through the relay (higher ping).\r\nOff: never.\r\nClick the gear to choose.\r\n\r\nNow: `), 0
tip_ru: dw __utf16__(`Релей — второй сервер: он передаёт вашу игру, когда провайдер блокирует наш.\r\nАвто: через релей, только если прямой путь заблокирован.\r\nВкл: всегда через релей (пинг выше).\r\nВыкл: никогда.\r\nНажмите на шестерёнку, чтобы выбрать.\r\n\r\nСейчас: `), 0
tip_uk: dw __utf16__(`Релей — другий сервер: він передає вашу гру, коли провайдер блокує наш.\r\nАвто: через релей, лише коли прямий шлях заблоковано.\r\nУвімк: завжди через релей (пінг вищий).\r\nВимк: ніколи.\r\nНатисніть на шестерню, щоб вибрати.\r\n\r\nЗараз: `), 0
tip_de: dw __utf16__(`Das Relay ist ein zweiter Server, der dein Spiel weiterleitet, wenn dein Anbieter unseren sperrt.\r\nAuto: über das Relay nur, wenn der direkte Weg gesperrt ist.\r\nAn: immer über das Relay (höherer Ping).\r\nAus: nie.\r\nKlicke auf das Zahnrad, um zu wählen.\r\n\r\nJetzt: `), 0
tip_pl: dw __utf16__(`Relay to drugi serwer, który przekazuje twoją grę, gdy dostawca blokuje nasz.\r\nAuto: przez relay tylko wtedy, gdy droga bezpośrednia jest zablokowana.\r\nWł.: zawsze przez relay (wyższy ping).\r\nWył.: nigdy.\r\nKliknij koło zębate, aby wybrać.\r\n\r\nTeraz: `), 0

now_en_1:       dw __utf16__('auto, checking...'), 0
now_en_2:       dw __utf16__('auto: direct.'), 0
now_en_3:       dw __utf16__('auto: through the relay (higher ping): direct did not answer.'), 0
now_en_4:       dw __utf16__('auto: the server does not answer.'), 0
now_en_5:       dw __utf16__('on: through the relay.'), 0
now_en_6:       dw __utf16__('off: direct.'), 0
now_ru_1:       dw __utf16__('авто, проверка...'), 0
now_ru_2:       dw __utf16__('авто: напрямую.'), 0
now_ru_3:       dw __utf16__('авто: через релей (пинг выше): напрямую ответа нет.'), 0
now_ru_4:       dw __utf16__('авто: сервер не отвечает.'), 0
now_ru_5:       dw __utf16__('вкл: через релей.'), 0
now_ru_6:       dw __utf16__('выкл: напрямую.'), 0
now_uk_1:       dw __utf16__('авто, перевірка...'), 0
now_uk_2:       dw __utf16__('авто: напряму.'), 0
now_uk_3:       dw __utf16__('авто: через релей (пінг вищий): напряму відповіді немає.'), 0
now_uk_4:       dw __utf16__('авто: сервер не відповідає.'), 0
now_uk_5:       dw __utf16__('увімк: через релей.'), 0
now_uk_6:       dw __utf16__('вимк: напряму.'), 0
now_de_1:       dw __utf16__('Auto, prüfe...'), 0
now_de_2:       dw __utf16__('Auto: direkt.'), 0
now_de_3:       dw __utf16__('Auto: über das Relay (höherer Ping): direkt keine Antwort.'), 0
now_de_4:       dw __utf16__('Auto: der Server antwortet nicht.'), 0
now_de_5:       dw __utf16__('An: über das Relay.'), 0
now_de_6:       dw __utf16__('Aus: direkt.'), 0
now_pl_1:       dw __utf16__('auto, sprawdzam...'), 0
now_pl_2:       dw __utf16__('auto: bezpośrednio.'), 0
now_pl_3:       dw __utf16__('auto: przez relay (wyższy ping): bezpośrednio brak odpowiedzi.'), 0
now_pl_4:       dw __utf16__('auto: serwer nie odpowiada.'), 0
now_pl_5:       dw __utf16__('wł.: przez relay.'), 0
now_pl_6:       dw __utf16__('wył.: bezpośrednio.'), 0

setting_key:    db 12, 'localization'
torrent_key:    db 22, 'enable_torrent_seeding'
on_text:        db 'on', 0
off_text:       db 'off', 0
        align   2, db 0
comctl32_wide:  dw __utf16__('comctl32.dll'), 0
tooltips_class: dw __utf16__('tooltips_class32'), 0
reset_name:     dw __utf16__('launcher_skhid.torrent_reset'), 0
folder_name:    dw __utf16__('\survarium'), 0
user_name:      dw __utf16__('\user'), 0
; the settings copy_settings takes from <Documents>\survarium; an empty name ends them
settings_names: dw __utf16__('user.cfg'), 0, __utf16__('launcher_skhid.route'), 0
                dw __utf16__('launcher_skhid.route_played'), 0, __utf16__('launcher_skhid.torrent_reset'), 0, 0
file_name:      dw __utf16__('\user.cfg'), 0
new_suffix:     dw __utf16__('.new'), 0
shell32_name:   db 'shell32.dll', 0
folder_path_name: db 'SHGetFolderPathW', 0
make_folder_name: db 'SHCreateDirectoryExW', 0
delete_name:    db 'DeleteFileW', 0
kernel32_name:  db 'kernel32.dll', 0
user32_name:    db 'user32.dll', 0
lcid_name:      db 'GetUserDefaultLCID', 0
move_name:      db 'MoveFileExW', 0
copy_name:      db 'CopyFileW', 0
create_name:    db 'CreatePopupMenu', 0
append_name:    db 'AppendMenuW', 0
track_name:     db 'TrackPopupMenu', 0
destroy_name:   db 'DestroyMenu', 0
show_name:      db 'ShowWindow', 0
parent_name:    db 'GetParent', 0
send_name:      db 'SendMessageW', 0
create_window_name: db 'CreateWindowExW', 0
destroy_window_name: db 'DestroyWindow', 0
load_library_name: db 'LoadLibraryW', 0
comctl32_name:  db 'comctl32.dll', 0
init_controls_name: db 'InitCommonControlsEx', 0

        align   2, db 0
%include "launcher_languages_026g.inc"

; The last bytes of the code: OFFLINE's command line after the updater's
; name, ASCII with a zero at its end (` offline <PLAY's game arguments>`),
; written by patch_launcher_026g.py (OFFLINE_TAIL_SIZE from the end).
OFFLINE_TAIL_SIZE       equ 192
offline_tail:
        times OFFLINE_TAIL_SIZE db 0
