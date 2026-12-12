; Patch 356: a static surface's vertices for its streaming factor, two at a
; time in SSE2 (rust/patches/src/static_mesh_uv.toml's `code` hook).
;
; static_render_surface::load (0x16EA30) copies each vertex's position and
; widens its two binary16 UVs (0xF66D0, a call each) into a 20-byte record of
; a stack buffer, appending it through buffer_vector's checked push (0x170D30),
; for calculate_streaming_texture_factor (0x1C83B0): 0x16EC05..0x16EC5A, for
; every vertex of every static surface loaded. Here two vertices a turn: the
; position copied as 16 bytes (its fourth word overwritten by U; strides 28
; and 32 keep it inside the record), the four halves widened exactly in SSE2
; lanes (normals rebiased, subnormals as significand * 2^-24, signs kept). A
; record with an infinite or NaN half, or a count whose 20 * n wrapped, goes
; through the game's own code from that vertex, which comes back here.
; check_static_mesh_uv_026g.py compares the records with the game's.
BITS 32
section .text
global static_mesh_uv

; XMM0 holds up to four finite binary16 coordinates in its low words.
; Expand normals by shifting the significand and rebiasing the exponent.
; A half subnormal is its significand times 2^-24, exact in binary32.
%macro expand_uvs 0
    pxor xmm1, xmm1
    punpcklwd xmm0, xmm1
    movdqa xmm1, xmm0
    pand xmm0, [magnitude]
    psrld xmm1, 15
    pslld xmm1, 31
    movdqa xmm2, xmm0
    pslld xmm2, 13
    paddd xmm2, [exponent_bias]
    movdqa xmm3, [first_normal]
    pcmpgtd xmm3, xmm0
    cvtdq2ps xmm0, xmm0
    mulps xmm0, [unit]
    pand xmm0, xmm3
    pandn xmm3, xmm2
    por xmm0, xmm3
    por xmm0, xmm1
%endmacro

; static_render_surface::load already allocated 20 * vertex_count bytes on its
; stack. EDI points at the current 28- or 32-byte vertex. Zero count skips us.
static_mesh_uv:
    ; Preserve stock's append checks if its 32-bit allocation size wrapped.
    cmp dword [ebx+0x10], 0xffffffff / 20
    ja .stock_vertex
    push ebx
    mov ebx, [ebx+0x10]
    sub ebx, [ebp-0x0c]         ; vertices left, including this one
    mov esi, [ebp-0x20]         ; next output record
    mov ecx, [ebp-8]            ; input stride
.next:
    cmp ebx, 2
    jb .one
    movd xmm0, [edi+24]
    movd xmm1, [edi+ecx+24]
    punpckldq xmm0, xmm1        ; u0, v0, u1, v1
    movdqa xmm2, xmm0
    pand xmm2, [half_exponent]
    pcmpeqw xmm2, [half_exponent]
    pmovmskb edx, xmm2
    test edx, edx
    jnz .one

    ; The 16-byte copies are inside both records. The fourth word is
    ; immediately overwritten with U. Neither buffer requires alignment.
    movdqu xmm2, [edi]
    movdqu [esi], xmm2
    movdqu xmm2, [edi+ecx]
    movdqu [esi+20], xmm2
    expand_uvs
    movq [esi+12], xmm0
    movhps [esi+32], xmm0
    lea edi, [edi+ecx*2]
    add esi, 40
    sub ebx, 2
    jnz .next
.done:
    pop ebx
    mov eax, [ebp-0x24]         ; the native streaming factor takes the start
    jmp 0x16ec5f

.one:
    mov eax, [edi+24]
    mov edx, eax
    and edx, 0x7c007c00
    cmp dx, 0x7c00
    je .native
    shr edx, 16
    cmp edx, 0x7c00
    je .native
    movdqu xmm2, [edi]
    movdqu [esi], xmm2
    movd xmm0, eax
    expand_uvs
    movq [esi+12], xmm0
    add edi, ecx
    add esi, 20
    dec ebx
    jnz .next
    jmp .done

.native:
    ; Keep the native half conversion and final x87 store for a nonfinite
    ; UV. The following iteration re-enters with the native index advanced.
    mov ecx, ebx
    pop ebx
    mov eax, [ebx+0x10]
    sub eax, ecx
    mov [ebp-0x0c], eax
    mov [ebp-0x20], esi
.stock_vertex:
    mov eax, [edi+8]
    movq xmm0, [edi]
    jmp 0x16ec0f

align 16
half_exponent: times 8 dw 0x7c00
magnitude:     times 4 dd 0x7fff
exponent_bias: times 4 dd 0x38000000
first_normal:  times 4 dd 1024
unit:          times 4 dd 0x33800000
