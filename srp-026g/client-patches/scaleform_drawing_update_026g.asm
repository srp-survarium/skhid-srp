; A Scaleform movie's walk of its drawings holds each one while it updates it
; and until it has read the next one's address.
bits 32
section .text
extern engine_drawing_context_update
extern engine_ref_count_nts_release

; %1 the drawing, in the loop's own register; %2 the loop's head.
%macro held_update 2
    inc dword [%1 + 4]                 ; its reference count, not shared by threads
    mov ecx, %1
    call engine_drawing_context_update
    mov ecx, %1
    mov %1, [%1 + 0xC]                 ; the next, read while this one is linked
    call engine_ref_count_nts_release
    jmp %2
%endmacro

global scaleform_drawing_update_advance
scaleform_drawing_update_advance:
    held_update edi, 0x51FE23

global scaleform_drawing_update_all
scaleform_drawing_update_all:
    held_update esi, 0x512690
