; The lobby's link callback starts the updater for two links only: "Watch
; replay" from the lobby's History (build 2777, patch revision 14,
; client_patch.md section 3.27), which fetches the replay and starts a second
; game to play it, and the shooting range, which fetches the range's setup and
; starts the local host. One entry, at the start: the hook's target, taken
; from the link by its symbol (REPLAY_LINK_HOOKS). In the arena since the
; range's shape: the first page of `.srp`, where it was (+220h), had 8 bytes
; left after it.
BITS 32
section .text
global replay_link

; The Flash callback video_tutorial_link_clicked (0x28CDA0, thiscall, one
; argument, `ret 4`, returns al = 1) gets the lobby client in eax through
; its owner's vtable+3Ch and then opened the client's link buffer (+1E6144h,
; filled as UTF-8 with a zero at its end by the server's 9E, 0x271426) with
; ShellExecuteA, whatever it held. The jump replaces `push 1 / push 0 /
; push 0` at 0x28CDB6; at that point [esp] is the handler's saved esi.
;
; Here the link is only read. Exactly one of
;   `replay ` + 8 + ` ` + 32 + ` ` + 64 lower-case hex digits + ` ` + 1 to 10
;   decimal digits, and its zero;
;   `range ` + 32 lower-case hex digits, and its zero
; starts <folder of this exe>\updater_skhid.exe with the link as its
; arguments and that folder as its working folder, the command line
; `updater_skhid.exe <link>` (CreateProcessW: no shell, no file association,
; no zone prompt). The program is always that fixed name; the link is never
; a program, a path or a URL. Anything else does nothing. The original's
; enable_element(videoTutorial) is not called.

PATH_UNITS  equ 0x208                   ; 520 UTF-16 units for a path
APP         equ 0                       ; the updater's path
FOLDER      equ APP + PATH_UNITS * 2    ; its folder, with its backslash
COMMAND     equ FOLDER + PATH_UNITS * 2 ; updater_skhid.exe <link>
COMMAND_UNITS equ PATH_UNITS + 0x100
STARTUP     equ COMMAND + COMMAND_UNITS * 2   ; STARTUPINFOW, 44h bytes
PROCESS     equ STARTUP + 0x44          ; PROCESS_INFORMATION, 10h bytes
FRAME       equ PROCESS + 0x10          ; under one page: no probe needed
NAME_UNITS  equ 18                      ; "updater_skhid.exe" and its zero
HEX_RUN     equ 0x80                    ; in a pattern: 80h + n = n hex digits
TEXT_END    equ HEX_RUN                 ; 80h alone: the link's zero here
LINK        equ 0x1e6144                ; the link buffer in the lobby client

; The game's imports (kernel32), read through their IAT slots.
GetModuleHandleA    equ 0x87003c
CloseHandle         equ 0x870040
GetModuleFileNameW  equ 0x870074
GetProcAddress      equ 0x870084

replay_link:
    pushad
    lea esi, [eax+LINK]                 ; the link
    mov edi, replay_pattern
.fixed:
    movzx eax, byte [edi]
    inc edi
    test al, al
    jz .size
    js .run
    cmp [esi], al                       ; a literal: a zero matches none
    jne .next
    inc esi
    jmp .fixed
.run:
    and eax, 0x7f
    jz .end
    xchg ecx, eax                       ; n hex digits
.hex:
    movzx edx, byte [esi]               ; a zero matches nothing: never read past it
    lea eax, [edx-0x30]                 ; 0..9
    cmp eax, 9
    jbe .hex_next
    sub edx, 0x61                       ; a..f
    cmp edx, 5
    ja .next
.hex_next:
    inc esi
    loop .hex
    jmp .fixed
.end:
    cmp byte [esi], 0                   ; the link ends here
    je .start
    jmp .next
.size:
    xor ecx, ecx
.digit:
    movzx edx, byte [esi+ecx]
    test edx, edx
    jz .digits_end
    sub edx, 0x30
    cmp edx, 9
    ja .next
    inc ecx
    cmp ecx, 10
    ja .next
    jmp .digit
.digits_end:
    test ecx, ecx
    jnz .start
; This shape does not match: the range's from the link's start, after the
; replay's; after the range's, nothing. edi is in the replay's pattern, or
; just past its zero (the range's first byte), until the range's first byte
; is read.
.next:
    cmp edi, range_pattern
    ja .ignore
    mov edi, range_pattern
    mov esi, [esp+28]                   ; pushad's eax: the lobby client
    add esi, LINK
    jmp .fixed

.start:
    mov esi, [esp+28]                   ; pushad's eax: the lobby client
    add esi, LINK                       ; the link again, checked
    sub esp, FRAME
    mov ebx, esp
    cld
    push PATH_UNITS
    push ebx
    push 0
    call [GetModuleFileNameW]           ; this exe's full path
    lea ecx, [eax-1]
    cmp ecx, PATH_UNITS - 1
    jae .free                           ; none, or cut short
    inc ecx
.back:
    dec ecx
    js .free                            ; no folder
    cmp word [ebx+ecx*2], 0x5c
    jne .back
    inc ecx                             ; the folder's units, its backslash too
    lea eax, [ecx+NAME_UNITS]
    cmp eax, PATH_UNITS
    ja .free
    push esi
    mov esi, ebx
    lea edi, [ebx+FOLDER]
    push ecx
    rep movsw
    mov word [edi], 0                   ; FOLDER = the folder
    pop ecx
    lea edi, [ebx+ecx*2]
    mov esi, updater_name
    mov ecx, NAME_UNITS
    rep movsw                           ; APP = the folder + updater_skhid.exe
    lea edi, [ebx+COMMAND]              ; the program's name, a space (the
    mov esi, updater_name               ; updater reads no first argument)
    mov cl, NAME_UNITS - 1
    rep movsw
    push 0x20
    pop eax
    stosw
    pop esi
.link:
    movzx eax, byte [esi]               ; checked ASCII: one unit each
    inc esi
    stosw
    test eax, eax
    jnz .link                           ; the zero too

    push kernel32_name
    call [GetModuleHandleA]
    test eax, eax
    jz .free
    push create_process_name
    push eax
    call [GetProcAddress]               ; CreateProcessW (the game imports the A form only)
    test eax, eax
    jz .free
    mov edx, eax
    lea edi, [ebx+STARTUP]
    xor eax, eax
    mov ecx, (0x44 + 0x10) / 4
    rep stosd
    mov byte [edi-0x54], 0x44           ; STARTUPINFOW's cb
    lea ecx, [ebx+PROCESS]
    push ecx
    lea ecx, [ebx+STARTUP]
    push ecx
    lea ecx, [ebx+FOLDER]
    push ecx                            ; working folder
    push eax                            ; this environment
    push eax                            ; no flags
    push eax                            ; no handle inherited
    push eax
    push eax
    lea ecx, [ebx+COMMAND]
    push ecx
    push ebx                            ; the program: APP, no search
    call edx
    test eax, eax
    jz .free
    push dword [ebx+PROCESS+4]          ; hThread
    call [CloseHandle]
    push dword [ebx+PROCESS]            ; hProcess
    call [CloseHandle]
.free:
    add esp, FRAME
.ignore:
    popad
    mov al, 1                           ; what the original returns
    pop esi
    ret 4

section .rodata
; The links' forms (a byte HEX_RUN + n is n lower-case hex digits, TEXT_END
; the link's zero, any other a literal). The replay's: "replay ", 8 hex,
; " ", 32 hex, " ", 64 hex, " ", then its zero: the size's 1 to 10 digits
; and the link's zero follow. The range's, right after it (.next counts on
; that): "range ", 32 hex, the link's zero.
replay_pattern:
    db "replay ", HEX_RUN + 8, " ", HEX_RUN + 32, " ", HEX_RUN + 64, " ", 0
range_pattern:
    db "range ", HEX_RUN + 32, TEXT_END
updater_name:
    dw __utf16__("updater_skhid.exe"), 0
kernel32_name:
    db "kernel32.dll", 0
create_process_name:
    db "CreateProcessW", 0
