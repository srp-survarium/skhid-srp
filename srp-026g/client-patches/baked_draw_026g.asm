; gbuffer.draw, before a surface's render_indexed. EDX is the surface
; instance. While a map's baked surface is drawn, the pixel shader's buffer
; slot 126 holds the window of the map's triangle records that belongs to
; the drawn surface, or nothing (baked_ao.rs, vostok/baked_surface.rs).
;
; SRP_BAKED_DRAW's first dword is the draws' table, 0 while no baked
; surface is drawn:
;   +0   the render device's immediate context (ID3D11DeviceContext)
;   +4   the view bound at slot 126 now (0 none)
;   +8   the entries, 8 bytes each: the surface instance's address, its view
; A surface instance has two entries it may be in, its slot's and the next
; (the table ends with one more entry than slots). One found: its view is
; bound unless it is the bound one. None: carry asks the Rust handler, which
; finds the surface's window, keeps it in the table and binds it.
; The generated entry preserves EFLAGS and replays the original span.
bits 32
section .text
extern SRP_BAKED_DRAW
global baked_draw_bound

SLOT_BITS equ 14
DRAWS_CONTEXT equ 0
DRAWS_BOUND equ 4
DRAWS_ENTRIES equ 8
; ID3D11DeviceContext::PSSetShaderResources
PS_SET_SHADER_RESOURCES equ 0x20
BUFFER_SLOT equ 126

baked_draw_bound:
    push eax
    push ecx
    mov eax, [SRP_BAKED_DRAW]
    test eax, eax
    jz .done
    mov ecx, edx
    imul ecx, ecx, 0x9E3779B1
    shr ecx, 32 - SLOT_BITS
    lea ecx, [eax + ecx*8 + DRAWS_ENTRIES]
    cmp [ecx], edx
    je .found
    add ecx, 8
    cmp [ecx], edx
    jne .rust
.found:
    mov ecx, [ecx + 4]
    cmp ecx, [eax + DRAWS_BOUND]
    je .done
    mov [eax + DRAWS_BOUND], ecx
    ; PSSetShaderResources(context, 126, 1, &bound): stdcall, the callee takes
    ; its four arguments off; EAX, ECX and EDX are its to use.
    push edx
    lea ecx, [eax + DRAWS_BOUND]
    push ecx
    push 1
    push BUFFER_SLOT
    mov eax, [eax + DRAWS_CONTEXT]
    push eax
    mov eax, [eax]
    call [eax + PS_SET_SHADER_RESOURCES]
    pop edx
.done:
    pop ecx
    pop eax
    clc
    ret
.rust:
    pop ecx
    pop eax
    stc
    ret
