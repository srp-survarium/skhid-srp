; Patch 406: the particle actions' empty updates not called
; (rust/patches/src/particle_actions.toml's three `code` hooks).
;
; particle_emitter_instance::tick (0x35EEB0) walks its emitter's action list
; ([[instance+1E8h]+128h], the next at +8, visible when the byte +10h is not
; 0) twice for every live particle: each visible action's update (vtable
; +10h, 0x35F1D2..0x35F1FE), and after the particle is moved, each one's
; second update (+14h, 0x3606E0..0x36070C). A call pushes the time delta
; through the x87 ([ebp+8]), the particle (EDI) and the instance (EBX), and
; reloads XMM5 (the delta) from [ebp+8] after it. Slot +10h is the shared
; `ret 0Ch` (0x31AD50) in 19 of the 35 action classes, slot +14h in 34 (all
; but particle_action_light's); patch 297's turbulence copy keeps the
; class's +14h.
;
; Here a call to 0x31AD50 is not made, every other call is made as the
; game makes it, in the same order, and the walk leaves EAX, ECX, EDX and
; [esp+10h] as the game's would (0x31AD50 changes no register). XMM5 is the
; delta on every way into both walks (the game's own walks rely on it when
; they make no call); [ebp+8] is not written in the tick.
;
; The second walk is not made at all in a tick whose list holds no action
; with another +14h: particle_actions_scan looks once a tick, before the
; particle loop, and keeps the answer in [esp+0Ch], the one dword of the
; tick's frame no instruction of the tick touches (and below every local
; it hands a callee). The lists and the actions' vtables are written only
; while a particle system is made, never during a tick. A walk not made
; leaves EAX and [esp+10h] 0 as the game's does; ECX and EDX are written
; before they are read past it. check_particle_actions_026g.py shows each
; of these on the exe and runs the stock and the patched tick on made-up
; emitters.
bits 32
section .text

%define NO_UPDATE 0x31AD50      ; ret 0Ch
%define PARTICLES 0x35F161      ; test edi,edi: the particle loop's start
%define UPDATED 0x35F200        ; past the first walk
%define READY 0x36070E          ; past the second walk

; One walk: each visible action's update at `slot`, but 0x31AD50's.
%macro WALK 2                   ; slot, the tick past the walk
    mov ecx, [ebx + 0x1E8]
    mov eax, [ecx + 0x128]
    mov [esp + 0x10], eax
    test eax, eax
    jz %%done
%%action:
    cmp byte [eax + 0x10], 0
    je %%next
    mov ecx, eax
    mov edx, [ecx]
    mov eax, [edx + %1]
    cmp eax, NO_UPDATE
    je %%made
    fld dword [ebp + 8]
    push ecx
    fstp dword [esp]
    push edi
    push ebx
    call eax
    movss xmm5, [ebp + 8]
%%made:
    mov eax, [esp + 0x10]
%%next:
    mov eax, [eax + 8]
    mov [esp + 0x10], eax
    test eax, eax
    jnz %%action
%%done:
    jmp %2
%endmacro

global particle_actions_scan
particle_actions_scan:          ; the jump from 0x35F15B, once a tick: EBX the instance
    mov dword [esp + 0x0C], 0
    mov eax, [ebx + 0x1E8]
    mov eax, [eax + 0x128]
    test eax, eax
    jz .scanned
.action:
    mov ecx, [eax]
    cmp dword [ecx + 0x14], NO_UPDATE
    jne .ready
    mov eax, [eax + 8]
    test eax, eax
    jnz .action
    jmp .scanned
.ready:
    mov dword [esp + 0x0C], 1
.scanned:
    mov edi, [ebx + 0x19C]      ; the first particle, as at the site
    jmp PARTICLES

global particle_actions_update
particle_actions_update:        ; the jump from 0x35F1BE: EBX the instance, EDI the particle
    WALK 0x10, UPDATED

global particle_actions_ready
particle_actions_ready:         ; the jump from 0x3606C5 (patch 298's growth ends here too)
    cmp dword [esp + 0x0C], 0
    jne .walk
    xor eax, eax                ; as the game's walk ends: EAX and the iterator 0
    mov [esp + 0x10], eax
    jmp READY
.walk:
    WALK 0x14, READY
