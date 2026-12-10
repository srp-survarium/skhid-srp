BITS 32
section .text
global anisotropy_sampler, option_initialize, option_apply_value

; Patch 347: Texture filtering, 16x or 8x (client_patch.md, README "Texture filtering: 16x or 8x";
; docs/notes/graphics-options.md). The command r_max_anisotropic (options+CCh, 0..16, the stock
; default 4) keeps its stock scale: 4 and above is 16x, below it 8x. The Graphics list shows two
; choices, 8x and 16x (the stock label table's last two), which write 3 and 4.

R_MAX_ANISOTROPIC equ 0xa06588  ; the command's name, the one string its registration and the menu use
ANISOTROPY_BASE equ 3           ; the stored value of the list's first choice (8x)

; register_samplers (0x157730) at 0x1577BA, `mov dword [esp+30h],8`: s_anisotropic's
; MaxAnisotropy. 16 from a value of 4 and above, 8 below. The function runs at the renderer's
; start and again at an options change whose reasons hold 20h, r_max_anisotropic's ("recreate
; samplers": engine_world::end_render_options_changing, 0x118185..0x11818E). Only EAX is used,
; kept; the flags change (the next instruction is the call 0x3C1D20, which sets them).
anisotropy_sampler:
    push eax
    mov eax, [0x2260498]
    cmp dword [eax+0xcc], 4
    pop eax
    mov dword [esp+0x30], 8
    jb .back
    mov dword [esp+0x30], 16
.back:
    jmp 0x1577c2

; options_item_int::initialize (0x261130), its whole body: the list's index from its command's
; value, no further than its last choice (+1Ch the count; +1Eh and +1Dh as the original). The
; Texture filtering list counts from ANISOTROPY_BASE: 0..3 (the stock Off, 2x, 4x, 8x) are its 8x,
; 4 and above its 16x. The monitor list (the same initialize) has a count of 0 until it lists the
; monitors: no limit then. ECX the item; EAX and EDX change, as the original's.
option_initialize:
    xor eax, eax
    mov edx, [ecx+0x8]
    test edx, edx
    je .store
    cmp dword [edx+0x10], R_MAX_ANISOTROPIC
    mov edx, [edx+0x40]
    mov eax, [edx]
    jne .clamp
    sub eax, ANISOTROPY_BASE
    jae .clamp
    xor eax, eax
.clamp:
    movzx edx, byte [ecx+0x1c]
    dec edx
    cmp eax, edx
    jbe .store
    mov eax, edx
.store:
    mov [ecx+0x1e], al
    mov [ecx+0x1d], al
    ret

; options_item_int::apply (0x2612A0) at 0x2612AA, `mov al,[esi+1Dh]` / `mov [esi+1Eh],al`: the
; index kept as the saved one, the value it formats ("%d", 0x2612BC) from AL. Texture filtering's
; is its index + ANISOTROPY_BASE. ESI the item. The flags of the original's `cmp dword [esi+8],0`
; (0x2612A6), which its next instruction (je 0x2612F1) reads, are made again; EDX is free there.
option_apply_value:
    mov al, [esi+0x1d]
    mov [esi+0x1e], al
    mov edx, [esi+0x8]
    test edx, edx
    je .back
    cmp dword [edx+0x10], R_MAX_ANISOTROPIC
    jne .back
    add al, ANISOTROPY_BASE
.back:
    cmp dword [esi+0x8], 0
    jmp 0x2612b0
