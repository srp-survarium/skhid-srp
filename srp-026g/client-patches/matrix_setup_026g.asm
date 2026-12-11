; Patch 237 (build 2777): a draw's matrices cost the render thread less, the
; same bytes (rust/patches/src/matrix_setup.toml's two `code` hooks; README
; "A draw's matrices without stalls").
;
; - matrix_setup_transpose (0x58B70, transpose(float4x4 const&), the whole
;   function; ECX the source, EAX the result, returned in EAX): each of the
;   original's four rows was four 4-byte stores to the stack read back as two
;   8-byte loads, a stalled store forward each. Here a row is gathered into
;   four registers and written, in the original's order (all of a row's reads
;   before its writes, so a result over its source comes out as the
;   original's); every register as the original leaves it, XMM0 the last
;   8 bytes written (the original's last movq) and the rest kept.
; - matrix_setup_set_w (0x149D10, renderer_context::set_w; EAX the world
;   matrix, [esp+4] the context, ret 4): the products into the context's own
;   fields by the game's multiply_affine, mul4x4 and try_invert, without its
;   six 64-byte `rep movs` copies through the stack, and the four transposes
;   inline (SSE shuffles: bits moved, no arithmetic); then the original's own
;   constant sets at 0x149E08 with its frame (EBX the context, EDI, ESI, EBX
;   pushed below EBP), which pop it as the original does.
bits 32
section .text

%include "engine_026g.inc"

%define CTX_W 4D98h             ; m_w
%define CTX_W_T 4DD8h           ; m_w_transposed
%define CTX_V 4E18h             ; m_v
%define CTX_WV_INV_T 4F18h      ; m_wv_inverted_transposed
%define CTX_P 4F58h             ; m_p
%define CTX_WV 5018h            ; m_wv
%define CTX_WV_T 5058h          ; m_wv_transposed
%define CTX_WVP 5118h           ; m_wvp
%define CTX_WVP_T 5158h         ; m_wvp_transposed
%define SET_W_CONSTANTS 0x149E08    ; set_w's mov edi,[2260490h], its constant sets and epilogue

global matrix_setup_transpose
matrix_setup_transpose:
    push ebx
    push edx
    push esi
    push edi
%assign row 0
%rep 4
    mov ebx, [ecx + row]
    mov edx, [ecx + row + 10h]
    mov esi, [ecx + row + 20h]
    mov edi, [ecx + row + 30h]
    mov [eax + row * 4], ebx
    mov [eax + row * 4 + 4], edx
    mov [eax + row * 4 + 8], esi
    mov [eax + row * 4 + 0Ch], edi
%assign row row + 4
%endrep
    movq xmm0, [eax + 38h]
    pop edi
    pop esi
    pop edx
    pop ebx
    ret

; the matrix at %1 transposed into %2 (the same address or another), XMM0..5
%macro TRANSPOSE 2
    movups xmm0, [%1]
    movups xmm1, [%1 + 10h]
    movups xmm2, [%1 + 20h]
    movups xmm3, [%1 + 30h]
    movaps xmm4, xmm0
    unpcklps xmm0, xmm1         ; a0 b0 a1 b1
    unpckhps xmm4, xmm1         ; a2 b2 a3 b3
    movaps xmm5, xmm2
    unpcklps xmm2, xmm3         ; c0 d0 c1 d1
    unpckhps xmm5, xmm3         ; c2 d2 c3 d3
    movaps xmm1, xmm0
    movlhps xmm0, xmm2          ; a0 b0 c0 d0
    movhlps xmm2, xmm1          ; a1 b1 c1 d1
    movaps xmm3, xmm4
    movlhps xmm4, xmm5          ; a2 b2 c2 d2
    movhlps xmm5, xmm3          ; a3 b3 c3 d3
    movups [%2], xmm0
    movups [%2 + 10h], xmm2
    movups [%2 + 20h], xmm4
    movups [%2 + 30h], xmm5
%endmacro

global matrix_setup_set_w
matrix_setup_set_w:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    mov ebx, [ebp + 8]
    movups xmm0, [eax]          ; m_w = the matrix
    movups xmm1, [eax + 10h]
    movups xmm2, [eax + 20h]
    movups xmm3, [eax + 30h]
    movups [ebx + CTX_W], xmm0
    movups [ebx + CTX_W + 10h], xmm1
    movups [ebx + CTX_W + 20h], xmm2
    movups [ebx + CTX_W + 30h], xmm3
    lea eax, [ebx + CTX_WV]     ; m_wv = m_w * m_v
    push eax
    lea eax, [ebx + CTX_V]
    push eax
    lea eax, [ebx + CTX_W]
    push eax
    call engine_multiply_affine
    lea eax, [ebx + CTX_WVP]    ; m_wvp = mul4x4(m_wv, m_p)
    push eax
    lea eax, [ebx + CTX_P]
    push eax
    lea eax, [ebx + CTX_WV]
    push eax
    call engine_mul4x4
    add esp, 24
    movups xmm0, [ebx + CTX_WV] ; m_wv_inverted_transposed = m_wv, inverted in place
    movups xmm1, [ebx + CTX_WV + 10h]
    movups xmm2, [ebx + CTX_WV + 20h]
    movups xmm3, [ebx + CTX_WV + 30h]
    movups [ebx + CTX_WV_INV_T], xmm0
    movups [ebx + CTX_WV_INV_T + 10h], xmm1
    movups [ebx + CTX_WV_INV_T + 20h], xmm2
    movups [ebx + CTX_WV_INV_T + 30h], xmm3
    lea eax, [ebx + CTX_WV_INV_T]
    push eax
    push eax
    call engine_try_invert
    add esp, 8
    TRANSPOSE ebx + CTX_WV_INV_T, ebx + CTX_WV_INV_T
    TRANSPOSE ebx + CTX_W, ebx + CTX_W_T
    TRANSPOSE ebx + CTX_WV, ebx + CTX_WV_T
    TRANSPOSE ebx + CTX_WVP, ebx + CTX_WVP_T
    jmp SET_W_CONSTANTS
