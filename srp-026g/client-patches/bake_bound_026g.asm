; gbuffer.bake_coordinates, after the material and its overrides. EDX is
; the live surface and EDI the backend. Carry requests the Rust handler.
; The generated entry preserves EFLAGS and replays the original span.
bits 32
section .text
extern SRP_BAKE_COORDINATES
global bake_coordinates_needed
bake_coordinates_needed:
    push eax
    push ecx
    mov eax, [SRP_BAKE_COORDINATES]
    test eax, eax
    jz .skip                         ; no host, no counter increment
    test edx, edx
    jz .rust
    test edi, edi
    jz .rust

    ; set_ps_constant reads the stamp from the global backend. Keep the
    ; original path if the draw has a different backend.
    cmp edi, [0x2260490]
    jne .rust
    mov ecx, [eax+0x28]
    cmp ecx, [edi+0x2a3c]
    jne .unbound
    cmp word [eax+0x14], 0xffff
    jne .rust                        ; every bound draw writes its own buffer

.unbound:
    ; Preserve the pose clock even when this program ignores the result.
    ; Drawn::of_surface tests both foreground bytes.
    cmp byte [edx+0x63], 0
    jne .rust
    mov eax, [edx+0x3c]
    test eax, eax
    jz .world
    cmp byte [eax+0x114], 0
    jne .rust
.world:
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
