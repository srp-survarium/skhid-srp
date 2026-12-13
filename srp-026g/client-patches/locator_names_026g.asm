; Patch 226: the IK solver's locator names without vsnprintf
; (rust/patches/src/locator_names.toml's `code` hook).
;
; fixed_string<32>::createf (0x20B410; EAX the string made, [esp+4] the
; format, [esp+8] its one argument, cdecl; called only by
; hand_to_weapon_ik_solver::set_weapon_locators 0x392AE0, sixteen times a
; weapon's activation, every restore of a world: "%s_idle", "%s_reload",
; "%s_reload_pivot" and "%s_lobby" of "LeftHand" and "RightHand") sets the
; string empty ({+0 begin, +4 end, +8 the capacity's end, +0Ch 32 bytes})
; and appends the format through appendf_va_list (0xE45D0): _vsnprintf_s
; into 32 bytes of the stack, the bytes copied at the end, a NUL after them.
;
; For a format "%s" and text with no '%' in it, a non-null argument and at
; most 31 bytes in all, the output is the argument's bytes then the text's:
; written here so, the same bytes, begin, end and capacity, EAX the string.
; Any other call goes to the original, its first instructions here.
bits 32
section .text

CREATEF_BODY equ 0x20B416           ; after push edi / mov edi,eax / lea eax,[edi+0Ch]
CAPACITY     equ 32

global locator_names_createf
locator_names_createf:              ; the jump from 0x20B410: EAX the string, [esp+4] the format, [esp+8] the argument
    push esi
    push edi
    mov edx, [esp + 12]             ; the format
    cmp word [edx], '%s'
    jne .original
    mov esi, [esp + 16]             ; the argument
    test esi, esi
    jz .original
    xor ecx, ecx                    ; the bytes: the argument's ...
.argument_length:
    cmp byte [esi + ecx], 0
    je .text_length
    inc ecx
    cmp ecx, CAPACITY
    jae .original
    jmp .argument_length
.text_length:
    lea edi, [edx + 2]              ; ... then the text's, none of them '%'
.text_byte:
    mov dl, [edi]
    test dl, dl
    jz .measured
    cmp dl, '%'
    je .original
    inc ecx
    cmp ecx, CAPACITY
    jae .original
    inc edi
    jmp .text_byte
.measured:                          ; ECX at most 31
    lea edi, [eax + 0Ch]
    mov [eax], edi
    lea edx, [edi + CAPACITY]
    mov [eax + 8], edx
.copy_argument:
    mov dl, [esi]
    test dl, dl
    jz .copy_text
    mov [edi], dl
    inc esi
    inc edi
    jmp .copy_argument
.copy_text:
    mov esi, [esp + 12]
    add esi, 2
.text_copy:
    mov dl, [esi]
    mov [edi], dl                   ; its NUL too
    inc esi
    inc edi
    test dl, dl
    jnz .text_copy
    dec edi
    mov [eax + 4], edi              ; the end: at the NUL
    pop edi
    pop esi
    ret
.original:
    pop edi
    pop esi
    push edi
    mov edi, eax
    lea eax, [edi + 0Ch]
    jmp CREATEF_BODY
