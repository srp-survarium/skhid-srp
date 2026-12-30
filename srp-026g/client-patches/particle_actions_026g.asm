; Patch 406: prepare the two ordered batches of particle actions once per
; emitter tick. The emitter list and the actions' vtables live from system
; creation to destruction (0x363D22, 0x372AE7). Visibility is read at each
; call. All scratch belongs to this invocation, including during nested ticks.
;
; The tick's locals are ESP-relative, its arguments EBP-relative and its
; epilogue restores ESP from EBP. Extend its frame by D0h, a multiple of
; 16, past the last local. No changes to the original offsets, to call
; alignment or to the saved registers (check_particle_actions_026g.py).
; Two arrays of {action, method} pairs, with the pointer past each.
; Overflow leaves both ends null and takes the original walks.
bits 32
section .text

%define NO_UPDATE 0x31AD50      ; ret 0Ch
%define BILLBOARD 0x3689F0      ; no work without sub-UVs
%define PARTICLES 0x35F161
%define READY 0x36070E
%define COUNT 12                ; up to nine actions in the installed effects
%define UPDATES    0x2D0        ; ESP after the original pushes to aligned EBP
%define LIGHTS     (UPDATES + COUNT*8)
%define LIGHTS_END (LIGHTS + COUNT*8)
%define UPDATE_END 0x0C         ; unused frame word, patch 406's
%define EXTENDED   (LIGHTS_END + 16 - 12)  ; includes room for LIGHTS_END, excludes three pushes

global particle_actions_frame
particle_actions_frame:         ; the jump from 0x35EEB6
    sub esp, EXTENDED
    jmp 0x35EEBC

global particle_actions_scan
particle_actions_scan:          ; the jump from 0x35F15B, EBX the instance
    mov edi, [ebx + 0x19C]
    test edi, edi
    jz PARTICLES                ; no particles, no work
    mov eax, [ebx + 0x1E8]
    mov eax, [eax + 0x128]
    lea edi, [esp + UPDATES]
    lea ecx, [esp + LIGHTS]
    push esi
    test eax, eax
    jz .scanned
.action:
    mov edx, [eax]
    mov esi, [edx + 0x10]
    cmp esi, NO_UPDATE
    je .second
    ; UseSubUV is part of the loaded template. This method returns at
    ; 0x368C5F without reading the particle when the flag is zero.
    cmp esi, BILLBOARD
    jne .keep
    cmp byte [eax + 0xD0], 0
    je .second
.keep:
    lea edx, [esp + LIGHTS + 4]
    cmp edi, edx
    je .overflow
    mov [edi], eax
    mov [edi + 4], esi
    add edi, 8
    mov edx, [eax]
.second:
    mov esi, [edx + 0x14]
    cmp esi, NO_UPDATE
    je .next
    lea edx, [esp + LIGHTS_END + 4]
    cmp ecx, edx
    je .overflow
    mov [ecx], eax
    mov [ecx + 4], esi
    add ecx, 8
.next:
    mov eax, [eax + 8]
    test eax, eax
    jnz .action
    jmp .scanned
.overflow:
    xor edi, edi
    xor ecx, ecx
.scanned:
    pop esi
    mov [esp + UPDATE_END], edi
    mov [esp + LIGHTS_END], ecx
    mov edi, [ebx + 0x19C]
    jmp PARTICLES

; Even if a callback alters an action's visibility we call the same updates
; in the same order. XMM5 is the delta on entry and after each call, and
; the argument still goes through the x87. The native iterator ends at 0.
%macro BATCH 2                 ; first, end
    lea eax, [esp + %1]
    cmp eax, [esp + %2]
    ja .native                  ; an overflow left both ends null
    je %%done
%if %1 == LIGHTS
    mov [esp + 0x10], esi
%endif
    mov esi, eax
%%action:
    mov ecx, [esi]
    add esi, 8
    cmp byte [ecx + 0x10], 0
    je %%next
    fld dword [ebp + 8]
    push ecx
    fstp dword [esp]
    push edi
    push ebx
    call [esi - 4]
    movss xmm5, [ebp + 8]
%%next:
    cmp esi, [esp + %2]
    jne %%action
%if %1 == LIGHTS
    mov esi, [esp + 0x10]
%else
    lea esi, [edi + 0x2C]        ; the position, as at 0x35F1AD
%endif
%%done:
    xor eax, eax
    mov [esp + 0x10], eax
%endmacro

global particle_actions_ready
particle_actions_ready:         ; the jump from 0x3606C5, after the bounds
    BATCH LIGHTS, LIGHTS_END
    jmp READY
.native:
    mov eax, [ebx + 0x1E8]
    jmp 0x3606CB

; Particle integration (0x35F200..0x35F371). Three components in SSE lanes,
; repeating z so even a NaN or infinity adds no new exception. The loads
; include the next word within the particle or matrix, stores only xyz.
; The untransformed x uses position + step, y/z use step + position. Keep
; that order for NaN payloads, and keep the two multiplies of rotation.
%macro xyz 2
    movups %1, %2
    shufps %1, %1, 0xA4
%endmacro

global particle_actions_update
particle_actions_update:        ; the jump from 0x35F1BE
    BATCH UPDATES, UPDATE_END
    ; ESI the local position, XMM5 the delta
    movaps xmm4, xmm5
    shufps xmm4, xmm4, 0
    cmp byte [ebx + 0x231], 0
    je .plain
    cmp byte [ebx + 9], 0
    je .plain
    xyz xmm0, [esp + 0x20]
    xyz xmm1, [esp + 0x30]
    xyz xmm2, [esp + 0x40]
    ; Actions can write single components. Don't read across those
    ; stores with one wide load.
    movss xmm3, [edi + 0x50]
    movss xmm6, [edi + 0x54]
    shufps xmm3, xmm3, 0
    mulps xmm0, xmm3
    movss xmm3, [edi + 0x58]
    shufps xmm6, xmm6, 0
    mulps xmm1, xmm6
    addps xmm0, xmm1
    shufps xmm3, xmm3, 0
    mulps xmm2, xmm3
    addps xmm0, xmm2
    mulps xmm0, xmm4
    xyz xmm1, [esi]
    addps xmm0, xmm1
    movq [esi], xmm0
    movhlps xmm0, xmm0
    movss [esi + 8], xmm0
    jmp .turn
.plain:
    movss xmm0, [edi + 0x50]
    movss xmm2, [edi + 0x54]
    movss xmm3, [edi + 0x58]
    mulss xmm0, xmm5
    mulss xmm2, xmm5
    mulss xmm3, xmm5
    movss xmm1, [esi]
    addss xmm1, xmm0
    addss xmm2, [esi + 4]
    addss xmm3, [esi + 8]
    unpcklps xmm1, xmm2
    movq [esi], xmm1
    movss [esi + 8], xmm3
.turn:
    movq xmm0, [edi + 0x138]     ; match the stores at 0x35F180 and 0x35F1A4
    movss xmm1, [edi + 0x140]
    movlhps xmm0, xmm1
    shufps xmm0, xmm0, 0xA4
    mulps xmm0, xmm4
    movss xmm1, [0x9C7290]
    shufps xmm1, xmm1, 0
    mulps xmm0, xmm1
    xyz xmm1, [edi + 0x12C]
    addps xmm1, xmm0
    movq [edi + 0x12C], xmm1
    movhlps xmm1, xmm1
    movss [edi + 0x134], xmm1
    jmp 0x35F371
; An overfull list keeps the game's first walk and scalar integration.
.native:
    mov ecx, [ebx + 0x1E8]
    jmp 0x35F1C4

; From local to render coordinates. All three axes use the same sum,
; ((row0 * x + z * row2) + y * row1) + translation. This order differs
; from velocity's above. Inputs XMM2 x, XMM4 y, XMM3 z, output XMM1 xyz.
%macro transform 0
    xyz xmm1, [esp + 0x20]
    shufps xmm2, xmm2, 0
    mulps xmm1, xmm2
    xyz xmm2, [esp + 0x40]
    shufps xmm3, xmm3, 0
    mulps xmm3, xmm2
    xyz xmm2, [esp + 0x30]
    shufps xmm4, xmm4, 0
    mulps xmm4, xmm2
    addps xmm1, xmm3
    xyz xmm2, [esp + 0x50]
    addps xmm1, xmm4
    addps xmm1, xmm2
%endmacro

global particle_actions_previous
particle_actions_previous:      ; 0x35FCC8, after following a bone if needed
    movss xmm2, [esp + 0x64]
    movss xmm4, [esp + 0x68]
    movss xmm3, [esp + 0x6C]
    transform
    movq [esp + 0x150], xmm1
    movq xmm0, xmm1
    movhlps xmm1, xmm1
    movss [esp + 0x158], xmm1
    movd edx, xmm1
    movss xmm2, [edi + 0x70]    ; keep the native direction test
    movss xmm1, [edi + 0x6C]
    jmp 0x35FD87

global particle_actions_current
particle_actions_current:       ; 0x35FED1, both sides of the direction test
    transform
    movq [esp + 0x168], xmm1
    movhlps xmm1, xmm1
    movss [esp + 0x170], xmm1
    movss xmm5, [ebp + 8]
    movss xmm6, [esp + 0x34]    ; used in the gravity path from 0x35FFCB
    movss xmm7, [esp + 0x40]
    jmp 0x35FF71
