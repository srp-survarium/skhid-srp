; gbuffer.bake_coordinates, after the material and its overrides. EDX is
; the live surface and EDI the backend. Carry requests the Rust handler.
; The generated entry preserves EFLAGS and replays the original span.
bits 32
section .text
%include "first_person_026g.inc"
extern SRP_BAKE_COORDINATES
global bake_coordinates_needed
bake_coordinates_needed:
    push eax
    push ecx
    mov eax, [SRP_BAKE_COORDINATES]
    test eax, eax
    jz .skip                         ; no host, no counter increment

    ; Bound as set_ps_constant 0x132A90 tests it: the host's stamp is the
    ; global backend's and the host has a slot.
    mov ecx, [0x2260490]
    mov ecx, [ecx+0x2a3c]
    cmp ecx, [eax+0x28]
    jne .unbound
    cmp word [eax+0x14], 0xffff
    jne .rust                        ; every bound draw writes its own buffer

.unbound:
    ; Preserve the pose clock even when this program ignores the result.
    JUMP_IF_FIRST_PERSON edx, eax, .rust
    inc dword [edi+0x29c0]           ; sole effect of 0x132A90 when unbound
.skip:
    pop ecx
    pop eax
    clc
    ret
.rust:
    pop ecx
    pop eax
    stc
    ret
