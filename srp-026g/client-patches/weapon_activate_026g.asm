; Patch 408: a held weapon's activation for less work, the same state
; (rust/patches/src/weapon_activate.toml's two `code` hooks).
;
; Every world load activates each player's held weapon again
; (base_player::deserialize 0x2DB80D, weapon::activate 0x244610): the newest
; world every frame, and every rollback. Two parts of it are rewritten here,
; each leaving exactly the bytes the game's own function leaves; any input
; the rewrite does not cover goes to the game's function.
bits 32
extern engine_managed_release       ; (holder): intrusive_ptr<managed_resource>::release 0x11450
section .text

; hand_to_weapon_ik_solver::set_weapon_locators (0x392AE0, ret 8; [esp+4] the
; solver's two hands of 33Ch, [esp+8] the weapon's model instance). For each
; hand it asks the model for "<Hand>_idle", "_reload", "_reload_pivot" and
; "_lobby" (vtable +24h, render_model::get_locator 0x1585B0: the first of the
; model's locators of that name, its 64h-byte record copied), sixteen scans of
; every locator with a strcmp each. A hand without its idle locator is left as
; it is; a missing other one is the idle one; records 4..7 are asked again with
; the same names, so they are records 0..3. Here: one scan a hand, its first
; eight bytes compared first, the same records.
SKELETON_GET_LOCATOR equ 0x15A9C0   ; skeleton_render_model_instance: the model at +62B4h
STATIC_GET_LOCATOR   equ 0x16F5E0   ; static_render_model_instance: the model at +290h
MODEL_GET_LOCATOR    equ 0x1585B0   ; the model's vtable +28h
SET_LOCATORS_BODY    equ 0x392AE6   ; after sub esp,94h
RECORD               equ 64h        ; a locator's record: its name first
HAND                 equ 33Ch       ; a hand's eight records and the rest

global weapon_activate_locators
weapon_activate_locators:
    mov eax, [esp + 8]              ; the model instance
    mov ecx, [eax]
    mov ecx, [ecx + 24h]
    cmp ecx, SKELETON_GET_LOCATOR
    je .skeleton
    cmp ecx, STATIC_GET_LOCATOR
    jne .original
    mov eax, [eax + 290h]
    jmp .model
.skeleton:
    mov eax, [eax + 62B4h]
.model:                             ; EAX the render model
    mov ecx, [eax]
    cmp dword [ecx + 28h], MODEL_GET_LOCATOR
    jne .original
    movzx ecx, word [eax + 124h]
    imul ecx, ecx, RECORD
    add ecx, [eax + 120h]           ; the locators' end
    jc .original                    ; past the address space: the game's walk
    push ebx
    push ebp
    push esi
    push edi
    sub esp, 16                     ; the four locators found, 0 none
    mov ebp, [eax + 120h]           ; the locators
    mov ebx, ecx
    mov edx, hands
    mov edi, [esp + 36]             ; the hand's records
.hand:
    xor eax, eax
    mov [esp], eax
    mov [esp + 4], eax
    mov [esp + 8], eax
    mov [esp + 12], eax
    mov esi, ebp
.locator:
    cmp esi, ebx
    jae .scanned
    mov eax, [esi]
    cmp eax, [edx]                  ; "LeftHand" / "RightHan"
    jne .next
    mov eax, [esi + 4]
    cmp eax, [edx + 4]
    jne .next
    push edi
    xor ecx, ecx
.name:                              ; each name not found yet, with its NUL
    cmp dword [esp + 4 + ecx * 4], 0
    jne .name_next
    push esi
    push ecx
    mov edi, [edx + 8 + ecx * 8]
    mov ecx, [edx + 12 + ecx * 8]
    repe cmpsb
    pop ecx
    pop esi
    jne .name_next
    mov [esp + 4 + ecx * 4], esi
.name_next:
    inc ecx
    cmp ecx, 4
    jb .name
    pop edi
.next:
    add esi, RECORD
    jmp .locator
.scanned:
    mov esi, [esp]
    test esi, esi
    jz .hand_done                   ; no idle locator: the hand as it is
    push edi
    mov ecx, RECORD / 4
    rep movsd
    pop edi
    mov eax, 1
.other:                             ; records 1..3: found, or record 0
    mov esi, [esp + eax * 4]
    test esi, esi
    jnz .copy
    mov esi, edi
.copy:
    push edi
    imul ecx, eax, RECORD
    add edi, ecx
    mov ecx, RECORD / 4
    rep movsd
    pop edi
    inc eax
    cmp eax, 4
    jb .other
    mov esi, edi                    ; records 4..7: records 0..3
    push edi
    add edi, 4 * RECORD
    mov ecx, RECORD
    rep movsd
    pop edi
.hand_done:
    add edi, HAND
    add edx, HAND_NAMES
    cmp edx, hands_end
    jb .hand
    add esp, 16
    pop edi
    pop esi
    pop ebp
    pop ebx
    ret 8
.original:
    sub esp, 94h
    jmp SET_LOCATORS_BODY

; animation event channels' compact_callbacks (0x391E10, ret 4; [esp+4] the
; channels: +E108h the channel list, +E10Ch the buffer's cursor, +E110h what is
; left of it, +E116h the clean byte, +E118h the buffer of 0A00h bytes). An
; unsubscribe outside a dispatch calls it whenever its channel exists, as
; weapon::activate's (0x2447B1) at every activation, and a dispatch's end after
; an unsubscribe in it. The game's copies each channel (0Ch record, its name) and
; its enabled callbacks (38h records, +31h set) to the stack with alloca, a
; memcpy and a function copy each, destroys every callback of the buffer
; (0x391DB0: its resource released, +0 cleared), and copies them back from the
; buffer's start (a channel, its name to the next four bytes, its callbacks),
; leaving out the channels without one; the bytes it does not write keep what
; the buffer had there. Here the same writes: the buffer's used bytes copied to
; the stack once, the destruction's writes, then the records from the copy.
; A callback's resource keeps its count: the game's two references and two
; releases of a kept one cancel (one is always held), a disabled one's is
; released as the game's destruction does, in the same order. Only where every
; function is empty or trivially copied (bit 0 of its manager: the game copies
; its 24 bytes, nothing to destroy); otherwise, or with the cursor outside the
; buffer, the game's function.
CHANNELS_HEAD   equ 0E108h
CHANNELS_CURSOR equ 0E10Ch
CHANNELS_LEFT   equ 0E110h
CHANNELS_CLEAN  equ 0E116h
CHANNELS_BUFFER equ 0E118h
BUFFER_BYTES    equ 0A00h
CALLBACK        equ 38h
COMPACT_BODY    equ 0x391E16            ; after push ebp / mov ebp,esp / sub esp,20h

global weapon_activate_compact
weapon_activate_compact:
    push ebp
    push ebx
    push esi
    push edi
    mov ebx, [esp + 20]             ; the channels
    lea ebp, [ebx + CHANNELS_BUFFER]
    mov ecx, [ebx + CHANNELS_CURSOR]
    sub ecx, ebp                    ; the bytes used
    cmp ecx, BUFFER_BYTES
    ja .original
    test cl, 3
    jnz .original
    mov esi, [ebx + CHANNELS_HEAD]
.check_channel:
    test esi, esi
    jz .copy
    mov edi, [esi + 8]
.check_callback:
    test edi, edi
    jz .check_next
    mov eax, [edi]
    test eax, eax
    jz .check_link
    test al, 1
    jz .original                    ; a function the game clones through its manager
.check_link:
    mov edi, [edi + 28h]
    jmp .check_callback
.check_next:
    mov esi, [esi + 4]
    jmp .check_channel
.original:
    pop edi
    pop esi
    pop ebx
    pop ebp
    push ebp
    mov ebp, esp
    sub esp, 20h
    jmp COMPACT_BODY

.copy:                              ; ECX the bytes used
    mov byte [ebx + CHANNELS_CLEAN], 1
    sub esp, ecx
    push ecx                        ; [esp] the bytes used, the copy above
    mov esi, ebp
    lea edi, [esp + 4]
    shr ecx, 2
    rep movsd
    mov esi, [ebx + CHANNELS_HEAD]  ; the destruction, in the list's order
.destroy_channel:
    test esi, esi
    jz .destroyed
    mov edi, [esi + 8]
.destroy_callback:
    test edi, edi
    jz .destroy_next
    cmp byte [edi + 31h], 0
    jne .clear
    cmp dword [edi + 20h], 0
    je .clear
    lea eax, [edi + 20h]
    push eax
    call engine_managed_release
    add esp, 4
.clear:
    mov dword [edi], 0
    mov edi, [edi + 28h]
    jmp .destroy_callback
.destroy_next:
    mov esi, [esi + 4]
    jmp .destroy_channel

.destroyed:
    lea eax, [esp + 4]
    sub eax, ebp
    push eax                        ; [esp] an old record's copy is at its address + this
    push dword [ebx + CHANNELS_HEAD]; [esp] the old channel next
    lea eax, [ebx + CHANNELS_HEAD]
    push eax                        ; [esp] where the next channel is linked
    mov edi, ebp                    ; the cursor
.channel:
    mov esi, [esp + 4]
    test esi, esi
    jz .channels_done
    add esi, [esp + 8]
    mov eax, [esi + 4]
    mov [esp + 4], eax
    mov edx, [esi + 8]
.first:                             ; its first enabled callback; none: the channel goes
    test edx, edx
    jz .channel
    add edx, [esp + 8]
    cmp byte [edx + 31h], 0
    jne .keep
    mov edx, [edx + 28h]
    jmp .first
.keep:                              ; ESI the channel's copy, EDX its callback's
    mov eax, [esp]
    mov [eax], edi
    lea eax, [edi + 4]
    mov [esp], eax
    mov ecx, [esi]
    add ecx, [esp + 8]              ; the name's copy
    lea eax, [edi + 0Ch]
    mov [edi], eax
    lea esi, [edi + 8]              ; where its first callback is linked
    mov edi, eax
    push edx
.name:                              ; its bytes, four at a time while none is the NUL
    mov eax, [ecx]
    mov edx, eax
    not edx
    sub eax, 01010101h
    and edx, eax
    test edx, 80808080h
    jnz .name_end
    mov eax, [ecx]
    mov [edi], eax
    add ecx, 4
    add edi, 4
    jmp .name
.name_end:                          ; then to the NUL; the rest of the four bytes kept
    mov al, [ecx]
    mov [edi], al
    inc ecx
    inc edi
    test al, al
    jnz .name_end
    pop edx
    add edi, 3
    and edi, ~3
.callback:
    mov [esi], edi
    mov eax, [edx]
    mov [edi], eax
    test eax, eax
    jz .fields                      ; an empty function: its bytes kept
    mov eax, [edx + 8]
    mov [edi + 8], eax
    mov eax, [edx + 0Ch]
    mov [edi + 0Ch], eax
    mov eax, [edx + 10h]
    mov [edi + 10h], eax
    mov eax, [edx + 14h]
    mov [edi + 14h], eax
    mov eax, [edx + 18h]
    mov [edi + 18h], eax
    mov eax, [edx + 1Ch]
    mov [edi + 1Ch], eax
.fields:
    mov eax, [edx + 20h]
    mov [edi + 20h], eax
    mov eax, [edx + 24h]
    mov [edi + 24h], eax
    mov eax, [edx + 2Ch]
    mov [edi + 2Ch], eax
    mov al, [edx + 30h]
    mov [edi + 30h], al
    mov byte [edi + 31h], 1
    lea esi, [edi + 28h]
    add edi, CALLBACK
.later:
    mov edx, [edx + 28h]
    test edx, edx
    jz .callbacks_done
    add edx, [esp + 8]
    cmp byte [edx + 31h], 0
    je .later
    jmp .callback
.callbacks_done:
    mov dword [esi], 0
    jmp .channel
.channels_done:
    mov eax, [esp]
    mov dword [eax], 0
    mov [ebx + CHANNELS_CURSOR], edi
    sub edi, ebp
    mov eax, BUFFER_BYTES
    sub eax, edi
    mov [ebx + CHANNELS_LEFT], eax
    add esp, 12
    pop ecx
    add esp, ecx
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 4

section .rodata
align 4
; Each hand: its names' first eight bytes, then each name and its bytes with
; the NUL (the game's "%s_idle", "%s_reload", "%s_reload_pivot", "%s_lobby" of
; "LeftHand" and "RightHand", 0xA23544.., 0xA21108, 0xA210FC).
hands:
    db "LeftHand"
    dd left_idle, 14, left_reload, 16, left_pivot, 22, left_lobby, 15
HAND_NAMES equ $ - hands
    db "RightHan"
    dd right_idle, 15, right_reload, 17, right_pivot, 23, right_lobby, 16
hands_end:
left_idle:   db "LeftHand_idle", 0
left_reload: db "LeftHand_reload", 0
left_pivot:  db "LeftHand_reload_pivot", 0
left_lobby:  db "LeftHand_lobby", 0
right_idle:   db "RightHand_idle", 0
right_reload: db "RightHand_reload", 0
right_pivot:  db "RightHand_reload_pivot", 0
right_lobby:  db "RightHand_lobby", 0
