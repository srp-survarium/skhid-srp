; Patch 408. Weapon locator lookups during activation at world load.
; Patch 561 now owns animation subscriptions, including compaction.
bits 32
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
